//! JSAV v3 document: locate fitness levels and money, and patch them in place.
//!
//! The JSON body is never re-serialised. It contains 64-bit integers and fixed six-decimal floats
//! that a parse-and-rewrite would alter, so values are replaced token by token and the block index
//! is rebuilt afterwards.

use crate::codec::Res;
#[path = "closet.rs"]
mod closet;
#[path = "saved_build.rs"]
mod saved_build;
pub use closet::{catalog_garment, Garment, Outfits, OUTFIT_MAX, STATE_DEFAULT};
pub use saved_build::SavedBuild;

pub const MAX_LEVEL: u8 = 3;
pub const CASH_MAX: i64 = 20_000;
/// The one checking amount allowed past the deposit boxes' limit. The game cuts every money entry
/// back to its box's limit when the save loads, so the excess is never put into one entry: it is
/// spread over extra entries ("stacks") under the boxes, each within the limit. The game counts
/// every entry under a box (Save Garage's notes: GarlicSaves fills a bank this way with the
/// 85,000 box, reported tested in game).
pub const OVERDRIVE: i64 = 999_999_999;
/// The box other tools stack in, and how many of its stacks are written before the rest goes
/// into stacks of the largest box. Stacking in the largest box is this tool's own extension.
const STACK_CAP: i64 = 85_000;
const PROVEN_STACKS: i64 = 1_000;
/// An inventory's item registry holds at most 4,095 entries (Save Garage); some are left free
/// for items the game adds later.
const ITEM_LIMIT: usize = 4_095;
const ITEM_RESERVE: usize = 300;
pub const CHARACTERS: [&str; 2] = ["Lucia", "Jason"];
pub const STATS: [&str; 3] = ["Strength", "Cardio", "Focus"];

// Stats block (code) and its lookup tables.
const K_STATS_BLOCK: &str = "$0x0635cbd9";
const K_BASE_TABLE: &str = "$0x50983a95";
const K_ITEM_TABLE: &str = "$0x592f1d24";
const K_INT_DATA: &str = "$0x085ee24c";
const K_MONEY_DATA: &str = "$0x97232209";
const K_BASE_IDS: &str = "$0x92f37a48";
const K_ITEM_IDS: &str = "$0x4d20ff5b";
const K_SCOPES: &str = "$0x46be9d78";
const K_VALUES: &str = "$0x450ce2f0";
const H_CURRENT_LEVEL: u32 = 0x29bf_0dee;
/// muscle, cardio, focus
const H_QUALIFIER: [u32; 3] = [0xba36_579a, 0x151f_a137, 0xe391_e9e5];
/// Stat scope per character: Lucia, Jason. Inventory n belongs to scope n + 1.
const SCOPE: [i64; 2] = [1, 2];
const H_STAT_CASH: u32 = 0x6cd9_e9f2;
const H_STAT_CHECKING: u32 = 0xf910_bc27;
const H_STAT_CASH_PLUS_CHECKING: u32 = 0xfac5_7990;
const H_STAT_SAVINGS: u32 = 0x76ec_53b8;

// Physique block (script).
const K_PHYSIQUE_BLOCK: &str = "$0x46f14889";
const K_SCRIPT_DATA: &str = "$0x45a134ec";
const K_RECORD: [&str; 2] = ["$0x149f1b42", "$0x6e3c5198"];
const K_FIELD: [&str; 3] = ["$0x2c4379f2", "$0x381bd0ae", "$0xd3de8c6b"];
const K_MODEL: &str = "$0xcd1245e5";
// Player block (code): Jason and Lucia's relationship. The score runs 0..=100 and the level
// 0..=3 (shown as 1..=4 in game). Seen in saves: score 69 at level 2, 95 and 100 at level 3.
const K_PLAYER_BLOCK: &str = "$0x22a87829";
const K_REL_SCORE: &str = "$0xab1347a3";
const K_REL_SHADOW: &str = "$0x41319109";
const K_REL_LEVEL: &str = "$0x650b110b";
/// Score written for each level: the two observed values, and mid-quarter guesses below them.
const REL_SCORE: [i64; 4] = [10, 40, 69, 100];
pub const RELATIONSHIP: [&str; 4] = ["Running on Empty", "Partners in Crime", "Crazy in Love", "Hot Together"];
// Criminal profile, "temperament" inside the game: one attribute set per character in the player
// block. `temperamentLevelProgress` is a recovered name; the level key's name is not known. The
// only state seen is level 0 with progress 9, in a save where both characters are Professional,
// so that pair is what "professional" writes.
const K_ATTRIBUTE_SETS: &str = "$0xdad204f6";
const K_SET_NAME: &str = "$0xacec22be";
/// Attribute set names: lucia, jason.
const SET_OWNER: [&str; 2] = ["\"0x2fe5af54\"", "\"0x257e5bac\""];
const K_TEMPER_LEVEL: &str = "$0x5a5b3473";
const K_TEMPER_PROGRESS: &str = "$0x177caa16";
const PROFESSIONAL: (i64, &str) = (0, "9.000000");
const K_MUSCLE_MASS: &str = "$0x98a91935";
/// Physique fields reset by "lean and balanced". The first is a signed decimal that swings
/// between about -50 and +10 across saves (the calorie balance); the other two sit next to the
/// muscle amount and are 0 in every save seen, so they are treated as the body-fat values.
const K_BODY: [&str; 3] = ["$0xd8540c1f", "$0x1f03ac22", "$0x08afad69"];
const MASS_PER_LEVEL: i64 = 4;
/// The muscle amount at the top strength level, full: 16, as the game itself accepts.
pub const MASS_FULL: i64 = (MAX_LEVEL as i64 + 1) * MASS_PER_LEVEL;

/// The muscle amount to store for a strength level. Each level spans 4 (level 0: 0-3, ..., the top
/// level: 12-16); within its level's span the amount is the progress towards the next level and is
/// kept. When the level changes, or the amount is outside the span (an older edit left it
/// behind), it is set to the start of the level, or to full at the top level.
fn mass_for(level: i64, have: i64, changed: bool) -> i64 {
    let top = level >= MAX_LEVEL as i64;
    let low = level.min(MAX_LEVEL as i64) * MASS_PER_LEVEL;
    let high = if top { MASS_FULL } else { low + MASS_PER_LEVEL - 1 };
    let set = if top { MASS_FULL } else { low };
    if changed || !(low..=high).contains(&have) {
        set
    } else {
        have
    }
}
const H_PLAYER_JASON: u32 = 0x072b_3ff4;

// Inventory block (code): money is stored as currency items in slots.
const K_INVENTORY_BLOCK: &str = "$0xd3f59a5e";
const K_INVENTORIES: &str = "$0x789bdd41";
const K_INV_MAIN: &str = "$0xfc8f2620";
const K_INV_ITEMS: &str = "$0xbe8e255c";
const K_INV_SLOTS: &str = "$0x12ae4287";
const K_INV_QUANTITIES: &str = "$0xe3fead7a";
/// Savings deposit boxes, one per bank tier; the slot name carries the box limit.
/// Cumulative limits: 5,000 / 100,000 / 500,000 / 1,000,000 / 2,000,000.
const SAVINGS_SLOTS: [(&str, i64); 5] = [
    ("slotid_currency_cash_5000", 5_000),
    ("slotid_currency_cash_95000", 95_000),
    ("slotid_currency_cash_400000", 400_000),
    ("slotid_currency_cash_500000", 500_000),
    ("slotid_currency_cash_1000000", 1_000_000),
];
/// Checking deposit boxes: (box item, slot of the money inside it, limit). Slot names are unknown.
/// The limits add up to the in-game 2,000,000 and reproduce two real saves exactly when deposits
/// fill the smallest box first and withdrawals drain the smallest box first.
const CHECKING_BOXES: [(u32, u32, i64); 4] =
    [(0x2645_7c8e, 0x0068_54cf, 15_000), (0x3389_4998, 0x81cc_2559, 85_000), (0x00fc_0216, 0x9e5f_7b71, 400_000), (0xdb44_180c, 0x33af_f5cf, 1_500_000)];
/// Ammunition lives in the "slotid_ammo" slot of each character's inventory, one entry per type,
/// and is not mirrored anywhere else (the stat table only counts shots and hits per type).
/// (item, amount written by "max ammo"). 120, 300, 100 and 60 are round amounts seen in real
/// saves and taken as the carry limits; rifle (289 seen) and shotgun (94 seen) are rounded up to
/// the next such limit. Pistol and MG limits are not known: these are cautious estimates.
/// Thrown and launched items share the slot. Their carry limits are not known either: each is
/// filled to the highest amount seen in a save (grenades: the amount Save Garage writes). Amounts
/// are only ever raised, and a type the character does not carry is not added.
const AMMO: [(&str, i64); 13] = [
    ("ammo_thrown_grenade", 5),
    ("ammo_thrown_bomb", 5),
    ("ammo_launched_rpg", 4),
    ("ammo_launched_spear", 8),
    ("ammo_sporting", 20),
    ("ammo_pistol", 100),
    ("ammo_revolver", 100),
    ("ammo_smg", 300),
    ("ammo_rifle", 300),
    ("ammo_shotgun", 100),
    ("ammo_marksman", 120),
    ("ammo_sniper", 60),
    ("ammo_mg", 200),
];
/// Healing items, carried in the "slotid_pocket" slot as one entry each: (item, name). Item ids
/// are from Save Garage's item table. Amounts seen in real saves are 2 to 4; the carry limit is
/// not known, so `MEDS_FULL` is a test amount the game may cut back when the save loads.
const MEDS: [(u32, &str); 2] = [(0x2d06_662e, "Zombix"), (0x11b5_2f05, "Adrenaline")];
pub const MEDS_FULL: i64 = 999;
const K_INV_GUIDS: &str = "$0xb4bfeab1";
const K_INV_PARENT_IDX: &str = "$0xc5730137";
const K_INV_FLAGS: &str = "$0x63b44f39";
const K_INV_REGISTRY: &str = "$0xabb1e011";
const K_INV_PARENT_GUIDS: &str = "$0xd558e4da";
const K_INV_SUBLISTS: [&str; 4] = ["$0x6ebbccb1", "$0xc500ddf4", "$0x9098d12e", "$0x1085013f"];

// Bank ledger block (script).
const K_LEDGER_BLOCK: &str = "$0x6296c122";
const K_LEDGER_CHECKING: &str = "$0x1e1e8a08";
const K_LEDGER_SAVINGS: &str = "$0xf4a14422";
const K_LEDGER_DELTA: &str = "$0xa662d8be";
const K_LEDGER_BALANCE: &str = "$0x818f6f6d";

// Vehicles: the "Vehicles" code block lists one record per owned vehicle. A record is a save key,
// a CRC-32 of its data, and the data itself: a bit-packed blob with the model hash at 0x14. A
// stored (parked) vehicle ends in a plain 8-character licence plate. Verified on six real saves.
const K_VEHICLES_BLOCK: &str = "$0x7e56d644";
const K_VEHICLE_LIST: &str = "$0x74b31be3";
const K_VEHICLE_KEY: &str = "$0x1b60404d";
const K_VEHICLE_CRC: &str = "$0x5405a4f4";
const K_VEHICLE_DATA: &str = "$0x08ccb621";
/// The inventory's vehicle list: one row per vehicle, joined to the records by save key.
const K_INV_VEHICLES: &str = "$0x6ebbccb1";
const K_VEH_SAVE_KEYS: &str = "$0xd65b1f97";
const K_VEH_PRESETS: &str = "$0xcba9e511";
const K_INV_EQUIPPED: &str = "$0x63b44f39";
pub const PLATE_LEN: usize = 8;

// Adding a vehicle. The player's vehicle list (the one ScooterBros delivers from) is the inventory's
// vehicle table: one row per vehicle, each under a storage container. Three containers hang under
// `vehicle_storage`: `vehicle_storage_personal` (the cars in use), `vehicle_storage_exclusive` (the
// reward cars) and one whose name is not known, which holds an owned vehicle that is neither in use
// nor in a property garage. New vehicles go into that last one.
// A new row is written the way the game writes a vehicle it has granted but not built yet (seen
// in early saves for the Dominator Buggy and the Elegy): no save key and so no vehicle record,
// no flags, and a trunk item as its child. The game builds the vehicle from the spec item.
// Other editors report a hard limit of 40 vehicles on the list.
pub const VEHICLE_LIMIT: usize = 40;
#[allow(dead_code)]
const H_VEHICLE_STORAGE: u32 = 0x87c3_67a9;
#[allow(dead_code)]
const H_VEHICLE_POOL: u32 = 0xd741_79c5;
/// The trunk every vehicle row has as a child (the smallest of the sizes seen: 2, 4 and 10).
#[allow(dead_code)]
const TRUNK_ITEM: &str = "vehicle_trunk_storage_2";
#[allow(dead_code)]
const TRUNK_SLOT: &str = "slotid_trunk";

// Armory. Each character's inventory has a weapons table (14 columns, one row per weapon under the
// character's `weapon_container`). A gun's kit hangs under its row in the main table and the kit's
// parts hang under the kit. Ammunition is one row per type in the main table, under the character,
// in "slotid_ammo": every weapon of a kind draws on the same row, and the row is absent when the
// character has none of that type. Checked on the saves examined, and against Save Garage's notes
// on how the game writes a bought gun (15 game-written saves).
pub const AMMO_MAX: i64 = 9_999;
const K_INV_WEAPONS: &str = "$0xc500ddf4";
const K_INV_CHARACTER: &str = "$0x1085013f";
const K_INV_ID: &str = "$0x3e226822";
const K_INV_HISTORY: &str = "$0x62edb0ef";
/// The weapons table's columns, in the order a new row is written.
const WEAPON_COLUMNS: [&str; 14] = [
    "$0xb4bfeab1", // Guids
    "$0xc5730137", // ParentGuidIndices
    "$0xbe8e255c", // ItemIds
    "$0x12ae4287", // SlotIds
    "$0xe3fead7a", // Quantities
    "$0x63b44f39", // in hand
    "$0x4b22373a", // DamageModes
    "$0xc0251e62", // AttachPoints
    "$0x73d707b5",
    "$0xce559722", // Locations
    "$0x37cd3fc1", // SourceLocations
    "$0xc84eb3e9", // IsFavouriteFlags
    "$0x0882cd47",
    "$0x590ad213",
];

/// A kit under a weapon, with its parts: (item, slot, amount, fitted).
#[derive(Clone)]
struct Kit {
    item: u32,
    slot: u32,
    fitted: bool,
    /// The kit's fitted flag in the main table (true/false), for switching which kit is in use.
    flag: Span,
    parts: Vec<(u32, u32, i64, bool)>,
}

struct Weapon {
    spec: u32,
    /// Guid of its row in the weapons table: the kits hang under it.
    guid: i64,
    /// True when the row sits in the owned-weapons slot (not a mission or pick-up weapon).
    owned: bool,
    kits: Vec<Kit>,
}

/// One character's weapons and ammunition.
struct Arsenal {
    /// Closing bracket of each weapons-table column, in `WEAPON_COLUMNS` order.
    ends: Vec<usize>,
    rows: usize,
    weapons: Vec<Weapon>,
    /// The `weapon_container` the weapons hang under, and the character the ammunition hangs under.
    container: Option<i64>,
    root: Option<i64>,
    /// The inventory's id as the weapons table writes it.
    id: u32,
    /// (index into `weapons::AMMO`, where the amount is, the amount).
    ammo: Vec<(usize, Span, i64)>,
    /// OwnedWeaponsHistory: where each entry starts, its weapon, and the closing bracket.
    history: Option<(Vec<(usize, u32)>, usize)>,
}

/// What the UI needs to know about a weapon.
pub struct WeaponInfo {
    pub spec: u32,
    pub name: String,
    pub kind: &'static str,
    /// Index into `weapons::AMMO` of the ammunition this weapon shares with its kind.
    pub ammo: Option<usize>,
    pub owned: bool,
    /// The other character does not have this weapon and can be given a copy.
    pub can_give: bool,
    /// The parts fitted to it, as (slot, part), in the order the save lists them.
    pub fitted: Vec<(u32, u32)>,
    /// Its kits, as (kit item, fitted): the stock kit and any of the game's named finishes.
    pub kits: Vec<(u32, bool)>,
}

/// A named finish to give a weapon a character has (`crate::weapons::finishes`): added as a kit
/// under the weapon, and, with `wear`, made the kit in use (the one in use before is switched off).
/// A finish the weapon already has is only switched to.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NewFinish {
    pub character: usize,
    pub spec: u32,
    pub kit: u32,
    pub wear: bool,
}

/// Append a row to an inventory's main table; returns its guid.
#[allow(clippy::too_many_arguments)]
fn add_main_row(
    meta: &InventoryMeta,
    st: &mut (usize, Vec<i64>, std::collections::HashSet<i64>),
    appends: &mut std::collections::BTreeMap<usize, String>,
    parent: i64,
    item: u32,
    slot: u32,
    amount: i64,
    flag: bool,
) -> i64 {
    let guid = fresh_guid(meta.max_guid, &mut st.2);
    let link = parent_index(&mut st.1, parent, meta.parents_end, appends);
    let columns = [guid.to_string(), link.to_string(), item.to_string(), slot.to_string(), amount.to_string()];
    for (end, text) in meta.ends.iter().zip(columns) {
        appends.entry(*end).or_default().push_str(&format!(",{text}"));
    }
    appends.entry(meta.flag_end).or_default().push_str(if flag { ",true" } else { ",false" });
    appends.entry(meta.registry_end).or_default().push_str(&format!(",{}", (st.0 << 4) | 1));
    st.0 += 1;
    guid
}

/// The item of a vehicle's registration row (`slotid_registration`); its name is not known. Every
/// registration row in the saves read holds it, marked true.
pub const REGISTRATION_ITEM: u32 = 0x1b0f_3a0e;

/// The item of each wear row (`slotid_vmod_<model>_base_wear_<kind>`): the same for every vehicle
/// in the saves read (names not known).
const WEAR_ROWS: [(&str, u32); 5] = [("bodywork", 0x7521_f812), ("engine", 0xf976_a238), ("interior", 0xd43a_d209), ("wheels", 0x9b13_bceb), ("tires", 0x7e41_7c7c)];

/// TRIAL. The rows the game keeps under the row of a vehicle it made itself, and that a vehicle an
/// editor adds never gets (not one of 20 editor-built vehicles in the saves read had a row under
/// it; 72 of 76 game-built ones did): a registration, the wear of five parts and a trunk. Players
/// reported that added cars cannot be modded or used at a gas station. Each is (item, slot, flag).
/// The mod-slot rows (kits, engine, rims and so on) are left out: their items differ per model and
/// are unknown for most. A trunk is the smallest of the three sizes seen (2, 4 and 10, an upgrade).
/// Motorcycles get the registration only (none of those read had a trunk); aircraft, boats,
/// bicycles and trains get nothing.
/// Switched off in 0.5.17: tried in the game, the game kept the rows but a gas station still
/// would not serve the car. Kept for a later try (with the mod-slot rows or bytes 24-25).
pub const VEHICLE_BASICS: bool = false;

pub fn vehicle_basics(model: &crate::vehicles::Model, air: bool) -> Vec<(u32, u32, bool)> {
    if VEHICLE_BASICS {
        basic_rows(model, air)
    } else {
        Vec::new()
    }
}

/// The rows of `vehicle_basics`, whatever the switch says.
pub fn basic_rows(model: &crate::vehicles::Model, air: bool) -> Vec<(u32, u32, bool)> {
    if air || matches!(model.class, "Bicycle" | "Boat" | "Helicopter" | "Plane" | "Rail") {
        return Vec::new();
    }
    let mut rows = vec![(REGISTRATION_ITEM, joaat("slotid_registration"), true)];
    if model.class != "Motorcycle" {
        rows.extend(WEAR_ROWS.iter().map(|&(kind, item)| (item, joaat(&format!("slotid_vmod_{}_base_wear_{kind}", model.id)), false)));
        rows.push((joaat("vehicle_trunk_storage_2"), joaat("slotid_trunk"), false));
    }
    rows
}

