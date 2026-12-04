//! The Wardrobe screen: a character's saved outfits, the outfit being worn, their clothes, and a
//! catalog of clothes to add (`crate::garments`). What the save holds is in `save/closet.rs`.

use super::*;
use crate::garments::{DETAILS, GARMENTS, SLOTS, TYPES};
use crate::outfit_presets::{OutfitPreset, OUTFIT_PRESETS, PRESET_SLOTS};

#[derive(Default)]
pub(super) struct Wardrobe {
    character: usize,
    /// The outfit shown in the middle (its key); the worn one when none is chosen.
    outfit: Option<u32>,
    /// The catalog of clothes to add is open in place of the character's clothes.
    catalog: bool,
    search: String,
    /// Show the other body's clothes in the catalog too.
    both_bodies: bool,
    /// The whole outfits to add (`crate::outfit_presets`) are open in place of the clothes.
    presets: bool,
}

impl Wardrobe {
    /// `presets`: open with the whole outfits to add.
    pub(super) fn for_character(character: usize, presets: bool) -> Self {
        Wardrobe { character, presets, ..Default::default() }
    }
}

/// Height of a list row (garments and section headers alike, so a long list draws only what is in view).
const ROW: f32 = 46.0;

/// The group a wardrobe slot is shown in.
fn group_of(slot: u32) -> &'static str {
    SLOTS.iter().find(|s| s.0 == slot).map_or("Other", |s| s.1)
}

/// The order the groups are shown in.
fn group_rank(group: &str) -> usize {
    let mut seen: Vec<&str> = Vec::new();
    for s in SLOTS {
        if !seen.contains(&s.1) {
            seen.push(s.1);
        }
    }
    seen.iter().position(|g| *g == group).unwrap_or(seen.len())
}

/// A garment on screen: its name, a line of detail, and its group.
pub(super) struct Label {
    pub name: String,
    pub detail: String,
    pub group: &'static str,
}

/// "Crewneck T-shirt" / "slim fit, untucked · style 19 · colour 4" for a catalog garment;
/// "Unnamed headwear" / "code 44F79A15" for one whose name is not known.
pub(super) fn garment_label(item: u32, slot: u32) -> Label {
    match crate::save::catalog_garment(item) {
        Some(&(_, slot, code)) => {
            let mut parts = code.split('_');
            let (kind, body, style, colour) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or("0"), parts.next().unwrap_or("0"));
            let name = TYPES.iter().find(|t| t.0 == kind).map_or(kind, |t| t.1);
            let num = |s: &str| s.trim_start_matches('0').parse::<u32>().unwrap_or(0);
            let cut = DETAILS.iter().find(|d| d.0 == &code[..code.len().saturating_sub(4)]).map(|d| d.1);
            let mut detail = cut.map_or(String::new(), |c| format!("{c} · "));
            detail += &format!("style {} · colour {}", num(style), num(colour));
            if body == "mr1" {
                detail += " · men's";
            }
            Label { name: name.to_string(), detail, group: group_of(slot) }
        }
        None => {
            let group = group_of(slot);
            let what = match group {
                "Tops" => "top",
                "Bottoms" => "bottoms",
                "Outerwear" => "jacket",
                "One-pieces" => "one-piece",
                "Shoes" => "shoes",
                "Socks" => "socks",
                "Glasses" => "glasses",
                "Gloves" => "gloves",
                "Armour" => "armour",
                "Other" => "item",
                g => return Label { name: format!("Unnamed {}", g.to_lowercase()), detail: format!("name not known yet · code {item:08X}"), group },
            };
            Label { name: format!("Unnamed {what}"), detail: format!("name not known yet · code {item:08X}"), group }
        }
    }
}

/// The garments an outfit lists now: as edited, or as in the save.
fn outfit_kits(l: &Loaded, c: usize, key: u32) -> Vec<(u32, u32)> {
    if let Some(e) = l.edits.outfit_kits.iter().find(|e| e.0 == c && e.1 == key) {
        return e.2.clone();
    }
    l.save.outfits(c).and_then(|o| o.list.iter().find(|x| x.key == key)).map_or_else(Vec::new, |x| x.kits.clone())
}

