//! The wardrobe: each character's clothes (the inventory's clothing table) and saved outfits
//! (`PlayerAppearance`). What is known about both is in docs/WARDROBE-SAVE-NOTES.md.
//!
//! - A garment is a row of the clothing table `$0x9098d12e` under the character's `wardrobe` row,
//!   registered in the inventory's registry as `(row << 4) | 4`. Adding one is a new row there,
//!   the way a weapon is added to the weapons table.
//! - `PlayerAppearance` > `PlayerSavedOutfits` has, per character (`$key` = joaat of
//!   `player_lucia` / `player_jason`), 31 saved outfits (a list of garment item and state each)
//!   and the outfit being worn (`ActiveOutfitSlot`, `PreferredActiveOutfitSlot`).
//! - Changing the worn outfit, or an outfit's garments, has not been tried in the game: TRIAL.

use super::*;

const K_CLOTHING: &str = "$0x9098d12e";
const K_WEAR_STATUS: &str = "$0x9dac6294";
/// The clothing table's columns, in the order a row is written.
const CLOTHING_COLUMNS: [&str; 7] = [K_INV_GUIDS, K_INV_PARENT_IDX, K_INV_ITEMS, K_INV_SLOTS, K_INV_QUANTITIES, K_WEAR_STATUS, K_INV_FLAGS];
const K_APPEARANCE: &str = "$0x9653b39d";
const K_PER_CHARACTER: &str = "$0x32fe6867";
const K_SAVED_OUTFITS: &str = "$0x05d6ce7c";
const K_INCLUDED_KITS: &str = "$0xfb5bb20d";
const K_KIT_NAME: &str = "$0x65121749";
const K_STATE_NAME: &str = "$0x3eaddcd7";
const K_ACTIVE: &str = "$0x6a7e136d";
const K_PREFERRED: &str = "$0x8272bc03";
/// The state a garment is usually in (the StateName of most outfit kits).
pub const STATE_DEFAULT: u32 = 0x44e2_1c90;
/// Registry type of a clothing row.
const REGISTRY_CLOTHING: i64 = 4;
/// The most garments one outfit can list here (the game's own full sets list about 50).
pub const OUTFIT_MAX: usize = 60;

/// One character's clothing table, when laid out as in the saves examined.
#[derive(Clone, Debug)]
pub struct Closet {
    /// Guid of the character's `wardrobe` row in the main table.
    wardrobe: i64,
    /// Closing bracket of each column, in `CLOTHING_COLUMNS` order.
    ends: [usize; 7],
    rows: usize,
    pub clothes: Vec<Garment>,
    /// The span of each row's value in the flags column (where `worn` is written).
    flag_spans: Vec<Span>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Garment {
    pub item: u32,
    pub slot: u32,
    /// Marked as worn in the save.
    pub worn: bool,
}

/// A saved outfit: its key and its garments as (item, state).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outfit {
    pub key: u32,
    pub kits: Vec<(u32, u32)>,
    /// The `IncludedKits` array, brackets included.
    kits_span: Span,
}

/// One character's saved outfits and the one being worn.
#[derive(Clone, Debug)]
pub struct Outfits {
    pub list: Vec<Outfit>,
    pub active: u32,
    active_span: Span,
    preferred_span: Option<Span>,
}

/// The hash in a `{"$data":"0x........"}` value.
fn hash_value(b: &[u8], v: usize) -> Res<Option<(Span, u32)>> {
    if b.get(v) != Some(&b'{') {
        return Ok(None);
    }
    let Some(d) = obj_get(b, v, "$data")? else { return Ok(None) };
    let end = skip_value(b, d)?;
    let text = std::str::from_utf8(&b[d..end]).map_err(|_| "A hash value is not text.")?;
    let hex = text.trim_matches('"').trim_start_matches("0x");
    let Ok(h) = u32::from_str_radix(hex, 16) else { return Ok(None) };
    Ok(Some(((v, skip_value(b, v)?), h)))
}