/// A special look for a new vehicle.
/// A livery or a kit is an item that sits under the vehicle in that model's livery or kits slot.
/// Their names are not known, so only the ones seen under a vehicle in a save can be offered.
/// A preset is one of the game's named special versions (`crate::presets`): the vehicle's row
/// names it by the hash of the preset id.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(dead_code)]
pub enum Look {
    Livery(u32),
    Kit(u32),
    Preset(u32),
    /// A service build of the model ("police", "taxi" or "lifeguard"): the game has a second spec
    /// for it, `<model>_<kind>_spec`, and the vehicle's row names that spec instead of the base one.
    /// A department's markings are one of the game's "recipes" (such as stanierg2-police-vcpd):
    /// the game picks one when it puts a police car on the street. They can be chosen only for a
    /// model whose police build is known (`Police` below). Only "police" is built for now.
    Service(&'static str),
    /// The game's own police build of the model in one department's markings: an index into
    /// `crate::builds::markings` of the model. Its paint job is one entry of the part list.
    Police(usize),
    /// A police conversion that also carries the police parts the game's own patrol builds share
    /// (`crate::builds::POLICE_SHARED`, the roof light bar among them), after the civilian parts.
    /// A plain conversion was seen to come out of the game as a plain car: the game delivers it,
    /// keeps it, and adds no police part of its own. Whether it fits these on a model they were
    /// not read from is untried.
    Equipped,
    /// TRIAL: the game's own police build (`crate::builds::police`: markings, light bar) on the
    /// model's normal spec, item and configuration: a car that should look like the patrol car while
    /// the game does not take it for a police vehicle. The look comes from the parts (a conversion,
    /// police spec with civilian parts, came out plain). Untried: whether the siren works, whether the
    /// game keeps parts that do not belong to the normal spec, and whether fuel and mods then work.
    /// It gets the registration, wear and trunk rows of `vehicle_basics` whatever `VEHICLE_BASICS` says.
    PoliceParts,
}

impl Look {
    /// The kind of service build this look is, if it is one.
    pub fn service(self) -> Option<&'static str> {
        match self {
            Look::Service(kind) => Some(kind),
            Look::Police(_) | Look::Equipped => Some("police"),
            _ => None,
        }
    }
}

/// The police spec of a model that has a civilian stock build and a police build in the game
/// (`<model>_police_spec`). None for a vehicle that is a police vehicle as it comes.
/// A conversion stands on the model's stock build, so a model that is only known as a shared car
/// has none; a police build read from a save (`crate::builds::police`) needs no stock build.
pub fn police_spec(model: &crate::vehicles::Model) -> Option<u32> {
    let spec = joaat(&format!("{}_police_spec", model.id));
    let stock = crate::builds::find(model.hash)?;
    let buildable = !stock.donor || police_known(model.hash);
    (!stock.air && buildable && stock.spec != spec && crate::vehicles::SERVICE.iter().any(|s| s.0 == model.id && s.1 == "police")).then_some(spec)
}

/// True when the game's own police build of this model is known, police parts and all: it is
/// built as that, not as a conversion.
pub fn police_known(model: u32) -> bool {
    crate::builds::police(model).is_some()
}

/// The spec item of a model's service build, named the way the base spec's item is.
fn service_item(id: &str, kind: &str) -> u32 {
    joaat(&format!("vehiclespec_{id}_{kind}_spec_item"))
}

/// Models whose police spec item, named by that pattern, the game is known to take in a vehicle
/// list: a police build of each, added by this tool, was delivered by the phone (the Stanier G2,
/// the '07 Buffalo and the Bison 1800). The name is a guess for every other model: the game's own files
/// name the item of some specs without the `_item` ending (the Riot's and the Ambulance's
/// police specs among them), and a '19 Buffalo listed under the guessed name did not show up in
/// the game at all.
pub const POLICE_ITEM_SEEN: [&str; 3] = ["stanierg2", "buffalo", "bison1800"];

/// The item the row of a police build names. Where the police item is not known to exist, the
/// row names the civilian car's item, which does: the phone then lists the car under the
/// civilian name, and the record decides what is delivered. That the record decides is seen on
/// the aircraft, which arrive although their rows name a car (the Lazer under a motorcycle's
/// item, delivered and flown).
pub fn police_row_item(model: &crate::vehicles::Model, stock: &crate::builds::Build) -> u32 {
    if POLICE_ITEM_SEEN.contains(&model.id) {
        service_item(model.id, "police")
    } else {
        stock.item
    }
}

/// The name a vehicle being added will go by in the save: a copied vehicle keeps its own, a police
/// conversion says so, and a shared car that is a special version has that version's name.
pub fn new_vehicle_name(new: &NewVehicle) -> String {
    if let Some(copy) = &new.saved {
        return copy.name();
    }
    let Some(m) = crate::vehicles::model(new.model) else { return format!("Unknown model {:08X}", new.model) };
    match (new.look, crate::builds::find(new.model)) {
        (Some(Look::Preset(preset)), _) => special_name(preset, new.model, Some(m)).map_or_else(|| format!("{} (special version)", m.name), str::to_string),
        (Some(Look::PoliceParts), _) => format!("{} (police look)", m.name),
        (Some(_), _) => format!("{} (police)", m.name),
        (None, Some(b)) => special_name(b.preset, b.model, Some(m)).map_or_else(|| m.name.to_string(), str::to_string),
        (None, None) => m.name.to_string(),
    }
}

/// A vehicle to add: its model hash and, optionally, a livery or kit to put on it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NewVehicle {
    pub model: u32,
    pub look: Option<Look>,
    pub saved: Option<std::sync::Arc<SavedBuild>>,
}

/// Liveries and kits seen in the saves this tool was written against: (model id, look, name).
#[allow(dead_code)]
const LOOKS: [(&str, Look, &str); 8] = [
    ("penumbraff", Look::Livery(0xad98_49e7), "Livery seen in a save"),
    ("hustler", Look::Livery(0x710f_3cbb), "Livery seen in a save"),
    ("cometretro", Look::Livery(0xe88c_b885), "Livery seen in a save"),
    ("ganado", Look::Livery(0x3616_7500), "Livery seen in a save"),
    ("ganado", Look::Kit(0xb4af_ce1f), "Kit seen in a save"),
    ("stanier55", Look::Kit(0xa32b_e1e5), "Kit seen in a save"),
    ("elegy", Look::Kit(0xfdc6_3d86), "Venturas BLVD kit"),
    ("dominatorbuggy", Look::Kit(0xfbc3_12fd), "Dominator Buggy kit"),
];

#[allow(dead_code)]
fn look_slot(id: &str, kit: bool) -> u32 {
    joaat(&format!("slotid_vmod_{id}_base_{}", if kit { "kits" } else { "livery" }))
}

/// What a column of the vehicle table gets for a new row.
#[derive(Clone, Copy)]
enum NewCell {
    Guid,
    Parent,
    Item,
    Slot,
    Config,
    Preset,
    Nick1,
    Nick2,
    Key,
    Radio,
    Text(&'static str),
}

/// Every column of the vehicle table, and what a vehicle added to the street list gets in it.
/// These are the values of the vehicle generator credited to Malygos (SaveRift), reported tested
/// on a PS5: the row of a vehicle that is out of any garage, under the same parent as a street
/// vehicle the save already has. A table with any other set of columns is left alone.
const VEHICLE_COLUMNS: [(&str, NewCell); 19] = [
    ("$0xb4bfeab1", NewCell::Guid),
    ("$0xc5730137", NewCell::Parent),
    ("$0xbe8e255c", NewCell::Item),
    ("$0x12ae4287", NewCell::Slot),         // slotid_vehicle_0
    ("$0xe3fead7a", NewCell::Text("1")),    // Quantities
    ("$0x63b44f39", NewCell::Text("true")), // out of a garage
    ("$0x3ac987de", NewCell::Text("0")),    // ModShops
    ("$0xc63eb2eb", NewCell::Text("0")),    // ParkingSpots
    ("$0x851442d9", NewCell::Config),       // SerialNumbers: the stock configuration
    ("$0xb3d46c50", NewCell::Nick1),        // first word of the name on the phone
    ("$0xa5a2cfed", NewCell::Nick2),        // second word
    ("$0xd65b1f97", NewCell::Key),          // SaveKeys: the vehicle record
    ("$0x28ce0fff", NewCell::Text("48")),   // VehicleBitSets
    ("$0xfb1eff6a", NewCell::Text("0")),    // Owners
    ("$0xb4ca9f4d", NewCell::Text("0")),    // Properties: no garage
    ("$0xa0481ea1", NewCell::Text("0")),    // RepairCosts
    ("$0xcba9e511", NewCell::Preset),       // OriginalPresets
    ("$0x953769aa", NewCell::Text("true")),
    ("$0x6a775761", NewCell::Radio), // LastRadioStations
];

/// The packed record of a stock vehicle, as the game stores a parked one: a header, the parts of
/// the configuration (section 1), a full fuel tank (section 5), the plate (section 7) and the
/// terminator. `footer` is the value after the terminator mark, taken from a record of the save.
fn build_record(spec: u32, model: u32, list: &[u32], plate: &str, footer: u32) -> Vec<u8> {
    let parts = 4 * (list.len() + 1);
    let mut b = vec![0u8; 38 + parts];
    let put = |b: &mut Vec<u8>, at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    for (at, v) in [(8, 10), (12, 1), (16, spec), (20, model), (26, 1), (30, parts as u32), (38, list.len() as u32)] {
        put(&mut b, at, v);
    }
    for (i, part) in list.iter().enumerate() {
        put(&mut b, 42 + 4 * i, *part);
    }
    // Fuel: section 5, flagged, twelve bytes starting with the level as a float.
    for v in [5u32, 12, 1, 1.0f32.to_bits(), 0, 0] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    // Plate: section 7, eight bytes.
    for v in [7u32, PLATE_LEN as u32, 0] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&plate_bytes(plate));
    for v in [u32::MAX, footer, 0] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    let len = b.len() as u32;
    put(&mut b, 0, len);
    b
}
const BODY_MAGIC: &[u8] = b"{\"CodeSaveBlocks\":[";

fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &x in data {
        c ^= x as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

/// A licence plate as typed: capitals, digits and spaces, at most 8 characters. Every character
/// kept is one byte, so the text never takes more than the plate's 8 bytes.
pub fn clean_plate(text: &str) -> String {
    text.chars().map(|c| c.to_ascii_uppercase()).filter(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == ' ').take(PLATE_LEN).collect()
}

/// The eight bytes a plate is stored as. Each of the game's plate styles holds 8 letters on one
/// line, and a vehicle record keeps exactly 8 bytes for the text: no more, no fewer, whatever is
/// typed. A text of fewer than 8 characters is followed by spaces, as in "AB  12  "; where it sits among the 8 places is the typed spaces' doing.
pub fn plate_bytes(text: &str) -> [u8; PLATE_LEN] {
    let mut out = [b' '; PLATE_LEN];
    for (place, ch) in out.iter_mut().zip(clean_plate(text).bytes()) {
        *place = ch;
    }
    out
}

/// The same plate with its text in the middle of the 8 places, the way the game writes its own
/// shorter plates (" XY 123 "). An odd place left over goes at the end ("AB1 2C3 ").
pub fn centre_plate(text: &str) -> String {
    let cleaned = clean_plate(text);
    let core = cleaned.trim();
    if core.is_empty() {
        return String::new();
    }
    format!("{}{core}", " ".repeat((PLATE_LEN - core.len()) / 2))
}

/// True when a typed plate has no letter or digit in it: such a plate is never written.
pub fn blank_plate(text: &str) -> bool {
    clean_plate(text).trim().is_empty()
}

type Span = (usize, usize);

pub fn joaat(s: &str) -> u32 {
    let mut x = 0u32;
    for c in s.bytes() {
        x = x.wrapping_add(c.to_ascii_lowercase() as u32);
        x = x.wrapping_add(x << 10);
        x ^= x >> 6;
    }
    x = x.wrapping_add(x << 3);
    x ^= x >> 11;
    x.wrapping_add(x << 15)
}

// ---------------------------------------------------------------------------------------------
// Minimal JSON scanner (positions only)
// ---------------------------------------------------------------------------------------------

fn ws(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && matches!(b[i], b' ' | b'\n' | b'\r' | b'\t') {
        i += 1;
    }
    i
}

fn skip_string(b: &[u8], mut i: usize) -> Res<usize> {
    i += 1;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 2,
            b'"' => return Ok(i + 1),
            _ => i += 1,
        }
    }
    Err("Save document is damaged (unterminated string).".into())
}