/// Set what an outfit lists; an outfit back as in the save is no longer an edit.
fn set_outfit_kits(l: &mut Loaded, c: usize, key: u32, kits: Vec<(u32, u32)>) {
    let original = l.save.outfits(c).and_then(|o| o.list.iter().find(|x| x.key == key)).map(|x| x.kits.clone());
    l.edits.outfit_kits.retain(|e| !(e.0 == c && e.1 == key));
    if original.as_ref() != Some(&kits) {
        l.edits.outfit_kits.push((c, key, kits));
    }
}

/// The slot a garment is worn in: its row's, or the catalog's for one being added.
fn slot_of(l: &Loaded, c: usize, item: u32) -> u32 {
    l.save
        .clothes(c)
        .and_then(|cl| cl.iter().find(|g| g.item == item))
        .map(|g| g.slot)
        .or_else(|| crate::save::catalog_garment(item).map(|g| g.1))
        .or_else(|| PRESET_SLOTS.iter().find(|s| s.0 == item).map(|s| s.1))
        .unwrap_or(0)
}

/// The cloned outfit with exactly these garments, when there is one with a name.
fn preset_named(c: usize, kits: &[(u32, u32)]) -> Option<&'static OutfitPreset> {
    OUTFIT_PRESETS.iter().find(|p| p.character == c && !p.name.is_empty() && p.kits == kits)
}

/// The first outfit slot that holds nothing (as edited), for putting a whole outfit in.
fn empty_outfit(l: &Loaded, c: usize, outfits: &crate::save::Outfits) -> Option<u32> {
    outfits.list.iter().map(|o| o.key).find(|&k| outfit_kits(l, c, k).is_empty())
}

/// What an outfit is, in a few words: its name when it is one of the cloned outfits, its main
/// garments, or "Full set" for the game's large sets.
fn outfit_summary(l: &Loaded, c: usize, kits: &[(u32, u32)]) -> String {
    if kits.is_empty() {
        return "Empty".to_string();
    }
    if let Some(p) = preset_named(c, kits) {
        return p.name.to_string();
    }
    if kits.len() > 12 {
        return format!("Full set · {} garments", kits.len());
    }
    let mut named: Vec<(usize, String)> = kits
        .iter()
        .map(|&(item, _)| garment_label(item, slot_of(l, c, item)))
        .filter(|label| !label.name.starts_with("Unnamed"))
        .map(|label| (group_rank(label.group), label.name))
        .collect();
    named.sort();
    named.dedup_by(|a, b| a.1 == b.1);
    let words: Vec<String> = named.into_iter().map(|(_, n)| n).take(3).collect();
    if words.is_empty() {
        format!("{} garments", kits.len())
    } else {
        words.join(", ")
    }
}

/// A small clothes hanger.
pub(super) fn hanger_icon(p: &Painter, c: Pos2, color: Color32) {
    let line = Stroke::new(1.7_f32, color);
    p.circle_stroke(c + vec2(0.0, -7.0), 2.4, line);
    p.line_segment([c + vec2(0.0, -4.6), c + vec2(0.0, -2.6)], line);
    p.add(Shape::closed_line(vec![c + vec2(0.0, -2.6), c + vec2(11.0, 5.5), c + vec2(-11.0, 5.5)], line));
}

/// A plus in a small circle (add), or a check (added).
fn add_mark(p: &Painter, c: Pos2, added: bool, hovered: bool) {
    let tone = if added {
        GREEN
    } else if hovered {
        TEXT
    } else {
        white(120)
    };
    p.circle_stroke(c, 11.0, Stroke::new(1.2_f32, alpha(tone, if hovered || added { 200 } else { 90 })));
    let s = Stroke::new(1.6_f32, tone);
    if added {
        p.line_segment([c + vec2(-4.5, 0.5), c + vec2(-1.2, 3.8)], s);
        p.line_segment([c + vec2(-1.2, 3.8), c + vec2(5.0, -3.5)], s);
    } else {
        p.line_segment([c + vec2(-5.0, 0.0), c + vec2(5.0, 0.0)], s);
        p.line_segment([c + vec2(0.0, -5.0), c + vec2(0.0, 5.0)], s);
    }
}