/// The clothing table of inventory `n` (0 Lucia, 1 Jason), when it is laid out as in the saves examined.
pub(super) fn parse_closet(b: &[u8], code: usize, n: usize) -> Res<Option<Closet>> {
    let inventory = find_block(b, code, K_INVENTORY_BLOCK, "inventory block")?;
    let inventories = arr_spans(b, need(b, inventory, K_INVENTORIES, "inventory list")?)?;
    let Some(inv) = inventories.get(n).map(|s| s.0) else { return Ok(None) };
    let (Some(main), Some(table)) = (obj_get(b, inv, K_INV_MAIN)?, obj_get(b, inv, K_CLOTHING)?) else { return Ok(None) };
    // Exactly the seven known columns, all of one length.
    let mut seen = 0;
    obj_walk(b, table, |_, _| {
        seen += 1;
        false
    })?;
    if seen != CLOTHING_COLUMNS.len() {
        return Ok(None);
    }
    let mut ends = [0usize; 7];
    let mut rows = None;
    for (k, key) in CLOTHING_COLUMNS.iter().enumerate() {
        let Some(at) = obj_get(b, table, key)? else { return Ok(None) };
        let Some((end, len)) = array_end(b, at)? else { return Ok(None) };
        if *rows.get_or_insert(len) != len {
            return Ok(None);
        }
        ends[k] = end;
    }
    let rows = rows.unwrap_or(0);
    // Every row registered as a clothing row, numbered 0..rows.
    let registry = ints(b, need(b, inv, K_INV_REGISTRY, "item registry")?)?;
    let mut numbers: Vec<i64> = registry.iter().filter(|&&v| v & 15 == REGISTRY_CLOTHING).map(|&v| v >> 4).collect();
    numbers.sort_unstable();
    if numbers != (0..rows as i64).collect::<Vec<_>>() {
        return Ok(None);
    }
    // The wardrobe row the clothes hang under.
    let column = |from: usize, key: &str| -> Res<Vec<i64>> { ints(b, need(b, from, key, "inventory column")?) };
    let (guids, items, slots) = (column(main, K_INV_GUIDS)?, column(main, K_INV_ITEMS)?, column(main, K_INV_SLOTS)?);
    let (want_item, want_slot) = (joaat("wardrobe"), joaat("slotid_wardrobe"));
    let Some(w) = (0..guids.len()).find(|&i| items[i] as u32 == want_item && slots[i] as u32 == want_slot) else { return Ok(None) };
    let (c_items, c_slots) = (column(table, K_INV_ITEMS)?, column(table, K_INV_SLOTS)?);
    let flags = need(b, table, K_INV_FLAGS, "clothing flags")?;
    let flags = if b.get(flags) == Some(&b'[') { arr_spans(b, flags)? } else { typed_array(b, flags)? };
    if c_items.len() != rows || c_slots.len() != rows || flags.len() != rows {
        return Ok(None);
    }
    let clothes = (0..rows).map(|i| Garment { item: c_items[i] as u32, slot: c_slots[i] as u32, worn: &b[flags[i].0..flags[i].1] == b"true" }).collect();
    Ok(Some(Closet { wardrobe: guids[w], ends, rows, clothes, flag_spans: flags }))
}