fn skip_value(b: &[u8], i: usize) -> Res<usize> {
    match b.get(i) {
        None => Err("Save document is damaged (unexpected end).".into()),
        Some(b'"') => skip_string(b, i),
        Some(b'{') | Some(b'[') => {
            let (mut depth, mut j) = (0usize, i);
            while j < b.len() {
                match b[j] {
                    b'"' => {
                        j = skip_string(b, j)?;
                        continue;
                    }
                    b'{' | b'[' => depth += 1,
                    b'}' | b']' => {
                        depth -= 1;
                        if depth == 0 {
                            return Ok(j + 1);
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
            Err("Save document is damaged (unbalanced brackets).".into())
        }
        Some(_) => {
            let mut j = i;
            while j < b.len() && !matches!(b[j], b',' | b']' | b'}' | b' ' | b'\n' | b'\r' | b'\t') {
                j += 1;
            }
            Ok(j)
        }
    }
}

/// Walk the members of the object at `i`; `f` gets (key bytes without quotes, value start) and
/// returns true to stop.
fn obj_walk(b: &[u8], i: usize, mut f: impl FnMut(&[u8], usize) -> bool) -> Res<()> {
    if b.get(i) != Some(&b'{') {
        return Err("Save document has an unexpected layout (object expected).".into());
    }
    let mut j = ws(b, i + 1);
    while b.get(j) == Some(&b'"') {
        let ke = skip_string(b, j)?;
        let key = &b[j + 1..ke - 1];
        let c = ws(b, ke);
        if b.get(c) != Some(&b':') {
            return Err("Save document is damaged (colon expected).".into());
        }
        let v = ws(b, c + 1);
        if f(key, v) {
            return Ok(());
        }
        j = ws(b, skip_value(b, v)?);
        if b.get(j) == Some(&b',') {
            j = ws(b, j + 1);
        } else {
            break;
        }
    }
    Ok(())
}

fn obj_get(b: &[u8], i: usize, key: &str) -> Res<Option<usize>> {
    let mut found = None;
    obj_walk(b, i, |k, v| {
        if k == key.as_bytes() {
            found = Some(v);
        }
        found.is_some()
    })?;
    Ok(found)
}

fn need(b: &[u8], i: usize, key: &str, what: &str) -> Res<usize> {
    obj_get(b, i, key)?.ok_or_else(|| format!("This save has no {what}. It may be from a different game version."))
}

fn arr_spans(b: &[u8], i: usize) -> Res<Vec<Span>> {
    if b.get(i) != Some(&b'[') {
        return Err("Save document has an unexpected layout (array expected).".into());
    }
    let mut out = Vec::new();
    let mut j = ws(b, i + 1);
    while j < b.len() && b[j] != b']' {
        let e = skip_value(b, j)?;
        out.push((j, e));
        j = ws(b, e);
        if b.get(j) == Some(&b',') {
            j = ws(b, j + 1);
        }
    }
    Ok(out)
}

fn int_at(b: &[u8], s: Span) -> Res<i64> {
    std::str::from_utf8(&b[s.0..s.1]).ok().and_then(|t| t.parse::<i64>().ok()).ok_or_else(|| "Save document has an unexpected layout (integer expected).".to_string())
}

fn value_at(b: &[u8], i: usize) -> Res<(Span, i64)> {
    let s = (i, skip_value(b, i)?);
    Ok((s, int_at(b, s)?))
}

/// `{"$content":"int_array","$data":[...]}` -> element spans
fn typed_array(b: &[u8], i: usize) -> Res<Vec<Span>> {
    match obj_get(b, i, "$data")? {
        Some(d) => arr_spans(b, d),
        None => Ok(Vec::new()),
    }
}

fn ints(b: &[u8], i: usize) -> Res<Vec<i64>> {
    typed_array(b, i)?.into_iter().map(|s| int_at(b, s)).collect()
}

/// Every block is `{"<group>":{"$0x<hash>":{...}}}`. Returns (hash, start of the inner value).
fn block_info(b: &[u8], span: Span) -> Res<(u32, usize)> {
    let mut inner = None;
    obj_walk(b, span.0, |_, v| {
        inner = Some(v);
        true
    })?;
    let inner = inner.ok_or("Save block is empty.")?;
    let mut out = None;
    obj_walk(b, inner, |k, v| {
        out = Some((k.to_vec(), v));
        true
    })?;
    let (key, v) = out.ok_or("Save block is empty.")?;
    let hash = std::str::from_utf8(&key).ok().and_then(|k| k.strip_prefix("$0x")).and_then(|h| u32::from_str_radix(h, 16).ok()).ok_or("Save block has no hash key.")?;
    Ok((hash, v))
}

fn find_block(b: &[u8], arr: usize, key: &str, what: &str) -> Res<usize> {
    let want = u32::from_str_radix(&key[3..], 16).unwrap();
    for span in arr_spans(b, arr)? {
        let (hash, v) = block_info(b, span)?;
        if hash == want {
            return Ok(v);
        }
    }
    Err(format!("This save has no {what}. It may be from a different game version."))
}

// ---------------------------------------------------------------------------------------------
// Model
// ---------------------------------------------------------------------------------------------

pub const CHECKING: usize = 0;
pub const SAVINGS: usize = 1;

/// Everything the editor can change.
#[derive(Clone, PartialEq, Debug)]
pub struct Edits {
    /// [character][stat]
    pub levels: [[u8; 3]; 2],
    /// Wallet cash per character.
    pub cash: [i64; 2],
    /// [CHECKING, SAVINGS]
    pub bank: [i64; 2],
    /// Set both characters' calorie balance and body-fat values to zero.
    pub lean: bool,
    /// [character] -> the amount of each ammunition type, in the order of `weapons::AMMO`.
    /// 0 for a type the character has none of.
    pub ammo: [Vec<i64>; 2],
    /// Weapons to copy to a character from the other one: (character who gets it, weapon).
    pub given: Vec<(usize, u32)>,
    /// Give both characters the Professional criminal profile.
    pub professional: bool,
    /// Relationship level as stored, 0..=3.
    pub relationship: u8,
    /// Licence plate per vehicle, in the order of `Save::vehicles`. Empty when it cannot be edited.
    pub plates: Vec<String>,
    /// Model hash per vehicle, in the same order.
    pub models: Vec<u32>,
    /// Clear the fog of war from every map cell this tool knows.
    pub reveal_map: bool,
    /// Raise the core stat bars, the special ability meter and health to their highest values,
    /// and top up a worn armour vest.
    pub max_stats: bool,
    /// Rewrite a checking balance that an earlier version left in one overfull money entry.
    pub restack: bool,
    /// Raise the Zombix and Adrenaline the characters already carry to `MEDS_FULL`.
    pub meds: bool,
    /// Raise both characters' skill values to `SKILL_FULL`.
    pub skills: bool,
    /// Vehicles to add to the vehicle list.
    pub added: Vec<NewVehicle>,
    /// Vehicles to take out of the save: the guids of their rows in the vehicle table.
    pub removed: Vec<i64>,
    /// Weapons neither character has, built from their stock kit (`crate::weapons::STOCK`).
    pub new_weapons: Vec<NewWeapon>,
    /// Garments to add to a character's wardrobe: (character, garment item), from `crate::garments`.
    pub new_garments: Vec<(usize, u32)>,
    /// Named finishes to give weapons, or to switch to.
    pub finishes: Vec<NewFinish>,
    /// The saved outfit each character wears (its key in `PlayerSavedOutfits`), 0 when unknown.
    pub outfit: [u32; 2],
    /// Saved outfits whose garments are changed: (character, outfit key, (item, state) per garment).
    pub outfit_kits: Vec<(usize, u32, Vec<(u32, u32)>)>,
}

/// A weapon to add from the catalog: who gets it, the weapon, and the mods to build it with as
/// (slot, part), each in the place of the stock part of that slot (`crate::weapons::MODS`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NewWeapon {
    pub character: usize,
    pub spec: u32,
    pub mods: Vec<(u32, u32)>,
}

/// The kit a catalog weapon is built with: the stock kit of `crate::weapons::STOCK`, a chosen mod
/// in the place of the stock part of its slot (or added, when the stock kit has nothing there).
fn catalog_kit(spec: u32, mods: &[(u32, u32)]) -> Option<Kit> {
    let &(_, item, slot, stock, _) = crate::weapons::STOCK.iter().find(|s| joaat(s.0) == spec)?;
    let mut parts: Vec<(u32, u32, i64, bool)> = stock.iter().map(|&(part, at)| (part, at, 1, true)).collect();
    for &(at, part) in mods {
        // Only a mod the table lists for this weapon and slot.
        if !crate::weapons::MODS.iter().any(|m| joaat(m.0) == spec && m.1 == at && m.3 == part) {
            continue;
        }
        match parts.iter_mut().find(|p| p.1 == at) {
            Some(p) => p.0 = part,
            None => parts.push((part, at, 1, true)),
        }
    }
    Some(Kit { item, slot, fitted: true, flag: (0, 0), parts })
}

// Skills: seven of the 37 attribute values. The game itself writes 50 (60 at most) to them; other
// editors write 99 (Save Garage's notes: GarlicSaves, reported tested in game; NinjaSaves lists
// the same 10..=99 range). Slot 14 sits at 40 in every save seen, also in saves whose other
// skills an editor already raised to 99, so it is left alone. The slots' own names are not known.
const SKILL_SLOTS: [usize; 7] = [9, 10, 13, 15, 19, 20, 35];
pub const SKILL_FULL: i64 = 99;

// Body armour: the PlayerAppearance block holds one saved-outfit entry per character with six
// armour parts, each an amount and a maximum. Part 1 is the vest, 150 at most while one is worn;
// a character without a vest has 0 of 0 everywhere (Save Garage's notes, 15 game-written saves).
// Only a worn vest is topped up to its own stored maximum. Putting a vest on is not done here.
const K_APPEARANCE_BLOCK: &str = "$0x9653b39d";
const K_OUTFITS: &str = "$0x32fe6867";
const K_ARMOUR_PARTS: &str = "$0x5e8a4ee1";
const K_ARMOUR: &str = "$0x45b925e3";
const K_ARMOUR_MAX: &str = "$0x9f8e2fa0";
const ARMOUR_PARTS: usize = 6;
const VEST_PART: usize = 1;
const VEST_MAX: f64 = 150.0;
/// Saved-outfit keys: lucia, jason.
const OUTFIT_OWNER: [&str; 2] = ["player_lucia", "player_jason"];

/// A character's vest as stored.
#[derive(Clone)]
struct Armour {
    span: Span,
    have: f64,
    max: f64,
    /// The maximum exactly as the save writes it, which is what a top-up writes.
    max_text: String,
}

/// A decimal written with six places, as the game writes its float values.
fn decimal6(b: &[u8], at: usize) -> Option<(Span, f64)> {
    let span = (at, skip_value(b, at).ok()?);
    let text = std::str::from_utf8(&b[span.0..span.1]).ok()?;
    (text.split('.').nth(1).map(str::len) == Some(6)).then(|| text.parse::<f64>().ok()).flatten().map(|v| (span, v))
}

/// Each character's vest, when the armour parts are laid out as in the saves examined: six parts,
/// the vest's amount within its maximum and the maximum within 150.
fn parse_armour(b: &[u8], code: usize) -> Res<[Option<Armour>; 2]> {
    let mut out = [None, None];
    let Ok(block) = find_block(b, code, K_APPEARANCE_BLOCK, "appearance block") else { return Ok(out) };
    let list = match obj_get(b, block, K_OUTFITS)? {
        Some(v) if b.get(v) == Some(&b'{') => obj_get(b, v, "$data")?,
        other => other,
    };
    let Some(list) = list.filter(|&v| b.get(v) == Some(&b'[')) else { return Ok(out) };
    let owners = OUTFIT_OWNER.map(|name| format!("\"0x{:08x}\"", joaat(name)));
    let mut seen = [false; 2];
    for entry in arr_spans(b, list)? {
        if b.get(entry.0) != Some(&b'{') {
            continue;
        }
        let Some(key) = obj_get(b, entry.0, "$key")? else { continue };
        let key = b[key..skip_value(b, key)?].to_ascii_lowercase();
        let Some(c) = owners.iter().position(|o| o.as_bytes() == key) else { continue };
        // Two entries for one character is not a layout this tool knows: leave both alone.
        if std::mem::replace(&mut seen[c], true) {
            out[c] = None;
            continue;
        }
        let parts = match obj_get(b, entry.0, K_ARMOUR_PARTS)? {
            Some(v) if b.get(v) == Some(&b'{') => obj_get(b, v, "$data")?,
            other => other,
        };
        let Some(parts) = parts.filter(|&v| b.get(v) == Some(&b'[')) else { continue };
        let parts = arr_spans(b, parts)?;
        if parts.len() != ARMOUR_PARTS || b.get(parts[VEST_PART].0) != Some(&b'{') {
            continue;
        }
        let vest = parts[VEST_PART].0;
        let (Some(have), Some(max)) = (obj_get(b, vest, K_ARMOUR)?, obj_get(b, vest, K_ARMOUR_MAX)?) else { continue };
        let (Some(have), Some(max)) = (decimal6(b, have), decimal6(b, max)) else { continue };
        if have.1 >= 0.0 && have.1 <= max.1 && max.1 <= VEST_MAX {
            let max_text = String::from_utf8_lossy(&b[max.0 .0..max.0 .1]).into_owned();
            out[c] = Some(Armour { span: have.0, have: have.1, max: max.1, max_text });
        }
    }
    Ok(out)
}

/// The same save with a new JSON body, for the self-test: the block index is rebuilt around it.
pub fn reindex(jsav: &[u8], edit: impl FnOnce(&mut Vec<u8>)) -> Res<Vec<u8>> {
    let start = jsav.windows(BODY_MAGIC.len()).position(|w| w == BODY_MAGIC).ok_or("The JSON body was not found.")?;
    let mut end = jsav.len();
    while end > start && jsav[end - 1] == 0 {
        end -= 1;
    }
    let mut body = jsav[start..end].to_vec();
    edit(&mut body);
    build_jsav(&body)
}

// Character attributes: each character's attribute set holds 37 whole numbers. Slots 0..=3 are the
// four core stat bars (0..=100) and slots 30..=33 always repeat them; slot 24 is the special
// ability meter. These are separate from the skill levels above: the level is the 4-step tier,
// the core value is the bar itself. The game's own names for the slots are not published.
const K_ATTRIBUTES: &str = "$0x749dbb9e";
const ATTRIBUTE_COUNT: usize = 37;
/// (slot, its mirror, highest value seen for it in a save the game wrote).
const CORE_STATS: [(usize, usize, i64); 4] = [(0, 30, 100), (1, 31, 100), (2, 32, 95), (3, 33, 100)];
const SPECIAL_METER: (usize, i64) = (24, 100);
// Health of the character the save was made as. The game itself writes up to 250 while the
// maximum stays 100 (overpowered health).
const K_PLAYER_PED_BLOCK: &str = "$0xe528fe31";
const K_HEALTH: &str = "$0x0834e1d0";
const K_MAX_HEALTH: &str = "$0x4802abf7";
const HEALTH_FULL: i64 = 250;

// Versions 0.5.7 to 0.5.9 had a Focus switch that stored the special ability meter (slot 24) far
// past full and marked the game's Unlimited Focus cheat done. Tried in the game, it did nothing for
// focus: the game puts the meter back (a save it wrote afterwards holds 100 and 50). The switch is
// gone; a save written with it is still read, so the meter may stand this high until the game has
// saved again.
const METER_SEEN_MAX: i64 = 1_000_000;

/// What the UI needs to know about a character's stat bars.
#[derive(Clone, Copy)]
pub struct StatBars {
    pub core: [i64; 4],
    pub core_max: [i64; 4],
    pub special: i64,
}

/// Each character's 37 attribute values with their positions, when laid out as in the saves seen:
/// exactly 37 whole numbers, the mirrors equal to the core values.
fn parse_attributes(b: &[u8], code: usize) -> Res<[Option<Vec<(Span, i64)>>; 2]> {
    let mut out = [None, None];
    let Ok(player) = find_block(b, code, K_PLAYER_BLOCK, "player block") else { return Ok(out) };
    let list = match obj_get(b, player, K_ATTRIBUTE_SETS)? {
        Some(v) if b.get(v) == Some(&b'{') => obj_get(b, v, "$data")?,
        other => other,
    };
    let Some(list) = list.filter(|&v| b.get(v) == Some(&b'[')) else { return Ok(out) };
    for set in arr_spans(b, list)? {
        if b.get(set.0) != Some(&b'{') {
            continue;
        }
        let name = match obj_get(b, set.0, K_SET_NAME)? {
            Some(v) if b.get(v) == Some(&b'{') => obj_get(b, v, "$data")?,
            other => other,
        };
        let Some(name) = name else { continue };
        let name = &b[name..skip_value(b, name)?];
        let Some(c) = SET_OWNER.iter().position(|o| o.as_bytes() == name) else { continue };
        let Some(attrs) = obj_get(b, set.0, K_ATTRIBUTES)? else { continue };
        let values: Vec<(Span, i64)> = match typed_array(b, attrs)?.into_iter().map(|s| int_at(b, s).map(|v| (s, v))).collect() {
            Ok(v) => v,
            Err(_) => continue,
        };
        let sound = values.len() == ATTRIBUTE_COUNT
            && CORE_STATS.iter().all(|&(slot, mirror, _)| values[slot].1 == values[mirror].1 && (0..=100).contains(&values[slot].1))
            && (0..=METER_SEEN_MAX).contains(&values[SPECIAL_METER.0].1);
        // Two sets for one character is not a layout this tool knows: leave both alone.
        out[c] = if sound && out[c].is_none() { Some(values) } else { None };
    }
    Ok(out)
}

/// The FogOfWar block: the map regions uncovered so far.
struct Fog {
    /// Position of the closing bracket of the region list.
    end: usize,
    ids: std::collections::HashSet<u32>,
    cells: usize,
    named: usize,
}

/// What the UI needs to know about the map's fog of war.
#[derive(Clone, Copy)]
pub struct MapInfo {
    /// Map cells uncovered in the save, of `fog::MAP_CELLS`.
    pub cells: usize,
    /// Named regions on the save's list (never changed by this tool).
    pub named: usize,
    /// Cells the Map option would add.
    pub addable: usize,
}

const K_FOG_BLOCK: &str = "$0x6ac593ca";
const K_FOG_VERSION: &str = "$0x3521b964";
const K_FOG_REGIONS: &str = "$0x31bfd061";
const K_FOG_ID: &str = "$0xbf2c8a79";
const K_FOG_TYPE: &str = "$0x9e96c714";

/// Read the FogOfWar block. Anything other than the layout seen in real saves (data version 9, a
/// list of {id, type} with type 1 or 2 and no id twice) is an error, and the map is left alone.
fn parse_fog(b: &[u8], code: usize) -> Res<Fog> {
    let block = find_block(b, code, K_FOG_BLOCK, "map block")?;
    let version = need(b, block, K_FOG_VERSION, "map data version")?;
    if value_at(b, version)?.1 != 9 {
        return Err("the map data has a version this tool does not know".into());
    }
    let list = need(b, block, K_FOG_REGIONS, "map region list")?;
    let mut fog = Fog { end: skip_value(b, list)? - 1, ids: Default::default(), cells: 0, named: 0 };
    for entry in arr_spans(b, list)? {
        let mut members = 0;
        obj_walk(b, entry.0, |_, _| {
            members += 1;
            false
        })?;
        let (Some(id), Some(kind)) = (obj_get(b, entry.0, K_FOG_ID)?, obj_get(b, entry.0, K_FOG_TYPE)?) else {
            return Err("a map region is not laid out as expected".into());
        };
        let (id, kind) = (value_at(b, id)?.1, value_at(b, kind)?.1);
        if members != 2 || !(0..=u32::MAX as i64).contains(&id) || !fog.ids.insert(id as u32) {
            return Err("a map region is not laid out as expected".into());
        }
        match kind {
            1 => fog.cells += 1,
            2 => fog.named += 1,
            _ => return Err("a map region has a type this tool does not know".into()),
        }
    }
    Ok(fog)
}

struct Vehicle {
    key: u32,
    model: u32,
    /// The model whose base spec the record names (the same as `model` for an ordinary vehicle).
    base: Option<&'static crate::vehicles::Model>,
    /// The vehicle has a row in an inventory's vehicle table: it is one the player owns. The save
    /// can also hold the record of a vehicle that is not on any list, such as a patrol car a
    /// character drove off in.
    listed: bool,
    in_use: bool,
    crc: Span,
    bytes: Vec<u8>,
    /// Spans of the 8 plate bytes in the data array, and the plate as stored.
    plate: Option<(Vec<Span>, String)>,
    /// Where the 8 plate bytes start in ytes.
    plate_at: usize,
    /// The plate is the record's last section: the layout of a vehicle that is parked or waiting
    /// on the list. A vehicle out in the world (a character's personal vehicle) has two more
    /// sections after its plate.
    parked: bool,
    /// What a model change rewrites: the spec and model hashes in the record header (bytes
    /// 0x10..0x18) and the spec item of the vehicle's inventory row. None when any part of that
    /// is not laid out as in the saves examined.
    swap: Option<(Vec<Span>, Span)>,
    /// The name of the special version the vehicle's row says it came as, when it is one of its
    /// model (`crate::presets`).
    special: Option<&'static str>,
}

/// The name a vehicle goes by: its special version when it has one, else its model, with a note
/// for a police build and for a body variant.
fn vehicle_name(model: u32, spec: u32, base: Option<&'static crate::vehicles::Model>, special: Option<&'static str>) -> String {
    match (special, crate::vehicles::model(model), base) {
        (Some(special), _, _) => special.to_string(),
        (None, Some(m), _) if police_spec(m) == Some(spec) => format!("{} (police)", m.name),
        (None, Some(m), _) => m.name.to_string(),
        (None, None, Some(base)) => format!("{} ({})", base.name, crate::vehicles::variant(model).unwrap_or("variant")),
        (None, None, None) => format!("Unknown model {model:08X}"),
    }
}

/// The special version a row names, when it is a version of the vehicle's own model.
fn special_name(original: u32, model: u32, base: Option<&'static crate::vehicles::Model>) -> Option<&'static str> {
    let preset = crate::presets::named(original)?;
    let own = crate::vehicles::model(model).or(base)?;
    (own.id == preset.0 || base.is_some_and(|b| b.id == preset.0)).then_some(preset.2)
}

/// What the UI needs to know about an owned vehicle.
pub struct VehicleInfo {
    pub name: String,
    /// Model id, used to look up a picture.
    pub id: Option<&'static str>,
    pub class: &'static str,
    pub in_use: bool,
    /// On the player's vehicle list. False for a vehicle the save only holds the record of.
    pub owned: bool,
    pub plate_editable: bool,
    /// The plate can be typed over: a personal vehicle, whose record is the live one. The game
    /// writes its own plate again on a vehicle it delivers from the list, so those are shown only.
    pub plate_writable: bool,
    pub model_editable: bool,
}

impl VehicleInfo {
    pub fn garage_status(&self) -> &'static str {
        if !self.owned {
            "Not owned"
        } else if self.in_use {
            "Out of garage"
        } else {
            "Owned"
        }
    }
}

/// What is needed to add a vehicle: a row in the inventory's vehicle table and a record in the
/// vehicle list.
struct VehiclePool {
    inventory: usize,
    /// Per column: position of its closing bracket, what a new row gets there, and whether the
    /// column writes hashes as negative numbers.
    columns: Vec<(usize, NewCell, bool)>,
    rows: usize,
    /// Rows that have a vehicle record: the vehicles the phone lists.
    cars: usize,
    /// The parent a street vehicle of this save hangs under, as its row writes it.
    parent: i64,
    radio: u32,
    /// Spec items, save keys, plates and models in use.
    items: std::collections::HashSet<u32>,
    keys: std::collections::HashSet<u32>,
    plates: std::collections::HashSet<String>,
    models: std::collections::HashSet<u32>,
    /// Rows already named "Flying ...".
    flying: usize,
    /// Closing bracket of the vehicle list, and whether its numbers are written signed.
    list_end: usize,
    signed: bool,
    /// Spec items of the rows that have no vehicle record.
    pending: Vec<u32>,
}
/// A vehicle on the list that the game has not built yet.
pub struct PendingVehicle {
    pub name: String,
    pub id: Option<&'static str>,
    pub class: &'static str,
}

/// A guid above every one in use.
fn fresh_guid(max: i64, used: &mut std::collections::HashSet<i64>) -> i64 {
    let mut guid = max + 1;
    while !used.insert(guid) {
        guid += 1;
    }
    guid
}

/// Index of a guid in the inventory's parent list, adding it when it is not there yet.
fn parent_index(parents: &mut Vec<i64>, guid: i64, end: usize, appends: &mut std::collections::BTreeMap<usize, String>) -> usize {
    match parents.iter().position(|&g| g == guid) {
        Some(i) => i,
        None => {
            parents.push(guid);
            appends.entry(end).or_default().push_str(&format!(",{guid}"));
            parents.len() - 1
        }
    }
}

/// The three names the game derives from a model id.
fn spec_hash(id: &str) -> u32 {
    joaat(&format!("{id}_base_spec"))
}

fn spec_item_hash(id: &str) -> u32 {
    joaat(&format!("vehiclespec_{id}_base_spec_item"))
}

struct Relationship {
    score: (Span, i64),
    shadow: Option<(Span, i64)>,
    level: (Span, i64),
}

#[derive(Clone, Copy, Default)]
struct StatRef {
    value: Span,
    physique: Span,
    /// Strength only: the physique record's muscle amount, which is 4 per level in every save seen.
    mass: Option<(Span, i64)>,
}

#[derive(Clone, Copy)]
struct Slot {
    span: Span,
    value: i64,
    scope: i64,
}

struct Ledger {
    delta: (Span, i64),
    balance: (Span, i64),
}

/// One deposit box of a bank account.
struct Deposit {
    /// The money entry's amount, or None when the box is empty and has no money entry yet.
    span: Option<Span>,
    value: i64,
    cap: i64,
    /// False when the limit is only the amount found in this save.
    cap_known: bool,
    /// How to add a money entry under this box (its first, or an extra stack).
    create: Option<NewRow>,
    slot: u32,
}

#[derive(Clone, Copy)]
struct NewRow {
    inventory: usize,
    box_guid: i64,
    slot: u32,
}

/// What is needed to append a row to an inventory's main table.
struct InventoryMeta {
    /// Position of the closing bracket of: ids, parent indices, items, slots, quantities.
    ends: [usize; 5],
    flag_end: usize,
    registry_end: usize,
    parents_end: usize,
    rows: usize,
    registry_len: usize,
    parents: Vec<i64>,
    used: std::collections::HashSet<i64>,
    max_guid: i64,
}

#[derive(Default)]
struct Account {
    deposits: Vec<Deposit>,
    /// Extra money entries under a box that already has one: (amount, stored value, limit).
    extras: Vec<(Span, i64, i64)>,
    ledger: Option<Ledger>,
    stats: Vec<Slot>,
    editable: bool,
}

impl Account {
    fn total(&self) -> i64 {
        self.deposits.iter().map(|d| d.value).sum::<i64>() + self.extras.iter().map(|e| e.1).sum::<i64>()
    }

    fn capacity(&self) -> i64 {
        self.deposits.iter().map(|d| d.cap).sum()
    }
}

#[derive(Default)]
struct Money {
    wallet: [Option<(Span, i64)>; 2],
    /// Per character: (amount, stored value, limit) of each known ammo type carried.
    ammo: [Vec<(Span, i64, i64)>; 2],
    /// Per character: (amount, stored value, name) of each healing item carried.
    meds: [Vec<(Span, i64, &'static str)>; 2],
    accounts: [Account; 2],
    inventories: [Option<InventoryMeta>; 2],
    cash_stats: Vec<Slot>,
    sum_stats: Vec<Slot>,
}

/// What the UI needs to know about a bank account.
pub struct AccountInfo {
    /// (amount, limit, limit is known) per deposit box, smallest box first.
    pub deposits: Vec<(i64, i64, bool)>,
    pub capacity: i64,
    pub editable: bool,
}

pub struct Save {
    jsav: Vec<u8>,
    span: Span,
    refs: [[StatRef; 3]; 2],
    /// [character][calorie balance, body fat a, body fat b]
    body: [[Option<(Span, f64)>; 3]; 2],
    relationship: Option<Relationship>,
    /// [character] -> (criminal profile level, progress)
    temper: [Option<((Span, i64), (Span, f64))>; 2],
    money: Money,
    vehicles: Vec<Vehicle>,
    /// The vehicle table, when new vehicles can be added to it.
    pool: Option<VehiclePool>,
    /// [character] -> weapons and ammunition, when laid out as in the saves examined.
    arsenal: [Option<Arsenal>; 2],
    /// [character] -> the clothing table, when garments can be added to it.
    closets: [Option<closet::Closet>; 2],
    /// [character] -> saved outfits and the one being worn.
    outfits: [Option<Outfits>; 2],
    fog: Option<Fog>,
    /// [character] -> the 37 attribute values.
    attributes: [Option<Vec<(Span, i64)>>; 2],
    /// Current health (rounded), when stored the usual way beside a maximum of 100.
    health: Option<(Span, i64)>,
    /// [character] -> the vest.
    armour: [Option<Armour>; 2],
    /// The guid of each vehicle's row in the vehicle table (None when it has no row), and of the
    /// rows that have no vehicle record, in the order of `vehicles` and `pending`.
    vehicle_guids: Vec<Option<i64>>,
    pending_guids: Vec<i64>,
    stored: Edits,
    pub warnings: Vec<String>,
}

impl Save {
    pub fn parse(jsav: Vec<u8>) -> Res<Save> {
        let b = &jsav[..];
        let start = b.windows(BODY_MAGIC.len()).position(|w| w == BODY_MAGIC).ok_or("The JSON body was not found in the decrypted save.")?;
        let mut end = b.len();
        while end > start && b[end - 1] == 0 {
            end -= 1;
        }
        let code = need(b, start, "CodeSaveBlocks", "code blocks")?;
        let script = need(b, start, "ScriptSaveBlocks", "script blocks")?;
        let mut warnings = Vec::new();

        // Fitness: resolve "currentlevel / muscle|cardio|focus / owner" through the save's own tables.
        let stats = find_block(b, code, K_STATS_BLOCK, "stats block")?;
        let bases = ints(b, need(b, stats, K_BASE_TABLE, "stat name table")?)?;
        let items = ints(b, need(b, stats, K_ITEM_TABLE, "stat qualifier table")?)?;
        let data = need(b, stats, K_INT_DATA, "integer stat table")?;
        let base_ids = ints(b, need(b, data, K_BASE_IDS, "stat base ids")?)?;
        let item_ids = ints(b, need(b, data, K_ITEM_IDS, "stat item ids")?)?;
        let scopes = ints(b, need(b, data, K_SCOPES, "stat scopes")?)?;
        let values = typed_array(b, need(b, data, K_VALUES, "stat values")?)?;
        if base_ids.len() != values.len() || item_ids.len() != values.len() || scopes.len() != values.len() {
            return Err("The stat tables in this save have different lengths.".into());
        }
        let index_of = |table: &[i64], hash: u32, what: &str| -> Res<i64> {
            table.iter().position(|&v| v as u32 == hash).map(|p| p as i64).ok_or_else(|| format!("This save does not define the '{what}' stat."))
        };
        let level_base = index_of(&bases, H_CURRENT_LEVEL, "current level")?;

        let physique = find_block(b, script, K_PHYSIQUE_BLOCK, "physique block")?;
        let records = need(b, physique, K_SCRIPT_DATA, "physique data")?;

        let mut refs = [[StatRef::default(); 3]; 2];
        let mut levels = [[0u8; 3]; 2];
        let mut body = [[None; 3]; 2];
        for c in 0..2 {
            let record = need(b, records, K_RECORD[c], "character physique record")?;
            for (i, key) in K_BODY.iter().enumerate() {
                if let Some(v) = obj_get(b, record, key)? {
                    let span = (v, skip_value(b, v)?);
                    if let Some(n) = std::str::from_utf8(&b[span.0..span.1]).ok().and_then(|t| t.parse::<f64>().ok()) {
                        body[c][i] = Some((span, n));
                    }
                }
            }
            for s in 0..3 {
                let item = index_of(&items, H_QUALIFIER[s], STATS[s])?;
                let slot = (0..values.len())
                    .find(|&i| base_ids[i] == level_base && item_ids[i] == item && scopes[i] == SCOPE[c])
                    .ok_or_else(|| format!("No {} level slot for {} in this save.", STATS[s], CHARACTERS[c]))?;
                let field = need(b, record, K_FIELD[s], "physique field")?;
                let mut r = StatRef { value: values[slot], physique: (field, skip_value(b, field)?), mass: None };
                if s == 0 {
                    if let Some(m) = obj_get(b, record, K_MUSCLE_MASS)? {
                        let span = (m, skip_value(b, m)?);
                        if let Ok(v) = int_at(b, span) {
                            r.mass = Some((span, v));
                        }
                    }
                }
                let (stat, phys) = (int_at(b, r.value)?, int_at(b, r.physique)?);
                if stat != phys {
                    warnings.push(format!("{} {}: stat table says {stat}, physique record says {phys}.", CHARACTERS[c], STATS[s]));
                }
                levels[c][s] = stat.clamp(0, MAX_LEVEL as i64) as u8;
                refs[c][s] = r;
            }
        }
        let jason = need(b, records, K_RECORD[1], "character physique record")?;
        if let Some(m) = obj_get(b, jason, K_MODEL)? {
            if int_at(b, (m, skip_value(b, m)?)).map(|v| v as u32) != Ok(H_PLAYER_JASON) {
                warnings.push("Character records are not in the expected order; names may be swapped.".into());
            }
        }

        // Relationship is optional too, and only offered when its level is in the known range.
        let mut relationship = None;
        if let Ok(player) = find_block(b, code, K_PLAYER_BLOCK, "player block") {
            if let (Some(s), Some(l)) = (obj_get(b, player, K_REL_SCORE)?, obj_get(b, player, K_REL_LEVEL)?) {
                if let (Ok(score), Ok(level)) = (value_at(b, s), value_at(b, l)) {
                    if (0..=3).contains(&level.1) && (0..=100).contains(&score.1) {
                        let shadow = obj_get(b, player, K_REL_SHADOW)?.and_then(|p| value_at(b, p).ok());
                        relationship = Some(Relationship { score, shadow, level });
                    }
                }
            }
        }

        // Criminal profile: optional, read from each character's attribute set.
        let mut temper = [None; 2];
        if let Ok(player) = find_block(b, code, K_PLAYER_BLOCK, "player block") {
            let list = match obj_get(b, player, K_ATTRIBUTE_SETS)? {
                Some(v) if b.get(v) == Some(&b'{') => obj_get(b, v, "$data")?,
                other => other,
            };
            if let Some(list) = list.filter(|&v| b.get(v) == Some(&b'[')) {
                for set in arr_spans(b, list)? {
                    if b.get(set.0) != Some(&b'{') {
                        continue;
                    }
                    // The name is a hash string wrapped as {"$data":"0x..."}.
                    let name = match obj_get(b, set.0, K_SET_NAME)? {
                        Some(v) if b.get(v) == Some(&b'{') => obj_get(b, v, "$data")?,
                        other => other,
                    };
                    let Some(name) = name else { continue };
                    let name = &b[name..skip_value(b, name)?];
                    let Some(c) = SET_OWNER.iter().position(|o| o.as_bytes() == name) else { continue };
                    if let (Some(l), Some(p)) = (obj_get(b, set.0, K_TEMPER_LEVEL)?, obj_get(b, set.0, K_TEMPER_PROGRESS)?) {
                        let span = (p, skip_value(b, p)?);
                        let progress = std::str::from_utf8(&b[span.0..span.1]).ok().and_then(|t| t.parse::<f64>().ok());
                        if let (Ok(l), Some(progress)) = (value_at(b, l), progress) {
                            temper[c] = Some((l, (span, progress)));
                        }
                    }
                }
            }
        }

        // Money is optional: a save without it can still have its fitness edited.
        let mut money = match parse_money(b, code, script, stats, &bases) {
            Ok(m) => m,
            Err(e) => {
                warnings.push(format!("Money could not be read: {e}"));
                Money::default()
            }
        };
        for (kind, name) in [(CHECKING, "Checking"), (SAVINGS, "Savings")] {
            let a = &mut money.accounts[kind];
            a.editable = !a.deposits.is_empty();
            if let Some(l) = &a.ledger {
                if a.editable && l.balance.1 != a.total() {
                    a.editable = false;
                    warnings.push(format!("{name} is read-only: the deposits do not match the Buckme ledger balance."));
                }
            }
        }
        // Vehicles are optional as well: without them the garage is simply empty.
        let vehicles = match parse_vehicles(b, code) {
            Ok(v) => v,
            Err(e) => {
                warnings.push(format!("Vehicles could not be read: {e}"));
                Vec::new()
            }
        };
        // Adding vehicles needs the vehicle table exactly as in the saves examined.
        let pool = parse_pool(b, code, &money.inventories, &vehicles).unwrap_or(None);
        let arsenal = [parse_arsenal(b, code, 0).unwrap_or(None), parse_arsenal(b, code, 1).unwrap_or(None)];
        // The wardrobe needs the clothing table and the outfits exactly as in the saves examined.
        let closets = [closet::parse_closet(b, code, 0).unwrap_or(None), closet::parse_closet(b, code, 1).unwrap_or(None)];
        let outfits = closet::parse_outfits(b, code).unwrap_or([None, None]);
        let ammo_of = |c: usize| -> Vec<i64> {
            let mut out = vec![0; crate::weapons::AMMO.len()];
            for a in arsenal[c].iter().flat_map(|a: &Arsenal| &a.ammo) {
                out[a.0] = a.2;
            }
            out
        };
        let stored_ammo = [ammo_of(0), ammo_of(1)];
        // The map is optional too. An unexpected layout only switches the Map option off.
        let fog = parse_fog(b, code).ok();
        // Stat bars and health: optional, and left alone when not laid out as expected.
        let attributes = parse_attributes(b, code).unwrap_or([None, None]);
        let mut health = None;
        if let Ok(ped) = find_block(b, code, K_PLAYER_PED_BLOCK, "player ped block") {
            if let (Some(h), Some(m)) = (obj_get(b, ped, K_HEALTH)?, obj_get(b, ped, K_MAX_HEALTH)?) {
                // Both are written as decimals with six places, e.g. 200.000000.
                if let (Some(h), Some(m)) = (decimal6(b, h), decimal6(b, m)) {
                    if m.1 == 100.0 && h.1 >= 1.0 && h.1 <= HEALTH_FULL as f64 {
                        health = Some((h.0, h.1.round() as i64));
                    }
                }
            }
        }
        // Armour is optional as well: an unexpected layout only leaves the vest alone.
        let armour = parse_armour(b, code).unwrap_or([None, None]);
        let stored = Edits {
            skills: false,
            added: Vec::new(),
            removed: Vec::new(),
            new_weapons: Vec::new(),
            new_garments: Vec::new(),
            finishes: Vec::new(),
            outfit: [0, 1].map(|c| outfits[c].as_ref().map_or(0, |o: &Outfits| o.active)),
            outfit_kits: Vec::new(),
            reveal_map: false,
            max_stats: false,
            restack: false,
            meds: false,
            plates: vehicles.iter().map(|v| v.plate.as_ref().map_or(String::new(), |p| p.1.clone())).collect(),
            models: vehicles.iter().map(|v| v.model).collect(),
            levels,
            cash: [money.wallet[0].map_or(0, |w| w.1), money.wallet[1].map_or(0, |w| w.1)],
            bank: [money.accounts[CHECKING].total(), money.accounts[SAVINGS].total()],
            lean: false,
            ammo: stored_ammo,
            given: Vec::new(),
            professional: false,
            relationship: relationship.as_ref().map_or(0, |r| r.level.1 as u8),
        };

        // Rows of the vehicle tables: (inventory, guid, save key).
        let rows = garage_rows(b, code).unwrap_or_default();
        let vehicle_guids = vehicles.iter().map(|v| rows.iter().find(|r| v.key != 0 && r.2 == v.key).map(|r| r.1)).collect();
        let pending_guids = match &pool {
            Some(p) => rows.iter().filter(|r| r.0 == p.inventory && r.2 == 0).map(|r| r.1).collect(),
            None => Vec::new(),
        };
        let save = Save {
            span: (start, end),
            refs,
            body,
            relationship,
            temper,
            money,
            vehicles,
            pool,
            arsenal,
            closets,
            outfits,
            fog,
            attributes,
            health,
            armour,
            vehicle_guids,
            pending_guids,
            stored,
            warnings,
            jsav,
        };
        // The index and the document must come out byte for byte. Only the zeros after the document
        // may differ: the game pads it to a multiple of 16 bytes, and saves another editor wrote
        // have been seen with other amounts of zeros there (all zero, so nothing is lost).
        let rebuilt = build_jsav(&save.jsav[start..end])?;
        if rebuilt.len() < end || rebuilt[..end] != save.jsav[..end] || save.jsav[end..].iter().any(|&b| b != 0) {
            return Err("This save's layout could not be reproduced exactly, so editing it is not safe.".into());
        }
        Ok(save)
    }

    /// The JSAV document for an edited body: the file as it was when nothing changed (so an
    /// unedited save keeps its own padding), else rebuilt with the game's padding.
    fn rebuild(&self, body: &[u8]) -> Res<Vec<u8>> {
        if body == &self.jsav[self.span.0..self.span.1] {
            return Ok(self.jsav.clone());
        }
        build_jsav(body)
    }

    /// Values as stored in the save.
    pub fn stored(&self) -> &Edits {
        &self.stored
    }

    /// The muscle amount stored for a character, and what it should be for a strength level.
    pub fn muscle(&self, character: usize, level: u8) -> Option<(i64, i64)> {
        let changed = level != self.stored.levels[character][0];
        self.refs[character][0].mass.map(|(_, v)| (v, mass_for(level.min(MAX_LEVEL) as i64, v, changed)))
    }

    /// The stored relationship score (0..=100), when this save has one.
    pub fn relationship_score(&self) -> Option<i64> {
        self.relationship.as_ref().map(|r| r.score.1)
    }

    /// Calorie balance stored for a character (negative is a deficit).
    pub fn calories(&self, character: usize) -> Option<f64> {
        self.body[character][0].map(|(_, v)| v)
    }

    /// True when "lean and balanced" would change something.
    pub fn body_off_balance(&self) -> bool {
        self.body.iter().flatten().flatten().any(|(_, v)| *v != 0.0)
    }

    /// Criminal profile of a character as stored: (level, progress). Level 0 is Professional.
    pub fn profile(&self, character: usize) -> Option<(i64, f64)> {
        self.temper[character].map(|t| (t.0 .1, t.1 .1))
    }

    /// A character's weapons, in the order the save lists them. Empty when the weapons are not
    /// laid out as in the saves examined.
    pub fn weapons(&self, character: usize) -> Vec<WeaponInfo> {
        let Some(a) = &self.arsenal[character] else { return Vec::new() };
        a.weapons
            .iter()
            .map(|w| {
                let known = crate::weapons::WEAPONS.iter().find(|x| joaat(x.0) == w.spec);
                let (kind, ammo) = known.map_or(("Weapon", None), |x| crate::weapons::kind(x.0));
                // A weapon with one of the game's named finishes fitted goes by that name ("Raul's 1922").
                let finish = w.kits.iter().find(|k| k.fitted).and_then(|k| crate::weapons::kit_name(k.item));
                WeaponInfo {
                    spec: w.spec,
                    name: finish.map(str::to_string).unwrap_or_else(|| known.map_or(format!("Unknown weapon {:08X}", w.spec), |x| x.1.to_string())),
                    kind,
                    ammo,
                    owned: w.owned,
                    can_give: self.givable(1 - character, w.spec),
                    fitted: w.kits.iter().find(|k| k.fitted).or(w.kits.first()).map_or_else(Vec::new, |k| k.parts.iter().map(|p| (p.1, p.0)).collect()),
                    kits: w.kits.iter().map(|k| (k.item, k.fitted)).collect(),
                }
            })
            .collect()
    }

    /// True when a character's weapon can get, or switch to, one of its named finishes.
    pub fn can_finish(&self, character: usize, spec: u32, kit: u32) -> bool {
        let Some(a) = self.arsenal.get(character).and_then(|a| a.as_ref()) else { return false };
        let Some(w) = a.weapons.iter().find(|w| w.spec == spec) else { return false };
        let Some(id) = crate::weapons::WEAPONS.iter().find(|x| joaat(x.0) == spec).map(|x| x.0) else { return false };
        !w.kits.is_empty() && self.money.inventories.get(character).is_some_and(|i| i.is_some()) && crate::weapons::finishes(id).iter().any(|k| k.0 == kit)
    }

    /// True when a weapon of the catalog (`crate::weapons::STOCK`) can be added for a character:
    /// the character has none of it, and the weapons table can take a new row.
    pub fn can_add_weapon(&self, character: usize, spec: u32) -> bool {
        let Some(a) = self.arsenal.get(character).and_then(|a| a.as_ref()) else { return false };
        a.container.is_some()
            && a.history.is_some()
            && self.money.inventories.get(character).is_some_and(|i| i.is_some())
            && !a.weapons.iter().any(|w| w.spec == spec)
            && crate::weapons::STOCK.iter().any(|s| joaat(s.0) == spec)
    }

    /// True when `to` can be given the other character's copy of a weapon: an owned gun or blade
    /// with a kit that `to` has none of, and tables that take new rows.
    pub fn givable(&self, to: usize, spec: u32) -> bool {
        let (Some(dst), Some(src)) = (&self.arsenal[to], &self.arsenal[1 - to]) else { return false };
        dst.container.is_some()
            && dst.history.is_some()
            && self.money.inventories[to].is_some()
            && !dst.weapons.iter().any(|w| w.spec == spec)
            && src.weapons.iter().any(|w| w.spec == spec && w.owned && !w.kits.is_empty())
    }

    /// True when an ammunition type the character has none of can be given to them.
    pub fn can_add_ammo(&self, character: usize) -> bool {
        self.arsenal[character].as_ref().is_some_and(|a| a.root.is_some()) && self.money.inventories[character].is_some()
    }

    /// True when this save's weapons could be read for the character.
    pub fn has_arsenal(&self, character: usize) -> bool {
        self.arsenal[character].is_some()
    }
    /// Healing items a character carries: (name, amount).
    pub fn meds(&self, character: usize) -> Vec<(&'static str, i64)> {
        self.money.meds[character].iter().map(|m| (m.2, m.1)).collect()
    }

    /// A character's core stat bars and special ability meter, when this save stores them the
    /// usual way.
    pub fn stat_bars(&self, character: usize) -> Option<StatBars> {
        self.attributes[character].as_ref().map(|a| StatBars {
            core: CORE_STATS.map(|(slot, _, _)| a[slot].1),
            core_max: CORE_STATS.map(|(_, _, max)| max),
            special: a[SPECIAL_METER.0].1,
        })
    }

    /// Health as stored, and the value the Stats option fills it to.
    pub fn health(&self) -> Option<(i64, i64)> {
        self.health.map(|h| (h.1, HEALTH_FULL))
    }

    /// True when the Stats option would change something.
    pub fn stats_below_max(&self) -> bool {
        let bars = (0..2).filter_map(|c| self.stat_bars(c)).any(|s| s.special < SPECIAL_METER.1 || (0..4).any(|i| s.core[i] < s.core_max[i]));
        bars || self.health.is_some_and(|h| h.1 < HEALTH_FULL) || self.armour.iter().flatten().any(|a| a.have < a.max)
    }

    /// A character's vest as stored: (amount, maximum). 0 of 0 when no vest is worn.
    pub fn armour(&self, character: usize) -> Option<(f64, f64)> {
        self.armour[character].as_ref().map(|a| (a.have, a.max))
    }

    /// A character's skill values as stored, when the attributes are laid out the usual way.
    pub fn skills(&self, character: usize) -> Option<[i64; 7]> {
        self.attributes[character].as_ref().map(|a| SKILL_SLOTS.map(|slot| a[slot].1))
    }

    /// True when the Skills option would change something.
    pub fn skills_below_max(&self) -> bool {
        (0..2).filter_map(|c| self.skills(c)).any(|s| s.iter().any(|&v| v < SKILL_FULL))
    }

    /// Known map cells the save has not uncovered yet, capped so the map is never completed:
    /// the game's exploration trophy asks for the whole map.
    fn cells_to_reveal(&self) -> Vec<u32> {
        let Some(fog) = &self.fog else { return Vec::new() };
        let room = crate::fog::MAX_CELLS.saturating_sub(fog.cells);
        crate::fog::known_cells().iter().copied().filter(|id| !fog.ids.contains(id)).take(room).collect()
    }

    /// The map's fog of war, when this save stores it the usual way.
    pub fn map(&self) -> Option<MapInfo> {
        self.fog.as_ref().map(|f| MapInfo { cells: f.cells, named: f.named, addable: self.cells_to_reveal().len() })
    }

    /// Owned vehicles, in the order the save lists them.
    pub fn vehicles(&self) -> Vec<VehicleInfo> {
        self.vehicles
            .iter()
            .map(|v| {
                let known = crate::vehicles::model(v.model);
                let spec = v.bytes.get(0x10..0x14).map_or(0, |s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]));
                VehicleInfo {
                    name: vehicle_name(v.model, spec, v.base, v.special),
                    id: known.or(v.base).map(|m| m.id),
                    class: known.or(v.base).map_or("Vehicle", |m| m.class),
                    in_use: v.in_use,
                    owned: v.listed,
                    plate_editable: v.plate.is_some(),
                    plate_writable: v.plate.is_some() && !v.parked,
                    model_editable: v.swap.is_some(),
                }
            })
            .collect()
    }

    /// The length of a vehicle's record and the 8 bytes it keeps for the plate, as they are stored.
    pub fn plate_record(&self, vehicle: usize) -> Option<(usize, [u8; PLATE_LEN])> {
        let v = self.vehicles.get(vehicle)?;
        v.plate.as_ref()?;
        Some((v.bytes.len(), v.bytes.get(v.plate_at..v.plate_at + PLATE_LEN)?.try_into().ok()?))
    }

    /// What `Edits::removed` takes to remove an owned vehicle (in the order of `vehicles`) or a
    /// row without a vehicle (in the order of `pending`). None when it cannot be removed.
    pub fn vehicle_guid(&self, vehicle: usize) -> Option<i64> {
        self.vehicle_guids.get(vehicle).copied().flatten()
    }

    pub fn pending_guid(&self, pending: usize) -> Option<i64> {
        self.pending_guids.get(pending).copied()
    }

    /// The save without the given vehicles: their rows in the vehicle table, everything that
    /// hangs under those rows (parts, trunk, paint), their entries in the item registry and the
    /// parent list, and their vehicle records. Every row after a removed one moves up, so the
    /// registry and the parent numbers of the rows that stay are renumbered to match.
    fn without_vehicles(&self, gone: &[i64]) -> Res<Vec<u8>> {
        use std::collections::HashSet;
        const ODD: &str = "This save's inventory is not laid out as expected, so no vehicle is removed from it.";
        struct Table {
            /// Its number in the item registry: 1 for the main table, 2 for vehicles, 0 for the rest.
            list: i64,
            guids: Vec<i64>,
            /// (is the parent column, element spans) per column.
            columns: Vec<(bool, Vec<Span>)>,
            parent: Vec<i64>,
        }
        let b = &self.jsav[..];
        let gone: HashSet<i64> = gone.iter().copied().collect();
        let code = need(b, self.span.0, "CodeSaveBlocks", "code blocks")?;
        let inventory = find_block(b, code, K_INVENTORY_BLOCK, "inventory block")?;
        let inventories = arr_spans(b, need(b, inventory, K_INVENTORIES, "inventory list")?)?;
        let mut out: Vec<(Span, String)> = Vec::new();
        let mut keys: HashSet<u32> = HashSet::new();
        let mut found = 0;
        for inv in inventories.iter().take(2) {
            let mut members = Vec::new();
            obj_walk(b, inv.0, |k, v| {
                members.push((k.to_vec(), v));
                false
            })?;
            let mut tables = Vec::new();
            for (name, at) in &members {
                if b.get(*at) != Some(&b'{') {
                    continue;
                }
                let Some(ids) = obj_get(b, *at, K_INV_GUIDS)? else { continue };
                let guids = ints(b, ids)?;
                let mut found_columns = Vec::new();
                obj_walk(b, *at, |k, v| {
                    found_columns.push((k.to_vec(), v));
                    false
                })?;
                let mut columns = Vec::new();
                let mut parent = None;
                for (key, v) in found_columns {
                    let spans = elements(b, v)?;
                    if spans.len() != guids.len() {
                        return Err(ODD.into());
                    }
                    let is_parent = key == K_INV_PARENT_IDX.as_bytes();
                    if is_parent {
                        parent = Some(spans.iter().map(|s| int_at(b, *s)).collect::<Res<Vec<i64>>>()?);
                    }
                    columns.push((is_parent, spans));
                }
                let list = if name == K_INV_MAIN.as_bytes() {
                    1
                } else if name == K_INV_VEHICLES.as_bytes() {
                    2
                } else {
                    0
                };
                tables.push(Table { list, guids, columns, parent: parent.ok_or(ODD)? });
            }
            let Some(vehicles) = tables.iter().find(|t| t.list == 2) else { continue };
            let rows: Vec<usize> = (0..vehicles.guids.len()).filter(|&r| gone.contains(&vehicles.guids[r])).collect();
            if rows.is_empty() {
                continue;
            }
            found += rows.len();
            // Save keys of the vehicles that go, to find their records.
            let sub = need(b, inv.0, K_INV_VEHICLES, "vehicle table")?;
            let saved = ints(b, need(b, sub, K_VEH_SAVE_KEYS, "vehicle save keys")?)?;
            keys.extend(rows.iter().map(|&r| saved[r] as u32).filter(|&k| k != 0));

            // Everything under those rows goes with them.
            let parents_at = need(b, inv.0, K_INV_PARENT_GUIDS, "parent list")?;
            let (parent_spans, parents) = (typed_array(b, parents_at)?, ints(b, parents_at)?);
            let parent_of = |t: &Table, r: usize| usize::try_from(t.parent[r]).ok().and_then(|i| parents.get(i)).copied();
            let mut doomed: HashSet<i64> = rows.iter().map(|&r| vehicles.guids[r]).collect();
            loop {
                let before = doomed.len();
                for t in &tables {
                    for r in 0..t.guids.len() {
                        if parent_of(t, r).is_some_and(|p| doomed.contains(&p)) {
                            doomed.insert(t.guids[r]);
                        }
                    }
                }
                if doomed.len() == before {
                    break;
                }
            }
            if tables.iter().any(|t| t.list == 0 && t.guids.iter().any(|g| doomed.contains(g))) {
                return Err("A vehicle to remove holds something this tool does not know how to remove with it.".into());
            }
            // The parent list loses the rows that go, and any entry that nothing hangs under any
            // more (the game keeps no such entry); the numbers that point into it follow.
            let mut used = [vec![false; parents.len()], vec![false; parents.len()]];
            for t in &tables {
                for r in 0..t.guids.len() {
                    if let Some(i) = usize::try_from(t.parent[r]).ok().filter(|&i| i < parents.len()) {
                        used[0][i] = true;
                        used[1][i] |= !doomed.contains(&t.guids[r]);
                    }
                }
            }
            let dropped: Vec<bool> = (0..parents.len()).map(|i| doomed.contains(&parents[i]) || (used[0][i] && !used[1][i])).collect();
            let mut moved = Vec::with_capacity(parents.len());
            let mut next = 0i64;
            for &d in &dropped {
                moved.push(next);
                next += !d as i64;
            }
            rewrite(b, &parent_spans, &mut out, |i, text| (!dropped[i]).then(|| text.to_string()));
            for t in &tables {
                let stays = |r: usize| !doomed.contains(&t.guids[r]);
                for (is_parent, spans) in &t.columns {
                    rewrite(b, spans, &mut out, |r, text| {
                        if !stays(r) {
                            return None;
                        }
                        match usize::try_from(t.parent[r]).ok().and_then(|i| moved.get(i)) {
                            Some(to) if *is_parent => Some(to.to_string()),
                            _ => Some(text.to_string()),
                        }
                    });
                }
            }
            // The registry names every row as (row << 4) | list.
            let registry_at = need(b, inv.0, K_INV_REGISTRY, "item registry")?;
            let (registry_spans, registry) = (typed_array(b, registry_at)?, ints(b, registry_at)?);
            let mut shifts: [Vec<i64>; 3] = Default::default();
            for t in tables.iter().filter(|t| t.list != 0) {
                let mut cut = 0;
                shifts[t.list as usize] = t
                    .guids
                    .iter()
                    .map(|g| {
                        if doomed.contains(g) {
                            cut += 1;
                            -1
                        } else {
                            cut
                        }
                    })
                    .collect();
            }
            if registry.iter().any(|&v| matches!(v & 15, 1 | 2) && (v < 0 || (v >> 4) as usize >= shifts[(v & 15) as usize].len())) {
                return Err(ODD.into());
            }
            rewrite(b, &registry_spans, &mut out, |i, text| {
                let (list, row) = (registry[i] & 15, registry[i] >> 4);
                if !matches!(list, 1 | 2) {
                    return Some(text.to_string());
                }
                match shifts[list as usize][row as usize] {
                    -1 => None,
                    cut => Some((((row - cut) << 4) | list).to_string()),
                }
            });
        }
        if found != gone.len() {
            return Err("A vehicle to remove was not found in this save.".into());
        }
        // Their records in the vehicle list.
        if !keys.is_empty() {
            let block = find_block(b, code, K_VEHICLES_BLOCK, "vehicles block")?;
            let records = arr_spans(b, need(b, block, K_VEHICLE_LIST, "vehicle list")?)?;
            let mut cut = 0;
            let mut record_keys = Vec::new();
            for rec in &records {
                record_keys.push(match obj_get(b, rec.0, K_VEHICLE_KEY)? {
                    Some(k) => Some(value_at(b, k)?.1 as u32),
                    None => None,
                });
            }
            rewrite(b, &records, &mut out, |i, text| {
                if record_keys[i].is_some_and(|k| keys.contains(&k)) {
                    cut += 1;
                    return None;
                }
                Some(text.to_string())
            });
            if cut != keys.len() {
                return Err("A vehicle to remove has no single record in the vehicle list.".into());
            }
        }
        out.sort_by_key(|e| std::cmp::Reverse(e.0 .0));
        let mut body = self.jsav[self.span.0..self.span.1].to_vec();
        for ((s, e), v) in out {
            body.splice(s - self.span.0..e - self.span.0, v.into_bytes());
        }
        self.rebuild(&body)
    }

    /// How many more vehicles the phone's list takes, or None when this save cannot take a new
    /// vehicle: its tables are not laid out as in the saves examined, or it has no vehicle out of
    /// a garage to place new ones beside.
    pub fn garage_room(&self) -> Option<usize> {
        let pool = self.pool.as_ref()?;
        let meta = self.money.inventories[pool.inventory].as_ref()?;
        let registry = ITEM_LIMIT.saturating_sub(ITEM_RESERVE).saturating_sub(meta.registry_len);
        Some(VEHICLE_LIMIT.saturating_sub(pool.cars).min(registry))
    }

    /// Why a vehicle copied from another save cannot be added to this one, if it cannot: the save
    /// has that vehicle already. The phone lists one of each.
    pub fn copy_blocked(&self, build: &SavedBuild) -> Option<&'static str> {
        let Some(base) = build.base() else { return Some("UNKNOWN") };
        let listed = self.pool.as_ref().is_some_and(|p| p.items.contains(&build.item));
        (listed || self.owns_model(build.model) || self.owns_model(base.hash)).then_some("OWNED")
    }

    /// True when the player already owns a vehicle of this model. The game is given one of each.
    /// A vehicle the save only holds the record of (a car that was driven and never owned) does
    /// not count: the game itself keeps such a record beside an owned vehicle of the same model.
    pub fn owns_model(&self, model: u32) -> bool {
        // A row the game has not built a vehicle for yet names only its item: the same model,
        // which a second row with that item would duplicate.
        let item = crate::builds::find(model).map(|b| b.item);
        self.pool.as_ref().is_some_and(|p| p.models.contains(&model) || item.is_some_and(|i| p.pending.contains(&i))) || self.vehicles.iter().any(|v| v.listed && v.model == model)
    }

    /// The name each added vehicle gets on the phone when it is an aircraft ("Flying Machine"),
    /// in the order of `added`. The game lists an aircraft under such a name, not its own.
    pub fn phone_names(&self, added: &[NewVehicle]) -> Vec<Option<String>> {
        let mut next = self.pool.as_ref().map_or(0, |p| p.flying);
        added
            .iter()
            .map(|v| {
                crate::builds::find(v.model).filter(|b| b.air).map(|_| {
                    next += 1;
                    format!("Flying {}", crate::builds::NICK_WORDS[(next - 1) % crate::builds::NICK_WORDS.len()].0)
                })
            })
            .collect()
    }

    /// Special versions that can be put on a new vehicle. One kind can be built: the police build
    /// of a model that has both a civilian and a police spec in the game. The game's own police
    /// builds carry police parts (a siren bar, a partition, service rims, markings). Where those
    /// are known (`crate::builds::police`) the vehicle is built with them. Elsewhere it is a
    /// conversion: the civilian build, with the police spec named in its record and its row,
    /// offered as an experiment. A named preset, a livery or a kit needs its own parts list too,
    /// and none of those is known.
    pub fn looks(&self, model: u32) -> Vec<(Look, String, String)> {
        let mut looks = self.police_looks(model);
        // TRIAL: the police build's parts on the normal car.
        if crate::builds::police(model).is_some() && crate::builds::find(model).is_some_and(|b| !b.air) {
            looks.push((
                Look::PoliceParts,
                "Police look, normal car".to_string(),
                "TRIAL. The parts of the game's own police build (markings, light bar) on the normal car: the game should not treat it as a police vehicle, so it may take fuel and mods. The siren may not work, and the game may drop parts that do not fit the normal car.".to_string(),
            ));
        }
        // Special versions whose parts were read from a car of that version the game built.
        let base = crate::vehicles::model(model);
        looks.extend(crate::builds::specials(model).map(|s| {
            let name = special_name(s.preset, model, base).map_or_else(|| "Special version seen in a save".to_string(), str::to_string);
            let about = crate::presets::named(s.preset).map_or("One of the game's special versions of this vehicle; its name is not known yet.", |p| p.3);
            (
                Look::Preset(s.preset),
                name,
                format!("{about} Parts read from a car of this version that the game built in a player's save, so it may carry their paint and mod shop parts. A trial build."),
            )
        }));
        looks
    }

    /// The police versions `looks` offers for a model.
    fn police_looks(&self, model: u32) -> Vec<(Look, String, String)> {
        match crate::vehicles::model(model).and_then(police_spec) {
            // One per department whose markings the build can wear, the one it was read with first.
            Some(_) if !crate::builds::markings(model).is_empty() => crate::builds::markings(model)
                .iter()
                .enumerate()
                .map(|(n, m)| {
                    let source = if n == 0 { "Captured patrol parts." } else { "Experimental variation of the captured patrol car." };
                    (Look::Police(n), m.name.to_string(), format!("{source} {}", m.about))
                })
                .collect(),
            Some(_) if police_known(model) => vec![(
                Look::Service("police"),
                "Police build".to_string(),
                "The game's own police build: siren bar, police parts and markings, as read from a patrol car in a save. A trial build.".to_string(),
            )],
            // No police build of this model is known. The plain conversion stays the first choice
            // until the one with police parts has been tried in the game.
            Some(_) => vec![
                (
                    Look::Service("police"),
                    "Police conversion".to_string(),
                    "The civilian build under the game's police spec. Tried on two models: the game delivers and keeps it, but adds no police parts, so expect a plain car."
                        .to_string(),
                ),
                (
                    Look::Equipped,
                    "Police conversion with light bar".to_string(),
                    "The same, with the five police parts the game's own patrol cars share added, the roof light bar among them. Untried: the game may fit them or leave them off."
                        .to_string(),
                ),
            ],
            None => Vec::new(),
        }
    }
    /// Vehicles on the list that have no vehicle record yet: added by this tool (or granted by
    /// the game) and not delivered so far.
    pub fn pending(&self) -> Vec<PendingVehicle> {
        let Some(pool) = &self.pool else { return Vec::new() };
        pool.pending
            .iter()
            .map(|&item| {
                // The item names the base spec: `vehiclespec_<id>_base_spec_item`, or for 14 models
                // (the Bottcher 015A among them) `vehiclespec_<id>_base_spec`; a build knows its own.
                let model = crate::vehicles::MODELS.iter().find(|m| {
                    spec_item_hash(m.id) == item || joaat(&format!("vehiclespec_{}_base_spec", m.id)) == item || crate::builds::find(m.hash).is_some_and(|b| b.item == item)
                });
                if let Some(m) = model {
                    return PendingVehicle { name: m.name.to_string(), id: Some(m.id), class: m.class };
                }
                // A service build names its own spec.
                let service = crate::vehicles::SERVICE.iter().find(|s| service_item(s.0, s.1) == item);
                match service.and_then(|s| crate::vehicles::MODELS.iter().find(|m| m.id == s.0).map(|m| (m, s.1))) {
                    Some((m, kind)) => PendingVehicle { name: format!("{} ({kind})", m.name), id: Some(m.id), class: m.class },
                    None => PendingVehicle { name: format!("Unknown vehicle {item:08X}"), id: None, class: "Vehicle" },
                }
            })
            .collect()
    }

    pub fn has_wallet(&self, character: usize) -> bool {
        self.money.wallet[character].is_some()
    }

    pub fn account(&self, kind: usize) -> AccountInfo {
        let a = &self.money.accounts[kind];
        AccountInfo { deposits: a.deposits.iter().map(|d| (d.value, d.cap, d.cap_known)).collect(), capacity: a.capacity(), editable: a.editable }
    }

    /// True when a checking box holds one money entry above its limit (an earlier skull edit).
    pub fn overfull(&self) -> bool {
        self.money.accounts[CHECKING].deposits.iter().any(|d| d.cap_known && d.value > d.cap)
    }

    /// New money entries that hold `amount` above what the boxes and existing stacks take: up to
    /// `PROVEN_STACKS` in the 85,000 box, the rest in the largest box, each within its limit.
    fn stack_rows(&self, amount: i64) -> Res<Vec<(NewRow, i64)>> {
        if amount <= 0 {
            return Ok(Vec::new());
        }
        let a = &self.money.accounts[CHECKING];
        let boxes: Vec<(NewRow, i64)> = a.deposits.iter().filter(|d| d.cap_known).filter_map(|d| d.create.map(|r| (r, d.cap))).collect();
        let Some(&(big, big_cap)) = boxes.iter().max_by_key(|b| b.1) else {
            return Err("This save's checking boxes cannot take extra money entries.".into());
        };
        let meta = self.money.inventories[big.inventory].as_ref().ok_or("This inventory cannot take a new money entry.")?;
        let pending = a.deposits.iter().filter(|d| d.span.is_none()).count();
        let room = (ITEM_LIMIT - ITEM_RESERVE).saturating_sub(meta.registry_len + pending) as i64;
        let need = |amount: i64, cap: i64| (amount + cap - 1) / cap;
        let small = boxes.iter().find(|b| b.1 == STACK_CAP && b.1 != big_cap && b.0.inventory == big.inventory).map(|b| b.0);
        let n_small = if small.is_some() { PROVEN_STACKS.min(amount / STACK_CAP).min(room - need(amount, big_cap)).max(0) } else { 0 };
        let rest = amount - n_small * STACK_CAP;
        let n_big = need(rest, big_cap);
        if n_small + n_big > room {
            return Err(format!(
                "This save's largest checking box holds {big_cap}, so that amount needs {} extra money entries and the inventory has room for {room}. Raise the Buckme limit in the game first.",
                n_small + n_big
            ));
        }
        let mut rows = Vec::with_capacity((n_small + n_big) as usize);
        if let Some(small) = small {
            rows.extend((0..n_small).map(|_| (small, STACK_CAP)));
        }
        rows.extend((0..n_big).map(|k| (big, if k + 1 < n_big { big_cap } else { rest - (n_big - 1) * big_cap })));
        Ok(rows)
    }

    /// Money above the checking boxes' limit for a total, and the extra entries that would hold it.
    pub fn stacks(&self, total: i64) -> (i64, usize) {
        let a = &self.money.accounts[CHECKING];
        let amount = (total - a.capacity()).max(0);
        let mut left = amount;
        let mut rows = 0;
        for e in &a.extras {
            if left > 0 {
                rows += 1;
            }
            left -= left.min(e.2);
        }
        (amount, rows + self.stack_rows(left).map_or(0, |r| r.len()))
    }

    /// True when the skull amount fits this save.
    pub fn can_overdrive(&self) -> bool {
        let a = &self.money.accounts[CHECKING];
        let held: i64 = a.extras.iter().map(|e| e.2).sum();
        a.editable && self.stack_rows(OVERDRIVE - a.capacity() - held).is_ok()
    }

    /// How a new account total would be spread over the deposit boxes (same order as `account`).
    /// Money only moves up to each box's limit; what is above all of them goes into stacks.
    pub fn distribute(&self, kind: usize, total: i64) -> Vec<i64> {
        let a = &self.money.accounts[kind];
        let mut vals: Vec<i64> = a.deposits.iter().map(|d| d.value.min(d.cap)).collect();
        let old: i64 = vals.iter().sum();
        let total = total.clamp(0, a.capacity());
        let grow = total > old;
        let mut left = (total - old).abs();
        // Like the game: deposits fill the smallest box first, withdrawals drain it first.
        for i in 0..vals.len() {
            let room = if grow { a.deposits[i].cap - vals[i] } else { vals[i] };
            let step = left.min(room.max(0));
            vals[i] += if grow { step } else { -step };
            left -= step;
        }
        vals
    }

    /// A new JSAV with the given values written everywhere the save mirrors them.
    pub fn with_edits(&self, edits: &Edits) -> Res<Vec<u8>> {
        // Vehicles are removed first, and every other change is then made to that save.
        if !edits.removed.is_empty() {
            let next = Save::parse(self.without_vehicles(&edits.removed)?)?;
            let stays = |i: &usize| !self.vehicle_guids.get(*i).copied().flatten().is_some_and(|g| edits.removed.contains(&g));
            let mut rest = edits.clone();
            rest.removed.clear();
            rest.plates = (0..edits.plates.len()).filter(stays).map(|i| edits.plates[i].clone()).collect();
            rest.models = (0..edits.models.len()).filter(stays).map(|i| edits.models[i]).collect();
            if rest.plates.len() != next.vehicles.len() || rest.models.len() != next.vehicles.len() {
                return Err("The vehicles left after removing did not read back as expected.".into());
            }
            return next.with_edits(&rest);
        }
        let mut out: Vec<(Span, String)> = Vec::new();
        let mut new_rows: Vec<(NewRow, i64)> = Vec::new();
        for c in 0..2 {
            for s in 0..3 {
                // A level another editor put above the game's range is left as it is unless it is
                // changed here: saving without changes must not alter the save.
                let raw = int_at(&self.jsav, self.refs[c][s].value).unwrap_or(0);
                if edits.levels[c][s] == self.stored.levels[c][s] && raw > MAX_LEVEL as i64 {
                    continue;
                }
                let v = edits.levels[c][s].min(MAX_LEVEL) as i64;
                out.push((self.refs[c][s].value, v.to_string()));
                out.push((self.refs[c][s].physique, v.to_string()));
                // The muscle amount follows the strength level (`mass_for`).
                if let Some((span, mass)) = self.refs[c][s].mass {
                    let want = mass_for(v, mass, edits.levels[c][s] != self.stored.levels[c][s]);
                    if want != mass {
                        out.push((span, want.to_string()));
                    }
                }
            }
        }

        if let Some(r) = &self.relationship {
            let level = edits.relationship.min(3) as i64;
            if level != r.level.1 {
                let score = REL_SCORE[level as usize];
                out.push((r.level.0, level.to_string()));
                out.push((r.score.0, score.to_string()));
                if let Some((span, _)) = r.shadow {
                    out.push((span, score.to_string()));
                }
            }
        }
        if edits.lean {
            for (span, value) in self.body.iter().flatten().flatten() {
                if *value != 0.0 {
                    out.push((*span, "0".to_string()));
                }
            }
        }

        if edits.professional {
            for (level, progress) in self.temper.iter().flatten() {
                if level.1 != PROFESSIONAL.0 {
                    out.push((level.0, PROFESSIONAL.0.to_string()));
                    out.push((progress.0, PROFESSIONAL.1.to_string()));
                }
            }
        }

        // Stats: raise each core bar and its mirror, the special ability meter and health. Values
        // are only ever raised, and only to a value the game itself has written.
        if edits.max_stats {
            for values in self.attributes.iter().flatten() {
                for (slot, mirror, max) in CORE_STATS {
                    if values[slot].1 < max {
                        out.push((values[slot].0, max.to_string()));
                        out.push((values[mirror].0, max.to_string()));
                    }
                }
                if values[SPECIAL_METER.0].1 < SPECIAL_METER.1 {
                    out.push((values[SPECIAL_METER.0].0, SPECIAL_METER.1.to_string()));
                }
            }
            if let Some((span, value)) = self.health {
                if value < HEALTH_FULL {
                    out.push((span, format!("{HEALTH_FULL}.000000")));
                }
            }
            // A worn vest is topped up to the maximum the save itself stores for it.
            for a in self.armour.iter().flatten() {
                if a.have < a.max {
                    out.push((a.span, a.max_text.clone()));
                }
            }
        }

        // Skills: raised to the value other editors write. Never lowered.
        if edits.skills {
            for values in self.attributes.iter().flatten() {
                for slot in SKILL_SLOTS {
                    if values[slot].1 < SKILL_FULL {
                        out.push((values[slot].0, SKILL_FULL.to_string()));
                    }
                }
            }
        }

        // Map: append the missing cells to the FogOfWar list, written the way the game writes an
        // entry. Existing entries stay as they are; named regions and every stat are untouched.
        if let (true, Some(fog)) = (edits.reveal_map, &self.fog) {
            let add = self.cells_to_reveal();
            if !add.is_empty() {
                let entries: Vec<String> = add.iter().map(|id| format!("{{\"{K_FOG_ID}\":{id},\"{K_FOG_TYPE}\":1}}")).collect();
                let lead = if fog.ids.is_empty() { "" } else { "," };
                out.push(((fog.end, fog.end), format!("{lead}{}", entries.join(","))));
            }
        }

        // Vehicles: a new plate rewrites the 8 plate bytes; a new model rewrites the spec and model
        // hashes in the record header and the spec item of the inventory row. Either way the
        // record's checksum follows.
        for (i, v) in self.vehicles.iter().enumerate() {
            let mut bytes = v.bytes.clone();
            if let (Some((spans, old)), Some(new)) = (&v.plate, edits.plates.get(i)) {
                // The 8 plate bytes are replaced in place: the record keeps its length, and
                // nothing beside the plate moves. An empty plate leaves the stored one alone.
                let new = clean_plate(new);
                if !blank_plate(&new) && new.trim_end() != old.as_str() && spans.len() == PLATE_LEN {
                    let at = v.plate_at;
                    for (k, (span, ch)) in spans.iter().zip(plate_bytes(&new)).enumerate() {
                        bytes[at + k] = ch;
                        out.push((*span, ch.to_string()));
                    }
                }
            }
            if let (Some((spans, item)), Some(&new)) = (&v.swap, edits.models.get(i)) {
                if new != v.model {
                    let target = crate::vehicles::model(new).filter(|m| m.road).ok_or("That vehicle model is not known to this tool.")?;
                    let header = [spec_hash(target.id).to_le_bytes(), new.to_le_bytes()].concat();
                    for (k, span) in spans.iter().enumerate() {
                        bytes[0x10 + k] = header[k];
                        out.push((*span, header[k].to_string()));
                    }
                    // Keep the row's number style: this save writes hashes unsigned, others signed.
                    let hash = spec_item_hash(target.id);
                    let signed = self.jsav[item.0] == b'-';
                    out.push((*item, if signed { (hash as i32).to_string() } else { hash.to_string() }));
                }
            }
            if bytes != v.bytes {
                out.push((v.crc, crc32(&bytes).to_string()));
            }
        }

        let m = &self.money;
        if edits.meds {
            for &(span, have, _) in m.meds.iter().flatten() {
                if have < MEDS_FULL {
                    out.push((span, MEDS_FULL.to_string()));
                }
            }
        }
        // Ammunition: a type the character already has is rewritten in place; a new type gets a
        // row further down. A row is never written as 0: the game drops the row instead.
        let mut new_ammo: Vec<(usize, usize, i64)> = Vec::new();
        for c in 0..2 {
            let Some(arsenal) = &self.arsenal[c] else { continue };
            for (kind, &want) in edits.ammo[c].iter().enumerate().take(crate::weapons::AMMO.len()) {
                let want = want.clamp(0, AMMO_MAX);
                match arsenal.ammo.iter().find(|a| a.0 == kind) {
                    Some(&(_, span, have)) if want.max(1) != have => out.push((span, want.max(1).to_string())),
                    Some(_) => {}
                    None if want > 0 => new_ammo.push((c, kind, want)),
                    None => {}
                }
            }
        }
        let old_checking = self.stored.bank[CHECKING];
        // Scopes whose "checking" stat currently mirrors the balance own the account.
        let owners: Vec<i64> = m.accounts[CHECKING].stats.iter().filter(|s| s.value == old_checking).map(|s| s.scope).collect();
        let scope_cash = |scope: i64| -> i64 { (0..2).find(|&c| SCOPE[c] == scope).and_then(|c| m.wallet[c]).map_or(0, |w| w.1) };
        let mut delta = [0i64; 3];

        for c in 0..2 {
            if let Some((span, old)) = m.wallet[c] {
                // Only an amount that was changed is held to the wallet's limit: a save that
                // already holds more (another editor's doing) keeps it when other things change.
                let new = if edits.cash[c] == old { old } else { edits.cash[c].clamp(0, CASH_MAX) };
                if new != old {
                    out.push((span, new.to_string()));
                    for s in m.cash_stats.iter().filter(|s| s.scope == SCOPE[c] && s.value == old) {
                        out.push((s.span, new.to_string()));
                    }
                    delta[SCOPE[c] as usize] += new - old;
                }
            }
        }

        for kind in [CHECKING, SAVINGS] {
            let a = &m.accounts[kind];
            let old = self.stored.bank[kind];
            // Checking goes past its boxes only for the skull amount, or to stay where it already is.
            let new = match edits.bank[kind] {
                v if kind == CHECKING && (v == OVERDRIVE || v == old) => v.max(0),
                v => v.clamp(0, a.capacity()),
            };
            let restack = kind == CHECKING && edits.restack && self.overfull();
            if !a.editable || (new == old && !restack) {
                continue;
            }
            let vals = self.distribute(kind, new);
            // What the boxes do not take goes into stacks: existing ones first, then new entries.
            let mut left = new - vals.iter().sum::<i64>();
            for &(span, value, cap) in &a.extras {
                let v = left.min(cap).max(0);
                left -= v;
                if v != value {
                    out.push((span, v.to_string()));
                }
            }
            if left != 0 && kind != CHECKING {
                return Err("The Buckme deposit boxes cannot hold that amount.".into());
            }
            new_rows.extend(self.stack_rows(left)?);
            for (d, v) in a.deposits.iter().zip(vals) {
                if v == d.value {
                    continue;
                }
                match (d.span, d.create) {
                    (Some(span), _) => out.push((span, v.to_string())),
                    (None, Some(row)) => new_rows.insert(0, (row, v)),
                    (None, None) => return Err("A deposit box has no money entry to edit.".into()),
                }
            }
            for s in a.stats.iter().filter(|s| s.value == old) {
                out.push((s.span, new.to_string()));
            }
            if let Some(l) = &a.ledger {
                out.push((l.delta.0, (l.delta.1 + new - old).to_string()));
                out.push((l.balance.0, new.to_string()));
            }
            if kind == CHECKING {
                for &scope in &owners {
                    if (0..3).contains(&scope) {
                        delta[scope as usize] += new - old;
                    }
                }
            }
        }

        for s in &m.sum_stats {
            let d = delta.get(s.scope as usize).copied().unwrap_or(0);
            let expected = scope_cash(s.scope) + if owners.contains(&s.scope) { old_checking } else { 0 };
            if d != 0 && s.value == expected {
                out.push((s.span, (s.value + d).to_string()));
            }
        }

        // Money entries for boxes that were empty: one new row in the inventory's main table,
        // registered in the item list, with the box as its parent.
        let cash_item = joaat("currency_cash");
        let mut appends: std::collections::BTreeMap<usize, String> = std::collections::BTreeMap::new();
        let mut live: [Option<(usize, Vec<i64>, std::collections::HashSet<i64>)>; 2] = [None, None];
        for (row, qty) in new_rows {
            let meta = m.inventories[row.inventory].as_ref().ok_or("This inventory cannot take a new money entry.")?;
            let st = live[row.inventory].get_or_insert_with(|| (meta.rows, meta.parents.clone(), meta.used.clone()));
            let mut guid = meta.max_guid + 1;
            while st.2.contains(&guid) {
                guid += 1;
            }
            st.2.insert(guid);
            let parent = match st.1.iter().position(|&g| g == row.box_guid) {
                Some(i) => i,
                None => {
                    st.1.push(row.box_guid);
                    appends.entry(meta.parents_end).or_default().push_str(&format!(",{}", row.box_guid));
                    st.1.len() - 1
                }
            };
            let columns = [guid.to_string(), parent.to_string(), cash_item.to_string(), row.slot.to_string(), qty.to_string()];
            for (end, text) in meta.ends.iter().zip(columns) {
                appends.entry(*end).or_default().push_str(&format!(",{text}"));
            }
            appends.entry(meta.flag_end).or_default().push_str(",false");
            appends.entry(meta.registry_end).or_default().push_str(&format!(",{}", (st.0 << 4) | 1));
            st.0 += 1;
        }
        // New vehicles: a record in the vehicle list and a row in the vehicle table beside the
        // save's own street vehicles. An aircraft's row borrows the item of a car the save has
        // none of and gets a two-word name, as the phone only lists it that way.
        if !edits.added.is_empty() {
            use crate::builds::{BUILDS, NICK_FLYING, NICK_WORDS};
            let pool = self
                .pool
                .as_ref()
                .ok_or("This save cannot take a new vehicle: it needs one vehicle that is out of a garage. Take any car out of a garage in the game, save, and try again.")?;
            let meta = m.inventories[pool.inventory].as_ref().ok_or("This inventory cannot take a new vehicle.")?;
            let st = live[pool.inventory].get_or_insert_with(|| (meta.rows, meta.parents.clone(), meta.used.clone()));
            if pool.cars + edits.added.len() > VEHICLE_LIMIT {
                return Err(format!("The phone lists {VEHICLE_LIMIT} vehicles and this save already has {}.", pool.cars));
            }
            // A copied vehicle brings a row for each thing fitted to it.
            // A new one gets the rows a game-made vehicle has (`vehicle_basics`): seven at most.
            let new_rows: usize =
                edits.added.iter().map(|v| 1 + v.saved.as_ref().map_or(if VEHICLE_BASICS || v.look == Some(Look::PoliceParts) { 7 } else { 0 }, |s| s.children.len())).sum();
            if meta.registry_len + (st.0 - meta.rows) + new_rows > ITEM_LIMIT {
                return Err("This inventory has no room left for another vehicle.".into());
            }
            let (mut items, mut keys, mut plates, mut models) = (pool.items.clone(), pool.keys.clone(), pool.plates.clone(), pool.models.clone());
            models.extend(self.vehicles.iter().filter(|v| v.listed).map(|v| v.model));
            let mut flying = pool.flying;
            let mut records = String::new();
            let number = |h: u32, signed: bool| if signed { (h as i32).to_string() } else { h.to_string() };
            for (k, new) in edits.added.iter().enumerate() {
                let saved = new.saved.as_deref();
                let model = crate::vehicles::model(new.model).or_else(|| saved.and_then(|s| s.base())).ok_or("That vehicle model is not known to this tool.")?;
                let stock = crate::builds::find(new.model);
                let (item_id, config, air, spec) = match (saved, stock, new.look) {
                    (Some(v), _, None) if v.model == new.model => (v.item, v.config, false, 0),
                    (None, Some(v), None) => (v.item, v.config, v.air, v.spec),
                    // A special version: the stock build's spec and item, the version's parts.
                    (None, Some(v), Some(Look::Preset(preset))) if crate::builds::special(new.model, preset).is_some() => (v.item, v.config, v.air, v.spec),
                    // A police build: the police spec in the record, with the game's own police
                    // parts when those are known and else the stock parts (a conversion). The row
                    // names the police spec's item where the game is known to take it, and the
                    // civilian car's item elsewhere (`police_row_item`). Only for a model that
                    // `looks` offers it for.
                    // TRIAL: the police parts under the normal spec, item and configuration.
                    (None, Some(v), Some(Look::PoliceParts)) if crate::builds::police(new.model).is_some() => (v.item, v.config, v.air, v.spec),
                    (None, Some(v), Some(Look::Service("police") | Look::Police(_) | Look::Equipped)) => match police_spec(model) {
                        Some(police) => (police_row_item(model, v), v.config, false, police),
                        None => return Err(format!("The {} has no police build to convert to.", model.name)),
                    },
                    _ => return Err("Choose a saved build or an available standard vehicle.".into()),
                };
                if !models.insert(new.model) {
                    return Err(format!("This save already has a {}.", model.name));
                }
                let (item, names) = if air {
                    let taken = |b: &crate::builds::Build| items.contains(&b.item) || edits.added.iter().any(|a| a.model == b.model);
                    let spare = BUILDS.iter().find(|b| !b.air && b.sure && !taken(b)).ok_or("No spare vehicle id is left in this save for an aircraft.")?;
                    flying += 1;
                    (spare.item, (NICK_FLYING, NICK_WORDS[(flying - 1) % NICK_WORDS.len()].1))
                } else if items.contains(&item_id) {
                    return Err(format!("This save already lists a {}.", model.name));
                } else {
                    (item_id, (0, 0))
                };
                items.insert(item);
                // The save key and the plate only have to be unused; both are derived, so the
                // same edit gives the same save.
                let mut key = joaat(&format!("{}:{}:{}", model.id, pool.rows + k, self.jsav.len()));
                while key == 0 || !keys.insert(key) {
                    key = key.wrapping_mul(0x9E37_79B1).wrapping_add(1);
                }
                let mut seed = key;
                let plate = loop {
                    let mut text = String::from("NT");
                    let mut v = seed;
                    for _ in 0..6 {
                        text.insert(2, char::from_digit(v % 36, 36).unwrap_or('0').to_ascii_uppercase());
                        v /= 36;
                    }
                    if plates.insert(text.clone()) {
                        break text;
                    }
                    seed = seed.wrapping_add(1);
                };
                let bytes = if let Some(v) = saved {
                    v.record_with_plate(&plate)
                } else {
                    let footer = self.vehicles.iter().rev().find(|v| v.parked).map_or(2, |v| u32::from_le_bytes(v.bytes[v.bytes.len() - 8..v.bytes.len() - 4].try_into().unwrap()));
                    let stock = stock.unwrap();
                    // A police build in a department's markings has that paint job among its parts.
                    let parts = match new.look {
                        Some(Look::Police(choice)) => {
                            crate::builds::police_marked(new.model, choice).ok_or_else(|| format!("The {} has no police build in those markings.", model.name))?
                        }
                        Some(Look::Service("police") | Look::PoliceParts) => crate::builds::police(new.model).unwrap_or(stock.parts).to_vec(),
                        // A conversion with the shared police parts; a model whose police build
                        // is known has them already and is built as that.
                        Some(Look::Equipped) => crate::builds::police(new.model).map_or_else(|| crate::builds::police_equipped(stock.parts), <[u32]>::to_vec),
                        Some(Look::Preset(preset)) => crate::builds::special(new.model, preset).map_or(stock.parts, |s| s.parts).to_vec(),
                        _ => stock.parts.to_vec(),
                    };
                    build_record(spec, stock.model, &parts, &plate, footer)
                };
                let data: Vec<String> = bytes.iter().map(|x| x.to_string()).collect();
                records.push_str(&format!(
                    ",{{\"{K_VEHICLE_KEY}\":{},\"$0x68c27e33\":1,\"{K_VEHICLE_CRC}\":{},\"{K_VEHICLE_DATA}\":{{\"$content\":\"char_array\",\"$data\":[{}]}}}}",
                    number(key, pool.signed),
                    number(crc32(&bytes), pool.signed),
                    data.join(",")
                ));
                let guid = fresh_guid(meta.max_guid, &mut st.2);
                for &(end, cell, signed) in &pool.columns {
                    let text = match cell {
                        NewCell::Guid => guid.to_string(),
                        NewCell::Parent => pool.parent.to_string(),
                        NewCell::Item => number(item, signed),
                        NewCell::Slot => number(joaat("slotid_vehicle_0"), signed),
                        NewCell::Config => number(config, signed),
                        NewCell::Preset => number(
                            match (saved, new.look) {
                                (Some(v), _) => v.preset,
                                (None, Some(Look::Preset(preset))) => preset,
                                (None, None) => stock.map_or(0, |b| b.preset),
                                (None, Some(_)) => 0,
                            },
                            signed,
                        ),
                        NewCell::Nick1 => number(names.0, signed),
                        NewCell::Nick2 => number(names.1, signed),
                        NewCell::Key => number(key, signed),
                        NewCell::Radio => number(pool.radio, signed),
                        NewCell::Text(t) => t.to_string(),
                    };
                    appends.entry(end).or_default().push_str(&format!(",{text}"));
                }
                appends.entry(meta.registry_end).or_default().push_str(&format!(",{}", ((pool.rows + k) << 4) | 2));
                if let Some(v) = saved {
                    let mut parents = vec![guid];
                    for &(parent, item, slot, qty, flag) in &v.children {
                        let child = add_main_row(meta, st, &mut appends, parents[parent], item, slot, qty, flag);
                        parents.push(child);
                    }
                } else {
                    // TRIAL: the registration, wear and trunk rows a game-made vehicle has.
                    let rows = if new.look == Some(Look::PoliceParts) { basic_rows(model, air) } else { vehicle_basics(model, air) };
                    for (item, slot, flag) in rows {
                        add_main_row(meta, st, &mut appends, guid, item, slot, 1, flag);
                    }
                }
            }
            appends.entry(pool.list_end).or_default().push_str(&records);
        }
        // New ammunition types: one row under the character, as the game adds it.
        for (c, kind, amount) in new_ammo {
            let (Some(arsenal), Some(meta)) = (&self.arsenal[c], m.inventories[c].as_ref()) else {
                return Err("This inventory cannot take a new ammunition type.".into());
            };
            let root = arsenal.root.ok_or("This inventory cannot take a new ammunition type.")?;
            let st = live[c].get_or_insert_with(|| (meta.rows, meta.parents.clone(), meta.used.clone()));
            add_main_row(meta, st, &mut appends, root, joaat(crate::weapons::AMMO[kind].0), joaat("slotid_ammo"), amount, false);
        }

        // Weapons copied from the other character: a row in the weapons table written as the game
        // writes a bought gun, the source's fitted kit and its parts under it, and an entry in
        // the owned-weapons history.
        // Weapons from the catalog are written the same way, with their stock kit and chosen mods.
        let mut wanted: Vec<(usize, u32, Kit)> = Vec::new();
        for &(to, spec) in &edits.given {
            if to > 1 || wanted.iter().any(|w| (w.0, w.1) == (to, spec)) {
                continue;
            }
            if !self.givable(to, spec) {
                return Err("That weapon cannot be given to this character.".into());
            }
            let Some(src) = &self.arsenal[1 - to] else { continue };
            let Some(kit) = src.weapons.iter().filter(|w| w.spec == spec && w.owned).find_map(|w| w.kits.iter().find(|k| k.fitted).or(w.kits.first())) else { continue };
            wanted.push((to, spec, kit.clone()));
        }
        for new in &edits.new_weapons {
            if new.character > 1 || wanted.iter().any(|w| (w.0, w.1) == (new.character, new.spec)) {
                continue;
            }
            if !self.can_add_weapon(new.character, new.spec) {
                return Err("That weapon cannot be added for this character.".into());
            }
            let kit = catalog_kit(new.spec, &new.mods).ok_or("That weapon is not in the catalog.")?;
            wanted.push((new.character, new.spec, kit));
        }
        let mut got: Vec<(usize, u32)> = Vec::new();
        for (to, spec, kit) in &wanted {
            let (to, spec) = (*to, *spec);
            got.push((to, spec));
            let (Some(dst), Some(meta)) = (&self.arsenal[to], m.inventories[to].as_ref()) else { continue };
            let (Some(container), Some((history, history_end))) = (dst.container, &dst.history) else { continue };
            let st = live[to].get_or_insert_with(|| (meta.rows, meta.parents.clone(), meta.used.clone()));
            let earlier = got.iter().filter(|g| g.0 == to).count() - 1;
            let guid = fresh_guid(meta.max_guid, &mut st.2);
            let parent = parent_index(&mut st.1, container, meta.parents_end, &mut appends);
            let row = [
                guid.to_string(),
                parent.to_string(),
                spec.to_string(),
                joaat("slotid_owned_weapons_0").to_string(),
                "1".to_string(),
                "false".to_string(),
                "0".to_string(),
                u32::MAX.to_string(),
                "0".to_string(),
                "0".to_string(),
                dst.id.to_string(),
                "true".to_string(),
                "true".to_string(),
                "false".to_string(),
            ];
            for (end, text) in dst.ends.iter().zip(row) {
                appends.entry(*end).or_default().push_str(&format!(",{text}"));
            }
            appends.entry(meta.registry_end).or_default().push_str(&format!(",{}", ((dst.rows + earlier) << 4) | 3));
            let kit_guid = add_main_row(meta, st, &mut appends, guid, kit.item, kit.slot, 1, true);
            for &(item, slot, amount, fitted) in &kit.parts {
                add_main_row(meta, st, &mut appends, kit_guid, item, slot, amount, fitted);
            }
            // The history is kept sorted by the game.
            if !history.iter().any(|h| h.1 == spec) {
                let entry = format!("{{\"$data\":\"0x{spec:08x}\"}}");
                match history.iter().find(|h| h.1 > spec) {
                    Some(&(at, _)) => appends.entry(at).or_default().push_str(&format!("{entry},")),
                    None => appends.entry(*history_end).or_default().push_str(&if history.is_empty() { entry } else { format!(",{entry}") }),
                }
            }
            if meta.registry_len + (st.0 - meta.rows) + got.len() > ITEM_LIMIT {
                return Err("This inventory has no room left for another weapon.".into());
            }
        }
        // Named finishes: a kit row under the weapon (no parts), and which kit is in use.
        let mut worn_once = std::collections::HashSet::new();
        for f in &edits.finishes {
            if !self.can_finish(f.character, f.spec, f.kit) {
                return Err("That finish cannot be given to this weapon.".into());
            }
            if f.wear && !worn_once.insert((f.character, f.spec)) {
                return Err("Only one finish of a weapon can be in use.".into());
            }
            let (Some(a), Some(meta)) = (self.arsenal[f.character].as_ref(), m.inventories[f.character].as_ref()) else { continue };
            let Some(w) = a.weapons.iter().find(|w| w.spec == f.spec) else { continue };
            let have = w.kits.iter().find(|k| k.item == f.kit);
            if have.is_none() {
                let slot = w.kits.first().map(|k| k.slot).ok_or("That weapon has no kit to go beside.")?;
                let st = live[f.character].get_or_insert_with(|| (meta.rows, meta.parents.clone(), meta.used.clone()));
                add_main_row(meta, st, &mut appends, w.guid, f.kit, slot, 1, f.wear);
            }
            if f.wear {
                for k in w.kits.iter().filter(|k| k.flag != (0, 0)) {
                    let want = k.item == f.kit;
                    if k.fitted != want {
                        out.push((k.flag, if want { "true" } else { "false" }.to_string()));
                    }
                }
            }
        }
        let garments = self.wardrobe_edits(edits, &mut out, &mut appends, &mut live)?;
        for (n, state) in live.iter().enumerate() {
            if let (Some(st), Some(meta)) = (state, &m.inventories[n]) {
                let cars = self.pool.as_ref().filter(|p| p.inventory == n).map_or(0, |_| edits.added.len());
                let weapons = got.iter().filter(|g| g.0 == n).count();
                if meta.registry_len + st.0 - meta.rows + cars + weapons + garments[n] > ITEM_LIMIT {
                    return Err("The selected vehicles and equipment exceed this inventory's capacity.".into());
                }
            }
        }
        for (pos, text) in appends {
            out.push(((pos, pos), text));
        }

        out.sort_by_key(|e| std::cmp::Reverse(e.0 .0));
        let mut body = self.jsav[self.span.0..self.span.1].to_vec();
        for ((s, e), v) in out {
            body.splice(s - self.span.0..e - self.span.0, v.into_bytes());
        }
        self.rebuild(&body)
    }

    /// One-line description of the money mirrors, for the self-test.
    pub fn money_summary(&self) -> String {
        let m = &self.money;
        let list = |v: &Vec<Slot>| v.iter().map(|s| format!("scope{}={}", s.scope, s.value)).collect::<Vec<_>>().join(" ");
        let acct = |a: &Account| {
            format!(
                "{:?} ledger={:?} stats[{}]",
                a.deposits.iter().map(|d| format!("{}/{}", d.value, d.cap)).collect::<Vec<_>>(),
                a.ledger.as_ref().map(|l| (l.delta.1, l.balance.1)),
                list(&a.stats)
            )
        };
        format!(
            "wallets={:?} | ammo {:?} | checking {} | savings {} | cash stats: {} | cash+checking stats: {}",
            [m.wallet[0].map(|w| w.1), m.wallet[1].map(|w| w.1)],
            m.ammo.iter().map(|a| a.iter().map(|x| format!("{}/{}", x.1, x.2)).collect::<Vec<_>>()).collect::<Vec<_>>(),
            acct(&m.accounts[CHECKING]),
            acct(&m.accounts[SAVINGS]),
            list(&m.cash_stats),
            list(&m.sum_stats),
        )
    }
}

/// Read the vehicle records. A record whose layout or checksum is not the one seen in real saves
/// is still listed, but its plate is left alone.
fn parse_vehicles(b: &[u8], code: usize) -> Res<Vec<Vehicle>> {
    let Ok(block) = find_block(b, code, K_VEHICLES_BLOCK, "vehicles block") else { return Ok(Vec::new()) };
    let Some(list) = obj_get(b, block, K_VEHICLE_LIST)? else { return Ok(Vec::new()) };

    // Save key -> (spec item, where it is written, in use), from the vehicle list of every inventory.
    let mut rows: std::collections::HashMap<u32, (u32, Span, bool)> = std::collections::HashMap::new();
    // Save key -> the special version the row names (its OriginalPresets column), when there is one.
    let mut originals: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();
    if let Ok(inventory) = find_block(b, code, K_INVENTORY_BLOCK, "inventory block") {
        if let Some(inventories) = obj_get(b, inventory, K_INVENTORIES)? {
            for inv in arr_spans(b, inventories)? {
                let Some(sub) = obj_get(b, inv.0, K_INV_VEHICLES)? else { continue };
                let (Some(keys), Some(items), Some(flags)) = (obj_get(b, sub, K_VEH_SAVE_KEYS)?, obj_get(b, sub, K_INV_ITEMS)?, obj_get(b, sub, K_INV_EQUIPPED)?) else {
                    continue;
                };
                let (keys, items) = (ints(b, keys)?, typed_array(b, items)?);
                let flags = if b.get(flags) == Some(&b'[') { arr_spans(b, flags)? } else { typed_array(b, flags)? };
                if items.len() != keys.len() {
                    continue;
                }
                for (i, key) in keys.iter().enumerate() {
                    let used = flags.get(i).is_some_and(|s| &b[s.0..s.1] == b"true");
                    rows.insert(*key as u32, (int_at(b, items[i])? as u32, items[i], used));
                }
                if let Some(named) = obj_get(b, sub, K_VEH_PRESETS)?.and_then(|col| ints(b, col).ok()).filter(|n| n.len() == keys.len()) {
                    originals.extend(keys.iter().zip(&named).map(|(key, preset)| (*key as u32, *preset as u32)));
                }
            }
        }
    }
    let by_spec: std::collections::HashMap<u32, &'static crate::vehicles::Model> = crate::vehicles::MODELS.iter().map(|m| (spec_hash(m.id), m)).collect();

    let mut out = Vec::new();
    for rec in arr_spans(b, list)? {
        if b.get(rec.0) != Some(&b'{') {
            continue;
        }
        let (Some(key), Some(crc), Some(data)) = (obj_get(b, rec.0, K_VEHICLE_KEY)?, obj_get(b, rec.0, K_VEHICLE_CRC)?, obj_get(b, rec.0, K_VEHICLE_DATA)?) else {
            continue;
        };
        let (key, crc) = (value_at(b, key)?, value_at(b, crc)?);
        let spans = typed_array(b, data)?;
        let values: Vec<i64> = spans.iter().map(|s| int_at(b, *s)).collect::<Res<_>>()?;
        let plain = values.iter().all(|v| (0..=255).contains(v));
        let bytes: Vec<u8> = values.iter().map(|v| *v as u8).collect();
        let n = bytes.len();
        let u32_at = |o: usize| u32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]);
        let sound = plain && n >= 64 && u32_at(0) as usize == n && crc32(&bytes) == crc.1 as u32;
        let model = if n >= 0x18 { u32_at(0x14) } else { 0 };

        // After the 26-byte header a record is a run of sections, each a number, a length, a flag
        // and that many bytes, closed by FF FF FF FF and 8 more bytes. Section 7 is the plate: 8
        // characters. It is the last section of a parked vehicle; a vehicle out in the world has
        // sections 8 and 9 after it.
        let (mut plate, mut plate_at, mut parked) = (None, 0, false);
        let mut found = None;
        let mut at = 26;
        while sound && at + 12 <= n {
            let (id, len) = (u32_at(at), u32_at(at + 4) as usize);
            if id == u32::MAX {
                // The closing mark must be where the record ends, or the walk went wrong.
                if at + 12 != n {
                    found = None;
                }
                break;
            }
            if at + 12 + len > n - 12 {
                found = None;
                break;
            }
            if id == 7 && len == PLATE_LEN && u32_at(at + 8) == 0 {
                found = Some((at + 12, at + 12 + len + 12 == n));
            }
            at += 12 + len;
        }
        if let Some((start, last)) = found {
            let raw = &bytes[start..start + PLATE_LEN];
            let text: Vec<u8> = raw.iter().copied().take_while(|c| *c != 0).collect();
            let known = text.iter().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == b' ');
            if known && raw[text.len()..].iter().all(|c| *c == 0) {
                let text = String::from_utf8_lossy(&text).trim_end().to_string();
                plate = Some((spans[start..start + PLATE_LEN].to_vec(), text));
                (plate_at, parked) = (start, last);
            }
        }
        let row = rows.get(&(key.1 as u32)).copied();
        let base = if n >= 0x18 { by_spec.get(&u32_at(0x10)).copied() } else { None };
        // A model change is only offered for a stored vehicle whose record and inventory row both
        // name the same base spec, so all three names can be replaced together.
        let swap = match (base, row) {
            (Some(m), Some((item, span, _))) if parked && item == spec_item_hash(m.id) => Some((spans[0x10..0x18].to_vec(), span)),
            _ => None,
        };
        let special = originals.get(&(key.1 as u32)).and_then(|original| special_name(*original, model, base));
        out.push(Vehicle { key: key.1 as u32, model, base, listed: row.is_some(), in_use: row.is_some_and(|r| r.2), crc: crc.0, bytes, plate, plate_at, parked, swap, special });
    }
    Ok(out)
}

