//! Map cells the "Map" option can reveal.
//!
//! The save's FogOfWar block lists every region the player has uncovered: 52 named regions
//! (type 2) and the cells of a 27 x 31 grid (type 1), 889 in all. A cell's id is a hash of a name
//! nobody has published, so only cells seen in real saves can be added. The game's exploration
//! trophy asks for the whole map, which is why `MAX_CELLS` keeps an edit short of every cell.

use std::sync::OnceLock;

include!("fog_cells.rs");

/// Cells on the whole map.
pub const MAP_CELLS: usize = 837;
/// The most cells a save may hold after an edit: never the complete map.
pub const MAX_CELLS: usize = MAP_CELLS - 1;

/// Every cell id this tool knows: the list above plus `map_regions.txt` (one id per line, decimal
/// or 0x hex; `#` starts a comment), which is built into the exe and can be replaced by a file
/// of that name in an `assets` folder next to the program.
pub fn known_cells() -> &'static [u32] {
    static CELLS_ALL: OnceLock<Vec<u32>> = OnceLock::new();
    CELLS_ALL.get_or_init(|| {
        let mut all: Vec<u32> = CELLS.to_vec();
        if let Some((data, _)) = crate::assets::find("map_regions", &["txt"]) {
            for line in String::from_utf8_lossy(&data).lines() {
                let t = line.split('#').next().unwrap_or("").trim();
                let id = match t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
                    Some(hex) => u32::from_str_radix(hex, 16).ok(),
                    None => t.parse::<u32>().ok(),
                };
                if let Some(id) = id {
                    all.push(id);
                }
            }
        }
        all.sort_unstable();
        all.dedup();
        all
    })
}