/// Each character's saved outfits, [Lucia, Jason], when laid out as in the saves examined.
pub(super) fn parse_outfits(b: &[u8], code: usize) -> Res<[Option<Outfits>; 2]> {
    let mut out = [None, None];
    let Ok(appearance) = find_block(b, code, K_APPEARANCE, "appearance") else { return Ok(out) };
    let Some(list) = obj_get(b, appearance, K_PER_CHARACTER)? else { return Ok(out) };
    let owners = [joaat("player_lucia"), joaat("player_jason")];
    for entry in arr_spans(b, list)? {
        let Some(key) = obj_get(b, entry.0, "$key")? else { continue };
        let key_end = skip_value(b, key)?;
        let Some(owner) = std::str::from_utf8(&b[key..key_end]).ok().and_then(|t| u32::from_str_radix(t.trim_matches('"').trim_start_matches("0x"), 16).ok()) else { continue };
        let Some(c) = owners.iter().position(|&o| o == owner) else { continue };
        let (Some(saved), Some(active)) = (obj_get(b, entry.0, K_SAVED_OUTFITS)?, obj_get(b, entry.0, K_ACTIVE)?) else { continue };
        let Some((active_span, active)) = hash_value(b, active)? else { continue };
        let preferred_span = match obj_get(b, entry.0, K_PREFERRED)? {
            Some(v) => hash_value(b, v)?.map(|(s, _)| s),
            None => None,
        };
        let mut outfits = Vec::new();
        let mut sound = true;
        for slot in arr_spans(b, saved)? {
            let Some(k) = obj_get(b, slot.0, "$key")? else {
                sound = false;
                break;
            };
            let k_end = skip_value(b, k)?;
            let Some(key) = std::str::from_utf8(&b[k..k_end]).ok().and_then(|t| u32::from_str_radix(t.trim_matches('"').trim_start_matches("0x"), 16).ok()) else {
                sound = false;
                break;
            };
            let Some(kits_at) = obj_get(b, slot.0, K_INCLUDED_KITS)? else {
                sound = false;
                break;
            };
            if b.get(kits_at) != Some(&b'[') {
                sound = false;
                break;
            }
            let mut kits = Vec::new();
            for kit in arr_spans(b, kits_at)? {
                let (Some(name), Some(state)) = (obj_get(b, kit.0, K_KIT_NAME)?, obj_get(b, kit.0, K_STATE_NAME)?) else {
                    sound = false;
                    break;
                };
                match (hash_value(b, name)?, hash_value(b, state)?) {
                    (Some((_, n)), Some((_, s))) => kits.push((n, s)),
                    _ => sound = false,
                }
            }
            outfits.push(Outfit { key, kits, kits_span: (kits_at, skip_value(b, kits_at)?) });
        }
        if sound && outfits.iter().any(|o| o.key == active) {
            out[c] = Some(Outfits { list: outfits, active, active_span, preferred_span });
        }
    }
    Ok(out)
}

/// The text of an outfit's `IncludedKits` array.
fn kits_text(kits: &[(u32, u32)]) -> String {
    let entries: Vec<String> =
        kits.iter().map(|&(item, state)| format!("{{\"{K_KIT_NAME}\":{{\"$data\":\"0x{item:08x}\"}},\"{K_STATE_NAME}\":{{\"$data\":\"0x{state:08x}\"}}}}")).collect();
    format!("[{}]", entries.join(","))
}

/// The catalog garment with this item, as (item, slot, code).
pub fn catalog_garment(item: u32) -> Option<&'static (u32, u32, &'static str)> {
    use std::{collections::HashMap, sync::OnceLock};
    static BY_ITEM: OnceLock<HashMap<u32, usize>> = OnceLock::new();
    let map = BY_ITEM.get_or_init(|| crate::garments::GARMENTS.iter().enumerate().map(|(i, g)| (g.0, i)).collect());
    map.get(&item).map(|&i| &crate::garments::GARMENTS[i])
}

impl Save {
    /// A character's clothes, when the save's clothing table can be read.
    pub fn clothes(&self, character: usize) -> Option<&[Garment]> {
        self.closets.get(character)?.as_ref().map(|c| c.clothes.as_slice())
    }

    /// A character's saved outfits, when they can be read.
    pub fn outfits(&self, character: usize) -> Option<&Outfits> {
        self.outfits.get(character)?.as_ref()
    }

    /// True when a catalog garment can be added for a character: the clothing table can take a
    /// row and the character does not have it yet.
    pub fn can_add_garment(&self, character: usize, item: u32) -> bool {
        self.closets.get(character).and_then(|c| c.as_ref()).is_some_and(|c| !c.clothes.iter().any(|g| g.item == item))
            && self.money.inventories.get(character).is_some_and(|i| i.is_some())
            && catalog_garment(item).is_some()
    }