/// Read one character's weapons and ammunition. None when the weapons table is not laid out as in
/// the saves examined.
fn parse_arsenal(b: &[u8], code: usize, n: usize) -> Res<Option<Arsenal>> {
    let inventory = find_block(b, code, K_INVENTORY_BLOCK, "inventory block")?;
    let inventories = arr_spans(b, need(b, inventory, K_INVENTORIES, "inventory list")?)?;
    let Some(inv) = inventories.get(n).map(|s| s.0) else { return Ok(None) };
    let (Some(main), Some(table)) = (obj_get(b, inv, K_INV_MAIN)?, obj_get(b, inv, K_INV_WEAPONS)?) else { return Ok(None) };
    let column = |from: usize, key: &str| -> Res<Vec<i64>> { ints(b, need(b, from, key, "inventory column")?) };
    let (guid, parent, item, slot) = (column(main, K_INV_GUIDS)?, column(main, K_INV_PARENT_IDX)?, column(main, K_INV_ITEMS)?, column(main, K_INV_SLOTS)?);
    let amounts = typed_array(b, need(b, main, K_INV_QUANTITIES, "inventory quantities")?)?;
    let flags = need(b, main, K_INV_FLAGS, "inventory flags")?;
    let flags = if b.get(flags) == Some(&b'[') { arr_spans(b, flags)? } else { typed_array(b, flags)? };
    let rows = guid.len();
    if [parent.len(), item.len(), slot.len(), amounts.len(), flags.len()].iter().any(|&l| l != rows) {
        return Ok(None);
    }
    let parents = ints(b, need(b, inv, K_INV_PARENT_GUIDS, "parent list")?)?;
    let on = |i: usize| &b[flags[i].0..flags[i].1] == b"true";
    let under = |g: i64| -> Vec<usize> {
        match parents.iter().position(|&p| p == g) {
            Some(link) => (0..rows).filter(|&i| parent[i] == link as i64).collect(),
            None => Vec::new(),
        }
    };

    // The weapons table: exactly the 14 known columns, all of one length.
    let mut seen = 0;
    obj_walk(b, table, |_, _| {
        seen += 1;
        false
    })?;
    if seen != WEAPON_COLUMNS.len() {
        return Ok(None);
    }
    let mut ends = Vec::new();
    let mut count = None;
    for key in WEAPON_COLUMNS {
        let Some(at) = obj_get(b, table, key)? else { return Ok(None) };
        let Some((end, len)) = array_end(b, at)? else { return Ok(None) };
        if *count.get_or_insert(len) != len {
            return Ok(None);
        }
        ends.push(end);
    }
    let count = count.unwrap_or(0);
    let registry = ints(b, need(b, inv, K_INV_REGISTRY, "item registry")?)?;
    let mut registered: Vec<i64> = registry.iter().filter(|&&v| v & 15 == 3).map(|&v| v >> 4).collect();
    registered.sort_unstable();
    if registered != (0..count as i64).collect::<Vec<_>>() {
        return Ok(None);
    }
    let (wguid, wparent, wspec, wslot) = (column(table, K_INV_GUIDS)?, column(table, K_INV_PARENT_IDX)?, column(table, K_INV_ITEMS)?, column(table, K_INV_SLOTS)?);

    let owned_slot = joaat("slotid_owned_weapons_0");
    let container_item = joaat("weapon_container");
    let mut container = None;
    let mut weapons = Vec::new();
    for r in 0..count {
        let holder = usize::try_from(wparent[r]).ok().and_then(|p| parents.get(p)).copied();
        let in_container = holder.and_then(|g| guid.iter().position(|&x| x == g)).is_some_and(|i| item[i] as u32 == container_item);
        let owned = in_container && wslot[r] as u32 == owned_slot;
        if owned {
            container = holder;
        }
        let kits = under(wguid[r])
            .into_iter()
            .map(|k| Kit {
                item: item[k] as u32,
                slot: slot[k] as u32,
                fitted: on(k),
                flag: flags[k],
                parts: under(guid[k]).into_iter().map(|i| (item[i] as u32, slot[i] as u32, int_at(b, amounts[i]).unwrap_or(1), on(i))).collect(),
            })
            .collect();
        weapons.push(Weapon { spec: wspec[r] as u32, guid: wguid[r], owned, kits });
    }

    // The character the ammunition hangs under: the one row of the character list.
    let mut root = None;
    if let Some(list) = obj_get(b, inv, K_INV_CHARACTER)? {
        if let (Some(g), Some(i), Some(s)) = (obj_get(b, list, K_INV_GUIDS)?, obj_get(b, list, K_INV_ITEMS)?, obj_get(b, list, K_INV_SLOTS)?) {
            let (g, i, s) = (ints(b, g)?, ints(b, i)?, ints(b, s)?);
            let want = (joaat("character"), joaat(&format!("slotid_character_{n}")));
            if g.len() == 1 && i.first().map(|&v| v as u32) == Some(want.0) && s.first().map(|&v| v as u32) == Some(want.1) {
                root = Some(g[0]);
            }
        }
    }
    let ammo_slot = joaat("slotid_ammo");
    let mut ammo: Vec<(usize, Span, i64)> = Vec::new();
    for i in (0..rows).filter(|&i| slot[i] as u32 == ammo_slot) {
        let Some(kind) = crate::weapons::AMMO.iter().position(|a| joaat(a.0) == item[i] as u32) else { continue };
        let held = usize::try_from(parent[i]).ok().and_then(|p| parents.get(p)).copied();
        // One row per type under the character is the only layout seen; anything else is left alone.
        if (root.is_none() || held == root) && !ammo.iter().any(|a| a.0 == kind) {
            ammo.push((kind, amounts[i], int_at(b, amounts[i])?));
        }
    }

    let mut history = None;
    if let Some(list) = obj_get(b, inv, K_INV_HISTORY)?.filter(|&v| b.get(v) == Some(&b'[')) {
        let mut entries = Vec::new();
        let mut sound = true;
        for el in arr_spans(b, list)? {
            let text = std::str::from_utf8(&b[el.0..el.1]).unwrap_or("");
            match text.split("0x").nth(1).and_then(|h| u32::from_str_radix(h.get(..8)?, 16).ok()) {
                Some(h) => entries.push((el.0, h)),
                None => sound = false,
            }
        }
        if sound && entries.windows(2).all(|w| w[0].1 < w[1].1) {
            history = Some((entries, skip_value(b, list)? - 1));
        }
    }
    let id = obj_get(b, inv, K_INV_ID)?.and_then(|v| value_at(b, v).ok()).map_or(0, |v| v.1 as u32);
    Ok(Some(Arsenal { ends, rows: count, weapons, container, root, id, ammo, history }))
}