/// One line of a list: a section header, or a garment.
enum Line {
    Header(&'static str, usize),
    Item { item: u32, slot: u32, label: Label, mark: &'static str },
}

/// Garments under a header per group, in group order and by name within a group.
fn grouped(mut items: Vec<(u32, u32, Label, &'static str)>) -> Vec<Line> {
    items.sort_by(|a, b| group_rank(a.2.group).cmp(&group_rank(b.2.group)).then(a.2.name.cmp(&b.2.name)).then(a.2.detail.cmp(&b.2.detail)));
    let mut counts: Vec<usize> = Vec::new();
    let mut last: Option<&'static str> = None;
    for it in &items {
        if last == Some(it.2.group) {
            *counts.last_mut().unwrap() += 1;
        } else {
            counts.push(1);
            last = Some(it.2.group);
        }
    }
    let mut out = Vec::with_capacity(items.len() + counts.len());
    let (mut last, mut k) = (None, 0);
    for (item, slot, label, mark) in items {
        if last != Some(label.group) {
            last = Some(label.group);
            out.push(Line::Header(label.group, counts[k]));
            k += 1;
        }
        out.push(Line::Item { item, slot, label, mark });
    }
    out
}

/// A garment row: name, detail under it, an optional dot at the left.
fn garment_row(p: &Painter, row: Rect, label: &Label, hovered: bool, dot: Option<Color32>, right_pad: f32) {
    if hovered {
        p.rect_filled(row, Rounding::same(10.0), white(12));
    }
    if let Some(c) = dot {
        p.circle_filled(pos2(row.left() + 6.0, row.center().y), 3.0, c);
    }
    let x = row.left() + 16.0;
    let clip = p.with_clip_rect(p.clip_rect().intersect(row.with_max_x(row.right() - right_pad)));
    let name = clip.layout_no_wrap(label.name.clone(), semi(13.5), TEXT);
    clip.galley(pos2(x, row.center().y - name.size().y - 1.0), name, TEXT);
    let detail = clip.layout_no_wrap(label.detail.clone(), body(11.5), white(120));
    clip.galley(pos2(x, row.center().y + 2.0), detail, white(120));
}

/// A group's name in small capitals, its count, and a thin rule.
fn section_header(p: &Painter, row: Rect, group: &str, n: usize) {
    let y = row.bottom() - 12.0;
    let text = p.layout_no_wrap(group.to_uppercase(), semi(11.0), white(140));
    let w = text.size().x;
    p.galley(pos2(row.left() + 16.0, y - text.size().y / 2.0), text, white(140));
    p.text(pos2(row.left() + 16.0 + w + 8.0, y), Align2::LEFT_CENTER, n.to_string(), body(11.0), white(80));
    p.line_segment([pos2(row.left() + 16.0 + w + 32.0, y), pos2(row.right() - 12.0, y)], Stroke::new(1.0_f32, white(14)));
}

/// The right card while adding whole outfits: the cloned outfits of this character; a click puts
/// one into the outfit in the middle (`key`, shown as Outfit `n + 1`), a second click undoes it.
#[allow(clippy::too_many_arguments)]
fn outfit_presets(ui: &mut Ui, p: &Painter, side: Rect, l: &mut Loaded, c: usize, key: u32, n: usize, kits: &[(u32, u32)], state: &mut Wardrobe) {
    p.text(pos2(side.left() + 22.0, side.top() + 28.0), Align2::LEFT_CENTER, "Add an outfit", semi(17.0), TEXT);
    let done = Rect::from_min_size(pos2(side.right() - 20.0 - 150.0, side.top() + 16.0), vec2(150.0, 36.0));
    if button(ui, Id::new(("wardrobe-presets-done", c)), done, "Done", Kind::Primary, true) {
        state.presets = false;
        state.search.clear();
        return;
    }
    let field = Rect::from_min_max(pos2(side.left() + 20.0, side.top() + 66.0), pos2(side.right() - 20.0, side.top() + 102.0));
    search_field(ui, field, &mut state.search, "Search outfits");
    let needle = state.search.trim().to_lowercase();
    let list: Vec<(&OutfitPreset, Label)> = OUTFIT_PRESETS
        .iter()
        .filter(|o| o.character == c)
        .map(|o| {
            let name = if o.name.is_empty() { outfit_summary(l, c, o.kits) } else { o.name.to_string() };
            let pieces = format!("{} {}", o.kits.len(), if o.kits.len() == 1 { "piece" } else { "pieces" });
            let detail = if o.detail.is_empty() { pieces } else { format!("{} · {pieces}", o.detail) };
            (o, Label { name, detail, group: "" })
        })
        .filter(|(_, label)| needle.is_empty() || label.name.to_lowercase().contains(&needle) || label.detail.to_lowercase().contains(&needle))
        .collect();
    let rows_rect = Rect::from_min_max(pos2(side.left() + 8.0, side.top() + 104.0), pos2(side.right() - 6.0, side.bottom() - 40.0));
    p.with_clip_rect(side.with_max_x(side.right() - 12.0)).text(
        pos2(side.left() + 22.0, side.bottom() - 22.0),
        Align2::LEFT_CENTER,
        "Cloned from outfits the game saved, and tried in the game.",
        body(12.0),
        white(95),
    );
    let mut clicked: Option<&OutfitPreset> = None;
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rows_rect), |ui| {
        if list.is_empty() {
            ui.add_space(16.0);
            ui.label(egui::RichText::new("    Nothing matches the search.").font(body(13.0)).color(white(110)));
            return;
        }
        egui::ScrollArea::vertical().id_salt(("wardrobe-presets", c)).auto_shrink([false, false]).show_rows(ui, ROW + 6.0, list.len(), |ui, range| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            for (o, label) in &list[range] {
                let (row, resp) = ui.allocate_exact_size(vec2(rows_rect.width() - 12.0, ROW + 6.0), Sense::click());
                let on = o.kits == kits;
                let hint = if on { "In this outfit: click to put back what it held.".to_string() } else { format!("Put this outfit in Outfit {}.", n + 1) };
                let resp = resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(hint);
                garment_row(ui.painter(), row, label, resp.hovered(), (o.name == "Naked").then_some(PINK), 52.0);
                add_mark(ui.painter(), pos2(row.right() - 22.0, row.center().y), on, resp.hovered());
                if resp.clicked() {
                    clicked = Some(*o);
                }
            }
        });
    });
    if let Some(o) = clicked {
        if o.kits == kits {
            let original = l.save.outfits(c).and_then(|x| x.list.iter().find(|x| x.key == key)).map_or_else(Vec::new, |x| x.kits.clone());
            set_outfit_kits(l, c, key, original);
        } else {
            set_outfit_kits(l, c, key, o.kits.to_vec());
        }
    }
}