    /// The wardrobe edits: new clothing rows (into `appends`), and the worn outfit and outfit
    /// contents (into `out`). `live` is the shared state of rows added to each inventory.
    pub(super) fn wardrobe_edits(
        &self,
        edits: &Edits,
        out: &mut Vec<(Span, String)>,
        appends: &mut std::collections::BTreeMap<usize, String>,
        live: &mut [Option<(usize, Vec<i64>, std::collections::HashSet<i64>)>; 2],
    ) -> Res<[usize; 2]> {
        let mut added = [0usize; 2];
        let mut seen = std::collections::HashSet::new();
        for &(c, item) in &edits.new_garments {
            if c > 1 || !seen.insert((c, item)) {
                continue;
            }
            if !self.can_add_garment(c, item) {
                return Err("That garment cannot be added for this character.".into());
            }
            let (Some(closet), Some(meta)) = (self.closets[c].as_ref(), self.money.inventories[c].as_ref()) else { continue };
            let &(_, slot, _) = catalog_garment(item).ok_or("That garment is not in the catalog.")?;
            let st = live[c].get_or_insert_with(|| (meta.rows, meta.parents.clone(), meta.used.clone()));
            let guid = fresh_guid(meta.max_guid, &mut st.2);
            let parent = parent_index(&mut st.1, closet.wardrobe, meta.parents_end, appends);
            let row = [guid.to_string(), parent.to_string(), item.to_string(), slot.to_string(), "1".to_string(), "0".to_string(), "false".to_string()];
            for (end, text) in closet.ends.iter().zip(row) {
                appends.entry(*end).or_default().push_str(&format!(",{text}"));
            }
            appends.entry(meta.registry_end).or_default().push_str(&format!(",{}", (((closet.rows + added[c]) as i64) << 4) | REGISTRY_CLOTHING));
            added[c] += 1;
        }
        // Outfits: what they list, then which is worn.
        for (c, key, kits) in &edits.outfit_kits {
            let o = self.outfits.get(*c).and_then(|o| o.as_ref()).ok_or("This character's outfits cannot be read.")?;
            let outfit = o.list.iter().find(|x| x.key == *key).ok_or("That outfit is not in this save.")?;
            if kits.len() > OUTFIT_MAX {
                return Err("An outfit can hold at most 60 garments here.".into());
            }
            // A garment one of the cloned outfits lists counts too: the game's own outfits list
            // garments the character does not have in the clothing table, and wears them.
            let owned = |item: u32| {
                self.clothes(*c).is_some_and(|cl| cl.iter().any(|g| g.item == item))
                    || edits.new_garments.iter().any(|&(who, it)| who == *c && it == item)
                    || crate::outfit_presets::OUTFIT_PRESETS.iter().any(|p| p.character == *c && p.kits.iter().any(|k| k.0 == item))
            };
            // A garment put into the outfit must be one the character has; what the outfit
            // already listed stays (the game's own outfits also list garments of other places).
            if kits.iter().any(|&(item, _)| !outfit.kits.iter().any(|k| k.0 == item) && !owned(item)) {
                return Err("An outfit can only get garments the character owns.".into());
            }
            if kits != &outfit.kits {
                out.push((outfit.kits_span, kits_text(kits)));
            }
        }
        for c in 0..2 {
            let Some(o) = self.outfits[c].as_ref() else { continue };
            let want = edits.outfit[c];
            if want == o.active {
                continue;
            }
            if !o.list.iter().any(|x| x.key == want) {
                return Err("That outfit is not in this save.".into());
            }
            let text = format!("{{\"$data\":\"0x{want:08x}\"}}");
            out.push((o.active_span, text.clone()));
            if let Some(span) = o.preferred_span {
                out.push((span, text));
            }
        }
        // Wearing an outfit also takes off the clothes the game keeps worn outside it: any
        // clothing row still flagged worn that the worn outfit does not list. Without this the
        // game shows them as "also worn" on top of the outfit (a hoodie, socks, shoes...).
        for c in 0..2 {
            if !edits.worn_set[c] {
                continue;
            }
            let Some(closet) = self.closets[c].as_ref() else { continue };
            let want = edits.outfit[c];
            let target = edits
                .outfit_kits
                .iter()
                .find(|e| e.0 == c && e.1 == want)
                .map(|e| e.2.as_slice())
                .or_else(|| self.outfits[c].as_ref().and_then(|o| o.list.iter().find(|x| x.key == want)).map(|x| x.kits.as_slice()));
            let target = target.unwrap_or(&[]);
            for (i, g) in closet.clothes.iter().enumerate() {
                if g.worn && !target.iter().any(|k| k.0 == g.item) {
                    out.push((closet.flag_spans[i], "false".to_string()));
                }
            }
        }
        Ok(added)
    }
}