/// Read the inventory's vehicle table and the vehicle list for adding a vehicle. None when
/// anything differs from the saves examined (an unknown or missing column, columns of different
/// lengths, rows not registered the usual way) or when the save has no vehicle out of a garage:
/// a new one is placed under the same parent as such a vehicle.
fn parse_pool(b: &[u8], code: usize, metas: &[Option<InventoryMeta>; 2], vehicles: &[Vehicle]) -> Res<Option<VehiclePool>> {
    // The vehicle list: its end, and the save key of every record.
    let Ok(block) = find_block(b, code, K_VEHICLES_BLOCK, "vehicles block") else { return Ok(None) };
    let Some(list) = obj_get(b, block, K_VEHICLE_LIST)?.filter(|&v| b.get(v) == Some(&b'[')) else { return Ok(None) };
    let mut recorded = std::collections::HashSet::new();
    let mut signed = false;
    for rec in arr_spans(b, list)? {
        if let Some(key) = obj_get(b, rec.0, K_VEHICLE_KEY)? {
            let (_, v) = value_at(b, key)?;
            signed |= v < 0;
            recorded.insert(v as u32);
        }
    }
    if recorded.is_empty() {
        return Ok(None);
    }
    let list_end = skip_value(b, list)? - 1;

    let inventory = find_block(b, code, K_INVENTORY_BLOCK, "inventory block")?;
    let inventories = arr_spans(b, need(b, inventory, K_INVENTORIES, "inventory list")?)?;
    for (n, span) in inventories.iter().enumerate().take(2) {
        let (Some(_), Some(table)) = (&metas[n], obj_get(b, span.0, K_INV_VEHICLES)?) else { continue };
        let mut found: Vec<(Vec<u8>, usize)> = Vec::new();
        obj_walk(b, table, |k, v| {
            found.push((k.to_vec(), v));
            false
        })?;
        if found.len() != VEHICLE_COLUMNS.len() {
            continue;
        }
        let mut columns = Vec::new();
        let mut rows = None;
        let mut values = std::collections::HashMap::new();
        let mut sound = true;
        for (key, cell) in VEHICLE_COLUMNS {
            let Some(&(_, at)) = found.iter().find(|f| f.0 == key.as_bytes()) else {
                sound = false;
                break;
            };
            let Some((end, count)) = array_end(b, at)? else {
                sound = false;
                break;
            };
            if *rows.get_or_insert(count) != count {
                sound = false;
                break;
            }
            let numbers = match cell {
                NewCell::Text("true") | NewCell::Text("false") => Vec::new(),
                _ => ints(b, at)?,
            };
            columns.push((end, cell, numbers.iter().any(|&v| v < 0)));
            values.insert(key, numbers);
        }
        if !sound {
            continue;
        }
        let rows = rows.unwrap_or(0);
        // Every vehicle row must be registered as (row << 4) | 2.
        let registry = ints(b, need(b, span.0, K_INV_REGISTRY, "item registry")?)?;
        let mut registered: Vec<i64> = registry.iter().filter(|&&v| v & 15 == 2).map(|&v| v >> 4).collect();
        registered.sort_unstable();
        if registered != (0..rows as i64).collect::<Vec<_>>() {
            return Ok(None);
        }
        let key = |r: usize| values["$0xd65b1f97"][r] as u32;
        let car = |r: usize| key(r) != 0 && recorded.contains(&key(r));
        // A street vehicle: one with a record and no garage.
        let Some(street) = (0..rows).find(|&r| car(r) && values["$0xb4ca9f4d"][r] == 0) else { return Ok(None) };
        let radio = match values["$0x6a775761"][street] as u32 {
            0 => 0xe3d4_f136,
            station => station,
        };
        return Ok(Some(VehiclePool {
            inventory: n,
            columns,
            rows,
            cars: (0..rows).filter(|&r| car(r)).count(),
            parent: values["$0xc5730137"][street],
            radio,
            items: values["$0xbe8e255c"].iter().map(|&v| v as u32).collect(),
            keys: recorded.iter().copied().chain((0..rows).map(key)).collect(),
            plates: vehicles.iter().filter_map(|v| v.plate.as_ref().map(|p| p.1.trim().to_string())).collect(),
            models: vehicles.iter().filter(|v| v.listed).map(|v| v.model).collect(),
            flying: (0..rows).filter(|&r| values["$0xb3d46c50"][r] as u32 == crate::builds::NICK_FLYING).count(),
            list_end,
            signed,
            pending: (0..rows).filter(|&r| key(r) == 0).map(|r| values["$0xbe8e255c"][r] as u32).collect(),
        }));
    }
    Ok(None)
}
/// Rows of the vehicle tables of the two characters' inventories: (inventory, guid, save key).
fn garage_rows(b: &[u8], code: usize) -> Res<Vec<(usize, i64, u32)>> {
    let inventory = find_block(b, code, K_INVENTORY_BLOCK, "inventory block")?;
    let mut out = Vec::new();
    for (n, inv) in arr_spans(b, need(b, inventory, K_INVENTORIES, "inventory list")?)?.iter().enumerate().take(2) {
        let Some(sub) = obj_get(b, inv.0, K_INV_VEHICLES)? else { continue };
        let (Some(ids), Some(keys)) = (obj_get(b, sub, K_INV_GUIDS)?, obj_get(b, sub, K_VEH_SAVE_KEYS)?) else { continue };
        let (ids, keys) = (ints(b, ids)?, ints(b, keys)?);
        if ids.len() == keys.len() {
            out.extend(ids.iter().zip(&keys).map(|(g, k)| (n, *g, *k as u32)));
        }
    }
    Ok(out)
}

