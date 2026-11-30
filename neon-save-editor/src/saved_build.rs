use super::*;
use std::collections::{HashMap, HashSet};

/// A parked vehicle and its fitted inventory, independent of the source save's keys and GUIDs.
/// Child parent 0 is the vehicle, and 1 is the first child in this list.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SavedBuild {
    pub model: u32,
    pub(super) item: u32,
    pub(super) config: u32,
    pub(super) preset: u32,
    record: Vec<u8>,
    pub(super) children: Vec<(usize, u32, u32, i64, bool)>,
}

impl SavedBuild {
    pub fn inventory_item(&self) -> u32 {
        self.item
    }

    /// Record bytes 24-25 (0 = none).
    pub fn number(&self) -> u16 {
        u16::from_le_bytes([self.record[24], self.record[25]])
    }

    /// The row's serial (the config column).
    pub fn serial(&self) -> u32 {
        self.config
    }

    /// The rows fitted under the vehicle, as (item, slot, flag), in save order.
    pub fn fitted_rows(&self) -> Vec<(u32, u32, bool)> {
        self.children.iter().map(|c| (c.1, c.2, c.4)).collect()
    }

    pub fn spec(&self) -> u32 {
        u32::from_le_bytes(self.record[16..20].try_into().unwrap())
    }

    /// The model the vehicle is listed under: its own, or for a body variant the model whose spec
    /// its record names.
    pub fn base(&self) -> Option<&'static crate::vehicles::Model> {
        crate::vehicles::model(self.model).or_else(|| crate::vehicles::MODELS.iter().find(|m| spec_hash(m.id) == self.spec()))
    }

    fn special(&self) -> Option<&'static str> {
        special_name(self.preset, self.model, self.base())
    }

    /// The name the vehicle goes by, as the Garage shows an owned one.
    pub fn name(&self) -> String {
        vehicle_name(self.model, self.spec(), self.base(), self.special())
    }

    /// How many parts its record lists.
    pub fn parts(&self) -> usize {
        u32::from_le_bytes(self.record[38..42].try_into().unwrap()) as usize
    }

    /// The section-one parts in the validated parked record, in save order.
    pub fn part_hashes(&self) -> impl Iterator<Item = u32> + '_ {
        self.record[42..42 + self.parts() * 4].chunks_exact(4).map(|bytes| u32::from_le_bytes(bytes.try_into().unwrap()))
    }

    /// One line on what the copy holds.
    pub fn about(&self) -> String {
        let base = self.base();
        let kind = match (self.special(), base) {
            (Some(_), Some(m)) => m.name,
            (_, Some(m)) => m.class,
            _ => "Vehicle",
        };
        let fitted = match self.children.len() {
            0 => "nothing fitted".to_string(),
            1 => "1 fitted item".to_string(),
            n => format!("{n} fitted items"),
        };
        format!("{kind}  ·  {} parts  ·  {fitted}", self.parts())
    }

    pub(super) fn record_with_plate(&self, plate: &str) -> Vec<u8> {
        let mut record = self.record.clone();
        let at = record.len() - 20;
        record[at..at + PLATE_LEN].copy_from_slice(&plate_bytes(plate));
        record
    }
}