pub(super) fn wardrobe(ui: &mut Ui, area: Rect, l: &mut Loaded, stored: &Edits, state: &mut Wardrobe) {
    let p = ui.painter().clone();
    p.text(area.left_top(), Align2::LEFT_TOP, "Wardrobe", light(38.0), TEXT);
    p.text(
        area.left_top() + vec2(2.0, 58.0),
        Align2::LEFT_TOP,
        "Choose an outfit to wear, change what it holds, or add clothes. Adding single clothes is still a trial.",
        body(13.5),
        white(120),
    );
    // Whose wardrobe
    let mut right = area.right();
    for c in (0..2).rev() {
        let text = p.layout_no_wrap(CHARACTERS[c].to_string(), semi(14.0), TEXT);
        let chip = Rect::from_min_size(pos2(right - text.size().x - 36.0, area.top() + 8.0), vec2(text.size().x + 36.0, 38.0));
        let resp = ui.interact(chip, Id::new(("wardrobe-who", c)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let on = state.character == c;
        p.rect_filled(
            chip,
            Rounding::same(19.0),
            if on {
                alpha(PINK, 46)
            } else if resp.hovered() {
                white(18)
            } else {
                white(8)
            },
        );
        p.rect_stroke(chip, Rounding::same(19.0), Stroke::new(1.0_f32, if on { alpha(PINK, 200) } else { white(24) }));
        p.galley(pos2(chip.left() + 18.0, chip.center().y - text.size().y / 2.0), text, if on { PINK } else { TEXT });
        if resp.clicked() && !on {
            state.character = c;
            state.outfit = None;
        }
        right = chip.left() - 8.0;
    }
    let c = state.character;
    let top = area.top() + 96.0;
    let (Some(_), Some(outfits)) = (l.save.clothes(c), l.save.outfits(c).cloned()) else {
        paragraph(&p, pos2(area.left(), top), area.width(), &format!("{}'s wardrobe could not be read from this save.", CHARACTERS[c]), white(140));
        return;
    };
    let key = state.outfit.filter(|k| outfits.list.iter().any(|o| o.key == *k)).unwrap_or(l.edits.outfit[c]);
    let gap = 18.0;
    let left_w = (area.width() * 0.26).clamp(240.0, 320.0);
    let mid_w = (area.width() - left_w - 2.0 * gap) * 0.46;
    let left = Rect::from_min_max(pos2(area.left(), top), pos2(area.left() + left_w, area.bottom()));
    let mid = Rect::from_min_max(pos2(left.right() + gap, top), pos2(left.right() + gap + mid_w, area.bottom()));
    let side = Rect::from_min_max(pos2(mid.right() + gap, top), area.max);

    // ---- Left: the outfits ----------------------------------------------------------------
    card(&p, left);
    p.text(pos2(left.left() + 22.0, left.top() + 28.0), Align2::LEFT_CENTER, "Outfits", semi(17.0), TEXT);
    // + : add a whole outfit, into the first empty outfit slot.
    let plus = Rect::from_min_size(pos2(left.right() - 20.0 - 104.0, left.top() + 12.0), vec2(104.0, 32.0));
    let plus_resp = ui
        .interact(plus, Id::new(("wardrobe-add-outfit", c)), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Add a whole outfit to this save: it goes into the first empty outfit, or into the one shown when none is empty.");
    let plus_on = state.presets;
    p.rect_filled(
        plus,
        Rounding::same(16.0),
        if plus_on {
            alpha(PINK, 46)
        } else if plus_resp.hovered() {
            white(18)
        } else {
            white(8)
        },
    );
    p.rect_stroke(plus, Rounding::same(16.0), Stroke::new(1.0_f32, if plus_on { alpha(PINK, 200) } else { white(24) }));
    let tone = if plus_on { PINK } else { TEXT };
    let pc = pos2(plus.left() + 18.0, plus.center().y);
    p.line_segment([pc + vec2(-5.0, 0.0), pc + vec2(5.0, 0.0)], Stroke::new(1.8_f32, tone));
    p.line_segment([pc + vec2(0.0, -5.0), pc + vec2(0.0, 5.0)], Stroke::new(1.8_f32, tone));
    p.text(pos2(plus.left() + 32.0, plus.center().y), Align2::LEFT_CENTER, "Outfit", semi(13.0), tone);
    if plus_resp.clicked() {
        state.presets = !state.presets;
        if state.presets {
            state.catalog = false;
            state.search.clear();
            if !outfit_kits(l, c, key).is_empty() {
                if let Some(k) = empty_outfit(l, c, &outfits) {
                    state.outfit = Some(k);
                }
            }
        }
    }
    // Adding whole outfits with no outfit chosen yet: show the first empty one.
    if state.presets && state.outfit.is_none() {
        state.outfit = empty_outfit(l, c, &outfits);
    }
    let key = state.outfit.filter(|k| outfits.list.iter().any(|o| o.key == *k)).unwrap_or(key);
    let list_rect = Rect::from_min_max(pos2(left.left() + 8.0, left.top() + 54.0), pos2(left.right() - 6.0, left.bottom() - 10.0));
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(list_rect), |ui| {
        egui::ScrollArea::vertical().id_salt(("wardrobe-outfits", c)).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 4.0);
            for (n, o) in outfits.list.iter().enumerate() {
                let kits = outfit_kits(l, c, o.key);
                let (row, resp) = ui.allocate_exact_size(vec2(list_rect.width() - 12.0, 54.0), Sense::click());
                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                let rp = ui.painter();
                let on = o.key == key;
                rp.rect_filled(
                    row,
                    Rounding::same(12.0),
                    if on {
                        alpha(PINK, 30)
                    } else if resp.hovered() {
                        white(12)
                    } else {
                        Color32::TRANSPARENT
                    },
                );
                if on {
                    rp.rect_filled(Rect::from_min_size(row.left_top() + vec2(0.0, 12.0), vec2(3.0, row.height() - 24.0)), Rounding::same(1.5), PINK);
                }
                let worn = o.key == l.edits.outfit[c];
                let clip = rp.with_clip_rect(rp.clip_rect().intersect(row.with_max_x(row.right() - if worn { 100.0 } else { 8.0 })));
                let edited = l.edits.outfit_kits.iter().any(|e| e.0 == c && e.1 == o.key);
                let title = format!("Outfit {}{}", n + 1, if edited { "  ·  changed" } else { "" });
                clip.text(pos2(row.left() + 16.0, row.center().y - 9.0), Align2::LEFT_CENTER, title, semi(14.0), if on { PINK } else { TEXT });
                clip.text(pos2(row.left() + 16.0, row.center().y + 10.0), Align2::LEFT_CENTER, outfit_summary(l, c, &kits), body(12.0), white(120));
                if worn {
                    let now = o.key == stored.outfit[c];
                    badge(rp, pos2(row.right() - 10.0, row.center().y), if now { "WEARING" } else { "WEAR NEXT" }, if now { GREEN } else { ORANGE });
                }
                if resp.clicked() {
                    state.outfit = Some(o.key);
                }
            }
        });
    });

    // ---- Middle: the chosen outfit --------------------------------------------------------
    card(&p, mid);
    let n = outfits.list.iter().position(|o| o.key == key).unwrap_or(0);
    let mut kits = outfit_kits(l, c, key);
    p.text(pos2(mid.left() + 22.0, mid.top() + 28.0), Align2::LEFT_CENTER, format!("Outfit {}", n + 1), semi(17.0), TEXT);
    let summary = p.layout_no_wrap(outfit_summary(l, c, &kits), body(12.5), white(120));
    p.with_clip_rect(mid.with_max_x(mid.right() - 22.0)).galley(pos2(mid.left() + 22.0, mid.top() + 50.0), summary, white(120));
    let wearing = l.edits.outfit[c] == key;
    let wear = Rect::from_min_size(pos2(mid.right() - 20.0 - 154.0, mid.top() + 16.0), vec2(154.0, 36.0));
    if wearing {
        let now = key == stored.outfit[c];
        badge(&p, pos2(wear.right(), wear.center().y), if now { "WEARING" } else { "WEAR NEXT" }, if now { GREEN } else { ORANGE });
    } else if button(ui, Id::new(("wardrobe-wear", c)), wear, "Wear this outfit", Kind::Primary, true) {
        l.edits.outfit[c] = key;
        // Take off the clothes the game keeps worn outside the outfit (see `closet.rs`).
        l.edits.worn_set[c] = true;
    }
    let rows_rect = Rect::from_min_max(pos2(mid.left() + 8.0, mid.top() + 78.0), pos2(mid.right() - 6.0, mid.bottom() - 40.0));
    let hint =
        if state.presets { format!("Click an outfit on the right to put it in Outfit {}.", n + 1) } else { "Click a garment on the right to put it in this outfit.".to_string() };
    p.with_clip_rect(mid.with_max_x(mid.right() - 12.0)).text(pos2(mid.left() + 22.0, mid.bottom() - 22.0), Align2::LEFT_CENTER, hint, body(12.0), white(95));
    let lines = grouped(
        kits.iter()
            .map(|&(item, _)| {
                let slot = slot_of(l, c, item);
                (item, slot, garment_label(item, slot), "")
            })
            .collect(),
    );
    let mut remove: Option<u32> = None;
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rows_rect), |ui| {
        egui::ScrollArea::vertical().id_salt(("wardrobe-kits", c, key)).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            if lines.is_empty() {
                ui.add_space(16.0);
                ui.label(egui::RichText::new("    This outfit holds no garments yet.").font(body(13.0)).color(white(110)));
            }
            for line in &lines {
                match line {
                    Line::Header(group, n) => {
                        let (row, _) = ui.allocate_exact_size(vec2(rows_rect.width() - 12.0, 34.0), Sense::hover());
                        section_header(ui.painter(), row, group, *n);
                    }
                    Line::Item { item, label, .. } => {
                        let (row, resp) = ui.allocate_exact_size(vec2(rows_rect.width() - 12.0, ROW), Sense::hover());
                        let hov = resp.hovered();
                        garment_row(ui.painter(), row, label, hov, None, 44.0);
                        let x = Rect::from_center_size(pos2(row.right() - 22.0, row.center().y), vec2(30.0, 30.0));
                        let xr = ui
                            .interact(x, Id::new(("wardrobe-kit-remove", c, key, *item)), Sense::click())
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text("Take it out of this outfit.");
                        if hov || xr.hovered() {
                            if xr.hovered() {
                                ui.painter().circle_filled(x.center(), 13.0, white(22));
                            }
                            ui.painter().text(x.center(), Align2::CENTER_CENTER, "×", semi(16.0), if xr.hovered() { TEXT } else { white(130) });
                        }
                        if xr.clicked() {
                            remove = Some(*item);
                        }
                    }
                }
            }
        });
    });
    if let Some(item) = remove {
        kits.retain(|k| k.0 != item);
        set_outfit_kits(l, c, key, kits.clone());
    }

    // ---- Right: the character's clothes, or the catalog -----------------------------------
    card(&p, side);
    if state.presets {
        outfit_presets(ui, &p, side, l, c, key, n, &kits, state);
        return;
    }
    let owned: Vec<crate::save::Garment> = l.save.clothes(c).map(<[_]>::to_vec).unwrap_or_default();
    let adding: Vec<u32> = l.edits.new_garments.iter().filter(|g| g.0 == c).map(|g| g.1).collect();
    let title = if state.catalog { "Add clothes".to_string() } else { format!("{}'s clothes", CHARACTERS[c]) };
    p.text(pos2(side.left() + 22.0, side.top() + 28.0), Align2::LEFT_CENTER, title, semi(17.0), TEXT);
    let toggle = Rect::from_min_size(pos2(side.right() - 20.0 - 150.0, side.top() + 16.0), vec2(150.0, 36.0));
    if button(ui, Id::new(("wardrobe-catalog", c)), toggle, if state.catalog { "Done" } else { "Add clothes" }, if state.catalog { Kind::Primary } else { Kind::Secondary }, true) {
        state.catalog = !state.catalog;
        state.search.clear();
    }
    let both_w = if state.catalog { 132.0 } else { 0.0 };
    let field_right = side.right() - 20.0 - if state.catalog { both_w + 10.0 } else { 0.0 };
    let field = Rect::from_min_max(pos2(side.left() + 20.0, side.top() + 66.0), pos2(field_right, side.top() + 102.0));
    search_field(ui, field, &mut state.search, if state.catalog { "Search the catalog" } else { "Search clothes" });
    if state.catalog {
        let both = Rect::from_min_size(pos2(side.right() - 20.0 - both_w, field.top()), vec2(both_w, 36.0));
        if button(ui, Id::new(("wardrobe-both", c)), both, if state.both_bodies { "All bodies" } else { "Own body" }, Kind::Secondary, true) {
            state.both_bodies = !state.both_bodies;
        }
    }
    let needle = state.search.trim().to_lowercase();
    let matches = |label: &Label| {
        needle.is_empty() || label.name.to_lowercase().contains(&needle) || label.detail.to_lowercase().contains(&needle) || label.group.to_lowercase().contains(&needle)
    };
    let items: Vec<(u32, u32, Label, &'static str)> = if state.catalog {
        let body = if c == 0 { "_fr1_" } else { "_mr1_" };
        GARMENTS
            .iter()
            .filter(|g| state.both_bodies || g.2.contains(body))
            .filter(|g| !owned.iter().any(|o| o.item == g.0))
            .map(|g| (g.0, g.1, garment_label(g.0, g.1), if adding.contains(&g.0) { "ADDED" } else { "" }))
            .filter(|x| matches(&x.2))
            .collect()
    } else {
        owned
            .iter()
            .filter(|g| SLOTS.iter().any(|s| s.0 == g.slot))
            .map(|g| (g.item, g.slot, garment_label(g.item, g.slot), if g.worn { "WORN" } else { "" }))
            .chain(adding.iter().filter_map(|&a| crate::save::catalog_garment(a)).map(|g| (g.0, g.1, garment_label(g.0, g.1), "NEW")))
            .filter(|x| matches(&x.2))
            .collect()
    };
    let count = items.len();
    let lines = grouped(items);
    let rows_rect = Rect::from_min_max(pos2(side.left() + 8.0, side.top() + 104.0), pos2(side.right() - 6.0, side.bottom() - 10.0));
    let mut clicked: Option<(u32, u32)> = None;
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rows_rect), |ui| {
        if count == 0 {
            ui.add_space(16.0);
            ui.label(egui::RichText::new(if needle.is_empty() { "    Nothing here." } else { "    Nothing matches the search." }).font(body(13.0)).color(white(110)));
            return;
        }
        egui::ScrollArea::vertical().id_salt(("wardrobe-clothes", c, state.catalog)).auto_shrink([false, false]).show_rows(ui, ROW, lines.len(), |ui, range| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            for line in &lines[range] {
                match line {
                    Line::Header(group, n) => {
                        let (row, _) = ui.allocate_exact_size(vec2(rows_rect.width() - 12.0, ROW), Sense::hover());
                        section_header(ui.painter(), row, group, *n);
                    }
                    Line::Item { item, slot, label, mark } => {
                        let (row, resp) = ui.allocate_exact_size(vec2(rows_rect.width() - 12.0, ROW), Sense::click());
                        let hint = match (state.catalog, mark.is_empty()) {
                            (true, true) => "Add this garment to the wardrobe.",
                            (true, false) => "Added: click to leave it out again.",
                            (false, _) => "Put it in the outfit in the middle, in place of the garment worn in that place.",
                        };
                        let resp = resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(hint);
                        let in_outfit = !state.catalog && kits.iter().any(|k| k.0 == *item);
                        garment_row(ui.painter(), row, label, resp.hovered(), in_outfit.then_some(PINK), 100.0);
                        if state.catalog {
                            add_mark(ui.painter(), pos2(row.right() - 22.0, row.center().y), !mark.is_empty(), resp.hovered());
                        } else if !mark.is_empty() {
                            badge(ui.painter(), pos2(row.right() - 10.0, row.center().y), mark, if *mark == "WORN" { GREEN } else { ORANGE });
                        }
                        if resp.clicked() {
                            clicked = Some((*item, *slot));
                        }
                    }
                }
            }
        });
    });
    if let Some((item, slot)) = clicked {
        if state.catalog {
            match l.edits.new_garments.iter().position(|g| *g == (c, item)) {
                Some(i) => {
                    l.edits.new_garments.remove(i);
                    // An outfit cannot keep a garment that is no longer being added.
                    for e in l.edits.outfit_kits.iter_mut().filter(|e| e.0 == c) {
                        e.2.retain(|k| k.0 != item || owned.iter().any(|o| o.item == item));
                    }
                }
                None if l.save.can_add_garment(c, item) => l.edits.new_garments.push((c, item)),
                None => {}
            }
        } else {
            // In place of the garment worn in the same slot.
            let mut next: Vec<(u32, u32)> = kits.iter().copied().filter(|k| k.0 != item && slot_of(l, c, k.0) != slot).collect();
            if next.len() < crate::save::OUTFIT_MAX {
                next.push((item, crate::save::STATE_DEFAULT));
                set_outfit_kits(l, c, key, next);
            }
        }
    }
}