/// The elements of an array written plainly or wrapped as `$data`.
fn elements(b: &[u8], v: usize) -> Res<Vec<Span>> {
    match b.get(v) {
        Some(b'[') => arr_spans(b, v),
        Some(b'{') => typed_array(b, v),
        _ => Err("Save document has an unexpected layout (list expected).".into()),
    }
}

/// Replace the contents of an array by what `keep` returns for each element (None drops it).
/// Nothing is recorded when the array comes out the same.
fn rewrite(b: &[u8], spans: &[Span], out: &mut Vec<(Span, String)>, mut keep: impl FnMut(usize, &str) -> Option<String>) {
    let (Some(first), Some(last)) = (spans.first(), spans.last()) else { return };
    let mut parts = Vec::with_capacity(spans.len());
    let mut same = true;
    for (i, s) in spans.iter().enumerate() {
        let text = std::str::from_utf8(&b[s.0..s.1]).unwrap_or("");
        match keep(i, text) {
            Some(new) => {
                same &= new == text;
                parts.push(new);
            }
            None => same = false,
        }
    }
    if !same {
        out.push(((first.0, last.1), parts.join(",")));
    }
}

/// Position of the closing bracket of a non-empty array (plain, or wrapped as `$data`).
fn array_end(b: &[u8], value: usize) -> Res<Option<(usize, usize)>> {
    let arr = match b.get(value) {
        Some(b'[') => value,
        Some(b'{') => match obj_get(b, value, "$data")? {
            Some(d) => d,
            None => return Ok(None),
        },
        _ => return Ok(None),
    };
    let count = arr_spans(b, arr)?.len();
    if count == 0 {
        return Ok(None);
    }
    Ok(Some((skip_value(b, arr)? - 1, count)))
}