impl Save {
    /// Extract self-contained parked land vehicles, using the source vehicle's actual keys to
    /// join the packed record and inventory. A trunk can travel empty, never with its contents.
    pub fn saved_builds(&self) -> Res<Vec<SavedBuild>> {
        let b = &self.jsav;
        let code = need(b, self.span.0, "CodeSaveBlocks", "code blocks")?;
        let block = find_block(b, code, K_INVENTORY_BLOCK, "inventory")?;
        let inventories = arr_spans(b, need(b, block, K_INVENTORIES, "inventories")?)?;
        let mut builds = Vec::new();
        for (n, inv) in inventories.iter().take(2).enumerate() {
            let Some(meta) = &self.money.inventories[n] else { continue };
            let Some(table) = obj_get(b, inv.0, K_INV_VEHICLES)? else { continue };
            let main = need(b, inv.0, K_INV_MAIN, "inventory items")?;
            let column = |table, key| ints(b, need(b, table, key, "inventory column")?);
            let keys = column(table, K_VEH_SAVE_KEYS)?;
            let owners = column(table, K_INV_GUIDS)?;
            let items = column(table, K_INV_ITEMS)?;
            let configs = column(table, "$0x851442d9")?;
            let presets = column(table, "$0xcba9e511")?;
            if [owners.len(), items.len(), configs.len(), presets.len()].iter().any(|&l| l != keys.len()) {
                continue;
            }
            let guids = column(main, K_INV_GUIDS)?;
            let parent_indices = column(main, K_INV_PARENT_IDX)?;
            let mods = column(main, K_INV_ITEMS)?;
            let slots = column(main, K_INV_SLOTS)?;
            let qty = column(main, K_INV_QUANTITIES)?;
            let flags = need(b, main, K_INV_FLAGS, "item flags")?;
            let flags = if b[flags] == b'[' { arr_spans(b, flags)? } else { typed_array(b, flags)? };
            if [guids.len(), parent_indices.len(), mods.len(), slots.len(), qty.len(), flags.len()].iter().any(|&l| l != meta.rows) {
                continue;
            }
            let mut under: HashMap<i64, Vec<usize>> = HashMap::new();
            for (i, &index) in parent_indices.iter().enumerate() {
                if let Some(&guid) = meta.parents.get(index as usize) {
                    under.entry(guid).or_default().push(i);
                }
            }
            for (i, &key) in keys.iter().enumerate().filter(|(_, k)| **k != 0) {
                let Some(car) = self.vehicles.iter().find(|v| v.key == key as u32 && v.parked) else { continue };
                let Some(model) = crate::vehicles::model(car.model).or(car.base) else { continue };
                if matches!(model.class, "Boat" | "Plane" | "Helicopter" | "Train") {
                    continue;
                }
                // Any other aircraft too (the jet is listed as military): its row is under a car's name.
                if crate::builds::find(model.hash).is_some_and(|stock| stock.air) {
                    continue;
                }
                let raw = &car.bytes;
                // Only the parked layouts used by the game and the stock generator.
                let word = |at| u32::from_le_bytes(raw[at..at + 4].try_into().unwrap());
                if word(8) != 10 || word(26) != 1 {
                    continue;
                }
                let len = word(30) as usize;
                if len != 4 + 4 * word(38) as usize || 38 + len > raw.len() - 32 {
                    continue;
                }
                let mut at = 38 + len;
                if word(at) == 5 && word(at + 4) == 12 {
                    at += 24;
                }
                if at + 32 != raw.len() || word(at) != 7 {
                    continue;
                }
                let mut children = Vec::new();
                let mut pending = vec![(owners[i], 0)];
                let mut seen = HashSet::from([owners[i]]);
                while let Some((owner, parent)) = pending.pop() {
                    for &j in under.get(&owner).into_iter().flatten() {
                        if !seen.insert(guids[j]) {
                            return Err("Vehicle inventory has duplicate links.".into());
                        }
                        let slot = slots[j] as u32;
                        children.push((parent, mods[j] as u32, slot, qty[j], &b[flags[j].0..flags[j].1] == b"true"));
                        if slot != joaat(TRUNK_SLOT) {
                            pending.push((guids[j], children.len()));
                        }
                    }
                }
                // The older generator's spec-only police conversions have no fitted inventory.
                if children.is_empty()
                    && police_spec(model) == Some(word(16))
                    && crate::builds::find(model.hash)
                        .is_some_and(|stock| stock.parts.len() == word(38) as usize && stock.parts.iter().enumerate().all(|(i, &p)| word(42 + 4 * i) == p))
                {
                    continue;
                }
                let mut record = raw.clone();
                let plate_at = record.len() - 20;
                record[plate_at..plate_at + PLATE_LEN].fill(b' ');
                builds.push(SavedBuild { model: car.model, item: items[i] as u32, config: configs[i] as u32, preset: presets[i] as u32, record, children });
            }
        }
        Ok(builds)
    }
}