/// Collect what is needed to append a row to an inventory. None when the layout is not the one
/// seen in real saves, in which case no rows are added to it.
fn inventory_meta(b: &[u8], inventory: usize, main: usize, columns: [usize; 5], guid: &[i64]) -> Res<Option<InventoryMeta>> {
    let rows = guid.len();
    let mut ends = [0usize; 5];
    for (end, col) in ends.iter_mut().zip(columns) {
        match array_end(b, col)? {
            Some((e, n)) if n == rows => *end = e,
            _ => return Ok(None),
        }
    }
    let flag_end = match obj_get(b, main, K_INV_FLAGS)?.map(|f| array_end(b, f)).transpose()?.flatten() {
        Some((e, n)) if n == rows => e,
        _ => return Ok(None),
    };
    let Some(registry) = obj_get(b, inventory, K_INV_REGISTRY)? else { return Ok(None) };
    let Some(parents_pos) = obj_get(b, inventory, K_INV_PARENT_GUIDS)? else { return Ok(None) };
    let (Some((registry_end, registry_len)), Some((parents_end, _))) = (array_end(b, registry)?, array_end(b, parents_pos)?) else {
        return Ok(None);
    };
    // Every row must be registered as (row << 4) | 1, as in the saves this was checked against.
    let registered = ints(b, registry)?.iter().filter(|&&v| v & 15 == 1).count();
    if registered != rows {
        return Ok(None);
    }
    let parents = ints(b, parents_pos)?;
    let mut used: std::collections::HashSet<i64> = guid.iter().chain(parents.iter()).copied().collect();
    for key in K_INV_SUBLISTS {
        if let Some(list) = obj_get(b, inventory, key)? {
            if let Some(ids) = obj_get(b, list, K_INV_GUIDS)? {
                used.extend(ints(b, ids)?);
            }
        }
    }
    let Some(&max_guid) = guid.iter().max() else { return Ok(None) };
    Ok(Some(InventoryMeta { ends, flag_end, registry_end, parents_end, rows, registry_len, parents, used, max_guid }))
}

fn parse_money(b: &[u8], code: usize, script: usize, stats: usize, bases: &[i64]) -> Res<Money> {
    let mut m = Money::default();
    let cash_item = joaat("currency_cash");
    let wallet_slot = joaat("slotid_currency_cash_20000");
    let savings_slots: Vec<(u32, i64)> = SAVINGS_SLOTS.iter().map(|&(name, cap)| (joaat(name), cap)).collect();

    let inventory = find_block(b, code, K_INVENTORY_BLOCK, "inventory block")?;
    let inventories = arr_spans(b, need(b, inventory, K_INVENTORIES, "inventory list")?)?;
    let box_slot = joaat("slotid_currency_cash_container");
    let ammo_slot = joaat("slotid_ammo");
    let pocket_slot = joaat("slotid_pocket");
    let ammo_items: Vec<(u32, i64)> = AMMO.iter().map(|&(name, cap)| (joaat(name), cap)).collect();
    let checking_root = joaat("bank_checking");
    for (n, span) in inventories.iter().enumerate().take(2) {
        let Some(main) = obj_get(b, span.0, K_INV_MAIN)? else { continue };
        let guid_arr = need(b, main, K_INV_GUIDS, "inventory ids")?;
        let parent_arr = need(b, main, K_INV_PARENT_IDX, "inventory parents")?;
        let item_arr = need(b, main, K_INV_ITEMS, "inventory items")?;
        let slot_arr = need(b, main, K_INV_SLOTS, "inventory slots")?;
        let qty_arr = need(b, main, K_INV_QUANTITIES, "inventory quantities")?;
        let guid = ints(b, guid_arr)?;
        let parent = ints(b, parent_arr)?;
        let item = ints(b, item_arr)?;
        let slot = ints(b, slot_arr)?;
        let qty = typed_array(b, qty_arr)?;
        let rows = qty.len();
        if item.len() != rows || slot.len() != rows || guid.len() != rows || parent.len() != rows {
            return Err("inventory tables have different lengths".into());
        }
        let meta = inventory_meta(b, span.0, main, [guid_arr, parent_arr, item_arr, slot_arr, qty_arr], &guid)?;
        for i in 0..rows {
            if slot[i] as u32 == ammo_slot {
                if let Some(&(_, cap)) = ammo_items.iter().find(|x| x.0 == item[i] as u32) {
                    m.ammo[n].push((qty[i], int_at(b, qty[i])?, cap));
                }
                continue;
            }
            if slot[i] as u32 == pocket_slot {
                if let Some(&(_, name)) = MEDS.iter().find(|x| x.0 == item[i] as u32) {
                    let have = int_at(b, qty[i])?;
                    // One entry per item is the only layout seen; anything else is left alone.
                    if have >= 0 && !m.meds[n].iter().any(|x| x.2 == name) {
                        m.meds[n].push((qty[i], have, name));
                    }
                }
                continue;
            }
            if item[i] as u32 != cash_item {
                continue;
            }
            let value = int_at(b, qty[i])?;
            let s = slot[i] as u32;
            if s == wallet_slot {
                if m.wallet[n].is_none() {
                    m.wallet[n] = Some((qty[i], value));
                }
            } else if let Some(&(_, cap)) = savings_slots.iter().find(|x| x.0 == s) {
                m.accounts[SAVINGS].deposits.push(Deposit { span: Some(qty[i]), value, cap: cap.max(value), cap_known: true, create: None, slot: s });
            } else {
                let known = CHECKING_BOXES.iter().find(|x| x.1 == s).copied();
                // A second money entry in a box that already has one is an extra stack.
                if let Some((_, _, cap)) = known {
                    if m.accounts[CHECKING].deposits.iter().any(|d| d.slot == s) {
                        m.accounts[CHECKING].extras.push((qty[i], value, cap));
                        continue;
                    }
                }
                // More entries can be added when the row's parent really is this slot's box.
                let create = known.and_then(|(box_item, _, _)| {
                    let meta = meta.as_ref()?;
                    let box_guid = *meta.parents.get(usize::try_from(parent[i]).ok()?)?;
                    let r = guid.iter().position(|&g| g == box_guid)?;
                    (item[r] as u32 == box_item).then_some(NewRow { inventory: n, box_guid, slot: s })
                });
                m.accounts[CHECKING].deposits.push(Deposit { span: Some(qty[i]), value, cap: known.map_or(value, |k| k.2), cap_known: known.is_some(), create, slot: s });
            }
        }

        // Empty checking boxes can be given a money entry if the table can take a new row.
        if let (Some(meta), Some(root)) = (&meta, item.iter().position(|&v| v as u32 == checking_root)) {
            if let Some(account) = meta.parents.iter().position(|&g| g == guid[root]) {
                for r in 0..rows {
                    if r == root || parent[r] != account as i64 || slot[r] as u32 != box_slot {
                        continue;
                    }
                    let Some(&(_, money_slot, cap)) = CHECKING_BOXES.iter().find(|x| x.0 == item[r] as u32) else { continue };
                    let link = meta.parents.iter().position(|&g| g == guid[r]);
                    let has_money = link.is_some_and(|l| (0..rows).any(|k| parent[k] == l as i64 && item[k] as u32 == cash_item));
                    if !has_money {
                        m.accounts[CHECKING].deposits.push(Deposit {
                            span: None,
                            value: 0,
                            cap,
                            cap_known: true,
                            create: Some(NewRow { inventory: n, box_guid: guid[r], slot: money_slot }),
                            slot: money_slot,
                        });
                    }
                }
            }
        }
        m.inventories[n] = meta;
    }
    for a in &mut m.accounts {
        a.deposits.sort_by_key(|d| d.cap);
    }

    if let Some(data) = obj_get(b, stats, K_MONEY_DATA)? {
        let base_ids = ints(b, need(b, data, K_BASE_IDS, "money stat base ids")?)?;
        let scopes = ints(b, need(b, data, K_SCOPES, "money stat scopes")?)?;
        let values = typed_array(b, need(b, data, K_VALUES, "money stat values")?)?;
        if base_ids.len() == values.len() && scopes.len() == values.len() {
            let find = |hash: u32| -> Res<Vec<Slot>> {
                let Some(base) = bases.iter().position(|&v| v as u32 == hash) else { return Ok(Vec::new()) };
                let mut out = Vec::new();
                for i in 0..values.len() {
                    if base_ids[i] == base as i64 {
                        out.push(Slot { span: values[i], value: int_at(b, values[i])?, scope: scopes[i] });
                    }
                }
                Ok(out)
            };
            m.cash_stats = find(H_STAT_CASH)?;
            m.accounts[CHECKING].stats = find(H_STAT_CHECKING)?;
            m.accounts[SAVINGS].stats = find(H_STAT_SAVINGS)?;
            m.sum_stats = find(H_STAT_CASH_PLUS_CHECKING)?;
        }
    }

    if let Ok(ledger) = find_block(b, script, K_LEDGER_BLOCK, "bank ledger") {
        if let Some(book) = obj_get(b, ledger, K_SCRIPT_DATA)? {
            for (kind, key) in [(CHECKING, K_LEDGER_CHECKING), (SAVINGS, K_LEDGER_SAVINGS)] {
                let Some(list) = obj_get(b, book, key)? else { continue };
                let Some(last) = arr_spans(b, list)?.last().copied() else { continue };
                let delta = obj_get(b, last.0, K_LEDGER_DELTA)?;
                let balance = obj_get(b, last.0, K_LEDGER_BALANCE)?;
                if let (Some(d), Some(bal)) = (delta, balance) {
                    m.accounts[kind].ledger = Some(Ledger { delta: value_at(b, d)?, balance: value_at(b, bal)? });
                }
            }
        }
    }
    Ok(m)
}

/// JSAV v3: 16-byte header, one 20-byte index entry per block, the JSON body, NUL padding.
fn build_jsav(body: &[u8]) -> Res<Vec<u8>> {
    let code = need(body, 0, "CodeSaveBlocks", "code blocks")?;
    let script = need(body, 0, "ScriptSaveBlocks", "script blocks")?;
    let (code, script) = (arr_spans(body, code)?, arr_spans(body, script)?);
    let count = code.len() + script.len();
    let body_off = (16 + 20 * count + 15) & !15;
    let mut out = Vec::with_capacity(body_off + body.len() + 16);
    out.extend_from_slice(b"JSAV");
    for v in [3u32, code.len() as u32, script.len() as u32] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for &span in code.iter().chain(script.iter()) {
        let (hash, _) = block_info(body, span)?;
        for v in [hash, 1, 0, (body_off + span.0) as u32, (span.1 - span.0) as u32] {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    out.resize(body_off, 0);
    out.extend_from_slice(body);
    let pad = 16 - out.len() % 16;
    out.resize(out.len() + pad, 0);
    Ok(out)
}

#[cfg(test)]
mod muscle_tests {
    use super::{mass_for, MASS_FULL};

    #[test]
    fn muscle_follows_the_strength_level() {
        assert_eq!(MASS_FULL, 16);
        // Raised to the top level: full.
        assert_eq!(mass_for(3, 4, true), 16);
        // At the top level, anything from 12 to 16 is kept; 16 is not pulled down to 12.
        assert_eq!(mass_for(3, 16, false), 16);
        assert_eq!(mass_for(3, 13, false), 13);
        // Progress within a level is kept; outside it, the start of the level.
        assert_eq!(mass_for(0, 1, false), 1);
        assert_eq!(mass_for(2, 3, false), 8);
        assert_eq!(mass_for(1, 9, false), 4);
        // A changed lower level starts at its beginning.
        assert_eq!(mass_for(2, 16, true), 8);
    }
}
