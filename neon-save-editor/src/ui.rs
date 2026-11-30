use std::path::{Path, PathBuf};

use eframe::egui::{self, pos2, vec2, Align2, Color32, CursorIcon, FontFamily, FontId, Id, Mesh, Painter, Pos2, Rect, Rounding, Sense, Shape, Stroke, Ui};

use crate::codec;
use crate::save::{Edits, Save, CASH_MAX, CHARACTERS, CHECKING, MAX_LEVEL, MEDS_FULL, OVERDRIVE, RELATIONSHIP, SAVINGS, SKILL_FULL, STATS};
use crate::update;
use crate::vehicles;

// Palette
const BG0: Color32 = Color32::from_rgb(10, 7, 18);
const BG1: Color32 = Color32::from_rgb(21, 12, 36);
const SURFACE: Color32 = Color32::from_rgb(25, 17, 41);
const SURFACE_HI: Color32 = Color32::from_rgb(34, 24, 55);
const TEXT: Color32 = Color32::from_rgb(245, 240, 250);
const INK: Color32 = Color32::from_rgb(26, 8, 28);
const PINK: Color32 = Color32::from_rgb(255, 84, 158);
const ORANGE: Color32 = Color32::from_rgb(255, 164, 96);
const GREEN: Color32 = Color32::from_rgb(64, 222, 152);
const PURPLE: Color32 = Color32::from_rgb(164, 124, 255);
const CYAN: Color32 = Color32::from_rgb(92, 204, 250);
const RED: Color32 = Color32::from_rgb(255, 110, 110);
const STAT_COLOR: [Color32; 3] = [PINK, GREEN, PURPLE];
const CHARACTER_COLOR: [Color32; 2] = [PINK, CYAN];

const TOP_BAR: f32 = 72.0;
const BOTTOM_BAR: f32 = 80.0;
const PAD: f32 = 48.0;

fn white(a: u8) -> Color32 {
    Color32::from_white_alpha(a)
}

fn alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()), f(a.a(), b.a()))
}

fn body(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("body".into()))
}

fn semi(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semi".into()))
}

fn light(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("light".into()))
}

fn spaced(s: &str) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        out.push(ch);
    }
    out
}

fn money(v: i64) -> String {
    let digits = v.abs().to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    format!("{}${out}", if v < 0 { "-" } else { "" })
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let dir = PathBuf::from(std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into())).join("Fonts");
    let base = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let wanted: [(&str, &[&str]); 3] =
        [("body", &["segoeui.ttf", "arial.ttf"]), ("semi", &["seguisb.ttf", "segoeuib.ttf", "arialbd.ttf"]), ("light", &["segoeuil.ttf", "segoeuisl.ttf", "segoeui.ttf"])];
    for (family, files) in wanted {
        let mut list = base.clone();
        for f in files {
            if let Ok(bytes) = std::fs::read(dir.join(f)) {
                fonts.font_data.insert(family.to_owned(), egui::FontData::from_owned(bytes));
                list.insert(0, family.to_owned());
                break;
            }
        }
        fonts.families.insert(FontFamily::Name(family.into()), list);
    }
    if fonts.font_data.contains_key("body") {
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "body".to_owned());
    }
    ctx.set_fonts(fonts);
}

fn install_style(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    let v = &mut style.visuals;
    *v = egui::Visuals::dark();
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = alpha(PINK, 150);
    v.selection.stroke = Stroke::new(1.0_f32, TEXT);
    v.slider_trailing_fill = true;
    v.extreme_bg_color = Color32::from_rgb(14, 9, 24);
    // Pop-up lists (the model picker) in the app's own colours.
    v.window_fill = Color32::from_rgb(30, 21, 49);
    v.window_stroke = Stroke::new(1.0_f32, white(40));
    v.menu_rounding = Rounding::same(12.0);
    v.widgets.inactive.bg_fill = Color32::from_rgb(58, 44, 86);
    v.widgets.hovered.bg_fill = Color32::from_rgb(250, 240, 252);
    v.widgets.active.bg_fill = Color32::WHITE;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT);
    ctx.set_style(style);
}

// ---------------------------------------------------------------------------------------------
// Optional artwork supplied by the user in an "assets" folder next to the program
// ---------------------------------------------------------------------------------------------

/// Where the face sits in a non-square portrait: (centre x, centre y, square size), all as a
/// fraction of the image width. Square images are used whole.
const FACE: [(f32, f32, f32); 2] = [(0.40, 0.27, 0.62), (0.505, 0.215, 0.33)];

#[derive(Default)]
struct Assets {
    logo: Option<egui::TextureHandle>,
    avatar: [Option<egui::TextureHandle>; 2],
    bank: Option<egui::TextureHandle>,
    console: Option<egui::TextureHandle>,
    /// The game's own criminal profile emoji (`assets/blip_emoji_temperament_04.png`).
    temperament: Option<egui::TextureHandle>,
}

/// A small picture from the assets, as it is: `assets/<name>.png`.
fn load_icon(ctx: &egui::Context, name: &str) -> Option<egui::TextureHandle> {
    let img = image::load_from_memory(&find_asset(name, &["png"])?.0).ok()?.to_rgba8();
    let color = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
    Some(ctx.load_texture(name, color, egui::TextureOptions::LINEAR))
}

/// Draws nothing: for a round switch whose picture is painted over it.
fn no_icon(_p: &Painter, _c: Pos2, _color: Color32) {}

/// The console picture of the guide: `assets/ps5.png`, with its own transparency.
fn load_console(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let img = image::load_from_memory(&find_asset("ps5", &["png"])?.0).ok()?.to_rgba8();
    let color = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
    Some(ctx.load_texture("ps5", color, egui::TextureOptions::LINEAR))
}

/// The bank tile picture: `assets/bank.(png|jpg)`, centre-cropped to a square.
fn load_bank(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let img = image::load_from_memory(&find_asset("bank", &["png", "jpg", "jpeg"])?.0).ok()?.to_rgba8();
    let side = img.width().min(img.height());
    let crop = image::imageops::crop_imm(&img, (img.width() - side) / 2, (img.height() - side) / 2, side, side).to_image();
    let small = image::imageops::resize(&crop, 256, 256, image::imageops::FilterType::Lanczos3);
    let color = egui::ColorImage::from_rgba_unmultiplied([256, 256], small.as_raw());
    Some(ctx.load_texture("bank", color, egui::TextureOptions::LINEAR))
}

/// An asset's bytes and extension: a file in an `assets` folder next to the program when there
/// is one, otherwise the copy built into the exe.
fn find_asset(stem: &str, extensions: &[&'static str]) -> Option<(std::borrow::Cow<'static, [u8]>, &'static str)> {
    crate::assets::find(stem, extensions)
}

fn load_avatar(ctx: &egui::Context, character: usize) -> Option<egui::TextureHandle> {
    let name = CHARACTERS[character].to_lowercase();
    let img = image::load_from_memory(&find_asset(&name, &["png", "jpg", "jpeg"])?.0).ok()?.to_rgba8();
    let (w, h) = (img.width() as f32, img.height() as f32);
    let square = (w - h).abs() <= 0.02 * w.max(h);
    let (cx, cy, size) = if square { (0.5, 0.5, 1.0) } else { FACE[character] };
    let side = (size * w).min(w).min(h);
    let x = (cx * w - side / 2.0).clamp(0.0, w - side);
    let y = (cy * w - side / 2.0).clamp(0.0, h - side);
    let crop = image::imageops::crop_imm(&img, x as u32, y as u32, side as u32, side as u32).to_image();
    let small = image::imageops::resize(&crop, 256, 256, image::imageops::FilterType::Lanczos3);
    let color = egui::ColorImage::from_rgba_unmultiplied([256, 256], small.as_raw());
    Some(ctx.load_texture(name, color, egui::TextureOptions::LINEAR))
}

fn load_logo(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let (data, ext) = find_asset("logo", &["svg", "png"])?;
    let color = if ext == "svg" {
        let tree = resvg::usvg::Tree::from_data(&data, &resvg::usvg::Options::default()).ok()?;
        let size = tree.size();
        let scale = 360.0 / size.height();
        let (w, h) = ((size.width() * scale).ceil() as u32, (size.height() * scale).ceil() as u32);
        let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h)?;
        resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
        egui::ColorImage::from_rgba_premultiplied([w as usize, h as usize], pixmap.data())
    } else {
        let img = image::load_from_memory(&data).ok()?.to_rgba8();
        egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw())
    };
    Some(ctx.load_texture("logo", color, egui::TextureOptions::LINEAR))
}

/// Rounded-square avatar: the user's image if there is one, otherwise a monogram.
fn avatar(ui: &Ui, rect: Rect, texture: Option<&egui::TextureHandle>, letter: &str, accent: Color32) {
    let round = Rounding::same(rect.width() * 0.24);
    match texture {
        Some(tex) => {
            egui::Image::from_texture(tex).rounding(round).paint_at(ui, rect);
        }
        None => {
            ui.painter().rect_filled(rect, round, alpha(accent, 34));
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, letter, semi(rect.width() * 0.36), accent);
        }
    }
    ui.painter().rect_stroke(rect, round, Stroke::new(1.5_f32, accent));
}

// ---------------------------------------------------------------------------------------------
// Painting helpers
// ---------------------------------------------------------------------------------------------

fn vgrad(p: &Painter, rect: Rect, stops: &[(f32, Color32)]) {
    let mut m = Mesh::default();
    for &(t, c) in stops {
        let y = rect.top() + rect.height() * t;
        m.colored_vertex(pos2(rect.left(), y), c);
        m.colored_vertex(pos2(rect.right(), y), c);
    }
    for i in 0..stops.len() as u32 - 1 {
        let a = i * 2;
        m.add_triangle(a, a + 1, a + 2);
        m.add_triangle(a + 1, a + 2, a + 3);
    }
    p.add(Shape::mesh(m));
}

/// Soft radial glow that fades to nothing at `r`.
fn glow(p: &Painter, c: Pos2, r: f32, color: Color32, strength: f32) {
    let tint = |a: f32| {
        let f = |x: u8| (x as f32 * a).round() as u8;
        Color32::from_rgba_premultiplied(f(color.r()), f(color.g()), f(color.b()), (255.0 * a).round() as u8)
    };
    let rings = [(0.0f32, strength), (0.30, strength * 0.62), (0.60, strength * 0.24), (1.0, 0.0)];
    let n = 72u32;
    let mut m = Mesh::default();
    m.colored_vertex(c, tint(rings[0].1));
    for &(k, a) in &rings[1..] {
        for i in 0..n {
            let ang = i as f32 * std::f32::consts::TAU / n as f32;
            m.colored_vertex(c + vec2(ang.cos(), ang.sin()) * r * k, tint(a));
        }
    }
    for i in 0..n {
        m.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    for ring in 0..rings.len() as u32 - 2 {
        let (a, b) = (1 + ring * n, 1 + (ring + 1) * n);
        for i in 0..n {
            let j = (i + 1) % n;
            m.add_triangle(a + i, a + j, b + i);
            m.add_triangle(a + j, b + i, b + j);
        }
    }
    p.add(Shape::mesh(m));
}

fn arc(p: &Painter, c: Pos2, r: f32, a0: f32, a1: f32, stroke: Stroke) {
    let n = (((a1 - a0).abs() / 3.0).ceil() as usize).max(2);
    let pts: Vec<Pos2> = (0..=n)
        .map(|i| {
            let a = (a0 + (a1 - a0) * i as f32 / n as f32).to_radians();
            c + vec2(a.cos(), a.sin()) * r
        })
        .collect();
    p.add(Shape::line(pts, stroke));
}

fn chevron(p: &Painter, c: Pos2, size: f32, right: bool, color: Color32) {
    let d = if right { 1.0 } else { -1.0 };
    let tip = c + vec2(d * size * 0.5, 0.0);
    let s = Stroke::new(1.8_f32, color);
    p.line_segment([c + vec2(-d * size * 0.5, -size), tip], s);
    p.line_segment([c + vec2(-d * size * 0.5, size), tip], s);
}

fn hash01(i: u32, salt: f32) -> f32 {
    ((i as f32 * 12.9898 + salt).sin() * 43758.547).fract().abs()
}

/// Opening screen art: a quiet sunset over water on the right half.
fn home_art(p: &Painter, rect: Rect, t: f32) {
    let (w, h) = (rect.width(), rect.height());
    let horizon = rect.top() + h * 0.66;
    let sky = Rect::from_min_max(rect.min, pos2(rect.right(), horizon));
    vgrad(p, sky, &[(0.0, BG0), (0.55, Color32::from_rgb(24, 12, 44)), (1.0, Color32::from_rgb(46, 16, 70))]);
    for i in 0..70u32 {
        let pos = pos2(rect.left() + hash01(i, 1.7) * w, rect.top() + hash01(i, 9.1) * h * 0.40);
        let tw = 0.6 + 0.4 * (t * (0.5 + hash01(i, 4.2)) + i as f32).sin();
        p.circle_filled(pos, 0.5 + hash01(i, 6.3) * 0.8, white((110.0 * tw) as u8));
    }

    let r = h * 0.27;
    let sun = pos2(rect.left() + w * 0.73, horizon - r * 0.30);
    let above = p.with_clip_rect(sky);
    glow(&above, sun, r * 3.4, Color32::from_rgb(255, 70, 150), 0.42);
    glow(&above, pos2(sun.x, horizon), r * 1.9, Color32::from_rgb(255, 150, 110), 0.30);
    let mut y = sun.y - r;
    while y < horizon {
        let dy = y - sun.y;
        let half = (r * r - dy * dy).max(0.0).sqrt();
        let k = (dy / r).max(0.0);
        let gap = ((k + t * 0.010) / 0.17).fract() < 0.14 + 0.55 * k;
        if !(dy > 0.0 && gap) {
            let c = mix(Color32::from_rgb(255, 222, 120), Color32::from_rgb(255, 72, 150), (dy + r) / (2.0 * r));
            p.line_segment([pos2(sun.x - half, y), pos2(sun.x + half, y)], Stroke::new(1.6_f32, c));
        }
        y += 1.0;
    }

    // water with the sun's reflection
    let water = Rect::from_min_max(pos2(rect.left(), horizon), rect.max);
    vgrad(p, water, &[(0.0, Color32::from_rgb(30, 12, 50)), (0.5, Color32::from_rgb(16, 9, 30)), (1.0, BG0)]);
    glow(&p.with_clip_rect(water), pos2(sun.x, horizon), r * 2.2, Color32::from_rgb(255, 80, 150), 0.20);
    for i in 0..16u32 {
        let f = i as f32 / 16.0;
        let yy = horizon + 8.0 + f.powf(1.5) * water.height() * 0.9;
        let half = r * (0.95 - 0.55 * f) * (0.86 + 0.14 * (t * 0.8 + i as f32 * 1.3).sin());
        let c = mix(Color32::from_rgb(255, 150, 130), Color32::from_rgb(255, 80, 160), f);
        p.line_segment([pos2(sun.x - half, yy), pos2(sun.x + half, yy)], Stroke::new(1.0 + 2.0 * f, alpha(c, (150.0 * (1.0 - f)) as u8)));
    }
    p.line_segment([pos2(rect.left(), horizon), pos2(rect.right(), horizon)], Stroke::new(1.0_f32, white(30)));
}

/// Three cartridges standing side by side.
/// Medical cross.
#[allow(dead_code)]
fn meds_icon(p: &Painter, c: Pos2, color: Color32) {
    p.rect_filled(Rect::from_center_size(c, vec2(6.0, 18.0)), Rounding::same(1.5), color);
    p.rect_filled(Rect::from_center_size(c, vec2(18.0, 6.0)), Rounding::same(1.5), color);
}

/// A capsule lying on a slant, one half filled and one half outlined.
fn pill_icon(p: &Painter, c: Pos2, color: Color32) {
    let d = vec2(0.707, -0.707);
    let (r, half) = (4.6_f32, 5.2_f32);
    // outlined half, towards the lower left
    for i in 0..=10 {
        let at = c - d * (half * i as f32 / 10.0);
        p.circle_filled(at, r, color);
    }
    for i in 0..=10 {
        let at = c - d * (0.9 + (half - 0.9) * i as f32 / 10.0);
        p.circle_filled(at, r - 1.6, mix(SURFACE, color, 0.12));
    }
    // filled half, towards the upper right
    for i in 0..=10 {
        p.circle_filled(c + d * (half * i as f32 / 10.0), r, color);
    }
}

/// A pistol, for the Armory button.
fn gun_icon(p: &Painter, c: Pos2, color: Color32) {
    gun_shape(p, c, 1.0, color);
}

/// The icon of a kind of ammunition with the amount next to it, starting at `left` on the line
/// `y`. Returns the x where it ends.
fn ammo_count(ui: &Ui, icon: Option<&egui::TextureHandle>, left: f32, y: f32, amount: i64, color: Color32) -> f32 {
    if let Some(tex) = icon {
        egui::Image::from_texture(tex).tint(color).paint_at(ui, Rect::from_center_size(pos2(left + 9.0, y), vec2(18.0, 18.0)));
    }
    let p = ui.painter();
    let text = p.layout_no_wrap(amount.to_string(), semi(12.5), color);
    let end = left + 24.0 + text.size().x;
    p.galley(pos2(left + 22.0, y - text.size().y / 2.0), text, color);
    end
}

/// The pistol of `gun_icon` at any size: `s` 1.0 is about 21 by 17 points.
fn gun_shape(p: &Painter, c: Pos2, s: f32, color: Color32) {
    let v = |x: f32, y: f32| c + vec2(x * s, y * s);
    p.rect_filled(Rect::from_min_max(v(-10.0, -7.0), v(10.5, -1.5)), Rounding::same(1.2 * s), color);
    p.add(egui::Shape::convex_polygon(vec![v(-9.5, -1.5), v(-3.0, -1.5), v(-5.0, 8.5), v(-10.5, 8.5)], color, Stroke::NONE));
    p.rect_stroke(Rect::from_min_max(v(-3.4, -1.5), v(2.4, 3.4)), Rounding::same(2.0 * s), Stroke::new(1.4 * s, color));
    p.rect_filled(Rect::from_min_max(v(7.5, -8.6), v(9.5, -7.0)), Rounding::ZERO, color);
}

#[allow(dead_code)]
fn ammo_icon(p: &Painter, c: Pos2, color: Color32) {
    let w = 4.4_f32;
    for x in [-6.6_f32, 0.0, 6.6] {
        let c = c + vec2(x, 0.0);
        let tip = Rounding { nw: w / 2.0, ne: w / 2.0, sw: 0.0, se: 0.0 };
        p.rect_filled(Rect::from_min_max(c + vec2(-w / 2.0, -9.2), c + vec2(w / 2.0, -3.4)), tip, color);
        p.rect_filled(Rect::from_min_max(c + vec2(-w / 2.0, -2.2), c + vec2(w / 2.0, 6.4)), Rounding::ZERO, color);
        p.rect_filled(Rect::from_min_max(c + vec2(-w / 2.0 - 0.8, 7.5), c + vec2(w / 2.0 + 0.8, 9.2)), Rounding::same(0.6), color);
    }
}

/// The game's "Professional" criminal profile face: yellow, small orange horns, level stare.
/// Always drawn in its own colours, whatever the button state.
fn profile_icon(p: &Painter, c: Pos2, _color: Color32) {
    let c = c + vec2(0.0, 0.8);
    let ink = Color32::from_rgb(24, 20, 30);
    let (skin, horn) = (Color32::from_rgb(247, 224, 142), Color32::from_rgb(236, 172, 84));
    let outline = Stroke::new(2.0_f32, ink);
    // Horns: a tapering stroke along a curve that rises from the temple and hooks inwards.
    let bezier = |t: f32, d: f32| {
        let (a, b, e) = (vec2(-8.4, -7.6), vec2(-11.6, -9.4), vec2(-9.8, -12.4));
        let v = a * (1.0 - t) * (1.0 - t) + b * 2.0 * t * (1.0 - t) + e * t * t;
        c + vec2(d * v.x, v.y)
    };
    for (grow, col) in [(1.5_f32, ink), (0.0, horn)] {
        for d in [-1.0_f32, 1.0] {
            for i in 0..=24 {
                let t = i as f32 / 24.0;
                p.circle_filled(bezier(t, d), 1.9 * (1.0 - t) + 0.3 + grow, col);
            }
        }
    }
    p.circle(c, 11.6, skin, outline);
    for d in [-1.0_f32, 1.0] {
        let eye = Rect::from_center_size(c + vec2(d * 5.0, -1.6), vec2(6.2, 3.4));
        p.rect_filled(eye, Rounding { nw: 0.4, ne: 0.4, sw: 2.6, se: 2.6 }, ink);
    }
    let mouth = Rect::from_center_size(c + vec2(0.0, 5.6), vec2(6.4, 2.6));
    p.rect_filled(mouth, Rounding { nw: 1.6, ne: 1.6, sw: 0.4, se: 0.4 }, ink);
}

/// Three horizontal stat bars, each filled to the end, with a small arrow pointing up.
fn bars_icon(p: &Painter, c: Pos2, color: Color32) {
    for (i, y) in [-6.5_f32, 0.0, 6.5].into_iter().enumerate() {
        let w = [17.0_f32, 13.0, 17.0][i];
        p.rect_filled(Rect::from_min_size(c + vec2(-10.5, y - 1.9), vec2(w, 3.8)), Rounding::same(1.9), color);
    }
    let tip = c + vec2(8.2, -2.6);
    p.add(Shape::convex_polygon(vec![tip, tip + vec2(3.4, 4.6), tip + vec2(-3.4, 4.6)], color, Stroke::NONE));
    p.rect_filled(Rect::from_min_max(tip + vec2(-1.1, 4.0), tip + vec2(1.1, 6.6)), Rounding::ZERO, color);
}

/// Five-pointed star.
#[allow(dead_code)]
fn skills_icon(p: &Painter, c: Pos2, color: Color32) {
    let point = |i: usize, r: f32| {
        let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
        c + vec2(a.cos(), a.sin()) * r + vec2(0.0, 0.8)
    };
    // Drawn as five triangles around the centre: the star itself is not convex.
    for i in (0..10).step_by(2) {
        p.add(Shape::convex_polygon(vec![point(i, 11.0), point(i + 1, 4.6), c + vec2(0.0, 0.8), point((i + 9) % 10, 4.6)], color, Stroke::NONE));
    }
}

/// Folded map: three panels with two fold lines and a route dot.
fn map_icon(p: &Painter, c: Pos2, color: Color32) {
    let at = |x: f32, y: f32| c + vec2(x, y);
    let line = Stroke::new(1.8_f32, color);
    let outline = vec![at(-10.5, -5.5), at(-3.5, -8.5), at(3.5, -5.5), at(10.5, -8.5), at(10.5, 5.5), at(3.5, 8.5), at(-3.5, 5.5), at(-10.5, 8.5)];
    p.add(Shape::closed_line(outline, line));
    p.line_segment([at(-3.5, -8.5), at(-3.5, 5.5)], line);
    p.line_segment([at(3.5, -5.5), at(3.5, 8.5)], line);
    p.circle_filled(at(7.0, -1.5), 1.6, color);
}

/// Car seen from the side: body, cabin with two windows, and two wheels.
fn car_icon(p: &Painter, c: Pos2, color: Color32) {
    car_shape(p, c + vec2(0.0, 0.5), 1.0, color, SURFACE_HI);
}

/// The car outline at any size; `hole` is the colour behind it, used for windows and wheel arches.
fn car_shape(p: &Painter, c: Pos2, s: f32, color: Color32, hole: Color32) {
    let at = |x: f32, y: f32| c + vec2(x, y) * s;
    p.add(Shape::convex_polygon(vec![at(-7.4, -1.6), at(-4.2, -7.6), at(3.6, -7.6), at(8.0, -1.6)], color, Stroke::NONE));
    p.rect_filled(Rect::from_min_max(at(-13.0, -2.2), at(13.0, 4.2)), Rounding::same(2.8 * s), color);
    p.add(Shape::convex_polygon(vec![at(-5.2, -2.6), at(-3.2, -6.0), at(-0.7, -6.0), at(-0.7, -2.6)], hole, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![at(0.7, -2.6), at(0.7, -6.0), at(2.9, -6.0), at(5.4, -2.6)], hole, Stroke::NONE));
    for x in [-7.2_f32, 7.2] {
        p.circle_filled(at(x, 4.4), 4.3 * s, hole);
        p.circle_filled(at(x, 4.4), 3.0 * s, color);
        p.circle_filled(at(x, 4.4), 1.1 * s, hole);
    }
}

/// Small skull: cranium, jaw with teeth gaps, eye sockets and nose cut out in `hole`.
fn skull_icon(p: &Painter, c: Pos2, col: Color32, hole: Color32) {
    p.circle_filled(c + vec2(0.0, -1.6), 7.2, col);
    p.rect_filled(Rect::from_center_size(c + vec2(0.0, 5.0), vec2(8.6, 5.6)), Rounding::same(1.6), col);
    for d in [-1.0_f32, 1.0] {
        p.circle_filled(c + vec2(d * 3.0, -1.4), 2.1, hole);
        p.line_segment([c + vec2(d * 1.45, 4.6), c + vec2(d * 1.45, 8.0)], Stroke::new(1.0_f32, hole));
    }
    p.add(Shape::convex_polygon(vec![c + vec2(0.0, 1.0), c + vec2(1.2, 3.2), c + vec2(-1.2, 3.2)], hole, Stroke::NONE));
}

/// Round on/off button: an icon in a circle with a small label underneath; `hint` shows on hover.
#[allow(clippy::too_many_arguments)]
fn round_toggle(ui: &Ui, id: Id, c: Pos2, label: &str, hint: &str, on: bool, enabled: bool, draw: fn(&Painter, Pos2, Color32)) -> bool {
    let r = 23.0;
    let rect = Rect::from_min_max(c - vec2(r + 6.0, r), c + vec2(r + 6.0, r + 24.0));
    let resp = ui.interact(rect, id, if enabled { Sense::click() } else { Sense::hover() });
    let resp = if enabled { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp };
    let hov = ui.ctx().animate_bool(id.with("hover"), enabled && resp.hovered());
    let p = ui.painter();
    let tone = if on {
        GREEN
    } else if enabled {
        TEXT
    } else {
        white(90)
    };
    p.circle_filled(c, r, if on { alpha(GREEN, 30) } else { mix(SURFACE_HI, white(60), 0.35 * hov) });
    p.circle_stroke(c, r, Stroke::new(1.0_f32, if on { GREEN } else { white(if enabled { 34 } else { 16 }) }));
    draw(p, c, tone);
    let ink = if on { GREEN } else { white(if enabled { 150 } else { 90 }) };
    p.text(c + vec2(0.0, r + 14.0), Align2::CENTER_CENTER, label, body(12.5), ink);
    let clicked = enabled && resp.clicked();
    resp.on_hover_text(hint);
    clicked
}

/// A round icon button without a label, the size of a bar button's height (46).
fn icon_button(ui: &Ui, id: Id, c: Pos2, hint: &str, enabled: bool, on: bool, draw: fn(&Painter, Pos2, Color32)) -> bool {
    let r = 23.0;
    let resp = ui.interact(Rect::from_center_size(c, vec2(2.0 * r, 2.0 * r)), id, if enabled { Sense::click() } else { Sense::hover() });
    let resp = if enabled { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp };
    let hov = ui.ctx().animate_bool(id.with("hover"), enabled && resp.hovered());
    let p = ui.painter();
    let tone = if on {
        CYAN
    } else if enabled {
        TEXT
    } else {
        white(90)
    };
    p.circle_filled(c, r, if on { alpha(CYAN, 30) } else { mix(SURFACE_HI, white(60), 0.35 * hov) });
    p.circle_stroke(c, r, Stroke::new(1.0_f32, if on { CYAN } else { white(if enabled { 34 } else { 16 }) }));
    draw(p, c, tone);
    let clicked = enabled && resp.clicked();
    resp.on_hover_text(hint);
    clicked
}

/// Share: three dots joined by two lines.
fn share_glyph(p: &Painter, c: Pos2, color: Color32) {
    let (a, b, d) = (c + vec2(-6.5, 0.0), c + vec2(6.0, -7.0), c + vec2(6.0, 7.0));
    let line = Stroke::new(1.8_f32, color);
    p.line_segment([a, b], line);
    p.line_segment([a, d], line);
    for at in [a, b, d] {
        p.circle_filled(at, 3.4, color);
    }
}

/// Dumbbell: a bar with two weight plates on each side.
fn fit_icon(p: &Painter, c: Pos2, color: Color32) {
    // Dumbbell: a bar with two weight plates on each side.
    let plate = |x: f32, w: f32, h: f32| {
        p.rect_filled(Rect::from_center_size(c + vec2(x, 0.0), vec2(w, h)), Rounding::same(w.min(h) * 0.42), color);
    };
    plate(0.0, 13.0, 3.0);
    for side in [-1.0f32, 1.0] {
        plate(side * 7.6, 4.4, 17.0);
        plate(side * 12.6, 3.6, 10.5);
    }
}
fn card(p: &Painter, rect: Rect) {
    p.rect_filled(rect, Rounding::same(18.0), SURFACE);
    p.rect_stroke(rect, Rounding::same(18.0), Stroke::new(1.0_f32, white(18)));
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Primary,
    Secondary,
}

fn button(ui: &Ui, id: Id, rect: Rect, label: &str, kind: Kind, enabled: bool) -> bool {
    let resp = ui.interact(rect, id, if enabled { Sense::click() } else { Sense::hover() });
    let resp = if enabled { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp };
    let h = ui.ctx().animate_bool(id.with("hover"), enabled && resp.hovered());
    let p = ui.painter();
    let round = Rounding::same(11.0);
    let (fill, stroke, text) = match (kind, enabled) {
        (Kind::Primary, true) => (mix(PINK, Color32::WHITE, 0.16 * h), Stroke::NONE, INK),
        (Kind::Primary, false) => (SURFACE_HI, Stroke::NONE, white(70)),
        (Kind::Secondary, true) => (mix(SURFACE_HI, white(60), 0.35 * h), Stroke::new(1.0_f32, white(30)), TEXT),
        (Kind::Secondary, false) => (Color32::TRANSPARENT, Stroke::new(1.0_f32, white(16)), white(64)),
    };
    p.rect_filled(rect, round, fill);
    if stroke != Stroke::NONE {
        p.rect_stroke(rect, round, stroke);
    }
    p.text(rect.center(), Align2::CENTER_CENTER, label, semi(if rect.height() >= 44.0 { 15.0 } else { 13.5 }), text);
    enabled && resp.clicked()
}

fn stepper(ui: &Ui, id: Id, c: Pos2, plus: bool, enabled: bool) -> bool {
    let r = 15.0;
    let rect = Rect::from_center_size(c, vec2(r * 2.0, r * 2.0));
    let resp = ui.interact(rect, id, if enabled { Sense::click() } else { Sense::hover() });
    let resp = if enabled { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp };
    let h = ui.ctx().animate_bool(id.with("hover"), enabled && resp.hovered());
    let p = ui.painter();
    p.circle_filled(c, r, if enabled { mix(SURFACE_HI, white(70), 0.4 * h) } else { Color32::TRANSPARENT });
    p.circle_stroke(c, r, Stroke::new(1.0_f32, white(if enabled { 44 } else { 16 })));
    let ink = if enabled { TEXT } else { white(50) };
    p.line_segment([c - vec2(5.0, 0.0), c + vec2(5.0, 0.0)], Stroke::new(1.8_f32, ink));
    if plus {
        p.line_segment([c - vec2(0.0, 5.0), c + vec2(0.0, 5.0)], Stroke::new(1.8_f32, ink));
    }
    enabled && resp.clicked()
}

fn icon(p: &Painter, stat: usize, c: Pos2, s: f32, col: Color32) {
    match stat {
        0 => {
            let c = c + vec2(0.0, -s * 0.04);
            p.circle_filled(c + vec2(-s * 0.30, -s * 0.20), s * 0.34, col);
            p.circle_filled(c + vec2(s * 0.30, -s * 0.20), s * 0.34, col);
            p.add(Shape::convex_polygon(
                vec![c + vec2(-s * 0.615, -s * 0.06), c + vec2(0.0, -s * 0.30), c + vec2(s * 0.615, -s * 0.06), c + vec2(0.0, s * 0.72)],
                col,
                Stroke::NONE,
            ));
        }
        1 => {
            let pts = [(-0.80, 0.0), (-0.42, 0.0), (-0.28, -0.30), (-0.10, 0.42), (0.08, -0.62), (0.26, 0.20), (0.38, 0.0), (0.80, 0.0)];
            let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| c + vec2(x * s, y * s)).collect();
            p.add(Shape::line(pts, Stroke::new(s * 0.12, col)));
        }
        _ => {
            p.circle_stroke(c, s * 0.48, Stroke::new(s * 0.10, col));
            for k in 0..4 {
                let a = k as f32 * std::f32::consts::FRAC_PI_2;
                let d = vec2(a.cos(), a.sin());
                p.line_segment([c + d * s * 0.30, c + d * s * 0.78], Stroke::new(s * 0.10, col));
            }
            p.circle_filled(c, s * 0.10, col);
        }
    }
}

/// Three-segment ring. `interactive` adds the label, steppers and click handling.
fn ring(p: &Painter, c: Pos2, r: f32, stat: usize, level: f32) {
    let col = STAT_COLOR[stat];
    let (gap, width) = (12.0f32, (r * 0.13).max(3.0));
    let span = 360.0 / STEPS as f32;
    for k in 0..STEPS as usize {
        let a0 = -90.0 + k as f32 * span + gap / 2.0;
        let a1 = a0 + span - gap;
        arc(p, c, r, a0, a1, Stroke::new(width, white(20)));
        let f = (level - k as f32).clamp(0.0, 1.0);
        if f > 0.01 {
            let end = a0 + (a1 - a0) * f;
            arc(p, c, r, a0, end, Stroke::new(width * 2.4, alpha(col, 30)));
            arc(p, c, r, a0, end, Stroke::new(width, col));
        }
    }
    icon(p, stat, c, r * 0.50, mix(Color32::from_rgb(82, 70, 106), col, 0.25 + 0.75 * level / STEPS as f32));
}

/// The game shows a stored level of 0..=3 as 1..=4 out of 4.
const STEPS: u8 = MAX_LEVEL + 1;

fn shown(level: u8) -> u8 {
    level + 1
}

fn gauge(ui: &Ui, id: Id, c: Pos2, r: f32, stat: usize, level: u8, stored: u8) -> u8 {
    let anim = ui.ctx().animate_value_with_time(id.with("level"), shown(level) as f32, 0.2);
    let hit = Rect::from_center_size(c, vec2(r * 2.0 + 14.0, r * 2.0 + 14.0));
    let resp = ui.interact(hit, id.with("ring"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let mut out = level;
    if resp.clicked() {
        out = if level >= MAX_LEVEL { 0 } else { level + 1 };
    }
    if resp.secondary_clicked() && level > 0 {
        out = level - 1;
    }
    let p = ui.painter();
    ring(p, c, r, stat, anim);
    p.text(c + vec2(0.0, r + 28.0), Align2::CENTER_CENTER, STATS[stat], semi(16.0), TEXT);
    p.text(c + vec2(0.0, r + 50.0), Align2::CENTER_CENTER, format!("Level {} of {STEPS}", shown(level)), body(13.0), white(140));
    if level != stored {
        p.text(c + vec2(0.0, r + 122.0), Align2::CENTER_CENTER, format!("Previously {}", shown(stored)), body(12.0), ORANGE);
    }
    if stepper(ui, id.with("minus"), c + vec2(-24.0, r + 88.0), false, level > 0) {
        out = level - 1;
    }
    if stepper(ui, id.with("plus"), c + vec2(24.0, r + 88.0), true, level < MAX_LEVEL) {
        out = level + 1;
    }
    out
}

fn money_field(ui: &mut Ui, rect: Rect, value: &mut i64, max: i64) {
    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(12.0), Color32::from_rgb(15, 10, 26));
    p.rect_stroke(rect, Rounding::same(12.0), Stroke::new(1.0_f32, white(30)));
    let inner = rect.shrink2(vec2(10.0, 4.0));
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
        for style in [egui::TextStyle::Button, egui::TextStyle::Body, egui::TextStyle::Monospace] {
            ui.style_mut().text_styles.insert(style, light(30.0));
        }
        let w = &mut ui.style_mut().visuals.widgets;
        for s in [&mut w.inactive, &mut w.hovered, &mut w.active] {
            s.bg_fill = Color32::TRANSPARENT;
            s.weak_bg_fill = Color32::TRANSPARENT;
            s.bg_stroke = Stroke::NONE;
            s.expansion = 0.0;
        }
        ui.add_sized(
            inner.size(),
            egui::DragValue::new(value)
                .range(0..=max)
                .speed((max as f64 / 800.0).max(1.0))
                .custom_formatter(|n, _| money(n as i64))
                .custom_parser(|s| s.replace([',', '$', ' '], "").parse::<f64>().ok()),
        )
        .on_hover_text("Click to enter an amount, or drag left or right to adjust it.");
    });
}

/// How a licence plate is drawn: one fixed-width letter in each of the 8 places a plate has.
struct PlatePlaces {
    font: FontId,
    /// Extra room between two letters, so that 8 of them fill the field.
    gap: f32,
    /// Where the first letter starts, and the width of one place.
    origin: Pos2,
    pitch: f32,
    height: f32,
}

impl PlatePlaces {
    fn new(ui: &Ui, field: Rect) -> Self {
        let font = FontId::new(19.0, FontFamily::Monospace);
        let inner = field.shrink2(vec2(9.0, 6.0));
        let pitch = inner.width() / crate::save::PLATE_LEN as f32;
        let gap = (pitch - ui.fonts(|f| f.glyph_width(&font, 'W'))).max(0.0);
        PlatePlaces { font, gap, origin: pos2(inner.left() + gap / 2.0, inner.top()), pitch, height: inner.height() }
    }

    fn layout(&self, ui: &Ui, text: &str, color: Color32) -> std::sync::Arc<egui::Galley> {
        let format = egui::TextFormat { font_id: self.font.clone(), color, extra_letter_spacing: self.gap, ..Default::default() };
        let mut job = egui::text::LayoutJob::single_section(text.to_owned(), format);
        job.wrap.max_width = f32::INFINITY;
        job.break_on_newline = false;
        ui.fonts(|f| f.layout_job(job))
    }

    /// The 8 places: a faint box each, with a dot in every place after the last typed one.
    fn paint(&self, p: &Painter, typed: usize, strong: bool) {
        for k in 0..crate::save::PLATE_LEN {
            let left = self.origin.x - self.gap / 2.0 + k as f32 * self.pitch;
            let place = Rect::from_min_size(pos2(left, self.origin.y), vec2(self.pitch, self.height)).shrink2(vec2(1.5, 0.0));
            p.rect_filled(
                place,
                Rounding::same(5.0),
                white(if !strong {
                    5
                } else if k < typed {
                    13
                } else {
                    7
                }),
            );
            if k >= typed {
                p.circle_filled(place.center(), 1.5, white(if strong { 70 } else { 36 }));
            }
        }
    }
}

/// A licence plate that is shown only, in its 8 places.
fn plate_shown(ui: &Ui, field: Rect, text: &str) {
    let p = ui.painter();
    p.rect_filled(field, Rounding::same(10.0), alpha(Color32::from_rgb(15, 10, 26), 120));
    p.rect_stroke(field, Rounding::same(10.0), Stroke::new(1.0_f32, white(16)));
    let places = PlatePlaces::new(ui, field);
    places.paint(p, text.chars().count(), false);
    let galley = places.layout(ui, text, white(105));
    p.galley(pos2(places.origin.x, field.center().y - galley.size().y / 2.0), galley, white(105));
}

/// The licence plate of a personal vehicle, typed into the 8 places a plate has. Every place is
/// drawn, so a space typed at the front or in the middle shows where the text will sit. What is
/// typed is kept to capitals, digits and spaces, 8 at most: each is one byte of the 8 the save
/// keeps for a plate. Left empty, the plate goes back to the stored one.
fn plate_field(ui: &mut Ui, field: Rect, value: &mut String, stored: &str, edited: bool) {
    use crate::save::{blank_plate, clean_plate, PLATE_LEN};
    let p = ui.painter().clone();
    p.rect_filled(field, Rounding::same(10.0), Color32::from_rgb(15, 10, 26));
    p.rect_stroke(field, Rounding::same(10.0), Stroke::new(1.0_f32, if edited { alpha(ORANGE, 190) } else { white(40) }));
    let places = PlatePlaces::new(ui, field);
    places.paint(&p, value.chars().count(), true);
    let tone = if edited { ORANGE } else { TEXT };
    let area = Rect::from_min_max(places.origin, pos2(field.right() - 4.0, places.origin.y + places.height));
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(area), |ui| {
        let mut layouter = |ui: &Ui, text: &str, _wrap: f32| places.layout(ui, text, tone);
        let typed = ui.add_sized(
            area.size(),
            egui::TextEdit::singleline(value).frame(false).margin(egui::Margin::ZERO).char_limit(PLATE_LEN).vertical_align(egui::Align::Center).layouter(&mut layouter),
        );
        if typed.changed() {
            *value = clean_plate(value);
        }
        if typed.lost_focus() && blank_plate(value) {
            *value = stored.to_string();
        }
        typed.on_hover_text("A plate has 8 places: capitals, digits and spaces. A space at the front moves the text along.");
    });
}

fn slider(ui: &mut Ui, rect: Rect, value: &mut i64, max: i64, accent: Color32) {
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.spacing_mut().slider_width = rect.width();
        ui.style_mut().visuals.selection.bg_fill = accent;
        ui.add(egui::Slider::new(value, 0..=max).show_value(false));
    });
}

fn badge(p: &Painter, right_center: Pos2, label: &str, color: Color32) {
    let galley = p.layout_no_wrap(label.to_owned(), semi(10.5), color);
    let size = galley.size() + vec2(18.0, 10.0);
    let rect = Rect::from_min_size(pos2(right_center.x - size.x, right_center.y - size.y / 2.0), size);
    p.rect_filled(rect, Rounding::same(size.y / 2.0), alpha(color, 26));
    p.rect_stroke(rect, Rounding::same(size.y / 2.0), Stroke::new(1.0_f32, alpha(color, 150)));
    p.galley(rect.min + vec2(9.0, 5.0), galley, color);
}

/// A painter clipped to `rect` within what `p` may already draw on: a row in a scrolling list
/// stays inside the list when it scrolls past the edge.
fn clipped(p: &Painter, rect: Rect) -> Painter {
    p.with_clip_rect(p.clip_rect().intersect(rect))
}

fn paragraph(p: &Painter, pos: Pos2, width: f32, text: &str, color: Color32) -> f32 {
    let galley = p.layout(text.to_owned(), body(13.5), color, width);
    let h = galley.size().y;
    p.galley(pos, galley, color);
    h
}

// ---------------------------------------------------------------------------------------------
// Files
// ---------------------------------------------------------------------------------------------

/// A clean arrow pointing right, centred on `c`.
fn arrow(p: &Painter, c: Pos2, len: f32, color: Color32, width: f32) {
    let stroke = Stroke::new(width, color);
    let (tail, tip) = (c - vec2(len / 2.0, 0.0), c + vec2(len / 2.0, 0.0));
    let head = len * 0.36;
    p.line_segment([tail, tip], stroke);
    p.line_segment([tip, tip + vec2(-head, -head)], stroke);
    p.line_segment([tip, tip + vec2(-head, head)], stroke);
    // Round off the joints.
    for at in [tail, tip, tip + vec2(-head, -head), tip + vec2(-head, head)] {
        p.circle_filled(at, width / 2.0, color);
    }
}

/// The Get started guide: (title, text). The first entry explains which file is needed before the
/// steps begin. Each has a drawing in `guide_scene`.
const GUIDE: [(&str, &str); 10] = [
    (
        "You need the game's own save file",
        "Neon Tide opens one kind of file: the SARC file the game itself writes, from your own save. It is named like SARC0000 and has no extension.\n\nA file that a save service has packaged, shared or converted will not work, whatever it is called. A NinjaSaves .nsav (such as shared.pub.nsav) is the usual example: it is that service's own locked package, not the game's file, and other services' exports, share links and backups are the same.\n\nTwo services fetch that file from your PS5: GarlicSaves, with its PS5 tool, and NinjaSaves. With GarlicSaves, open your save for editing in GarlicTransfer: Neon Tide finds it by itself under Recent saves. Make your changes, choose Save for GarlicSaves, and send it back to the PS5 with GarlicTransfer. The steps that follow show NinjaSaves.",
    ),
    (
        "Import from your PS5",
        "Open NinjaSaves and choose Import from PS5.\n\nTurn on your PS5, sign in and leave it on the home screen, on the same network as this PC. Select your PS5 when it appears in the list.",
    ),
    (
        "Put the PS5 in Data Transfer",
        "Hold the power button on the console itself, not the PS button on the controller, until it beeps. Then let go.\n\nPress it only once: a second press turns the console off. Wait for \"Transfer Data to Another Console\"; NinjaSaves carries on by itself.",
    ),
    ("Choose Grand Theft Auto VI", "NinjaSaves lists the saves it found on your PS5. Tick Grand Theft Auto VI and import it."),
    ("Mod this save", "When NinjaSaves says the import is complete, choose Mod this save."),
    (
        "Edit with your own tools",
        "Open Edit with your own tools and choose Download editable files.\n\nDo not pick the NinjaSaves cheats for this save: the editing is done in Neon Tide.",
    ),
    (
        "Your editing workspace",
        "NinjaSaves has now unpacked the save on this PC, in Documents\\NinjaSaves\\Workspaces. Open folder in NinjaSaves takes you there.\n\nThe SARC file is inside that folder, in files\\00002. Leave the folder and its other files as they are.",
    ),
    (
        "Edit the save in Neon Tide",
        "Close this guide: your save is now under Recent saves on the start screen. Open it and make your changes.\n\nThen choose Encrypt and save and keep the name and folder it suggests, so the file goes back where NinjaSaves expects it.",
    ),
    (
        "Upload and send to your PS5",
        "Back in NinjaSaves, choose Upload edited files, then Send to PS5.\n\nOn the PS5, switch to the user the save belongs to, close the game and stay on the home screen.",
    ),
    (
        "Finish the transfer on the PS5",
        "On the PS5 open Settings, System, System Software, Data Transfer. Choose Continue and pick NinjaSaves Connector.\n\nKeep NinjaSaves open until the transfer is done, then start the game. If something does not work, see Instructions and FAQ on the site.",
    ),
];

/// The drawing for a step of the guide, animated by `t` (seconds). Laid out on a 600 x 380 board
/// that is scaled to fit `area`. The same scenes are on the site as animated SVGs.
fn guide_scene(p: &Painter, area: Rect, step: usize, t: f32, console: Option<&egui::TextureHandle>) {
    let s = (area.width() / 600.0).min(area.height() / 380.0);
    let origin = area.center() - vec2(300.0, 190.0) * s;
    let pt = |x: f32, y: f32| origin + vec2(x, y) * s;
    let card = Color32::from_rgb(26, 20, 44);
    let dark = Color32::from_rgb(15, 11, 27);
    let bad = Color32::from_rgb(255, 110, 110);
    let line = |w: f32, c: Color32| Stroke::new((w * s).max(1.0), c);
    let rr = |x: f32, y: f32, w: f32, h: f32, r: f32, fill: Color32, edge: Color32| {
        let rect = Rect::from_min_size(pt(x, y), vec2(w, h) * s);
        p.rect_filled(rect, Rounding::same(r * s), fill);
        if edge != Color32::TRANSPARENT {
            p.rect_stroke(rect, Rounding::same(r * s), line(1.5, edge));
        }
    };
    let label = |x: f32, y: f32, text: &str, size: f32, color: Color32, strong: bool| {
        let font = if strong { semi(size * s) } else { body(size * s) };
        p.text(pt(x, y), Align2::CENTER_CENTER, text, font, color);
    };
    // 0..1, rising and falling smoothly once per `period`; and 0..1 rising once per `period`.
    let pulse = |period: f32, phase: f32| 0.5 - 0.5 * ((t / period + phase) * std::f32::consts::TAU).cos();
    let ramp = |period: f32, phase: f32| (t / period + phase).rem_euclid(1.0);
    let fade = |c: Color32, a: f32| alpha(c, (a.clamp(0.0, 1.0) * 255.0) as u8);
    let tick = |c: Pos2, r: f32, color: Color32, w: f32| {
        p.line_segment([c + vec2(-0.45, 0.0) * r, c + vec2(-0.1, 0.35) * r], Stroke::new(w, color));
        p.line_segment([c + vec2(-0.1, 0.35) * r, c + vec2(0.5, -0.35) * r], Stroke::new(w, color));
    };
    let cross = |c: Pos2, r: f32, color: Color32, w: f32| {
        p.line_segment([c + vec2(-r, -r), c + vec2(r, r)], Stroke::new(w, color));
        p.line_segment([c + vec2(r, -r), c + vec2(-r, r)], Stroke::new(w, color));
    };
    // A monitor and a console, centred on (x, y).
    let pc = |x: f32, y: f32| {
        rr(x - 62.0, y - 46.0, 124.0, 82.0, 9.0, card, white(80));
        rr(x - 53.0, y - 37.0, 106.0, 64.0, 4.0, dark, Color32::TRANSPARENT);
        rr(x - 8.0, y + 36.0, 16.0, 14.0, 2.0, white(70), Color32::TRANSPARENT);
        rr(x - 32.0, y + 49.0, 64.0, 7.0, 3.5, white(70), Color32::TRANSPARENT);
    };
    // The console: its picture, `h` tall and centred on (x, y); drawn from shapes without one.
    let ps5 = |x: f32, y: f32, h: f32| {
        if let Some(tex) = console {
            let w = h * tex.size()[0] as f32 / tex.size()[1] as f32;
            let rect = Rect::from_min_size(pt(x - w / 2.0, y - h / 2.0), vec2(w, h) * s);
            p.image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            return;
        }
        let (x, y) = (x, y + (h - 152.0) * 0.0);
        rr(x - 27.0, y - 72.0, 54.0, 144.0, 16.0, Color32::from_rgb(232, 228, 242), Color32::TRANSPARENT);
        rr(x - 8.0, y - 66.0, 16.0, 132.0, 7.0, Color32::from_rgb(22, 17, 36), Color32::TRANSPARENT);
        rr(x - 3.0, y - 56.0, 6.0, 30.0, 3.0, fade(CYAN, 0.55 + 0.45 * pulse(2.0, 0.0)), Color32::TRANSPARENT);
    };

    match step {
        // Which file: the shared package against the save file.
        0 => {
            label(300.0, 60.0, "Which file Neon Tide opens", 22.0, TEXT, false);
            let wobble = (ramp(0.9, 0.0) * std::f32::consts::TAU).sin() * 1.6 * (1.0 - pulse(3.6, 0.0));
            for (x, name, about, good) in [(160.0 + wobble, ".nsav and the like", "A service's own package", false), (440.0, "SARC0000", "The game's own save file", true)] {
                let tone = if good { GREEN } else { bad };
                let lift = if good { 3.0 * pulse(2.4, 0.0) } else { 0.0 };
                rr(x - 118.0, 120.0 - lift, 236.0, 168.0, 18.0, fade(tone, 0.10 + if good { 0.08 * pulse(2.4, 0.0) } else { 0.0 }), fade(tone, 0.75));
                let mark = pt(x, 172.0 - lift);
                p.circle_stroke(mark, 22.0 * s, line(2.6, tone));
                if good {
                    tick(mark, 20.0 * s, tone, (2.8 * s).max(1.2));
                } else {
                    cross(mark, 8.5 * s, tone, (2.8 * s).max(1.2));
                }
                label(x, 226.0 - lift, name, 18.0, TEXT, true);
                label(x, 254.0 - lift, about, 13.0, white(160), false);
            }
        }
        // PC and console on one network.
        1 => {
            label(300.0, 62.0, "Same network", 14.0, white(150), false);
            pc(140.0, 180.0);
            ps5(460.0, 180.0, 152.0);
            label(140.0, 262.0, "This PC", 14.0, white(190), true);
            label(460.0, 276.0, "Your PS5", 14.0, white(190), true);
            for k in 0..6 {
                let on = pulse(1.8, -(k as f32) / 6.0);
                p.circle_filled(pt(232.0 + k as f32 * 27.0, 180.0), (3.0 + 2.6 * on) * s, fade(PINK, 0.25 + 0.75 * on));
            }
            // Found: a small tick beside the console.
            let found = pulse(3.6, 0.0);
            p.circle_filled(pt(504.0, 112.0), 11.0 * s, fade(GREEN, 0.35 + 0.65 * found));
            tick(pt(504.0, 112.0), 10.0 * s, INK, (2.0 * s).max(1.0));
        }
        // Hold the power button until it beeps.
        2 => {
            if console.is_some() {
                ps5(300.0, 177.0, 250.0);
            } else {
                rr(246.0, 52.0, 108.0, 250.0, 26.0, Color32::from_rgb(232, 228, 242), Color32::TRANSPARENT);
                rr(286.0, 62.0, 28.0, 230.0, 12.0, Color32::from_rgb(22, 17, 36), Color32::TRANSPARENT);
            }
            // The power button sits low on the front of the console.
            let button = pt(300.0, 274.0);
            let grow = ramp(1.6, 0.0);
            p.circle_stroke(button, (13.0 + 30.0 * grow) * s, line(2.2, fade(PINK, 0.9 * (1.0 - grow))));
            p.circle_filled(button, 11.0 * s, PINK);
            p.circle_stroke(button, 5.0 * s, line(1.8, INK));
            p.line_segment([button + vec2(0.0, -7.0) * s, button + vec2(0.0, -1.0) * s], line(1.8, INK));
            // The beep.
            for k in 0..3 {
                let on = pulse(1.6, -(k as f32) * 0.16);
                let r = (16.0 + k as f32 * 13.0) * s;
                let c = pt(392.0, 150.0);
                let points: Vec<Pos2> = (-5..=5).map(|i| c + vec2((i as f32 * 0.16).cos(), (i as f32 * 0.16).sin()) * r).collect();
                p.add(egui::Shape::line(points, line(2.4, fade(ORANGE, 0.2 + 0.8 * on))));
            }
            label(462.0, 150.0, "beep", 15.0, ORANGE, true);
            label(300.0, 334.0, "Hold once, on the console", 14.0, white(170), false);
        }
        // The list of saves, one ticked.
        3 => {
            rr(120.0, 60.0, 360.0, 260.0, 16.0, card, white(30));
            for (k, y) in [86.0, 164.0, 242.0].into_iter().enumerate() {
                let chosen = k == 0;
                rr(138.0, y, 324.0, 56.0, 10.0, if chosen { fade(GREEN, 0.10) } else { dark }, if chosen { fade(GREEN, 0.7) } else { white(18) });
                rr(190.0, y + 13.0, 30.0, 30.0, 6.0, if chosen { fade(PINK, 0.8) } else { white(24) }, Color32::TRANSPARENT);
                if chosen {
                    p.text(pt(232.0, y + 20.0), Align2::LEFT_CENTER, "Grand Theft Auto VI", semi(14.5 * s), TEXT);
                    rr(232.0, y + 34.0, 96.0, 7.0, 3.5, white(40), Color32::TRANSPARENT);
                } else {
                    rr(232.0, y + 15.0, 150.0 - k as f32 * 30.0, 9.0, 4.5, white(36), Color32::TRANSPARENT);
                    rr(232.0, y + 33.0, 90.0, 7.0, 3.5, white(22), Color32::TRANSPARENT);
                }
                // The checkbox: the first one ticks itself.
                let on = if chosen { ((ramp(3.0, 0.0) - 0.25) * 6.0).clamp(0.0, 1.0) } else { 0.0 };
                rr(152.0, y + 17.0, 22.0, 22.0, 5.0, fade(GREEN, on), if on > 0.0 { GREEN } else { white(70) });
                if on > 0.6 {
                    tick(pt(163.0, y + 28.0), 10.0 * s, INK, (2.2 * s).max(1.0));
                }
            }
        }
        // Import complete: Mod this save.
        4 => {
            rr(110.0, 70.0, 380.0, 230.0, 18.0, fade(GREEN, 0.07), fade(GREEN, 0.55));
            let mark = pt(300.0, 128.0);
            p.circle_filled(mark, 30.0 * s, GREEN);
            tick(mark, 26.0 * s, INK, (3.4 * s).max(1.4));
            label(300.0, 184.0, "Import complete", 18.0, TEXT, true);
            let glow = pulse(1.8, 0.0);
            rr(146.0 - 4.0 * glow, 222.0 - 4.0 * glow, 150.0 + 8.0 * glow, 46.0 + 8.0 * glow, 14.0, fade(PINK, 0.30 * glow), Color32::TRANSPARENT);
            rr(146.0, 222.0, 150.0, 46.0, 11.0, PINK, Color32::TRANSPARENT);
            label(221.0, 245.0, "Mod this save", 14.5, INK, true);
            rr(310.0, 222.0, 144.0, 46.0, 11.0, dark, white(30));
            rr(334.0, 241.0, 96.0, 8.0, 4.0, white(40), Color32::TRANSPARENT);
        }
        // Your own tools, not the cheats.
        5 => {
            rr(70.0, 96.0, 210.0, 190.0, 18.0, dark, white(26));
            cross(pt(175.0, 158.0), 13.0 * s, fade(bad, 0.8), (3.0 * s).max(1.2));
            label(175.0, 214.0, "Ninja cheats", 15.0, white(120), true);
            label(175.0, 240.0, "Not for this", 12.5, white(90), false);
            let on = pulse(2.2, 0.0);
            rr(320.0, 96.0, 210.0, 190.0, 18.0, fade(GREEN, 0.08 + 0.06 * on), fade(GREEN, 0.6 + 0.4 * on));
            // A download arrow, dipping into a tray.
            let c = pt(425.0, 150.0 + 7.0 * pulse(1.2, 0.0));
            p.line_segment([c + vec2(0.0, -16.0) * s, c + vec2(0.0, 10.0) * s], line(3.0, GREEN));
            p.line_segment([c + vec2(-9.0, 1.0) * s, c + vec2(0.0, 10.0) * s], line(3.0, GREEN));
            p.line_segment([c + vec2(9.0, 1.0) * s, c + vec2(0.0, 10.0) * s], line(3.0, GREEN));
            p.line_segment([pt(403.0, 178.0), pt(447.0, 178.0)], line(3.0, GREEN));
            label(425.0, 214.0, "Your own tools", 15.0, TEXT, true);
            label(425.0, 240.0, "Download editable files", 12.5, white(170), false);
        }
        // The workspace folder, down to the SARC file.
        6 => {
            let rows = ["Documents", "NinjaSaves", "Workspaces", "files", "00002"];
            let shown = ramp(5.2, 0.0) * 7.6;
            for (k, name) in rows.iter().enumerate() {
                let a = (shown - k as f32).clamp(0.0, 1.0);
                let (x, y) = (140.0 + k as f32 * 26.0, 64.0 + k as f32 * 40.0);
                // A folder: a tab and a body.
                rr(x, y + 2.0, 13.0, 6.0, 2.0, fade(ORANGE, 0.9 * a), Color32::TRANSPARENT);
                rr(x, y + 6.0, 26.0, 18.0, 3.5, fade(ORANGE, 0.9 * a), Color32::TRANSPARENT);
                p.text(pt(x + 38.0, y + 14.0), Align2::LEFT_CENTER, *name, semi(15.0 * s), fade(TEXT, a));
                if k > 0 {
                    p.line_segment([pt(x - 13.0, y - 14.0), pt(x - 13.0, y + 15.0)], line(1.5, fade(Color32::WHITE, 0.22 * a)));
                    p.line_segment([pt(x - 13.0, y + 15.0), pt(x - 4.0, y + 15.0)], line(1.5, fade(Color32::WHITE, 0.22 * a)));
                }
            }
            let a = (shown - 5.0).clamp(0.0, 1.0);
            let glow = pulse(1.4, 0.0) * a;
            rr(270.0, 266.0, 190.0, 50.0, 12.0, fade(GREEN, (0.12 + 0.14 * glow) * a), fade(GREEN, a));
            label(365.0, 291.0, "SARC0000", 17.0, fade(TEXT, a), true);
            p.line_segment([pt(257.0, 250.0), pt(257.0, 291.0)], line(1.5, fade(Color32::WHITE, 0.22 * a)));
            p.line_segment([pt(257.0, 291.0), pt(266.0, 291.0)], line(1.5, fade(Color32::WHITE, 0.22 * a)));
        }
        // Neon Tide: open, edit, encrypt and save.
        7 => {
            rr(86.0, 50.0, 428.0, 280.0, 16.0, Color32::from_rgb(22, 14, 40), white(40));
            p.line_segment([pt(86.0, 84.0), pt(514.0, 84.0)], line(1.2, white(24)));
            label(300.0, 67.0, "Neon Tide", 13.5, white(200), true);
            // Recent saves on the left, the top one chosen.
            for (k, y) in [106.0, 156.0, 206.0].into_iter().enumerate() {
                let on = if k == 0 { pulse(2.4, 0.0) } else { 0.0 };
                rr(104.0, y, 170.0, 40.0, 9.0, if k == 0 { fade(PINK, 0.10 + 0.10 * on) } else { dark }, if k == 0 { fade(PINK, 0.5 + 0.5 * on) } else { white(18) });
                rr(112.0, y + 8.0, 24.0, 24.0, 6.0, fade(if k == 0 { PINK } else { PURPLE }, 0.5), Color32::TRANSPARENT);
                rr(146.0, y + 11.0, 90.0 - k as f32 * 14.0, 7.0, 3.5, white(60), Color32::TRANSPARENT);
                rr(146.0, y + 24.0, 60.0, 5.0, 2.5, white(28), Color32::TRANSPARENT);
            }
            // Values going up on the right.
            for (k, tone) in [PINK, GREEN, PURPLE].into_iter().enumerate() {
                let y = 112.0 + k as f32 * 34.0;
                let fill = (0.25 + 0.75 * ((ramp(4.0, 0.0) * 2.4) - k as f32 * 0.3).clamp(0.0, 1.0)) * 180.0;
                rr(302.0, y, 180.0, 12.0, 6.0, dark, white(18));
                rr(302.0, y, fill, 12.0, 6.0, tone, Color32::TRANSPARENT);
            }
            let glow = pulse(1.6, 0.0);
            rr(334.0 - 4.0 * glow, 260.0 - 4.0 * glow, 164.0 + 8.0 * glow, 44.0 + 8.0 * glow, 14.0, fade(PINK, 0.28 * glow), Color32::TRANSPARENT);
            rr(334.0, 260.0, 164.0, 44.0, 11.0, PINK, Color32::TRANSPARENT);
            label(416.0, 282.0, "Encrypt and save", 13.5, INK, true);
        }
        // From the PC through NinjaSaves to the console.
        8 => {
            pc(110.0, 170.0);
            rr(244.0, 124.0, 112.0, 92.0, 16.0, card, fade(GREEN, 0.7));
            label(300.0, 162.0, "NinjaSaves", 13.5, TEXT, true);
            label(300.0, 184.0, "Upload, then send", 10.5, white(150), false);
            ps5(492.0, 170.0, 152.0);
            for (a, b) in [(178.0, 238.0), (362.0, 458.0)] {
                p.line_segment([pt(a, 170.0), pt(b, 170.0)], line(2.0, white(40)));
                p.line_segment([pt(b, 170.0), pt(b - 8.0, 163.0)], line(2.0, white(40)));
                p.line_segment([pt(b, 170.0), pt(b - 8.0, 177.0)], line(2.0, white(40)));
            }
            // The file travels along both arrows in turn.
            let go = ramp(3.6, 0.0);
            let (x, a) = if go < 0.5 {
                (178.0 + (238.0 - 178.0) * (go / 0.5), (go * 12.0).min(1.0).min((0.5 - go) * 12.0))
            } else {
                (362.0 + (458.0 - 362.0) * ((go - 0.5) / 0.5), ((go - 0.5) * 12.0).min(1.0).min((1.0 - go) * 12.0))
            };
            rr(x - 13.0, 157.0, 26.0, 26.0, 6.0, fade(PINK, a), Color32::TRANSPARENT);
            label(110.0, 250.0, "Upload edited files", 13.0, white(190), true);
            label(492.0, 268.0, "Send to PS5", 13.0, white(190), true);
        }
        // On the console: the menu path, then the transfer.
        _ => {
            let path = ["Settings", "System", "System Software", "Data Transfer"];
            let at = ramp(6.0, 0.0) * 7.0;
            let mut x = 44.0;
            for (k, name) in path.iter().enumerate() {
                let w = 46.0 + name.len() as f32 * 7.2;
                let on = ((at - k as f32) * 2.0).clamp(0.0, 1.0);
                rr(x, 84.0, w, 40.0, 20.0, fade(PINK, 0.10 + 0.75 * on), fade(PINK, 0.4 + 0.6 * on));
                label(x + w / 2.0, 104.0, name, 12.5, if on > 0.5 { INK } else { white(190) }, true);
                if k + 1 < path.len() {
                    p.line_segment([pt(x + w + 5.0, 104.0), pt(x + w + 13.0, 104.0)], line(1.8, white(90)));
                }
                x += w + 18.0;
            }
            let done = ((at - 4.0) / 2.4).clamp(0.0, 1.0);
            label(300.0, 176.0, "NinjaSaves Connector", 15.0, fade(TEXT, 0.4 + 0.6 * ((at - 3.6).clamp(0.0, 1.0))), true);
            rr(110.0, 206.0, 380.0, 16.0, 8.0, dark, white(26));
            rr(110.0, 206.0, 380.0 * done, 16.0, 8.0, GREEN, Color32::TRANSPARENT);
            if done >= 1.0 {
                p.circle_filled(pt(300.0, 276.0), 24.0 * s, GREEN);
                tick(pt(300.0, 276.0), 21.0 * s, INK, (3.0 * s).max(1.3));
                label(300.0, 322.0, "Transfer done", 14.0, white(200), true);
            } else {
                label(300.0, 250.0, "Keep NinjaSaves open", 13.0, white(150), false);
            }
        }
    }
}
/// Where the instructions and the FAQ are.
const SITE: &str = "https://neontidevi.netlify.app/";

/// Open a web page in the default browser. This makes no connection from the program itself:
/// the only one it ever makes is the update check the user asks for (see update.rs).
fn open_site() {
    let _ = std::process::Command::new("explorer.exe").arg(SITE).spawn();
}

/// The project's source code on GitHub.
const GITHUB: &str = "https://github.com/NeonTideVI/neon-tide";

fn open_github() {
    let _ = std::process::Command::new("explorer.exe").arg(GITHUB).spawn();
}

/// Move a file to the Windows Recycle Bin, where it can be restored.
#[cfg(windows)]
fn recycle(path: &Path) -> Result<(), String> {
    use std::ffi::c_void;
    #[repr(C)]
    struct FileOp {
        hwnd: *mut c_void,
        func: u32,
        from: *const u16,
        to: *const u16,
        flags: u16,
        aborted: i32,
        mappings: *mut c_void,
        title: *const u16,
    }
    #[link(name = "shell32", kind = "raw-dylib")]
    extern "system" {
        fn SHFileOperationW(op: *mut FileOp) -> i32;
    }
    const FO_DELETE: u32 = 3;
    // Silent, no question, no error dialog, and to the Recycle Bin (undo), never deleted outright.
    const FLAGS: u16 = 0x0004 | 0x0010 | 0x0040 | 0x0400;
    let full = std::fs::canonicalize(path).map_err(|e| e.to_string())?;
    let text = full.to_string_lossy();
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
    // A list of paths, each ended by a NUL, the list by a second NUL.
    let from: Vec<u16> = text.encode_utf16().chain([0, 0]).collect();
    let mut op = FileOp {
        hwnd: std::ptr::null_mut(),
        func: FO_DELETE,
        from: from.as_ptr(),
        to: std::ptr::null(),
        flags: FLAGS,
        aborted: 0,
        mappings: std::ptr::null_mut(),
        title: std::ptr::null(),
    };
    // SAFETY: `op` and the NUL-ended path list live until the call returns.
    let code = unsafe { SHFileOperationW(&mut op) };
    if code != 0 || op.aborted != 0 || path.exists() {
        return Err(format!("{} could not be moved to the Recycle Bin (error {code}).", file_name(path)));
    }
    Ok(())
}

#[cfg(not(windows))]
fn recycle(path: &Path) -> Result<(), String> {
    Err(format!("{} can only be moved to the Recycle Bin on Windows.", file_name(path)))
}

/// A waste bin.
fn bin_glyph(p: &Painter, c: Pos2, color: Color32) {
    let line = Stroke::new(1.6_f32, color);
    p.line_segment([c + vec2(-6.5, -4.5), c + vec2(6.5, -4.5)], line);
    p.line_segment([c + vec2(-2.0, -6.5), c + vec2(2.0, -6.5)], line);
    p.add(Shape::closed_line(vec![c + vec2(-5.0, -2.5), c + vec2(5.0, -2.5), c + vec2(4.0, 6.5), c + vec2(-4.0, 6.5)], line));
    for x in [-1.8_f32, 1.8] {
        p.line_segment([c + vec2(x, -0.5), c + vec2(x * 0.85, 4.5)], Stroke::new(1.2_f32, color));
    }
}

/// A SARC save file found on this PC.
struct FoundSave {
    path: PathBuf,
    /// The save's title and slot, read from its header.
    title: String,
    slot: String,
    /// The game id of the NinjaSaves workspace it is in, such as PPSA01547.
    game: String,
    modified: Option<std::time::SystemTime>,
}

/// The title and slot in a SARC file's header, when the file is one.
fn sarc_header(path: &Path) -> Option<(String, String)> {
    use std::io::Read;
    let mut head = [0u8; 0x170];
    let mut file = std::fs::File::open(path).ok()?;
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic).ok()?;
    if &magic == b"JSAV" {
        // Unlocked by a save service: no game header, so the title comes from the param.sfo the
        // PS5 keeps beside the save (sce_sys\param.sfo), and the slot is the file's own name.
        return unlocked(path).then(|| (param_sfo_title(path).unwrap_or_default(), file_name(path)));
    }
    head[..4].copy_from_slice(&magic);
    file.read_exact(&mut head[4..]).ok()?;
    if &head[..4] != b"ASAV" {
        return None;
    }
    let title: Vec<u16> = head[0x28..0x128].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    let slot: Vec<u8> = head[0x128..0x160].iter().copied().take_while(|&c| c != 0).collect();
    Some((String::from_utf16_lossy(&title), String::from_utf8_lossy(&slot).into_owned()))
}

/// True for a save that a save service has unlocked for editing: a file named like SARC0000,
/// without an extension, whose content is the game's JSAV document itself (GarlicSaves leaves
/// it like that in GarlicTransfer's edit folder, and takes it back in the same form). A `.jsav`
/// copy, such as the ones Neon Tide keeps itself, is not one: opening it would change nothing on
/// the PS5.
fn unlocked(path: &Path) -> bool {
    use std::io::Read;
    let mut magic = [0u8; 4];
    path.extension().is_none() && file_name(path).starts_with("SARC") && std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut magic)).is_ok() && &magic == b"JSAV"
}

/// The save's title from the param.sfo the PS5 keeps in `sce_sys` beside it (its SUBTITLE, else
/// its MAINTITLE), when there is one. A param.sfo is a small key/value table ("\0PSF").
fn param_sfo_title(save: &Path) -> Option<String> {
    let sfo = std::fs::read(save.parent()?.join("sce_sys").join("param.sfo")).ok()?;
    if sfo.len() < 20 || &sfo[..4] != b"\0PSF" {
        return None;
    }
    let u16_at = |o: usize| sfo.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize);
    let u32_at = |o: usize| sfo.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let (keys, data, count) = (u32_at(8)?, u32_at(12)?, u32_at(16)?.min(256));
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes.split(|&c| c == 0).next().unwrap_or_default()).trim().to_string();
    let mut found: Vec<(String, String)> = Vec::new();
    for i in 0..count {
        let e = 20 + 16 * i;
        let (key, len, at) = (u16_at(e)?, u32_at(e + 4)?, u32_at(e + 12)?);
        let name = text(sfo.get(keys + key..)?);
        let value = text(sfo.get(data + at..data + at + len)?);
        found.push((name, value));
    }
    ["SUBTITLE", "MAINTITLE"].iter().find_map(|k| found.iter().find(|(n, v)| n == k && !v.is_empty()).map(|(_, v)| v.clone()))
}

/// The user's Documents folder as Windows knows it: it may have been moved to another drive or
/// into OneDrive, so it is asked for instead of assumed.
#[cfg(windows)]
fn documents_folder() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);
    #[link(name = "shell32")]
    extern "system" {
        fn SHGetKnownFolderPath(id: *const Guid, flags: u32, token: *mut std::ffi::c_void, path: *mut *mut u16) -> i32;
    }
    #[link(name = "ole32")]
    extern "system" {
        fn CoTaskMemFree(p: *mut std::ffi::c_void);
    }
    // FOLDERID_Documents
    let id = Guid(0xFDD3_9AD0, 0x238F, 0x46AF, [0xAD, 0xB4, 0x6C, 0x85, 0x48, 0x03, 0x69, 0xC7]);
    let mut raw: *mut u16 = std::ptr::null_mut();
    // SAFETY: the call fills `raw` with a NUL-terminated string that is freed below.
    unsafe {
        let ok = SHGetKnownFolderPath(&id, 0, std::ptr::null_mut(), &mut raw) >= 0 && !raw.is_null();
        let mut out = None;
        if ok {
            let mut len = 0;
            while *raw.add(len) != 0 {
                len += 1;
            }
            out = Some(PathBuf::from(std::ffi::OsString::from_wide(std::slice::from_raw_parts(raw, len))));
        }
        if !raw.is_null() {
            CoTaskMemFree(raw.cast());
        }
        out
    }
}

#[cfg(not(windows))]
fn documents_folder() -> Option<PathBuf> {
    None
}

/// Where this program keeps its own files: decrypted copies, backups and the folder it last
/// opened a save from. A "NeonTide files" folder next to the program; when that cannot be
/// written (a read-only place), a NeonTide folder in the user's local application data.
/// Nothing is ever written beside a save, so a save manager's folders stay as it left them.
fn data_folder() -> Option<PathBuf> {
    let beside = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("NeonTide files")));
    let local = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("NeonTide"));
    [beside, local].into_iter().flatten().find(|dir| {
        let probe = dir.join(".write-test");
        std::fs::create_dir_all(dir).is_ok() && std::fs::write(&probe, b"").is_ok() && std::fs::remove_file(&probe).is_ok()
    })
}

/// A file name for a copy of `path` kept in the data folder: the save's own name plus a short
/// code for the folder it came from, so saves with the same name do not overwrite each other.
fn copy_name(path: &Path, ending: &str) -> String {
    let code = crate::save::joaat(&path.to_string_lossy());
    format!("{}-{code:08x}{ending}", file_name(path))
}

/// Folders a save was opened from before, remembered so the list finds them again.
fn remembered_folders() -> Vec<PathBuf> {
    let Some(file) = data_folder().map(|d| d.join("save folders.txt")) else { return Vec::new() };
    std::fs::read_to_string(file).unwrap_or_default().lines().map(str::trim).filter(|l| !l.is_empty()).map(PathBuf::from).collect()
}

/// Remember where a save was opened from: the save manager's whole workspace when the save is
/// inside one, its own folder otherwise.
fn remember_folder(save: &Path) {
    let Some(data) = data_folder() else { return };
    let workspace = save.ancestors().find(|a| a.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Workspaces")));
    let Some(folder) = workspace.or(save.parent()) else { return };
    let mut list = remembered_folders();
    list.retain(|f| f != folder);
    list.insert(0, folder.to_path_buf());
    list.truncate(6);
    let text: Vec<String> = list.iter().map(|f| f.to_string_lossy().into_owned()).collect();
    let _ = std::fs::write(data.join("save folders.txt"), text.join("\n"));
}

/// SARC files on this PC, newest first. NinjaSaves unpacks a save it opens for editing to
/// Documents\NinjaSaves\Workspaces\<game>-<id>\<ticket>\files\<n>\SARC0000. The Documents folder
/// is the one Windows reports for the current user (plus the usual fallbacks), and folders a
/// save was opened from before are searched as well. Only folder listings and each candidate's
/// header are read.
fn find_saves() -> Vec<FoundSave> {
    let mut roots: Vec<PathBuf> = Vec::new();
    let mut add = |root: PathBuf| {
        if !roots.contains(&root) && root.is_dir() {
            roots.push(root);
        }
    };
    let mut documents: Vec<PathBuf> = documents_folder().into_iter().collect();
    for var in ["USERPROFILE", "OneDrive", "OneDriveConsumer", "OneDriveCommercial"] {
        if let Some(home) = std::env::var_os(var) {
            documents.push(PathBuf::from(home).join("Documents"));
        }
    }
    for folder in documents {
        add(folder.join("NinjaSaves").join("Workspaces"));
    }
    // GarlicTransfer (GarlicSaves) unpacks a save it opens for editing, already unlocked, to
    // %APPDATA%\garlic-transfer\save-editor\upload-<id>\workspace\sdimg_SAVEDATASARC0000\SARC0000.
    if let Some(appdata) = std::env::var_os("APPDATA") {
        add(PathBuf::from(appdata).join("garlic-transfer").join("save-editor"));
    }
    for folder in remembered_folders() {
        add(folder);
    }

    // Walk each root a few levels deep; a workspace is four folders above its save.
    let mut out: Vec<FoundSave> = Vec::new();
    let mut visited = 0;
    let mut stack: Vec<(PathBuf, usize)> = roots.into_iter().map(|r| (r, 0)).collect();
    while let Some((dir, depth)) = stack.pop() {
        visited += 1;
        if visited > 5_000 {
            break;
        }
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                if depth < 5 {
                    stack.push((path, depth + 1));
                }
            } else if path.extension().is_none() && file_name(&path).starts_with("SARC") && !out.iter().any(|f| f.path == path) {
                if let Some((title, slot)) = sarc_header(&path) {
                    // The game id is the part of a folder name such as PPSA01547-<id>.
                    let game = path
                        .ancestors()
                        .filter_map(|a| a.file_name().map(|n| n.to_string_lossy().into_owned()))
                        .filter_map(|n| n.split('-').next().map(str::to_string))
                        // Checked byte by byte: a folder name with other letters in it must not be cut in the middle of one.
                        .find(|n| n.len() == 9 && n.bytes().take(4).all(|c| c.is_ascii_uppercase()) && n.bytes().skip(4).all(|c| c.is_ascii_digit()))
                        .unwrap_or_else(|| if unlocked(&path) { "GarlicSaves".to_string() } else { String::new() });
                    let modified = entry.metadata().and_then(|m| m.modified()).ok();
                    out.push(FoundSave { path, title, slot, game, modified });
                }
            }
        }
    }
    out.sort_by(|a, b| b.modified.cmp(&a.modified));
    out.truncate(60);
    out
}
/// "5 minutes ago", "3 days ago".
fn ago(when: Option<std::time::SystemTime>) -> String {
    let Some(secs) = when.and_then(|t| t.elapsed().ok()).map(|d| d.as_secs()) else { return String::new() };
    let (n, unit) = match secs {
        0..=89 => return "just now".to_string(),
        90..=5_399 => (secs / 60, "minute"),
        5_400..=129_599 => (secs / 3_600, "hour"),
        _ => (secs / 86_400, "day"),
    };
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

/// Why a file cannot be opened as a save, when its first bytes show it is something else.
fn not_a_save(path: &Path) -> Option<String> {
    use std::io::Read;
    let mut head = [0u8; 16];
    let read = std::fs::File::open(path).ok()?.read(&mut head).ok()?;
    let head = &head[..read];
    let nsav = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("nsav"));
    if nsav || head.starts_with(b"NSAVPUB") || head.starts_with(b"NSBACKUP") {
        return Some(
            "That is a NinjaSaves package (.nsav), not the game's save file. A file packaged or shared by a save service cannot be opened here. \
             Get your own save from the PS5 with GarlicSaves or NinjaSaves and open the game's SARC file. Get started shows how."
                .to_string(),
        );
    }
    if head.starts_with(b"JSAV") {
        if unlocked(path) {
            return None;
        }
        return Some(
            "That is a decrypted .jsav copy. Open the SARC file instead: the one next to it with the same name without .jsav, \
             or the SARC0000 that GarlicSaves unlocked in GarlicTransfer's edit folder."
                .to_string(),
        );
    }
    if head.starts_with(b"PK\x03\x04") {
        return Some("That is a zip file. Unpack it first and open the SARC file inside (for example SARC0000).".to_string());
    }
    if !head.starts_with(b"ASAV") {
        return Some(format!(
            "{} is not the game's save file. Neon Tide opens only the SARC file the game itself wrote (named like SARC0000, without an extension), not a file packaged, shared or converted by a save service. Get started shows how to fetch it.",
            file_name(path)
        ));
    }
    None
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Write `bytes` to `path`. An existing file with different content is first copied to the
/// program's own backups folder, never beside the save. Returns the backup path if one was made.
/// When no backup can be kept, the file is not overwritten.
fn write_with_backup(path: &Path, bytes: &[u8], backup_dir: Option<PathBuf>) -> Result<Option<PathBuf>, String> {
    use std::fs::File;
    use std::io::{ErrorKind, Write};

    let mut backup = None;
    let old = match std::fs::read(path) {
        Ok(old) => Some(old),
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) => return Err(format!("Could not read {} for backup: {e}", file_name(path))),
    };
    if let Some(old) = old {
        if old == bytes {
            return Ok(None);
        }
        let folder = backup_dir.ok_or("No folder could be made for the backup, so the file was not overwritten.")?;
        std::fs::create_dir_all(&folder).map_err(|e| format!("Could not make the backups folder: {e}"))?;
        let mut n = 1;
        let (bak, mut file) = loop {
            let cand = folder.join(copy_name(path, &if n == 1 { ".bak".to_string() } else { format!(".bak{n}") }));
            match File::create_new(&cand) {
                Ok(file) => break (cand, file),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => n += 1,
                Err(e) => return Err(format!("Could not create a backup of {}: {e}", file_name(path))),
            }
        };
        let result = file.write_all(&old).and_then(|()| file.sync_all());
        drop(file);
        if let Err(e) = result {
            let _ = std::fs::remove_file(&bak);
            return Err(format!("Could not back up {}: {e}", file_name(path)));
        }
        backup = Some(bak);
    }
    // Stage on the destination volume so a failed write cannot truncate the active save.
    let mut n = 0;
    let (temp, mut file) = loop {
        let mut temp_name = path.file_name().ok_or("Choose a file for the save.")?.to_os_string();
        temp_name.push(format!(".{}-{n}.tmp", std::process::id()));
        let candidate = path.with_file_name(temp_name);
        match File::create_new(&candidate) {
            Ok(file) => break (candidate, file),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => n += 1,
            Err(e) => return Err(format!("Could not stage {}: {e}", file_name(path))),
        }
    };
    let result = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    if let Err(e) = result.and_then(|()| std::fs::rename(&temp, path)) {
        let _ = std::fs::remove_file(temp);
        return Err(format!("Could not write {}: {e}", file_name(path)));
    }
    Ok(backup)
}

#[cfg(test)]
mod export_tests {
    use super::write_with_backup;
    use std::{fs, io};

    #[test]
    fn replacement_preserves_previous_bytes_and_requires_a_backup() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!(
            "neontide-export-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        fs::create_dir(&root)?;
        let save = root.join("SARC0000");
        let dir = root.join("backups");
        assert_eq!(write_with_backup(&save, b"one", None).unwrap(), None);
        assert_eq!(write_with_backup(&save, b"one", None).unwrap(), None);
        assert!(write_with_backup(&save, b"two", None).is_err());
        assert_eq!(fs::read(&save)?, b"one");
        let first = write_with_backup(&save, b"two", Some(dir.clone())).unwrap().unwrap();
        let second = write_with_backup(&save, b"three", Some(dir.clone())).unwrap().unwrap();
        assert_eq!(fs::read(first)?, b"one");
        assert_eq!(fs::read(second)?, b"two");
        assert_eq!(fs::read(&save)?, b"three");
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            let _reader = fs::OpenOptions::new().read(true).share_mode(1).open(&save)?;
            assert!(write_with_backup(&save, b"four", Some(dir)).is_err());
            assert_eq!(fs::read(&save)?, b"three");
        }
        assert_eq!(fs::read_dir(&root)?.count(), 2);
        fs::remove_dir_all(root)
    }
}

/// Keep a decrypted copy of a save in the program's own folder. Returns where it went.
fn keep_decrypted(save: &Path, jsav: &[u8]) -> Option<PathBuf> {
    let folder = data_folder()?.join("decrypted");
    std::fs::create_dir_all(&folder).ok()?;
    let copy = folder.join(copy_name(save, ".jsav"));
    std::fs::write(&copy, jsav).ok()?;
    Some(copy)
}

/// "NeonTide files\backups", for messages: the folder a file was put in, without the full path.
fn kept_in(file: &Path) -> String {
    let parts: Vec<String> = file.parent().into_iter().flat_map(|p| p.iter().rev().take(2)).map(|s| s.to_string_lossy().into_owned()).collect();
    parts.into_iter().rev().collect::<Vec<_>>().join("\\")
}

struct Loaded {
    path: PathBuf,
    raw: Vec<u8>,
    save: Save,
    edits: Edits,
    title: String,
    slot: String,
    /// Unlocked by a save service (GarlicSaves): read and written as the JSAV document itself,
    /// so the service can lock it again when it sends the save back to the PS5.
    unlocked: bool,
}

/// A save file's JSAV document: decrypted from the game's SARC file, or as it is when a save
/// service has already unlocked it (see `unlocked`).
fn open_save(path: &Path, raw: &[u8]) -> Result<codec::Decrypted, String> {
    if unlocked(path) {
        return Ok(codec::Decrypted { title: param_sfo_title(path).unwrap_or_default(), slot: file_name(path), intact: true, jsav: raw.to_vec() });
    }
    codec::decrypt(raw)
}

fn load(path: &Path, write_jsav: bool) -> Result<(Loaded, String, bool), String> {
    let raw = std::fs::read(path).map_err(|e| format!("Could not read {}: {e}", file_name(path)))?;
    let dec = open_save(path, &raw)?;
    let unlocked = unlocked(path);
    let mut note = String::new();
    let mut bad = false;
    if write_jsav {
        // The decrypted copy goes to the program's own folder; nothing is written beside the save.
        // An unlocked save is that document already, so it needs no copy.
        if !unlocked {
            if let Some(copy) = keep_decrypted(path, &dec.jsav) {
                note = format!("A decrypted copy was put in {}.", kept_in(&copy));
            }
        }
        remember_folder(path);
    }
    if !dec.intact {
        note += " This save failed its integrity check.";
        bad = true;
    }
    let save = Save::parse(dec.jsav)?;
    for w in &save.warnings {
        note += " ";
        note += w;
        bad = true;
    }
    let mut edits = save.stored().clone();
    // A balance an earlier version left in one overfull entry is offered as a pending change.
    edits.restack = save.overfull() && save.can_overdrive();
    Ok((Loaded { path: path.to_owned(), raw, save, edits, title: dec.title, slot: dec.slot, unlocked }, note, bad))
}

/// The bytes to write for the edited save, and the document they hold: the game's encrypted SARC
/// file, or for an unlocked save the JSAV document itself, which GarlicSaves locks again when it
/// sends the save back.
fn encode(l: &Loaded) -> Result<(Vec<u8>, Vec<u8>), String> {
    let jsav = l.save.with_edits(&l.edits)?;
    let bytes = if l.unlocked { jsav.clone() } else { codec::encrypt(&jsav, &l.raw)? };
    Ok((bytes, jsav))
}

fn export(l: &mut Loaded) -> Result<Option<String>, String> {
    let (bytes, jsav) = encode(l)?;
    let updated = Save::parse(jsav.clone())?;
    let title = if l.unlocked { "Save the unlocked SARC file for GarlicSaves" } else { "Save encrypted SARC file" };
    let mut dialog = rfd::FileDialog::new().set_title(title).set_file_name(file_name(&l.path));
    if let Some(dir) = l.path.parent() {
        dialog = dialog.set_directory(dir);
    }
    let Some(out) = dialog.save_file() else { return Ok(None) };
    let bak = write_with_backup(&out, &bytes, data_folder().map(|d| d.join("backups")))?;
    // A file this program wrote is never shared as if the game had written it.
    crate::share::remember_written(data_folder(), &bytes);
    if !l.unlocked {
        keep_decrypted(&out, &jsav);
    }
    remember_folder(&out);
    let mut msg = if l.unlocked {
        format!("Saved {} unlocked, as GarlicSaves expects it, and verified that it reads back. Send it back to the PS5 with GarlicTransfer.", file_name(&out))
    } else {
        format!("Saved {} and verified that it decrypts correctly.", file_name(&out))
    };
    if let Some(b) = bak {
        msg += &format!(" The previous file was kept as {} in {}.", file_name(&b), kept_in(&b));
    }
    l.save = updated;
    l.edits = l.save.stored().clone();
    l.raw = bytes;
    l.path = out;
    Ok(Some(msg))
}

fn plate_changes(a: &Edits, b: &Edits) -> usize {
    a.plates.iter().zip(&b.plates).filter(|(x, y)| x.trim_end() != y.trim_end()).count() + a.models.iter().zip(&b.models).filter(|(x, y)| x != y).count()
}

fn change_count(a: &Edits, b: &Edits) -> usize {
    let levels = (0..2).flat_map(|c| (0..3).map(move |s| (c, s))).filter(|&(c, s)| a.levels[c][s] != b.levels[c][s]).count();
    levels
        + (0..2).filter(|&c| a.cash[c] != b.cash[c]).count()
        + (0..2).filter(|&k| a.bank[k] != b.bank[k]).count()
        + (a.lean != b.lean) as usize
        + (a.ammo != b.ammo) as usize
        + a.added.len()
        + a.removed.len()
        + a.given.len()
        + a.new_weapons.len()
        + a.new_garments.len()
        + a.finishes.len()
        + (0..2).filter(|&c| a.outfit[c] != b.outfit[c]).count()
        + a.outfit_kits.len()
        + (a.professional != b.professional) as usize
        + (a.relationship != b.relationship) as usize
        + plate_changes(a, b)
        + (a.reveal_map != b.reveal_map) as usize
        + (a.max_stats != b.max_stats) as usize
        + (a.meds != b.meds) as usize
        + (a.skills != b.skills) as usize
}

// ---------------------------------------------------------------------------------------------
// App
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Menu,
    Character(usize),
    Bank,
    Garage,
    Armory,
    Wardrobe,
}

#[path = "wardrobe_ui.rs"]
mod wardrobe_ui;

pub struct App {
    assets: Assets,
    loaded: Option<Loaded>,
    screen: Screen,
    status: String,
    status_bad: bool,
    /// Why the last "Encrypt and save" did not save, and the changes it was asked to save. Shown
    /// until those changes are edited, discarded or saved.
    failed: Option<(String, Edits)>,
    shot: Option<PathBuf>,
    /// SARC files found in the NinjaSaves workspaces, for the start screen.
    found: Vec<FoundSave>,
    /// The step of the Get started guide that is open, when it is.
    guide: Option<usize>,
    /// Whether the About panel (version and update check) is open.
    about: bool,
    updater: update::Updater,
    /// Sharing the open save's game data with the community file (`crate::share`).
    sharer: crate::share::Sharer,
    wardrobe: wardrobe_ui::Wardrobe,
    /// A recent save whose bin was clicked once: the next click moves it to the Recycle Bin.
    delete_armed: Option<PathBuf>,

    frames: u32,
    garage: Garage,
    armory: Armory,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, open: Option<PathBuf>, shot: Option<PathBuf>, screen: Option<String>) -> Self {
        install_fonts(&cc.egui_ctx);
        install_style(&cc.egui_ctx);
        let shot_screen = screen.clone();
        let preview_models = screen.as_deref() == Some("garage-models");
        let catalog = matches!(screen.as_deref(), Some("garage-catalog") | Some("garage-versions") | Some("garage-police"))
            || screen.as_deref().is_some_and(|s| s.starts_with("garage-donor"));
        let _ = "garage-police opens the catalog on the Experimental group";
        // `--shot ... garage-versions`: the catalog showing the special versions of the Elegy.
        let versions = (screen.as_deref() == Some("garage-versions")).then_some(0x0bba_2261);
        // `--shot ... garage-new`: the Garage with a vehicle being added selected.
        let preview_new = screen.as_deref() == Some("garage-new");
        let preview_remove = screen.as_deref() == Some("garage-remove");
        let screen = match screen.as_deref() {
            Some("lucia") => Screen::Character(0),
            Some("jason") => Screen::Character(1),
            Some("bank") => Screen::Bank,
            Some("armory") | Some("armory-jason") | Some("armory-finishes") => Screen::Armory,
            Some(s) if s.starts_with("armory-pick=") => Screen::Armory,
            Some("wardrobe") | Some("wardrobe-jason") | Some("wardrobe-outfits") => Screen::Wardrobe,
            Some("garage")
            | Some("garage-models")
            | Some("garage-catalog")
            | Some("garage-versions")
            | Some("garage-police")
            | Some("garage-new")
            | Some("garage-remove")
            | Some("garage-personal")
            | Some("garage-plate") => Screen::Garage,
            Some(s) if s.starts_with("garage-donor") || s.starts_with("garage-copied") || s.starts_with("garage-add=") => Screen::Garage,
            _ => Screen::Menu,
        };
        let ctx = &cc.egui_ctx;
        let assets = Assets {
            logo: load_logo(ctx),
            avatar: [load_avatar(ctx, 0), load_avatar(ctx, 1)],
            bank: load_bank(ctx),
            console: load_console(ctx),
            temperament: load_icon(ctx, "blip_emoji_temperament_04"),
        };
        let mut app = App {
            assets,
            loaded: None,
            screen,
            status: String::new(),
            status_bad: false,
            failed: None,
            shot,
            frames: 0,
            garage: Garage {
                preview_models,
                catalog,
                versions,
                group: if shot_screen.as_deref() == Some("garage-police") { CATALOG_GROUPS.iter().position(|g| g.0 == "Police").unwrap_or(0) } else { 0 },
                ..Garage::default()
            },
            armory: Armory {
                character: (shot_screen.as_deref() == Some("armory-jason")) as usize,
                page: if shot_screen.as_deref() == Some("armory-finishes") { 2 } else { 0 },
                // `--shot ... armory-pick=<n>`: Lucia's Armory on her weapon number n.
                selected: shot_screen
                    .as_deref()
                    .and_then(|s| s.strip_prefix("armory-pick="))
                    .and_then(|n| n.parse().ok())
                    .unwrap_or((shot_screen.as_deref() == Some("armory-finishes")) as usize),
                ..Default::default()
            },
            found: find_saves(),
            about: shot_screen.as_deref() == Some("about"),
            updater: update::Updater::default(),
            sharer: crate::share::Sharer::default(),
            wardrobe: wardrobe_ui::Wardrobe::for_character((shot_screen.as_deref() == Some("wardrobe-jason")) as usize, shot_screen.as_deref() == Some("wardrobe-outfits")),
            delete_armed: None,
            guide: shot_screen.as_deref().and_then(|s| s.strip_prefix("guide")).map(|n| n.trim_start_matches('-').parse().unwrap_or(0)),
        };
        if let Some(path) = open {
            // Opened from the command line for a preview: do not write files next to the save.
            let preview = app.shot.is_some();
            app.open(&path, !preview);
            // `--shot ... garage-personal`: the Garage on the first personal vehicle, with a typed plate;
            // `garage-plate`: the same with a shorter plate, which leaves places open.
            if matches!(shot_screen.as_deref(), Some("garage-personal") | Some("garage-plate")) {
                if let Some(l) = &mut app.loaded {
                    if let Some(i) = l.save.vehicles().iter().position(|v| v.plate_writable) {
                        l.edits.plates[i] = if shot_screen.as_deref() == Some("garage-plate") { "NEON" } else { "XY4  56Z" }.to_string();
                        app.garage.selected = i;
                        app.garage.reveal = true;
                    }
                }
            }
            // `--shot ... garage-donor=<SARC>`: the catalog listing the vehicles of another save;
            // `garage-copied=<SARC>`: the Garage with the first one of them that fits being added.
            if let Some(other) = shot_screen.as_deref().and_then(|s| s.strip_prefix("garage-donor").or(s.strip_prefix("garage-copied"))) {
                let donor = load_donor(&other.strip_prefix('=').map_or(path.clone(), PathBuf::from));
                if shot_screen.as_deref().is_some_and(|s| s.starts_with("garage-copied")) {
                    if let Some(l) = &mut app.loaded {
                        if let Some(build) = donor.builds.iter().find(|b| l.save.copy_blocked(b).is_none()) {
                            l.edits.added.push(crate::save::NewVehicle { model: build.model, look: None, saved: Some(build.clone()) });
                            app.garage.extra = Some((true, 0));
                            app.garage.reveal = true;
                        }
                    }
                } else {
                    app.garage.donor = Some(donor);
                }
            }
            // `--shot ... garage-add=<model id>`: the Garage with that vehicle being added.
            if let Some(id) = shot_screen.as_deref().and_then(|s| s.strip_prefix("garage-add=")) {
                if let (Some(l), Some(m)) = (&mut app.loaded, vehicles::MODELS.iter().find(|m| m.id == id)) {
                    l.edits.added.push(crate::save::NewVehicle { model: m.hash, look: None, saved: None });
                    app.garage.extra = Some((true, 0));
                    app.garage.reveal = true;
                }
            }
            if preview_remove {
                if let Some(l) = &mut app.loaded {
                    l.edits.removed.extend(l.save.vehicle_guid(0));
                }
            }
            if preview_new {
                if let Some(l) = &mut app.loaded {
                    let lazer = vehicles::MODELS.iter().find(|m| m.id == "lazer").map_or(0, |m| m.hash);
                    l.edits.added.push(crate::save::NewVehicle { model: lazer, look: None, saved: None });
                    app.garage.extra = Some((true, 0));
                    app.garage.reveal = true;
                }
            }
        }
        app
    }

    fn open(&mut self, path: &Path, write_jsav: bool) {
        self.failed = None;
        if self.sharer.state() != crate::share::State::Sending {
            self.sharer.set(crate::share::State::Idle);
        }
        if let Some(problem) = not_a_save(path) {
            self.status = problem;
            self.status_bad = true;
            self.found = find_saves();
            return;
        }
        match load(path, write_jsav) {
            Ok((l, note, bad)) => {
                self.status = note;
                self.status_bad = bad;
                self.loaded = Some(l);
            }
            Err(e) => {
                self.status = e;
                self.status_bad = true;
            }
        }
    }

    fn home(&mut self, ui: &mut Ui, rect: Rect, t: f32) {
        let p = ui.painter().clone();
        home_art(&p, rect, t);
        let x = rect.left() + (rect.width() * 0.085).max(56.0);
        let cy = rect.top() + rect.height() * 0.66 - 162.0;
        match &self.assets.logo {
            Some(logo) => {
                let h = 30.0;
                let size = vec2(h * logo.aspect_ratio(), h);
                egui::Image::from_texture(logo).tint(white(215)).paint_at(ui, Rect::from_min_size(pos2(x, cy - 162.0 - h / 2.0), size));
                p.text(pos2(x + size.x + 14.0, cy - 162.0), Align2::LEFT_CENTER, spaced("SAVE EDITOR"), semi(12.5), PINK);
            }
            None => {
                p.text(pos2(x, cy - 162.0), Align2::LEFT_CENTER, spaced("SAVE EDITOR"), semi(12.5), PINK);
            }
        }
        p.text(pos2(x - 5.0, cy - 100.0), Align2::LEFT_CENTER, "Neon Tide", light(86.0), TEXT);
        p.text(pos2(x, cy - 24.0), Align2::LEFT_CENTER, "A general save editor for skills, stats, cash and more.", body(18.0), white(200));
        p.text(pos2(x, cy + 4.0), Align2::LEFT_CENTER, "Open your save's SARC file (such as SARC0000), or drop it here.", body(18.0), white(120));

        // Drag and drop: a file dropped on the start screen is opened like one picked in the dialog.
        let (hovering, dropped) = ui.input(|i| (!i.raw.hovered_files.is_empty(), i.raw.dropped_files.iter().find_map(|f| f.path.clone())));
        if let Some(path) = dropped {
            self.screen = Screen::Menu;
            self.open(&path, true);
        }
        if hovering {
            let frame = rect.shrink(18.0);
            p.rect_filled(frame, Rounding::same(18.0), alpha(BG0, 190));
            p.rect_stroke(frame, Rounding::same(18.0), Stroke::new(2.0_f32, PINK));
            p.text(frame.center() - vec2(0.0, 14.0), Align2::CENTER_CENTER, "Drop the save file to open it", light(34.0), TEXT);
            p.text(frame.center() + vec2(0.0, 26.0), Align2::CENTER_CENTER, "An encrypted SARC save file, for example SARC0000", body(14.0), white(150));
        }

        if button(ui, Id::new("decrypt"), Rect::from_min_size(pos2(x, cy + 48.0), vec2(196.0, 52.0)), "Open SARC file", Kind::Primary, true) {
            // Start in the NinjaSaves workspace when there is one.
            let mut dialog = rfd::FileDialog::new().set_title("Select the SARC file of your save (for example SARC0000)");
            if let Some(folder) = self.found.first().and_then(|f| f.path.parent()) {
                dialog = dialog.set_directory(folder);
            }
            if let Some(path) = dialog.pick_file() {
                self.screen = Screen::Menu;
                self.open(&path, true);
            }
        }
        // Get started: the step-by-step guide to getting your SARC file out of the PS5 and back.
        let start = Rect::from_min_size(pos2(x + 196.0 + 14.0, cy + 48.0), vec2(196.0, 52.0));
        if button(ui, Id::new("get-started"), start, "Get started      ", Kind::Secondary, true) {
            self.guide = Some(0);
        }
        let lit = ui.ctx().animate_bool(Id::new("get-started-arrow"), ui.rect_contains_pointer(start));
        arrow(&p, pos2(start.right() - 34.0 + 4.0 * lit, start.center().y), 16.0, mix(TEXT, PINK, lit), 2.0);
        let note = if self.status.is_empty() {
            ("Backups and decrypted copies are kept in a NeonTide files folder next to the program, never beside your save.".to_string(), white(100))
        } else {
            (self.status.clone(), if self.status_bad { ORANGE } else { GREEN })
        };
        let note_h = paragraph(&p, pos2(x, cy + 122.0), rect.width() * 0.40, &note.0, note.1);
        // The site, as a quiet link under the note.
        let link = p.layout_no_wrap("Instructions and FAQ on the site".to_string(), semi(13.5), PINK);
        let spot = Rect::from_min_size(pos2(x, cy + 122.0 + note_h + 14.0), link.size() + vec2(26.0, 6.0));
        let site = ui.interact(spot, Id::new("site"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(format!("Opens {SITE} in your browser."));
        let tone = if site.hovered() { ORANGE } else { PINK };
        p.galley(spot.min + vec2(0.0, 3.0), link, tone);
        arrow(&p, pos2(spot.right() - 12.0, spot.center().y), 10.0, tone, 1.6);
        if site.clicked() {
            open_site();
        }

        // Right: the most recent saves NinjaSaves has unpacked on this PC, one click to open.
        const SHOWN: usize = 4;
        let shown = self.found.len().min(SHOWN);
        let older = self.found.len() - shown;
        let width = (rect.width() * 0.34).clamp(360.0, 470.0);
        let body_h = if shown == 0 { 132.0 } else { shown as f32 * 76.0 - 10.0 + if older > 0 { 30.0 } else { 0.0 } };
        let height = 78.0 + body_h + 20.0;
        let right = rect.right() - (rect.width() * 0.06).max(44.0);
        let top = (rect.center().y - height / 2.0 + 6.0).max(rect.top() + 70.0);
        let panel = Rect::from_min_size(pos2(right - width, top), vec2(width, height));
        glow(&p, panel.center(), width * 0.75, PINK, 0.05);
        p.rect_filled(panel, Rounding::same(24.0), Color32::from_rgba_unmultiplied(17, 10, 30, 214));
        p.rect_stroke(panel, Rounding::same(24.0), Stroke::new(1.0_f32, white(40)));
        // A thin highlight along the top edge.
        p.line_segment([panel.left_top() + vec2(26.0, 0.5), panel.right_top() + vec2(-26.0, 0.5)], Stroke::new(1.0_f32, alpha(PINK, 120)));
        let (px, pw) = (panel.left() + 22.0, width - 44.0);
        p.text(pos2(px, panel.top() + 30.0), Align2::LEFT_CENTER, "Recent saves", semi(18.0), TEXT);
        p.text(pos2(px, panel.top() + 53.0), Align2::LEFT_CENTER, "Unpacked by GarlicSaves or NinjaSaves on this PC", body(12.5), white(120));
        let chip = Rect::from_min_size(pos2(panel.right() - 22.0 - 78.0, panel.top() + 18.0), vec2(78.0, 28.0));
        let again = ui.interact(chip, Id::new("rescan"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Look for SARC files again.");
        let lit = ui.ctx().animate_bool(Id::new("rescan-hover"), again.hovered());
        p.rect_filled(chip, Rounding::same(14.0), alpha(PINK, 20 + (30.0 * lit) as u8));
        p.rect_stroke(chip, Rounding::same(14.0), Stroke::new(1.0_f32, alpha(PINK, 150)));
        p.text(chip.center(), Align2::CENTER_CENTER, "Rescan", semi(12.5), mix(PINK, TEXT, lit));
        if again.clicked() {
            self.found = find_saves();
        }
        let first = panel.top() + 78.0;
        if shown == 0 {
            p.text(pos2(px, first + 8.0), Align2::LEFT_CENTER, "No SARC file found yet", semi(14.0), white(210));
            paragraph(
                &p,
                pos2(px, first + 24.0),
                pw,
                "Get your own save with GarlicSaves or NinjaSaves and open its SARC file. A save NinjaSaves unpacks to Documents\\NinjaSaves\\Workspaces shows up here. Packaged or shared files, such as a .nsav, cannot be opened.",
                white(125),
            );
        }
        let mut pick = None;
        let mut delete = None;
        for (i, f) in self.found.iter().take(SHOWN).enumerate() {
            let row = Rect::from_min_size(pos2(px, first + i as f32 * 76.0), vec2(pw, 66.0));
            let resp = ui.interact(row, Id::new(("found-save", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(f.path.display().to_string());
            let hov = ui.ctx().animate_bool(Id::new(("found-save-hover", i)), resp.hovered());
            let row = row.translate(vec2(-3.0 * hov, 0.0));
            p.rect_filled(row, Rounding::same(16.0), alpha(mix(SURFACE, SURFACE_HI, hov), 235));
            p.rect_stroke(row, Rounding::same(16.0), Stroke::new(1.0_f32, mix(white(26), PINK, hov)));
            // A coloured tile with the save's initial: pink for the newest, cooling towards purple.
            let tone = mix(PINK, PURPLE, i as f32 / 3.0);
            let tile = Rect::from_min_size(row.left_top() + vec2(11.0, 11.0), vec2(44.0, 44.0));
            p.rect_filled(tile, Rounding::same(12.0), alpha(tone, 46));
            p.rect_stroke(tile, Rounding::same(12.0), Stroke::new(1.0_f32, alpha(tone, 190)));
            let name = if f.title.is_empty() { file_name(&f.path) } else { f.title.clone() };
            let initial = name.chars().find(|c| c.is_alphanumeric()).map_or("?".to_string(), |c| c.to_uppercase().to_string());
            p.text(tile.center(), Align2::CENTER_CENTER, initial, semi(19.0), mix(tone, TEXT, 0.55));
            let tx = tile.right() + 14.0;
            let title = p.layout_no_wrap(name, semi(15.0), TEXT);
            p.with_clip_rect(row.with_max_x(row.right() - 148.0)).galley(pos2(tx, row.center().y - 19.0), title, TEXT);
            p.text(pos2(tx, row.center().y + 12.0), Align2::LEFT_CENTER, format!("{}  ·  {}", f.slot, f.game), body(12.0), white(120));
            // A bin at the right end: the first click arms it, the second moves the file to the
            // Recycle Bin. The date sits left of it.
            let right = row.right() - 54.0;
            if i == 0 {
                badge(&p, pos2(right, row.center().y - 11.0), "LATEST", PINK);
                p.text(pos2(right, row.center().y + 13.0), Align2::RIGHT_CENTER, ago(f.modified), body(12.0), white(140));
            } else {
                p.text(pos2(right, row.center().y), Align2::RIGHT_CENTER, ago(f.modified), body(12.0), white(140));
            }
            let armed = self.delete_armed.as_ref() == Some(&f.path);
            let bin_at = pos2(row.right() - 28.0, row.center().y);
            let bin = ui.interact(Rect::from_center_size(bin_at, vec2(36.0, 36.0)), Id::new(("found-save-delete", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let bin_hov = bin.hovered();
            let bin = bin.on_hover_text(if armed {
                "Click again to move this save file to the Recycle Bin."
            } else {
                "Delete this save: moves the file to the Recycle Bin, where it can be restored."
            });
            if armed || bin_hov || hov > 0.0 {
                let tone = if armed {
                    Color32::from_rgb(255, 110, 110)
                } else if bin_hov {
                    TEXT
                } else {
                    white(130)
                };
                if armed || bin_hov {
                    p.circle_filled(bin_at, 16.0, if armed { Color32::from_rgba_unmultiplied(255, 110, 110, 40) } else { white(18) });
                }
                bin_glyph(&p, bin_at, tone);
            }
            if bin.clicked() {
                if armed {
                    delete = Some(f.path.clone());
                } else {
                    self.delete_armed = Some(f.path.clone());
                }
            } else if resp.clicked() {
                self.delete_armed = None;
                pick = Some(f.path.clone());
            }
        }
        if older > 0 {
            let text = format!("{older} older save{} in the workspace: use Open SARC file.", if older == 1 { "" } else { "s" });
            p.text(pos2(px, first + shown as f32 * 76.0 + 6.0), Align2::LEFT_CENTER, text, body(12.0), white(105));
        }
        if let Some(path) = pick {
            self.screen = Screen::Menu;
            self.open(&path, true);
        }
        if let Some(path) = delete {
            self.delete_armed = None;
            match recycle(&path) {
                Ok(()) => {
                    self.status = format!("{} was moved to the Recycle Bin. Restore it from there if you need it again.", path.display());
                    self.status_bad = false;
                }
                Err(e) => {
                    self.status = e;
                    self.status_bad = true;
                }
            }
            self.found = find_saves();
        }
        let foot = p.layout_no_wrap(
            "Unofficial, fan-made tool. Always keep a backup of your save files.  ·  Vehicle pictures: see the credits file  ·  ".to_string(),
            body(12.0),
            white(80),
        );
        let foot_y = rect.bottom() - 28.0;
        let foot_w = foot.size().x;
        p.galley(pos2(x, foot_y - foot.size().y / 2.0), foot, white(80));
        // © and the source code on GitHub, as a link.
        let credit = p.layout_no_wrap("© 2026 ValorousDuty · Neon Tide on GitHub".to_string(), semi(12.0), PINK);
        let spot = Rect::from_min_size(pos2(x + foot_w, foot_y - credit.size().y / 2.0 - 2.0), credit.size() + vec2(0.0, 4.0));
        let gh = ui
            .interact(spot, Id::new("github"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(format!("Free and open source (GPL-3.0). Opens {GITHUB} in your browser."));
        let tone = if gh.hovered() { ORANGE } else { PINK };
        p.galley(spot.min + vec2(0.0, 2.0), credit, tone);
        if gh.clicked() {
            open_github();
        }
        // Top right, beside the window buttons: the version, and a round "i" that opens the About
        // panel. The update check is in there; nothing connects until it is asked for.
        let state = self.updater.state();
        let (note, tone) = match &state {
            update::State::Available(r) => (format!("Version {} is available", r.version), PINK),
            update::State::Downloading(_) => ("Downloading the update".to_string(), PINK),
            update::State::Installed(_) => ("Restart to finish updating".to_string(), GREEN),
            _ => (format!("Version {}", update::VERSION), white(120)),
        };
        let c = pos2(rect.right() - WINDOW_BUTTONS - 24.0, rect.top() + 17.0);
        let text = p.layout_no_wrap(note, body(12.5), Color32::PLACEHOLDER);
        let spot = Rect::from_min_max(pos2(c.x - 20.0 - text.size().x - 8.0, c.y - 14.0), pos2(c.x + 14.0, c.y + 14.0));
        let info = ui.interact(spot, Id::new("about"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text("About Neon Tide, and checking for updates.");
        let lit = ui.ctx().animate_bool(Id::new("about-hover"), info.hovered());
        let ink = mix(tone, TEXT, lit);
        p.rect_filled(spot, Rounding::same(14.0), white((16.0 * lit) as u8));
        p.galley(pos2(spot.left() + 8.0, c.y - text.size().y / 2.0), text, ink);
        p.circle_stroke(c, 9.0, Stroke::new(1.3_f32, ink));
        p.circle_filled(c - vec2(0.0, 4.2), 1.25, ink);
        p.line_segment([c - vec2(0.0, 1.2), c + vec2(0.0, 4.8)], Stroke::new(1.7_f32, ink));
        if info.clicked() {
            self.about = true;
        }

        if self.guide.is_some() {
            self.show_guide(ui.ctx());
        }
        if self.about {
            self.show_about(ui.ctx(), &state);
        }
    }

    /// The About panel: the version that is running, and the update check. Checking asks the
    /// site for its latest version; updating downloads that release and puts it in this
    /// program's place. Both happen only when their button is pressed.
    fn show_about(&mut self, ctx: &egui::Context, state: &update::State) {
        use update::State;
        let screen = ctx.screen_rect();
        let panel = Rect::from_center_size(screen.center(), vec2(580.0, 384.0));
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let (mut check, mut install, mut restart) = (false, None, false);
        egui::Area::new(Id::new("about-area")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            let back = ui.interact(screen, Id::new("about-back"), Sense::click());
            ui.painter().rect_filled(screen, Rounding::ZERO, Color32::from_black_alpha(205));
            let p = ui.painter().clone();
            p.rect_filled(panel, Rounding::same(22.0), SURFACE);
            p.rect_stroke(panel, Rounding::same(22.0), Stroke::new(1.0_f32, white(28)));
            p.line_segment([panel.left_top() + vec2(26.0, 0.5), panel.right_top() + vec2(-26.0, 0.5)], Stroke::new(1.0_f32, alpha(PINK, 120)));
            let inside = ui.interact(panel, Id::new("about-inside"), Sense::click());
            close |= back.clicked() && !inside.hovered();

            let pad = 32.0;
            let (x, w) = (panel.left() + pad, panel.width() - pad * 2.0);
            p.text(pos2(x, panel.top() + pad + 6.0), Align2::LEFT_CENTER, spaced("ABOUT"), semi(11.5), PINK);
            p.text(pos2(x - 3.0, panel.top() + pad + 48.0), Align2::LEFT_CENTER, "Neon Tide", light(40.0), TEXT);
            p.text(pos2(x, panel.top() + pad + 86.0), Align2::LEFT_CENTER, format!("Version {}  ·  Free and open source", update::VERSION), body(14.0), white(150));
            p.line_segment([pos2(x, panel.top() + pad + 110.0), pos2(x + w, panel.top() + pad + 110.0)], Stroke::new(1.0_f32, white(16)));

            let quiet = format!("Neon Tide never connects on its own. Checking asks the project's releases on {} for the latest version number. Nothing about you or your saves is sent.", update::HOST);
            let (headline, tone, detail) = match state {
                State::Idle => ("Updates".to_string(), TEXT, quiet),
                State::Checking => ("Checking for updates…".to_string(), TEXT, quiet),
                State::Current => ("You have the latest version.".to_string(), GREEN, quiet),
                State::Available(r) => (
                    format!("Version {} is available.", r.version),
                    PINK,
                    "Update downloads it from GitHub, checks it against the published SHA-256 and puts it in this program's place. Your saves and the NeonTide files folder are not touched.".to_string(),
                ),
                State::Downloading(r) => {
                    let (done, total) = self.updater.progress();
                    let mb = |b: u64| b as f32 / 1_048_576.0;
                    let amount = if total > 0 { format!("{:.1} of {:.1} MB", mb(done), mb(total)) } else { format!("{:.1} MB", mb(done)) };
                    (format!("Downloading version {}…", r.version), TEXT, amount)
                }
                State::Installed(r) => (
                    format!("Version {} is installed.", r.version),
                    GREEN,
                    "Restart Neon Tide to use it. The version that is running now stays beside it as an .old.exe file until then.".to_string(),
                ),
                State::Failed(e) => ("The update did not work.".to_string(), ORANGE, e.clone()),
            };
            let y = panel.top() + pad + 140.0;
            p.text(pos2(x, y), Align2::LEFT_CENTER, headline, semi(17.0), tone);
            let h = paragraph(&p, pos2(x, y + 18.0), w, &detail, white(165));
            if matches!(state, State::Downloading(_)) {
                let (done, total) = self.updater.progress();
                let part = if total > 0 { (done as f32 / total as f32).clamp(0.0, 1.0) } else { 0.0 };
                let track = Rect::from_min_size(pos2(x, y + 18.0 + h + 16.0), vec2(w, 6.0));
                p.rect_filled(track, Rounding::same(3.0), white(22));
                p.rect_filled(track.with_max_x(track.left() + w * part), Rounding::same(3.0), PINK);
            }

            let row = panel.bottom() - pad - 48.0;
            let main = Rect::from_min_size(pos2(x, row), vec2(232.0, 48.0));
            match state {
                State::Idle => check = button(ui, Id::new("about-check"), main, "Check for updates", Kind::Primary, true),
                State::Current => check = button(ui, Id::new("about-check"), main, "Check again", Kind::Secondary, true),
                State::Failed(_) => check = button(ui, Id::new("about-check"), main, "Try again", Kind::Primary, true),
                State::Checking => {
                    button(ui, Id::new("about-wait"), main, "Checking…", Kind::Primary, false);
                }
                State::Downloading(_) => {
                    button(ui, Id::new("about-wait"), main, "Downloading…", Kind::Primary, false);
                }
                State::Available(r) => {
                    if button(ui, Id::new("about-install"), main, &format!("Update to {}", r.version), Kind::Primary, true) {
                        install = Some(r.clone());
                    }
                }
                State::Installed(_) => restart = button(ui, Id::new("about-restart"), main, "Restart now", Kind::Primary, true),
            }
            if button(ui, Id::new("about-close"), Rect::from_min_size(pos2(panel.right() - pad - 110.0, row), vec2(110.0, 48.0)), "Close", Kind::Secondary, true) {
                close = true;
            }
        });
        if check {
            self.updater.check();
        }
        if let Some(release) = install {
            self.updater.install(release);
        }
        if restart && update::restart() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if close {
            self.about = false;
        }
    }

    /// The Get started guide: one step at a time over the start screen, each with a screenshot.
    fn show_guide(&mut self, ctx: &egui::Context) {
        let Some(step) = self.guide else { return };
        let step = step.min(GUIDE.len() - 1);
        let (title, text) = GUIDE[step];
        let screen = ctx.screen_rect();
        let panel = Rect::from_center_size(screen.center(), vec2((screen.width() - 90.0).min(1240.0), (screen.height() - 90.0).min(760.0)));
        // The illustrations move, so keep drawing while the guide is open.
        ctx.request_repaint();
        let time = ctx.input(|i| i.time) as f32;
        let (mut go, mut close) = (None, false);
        ctx.input(|i| {
            close |= i.key_pressed(egui::Key::Escape);
            if i.key_pressed(egui::Key::ArrowRight) && step + 1 < GUIDE.len() {
                go = Some(step + 1);
            }
            if i.key_pressed(egui::Key::ArrowLeft) && step > 0 {
                go = Some(step - 1);
            }
        });
        egui::Area::new(Id::new("guide")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            let back = ui.interact(screen, Id::new("guide-back"), Sense::click());
            ui.painter().rect_filled(screen, Rounding::ZERO, Color32::from_black_alpha(205));
            let p = ui.painter().clone();
            p.rect_filled(panel, Rounding::same(22.0), SURFACE);
            p.rect_stroke(panel, Rounding::same(22.0), Stroke::new(1.0_f32, white(28)));
            p.line_segment([panel.left_top() + vec2(26.0, 0.5), panel.right_top() + vec2(-26.0, 0.5)], Stroke::new(1.0_f32, alpha(PINK, 120)));
            let inside = ui.interact(panel, Id::new("guide-panel"), Sense::click());
            close |= back.clicked() && !inside.hovered();

            let pad = 26.0;
            let side = (panel.width() * 0.34).clamp(300.0, 400.0);
            let shot = Rect::from_min_max(panel.min + vec2(pad, pad), pos2(panel.right() - side - pad, panel.bottom() - pad));
            let (x, w) = (shot.right() + pad, side - pad);

            // Left: an animated drawing of the step.
            p.rect_filled(shot, Rounding::same(14.0), Color32::from_rgb(12, 9, 20));
            guide_scene(&p.with_clip_rect(shot), shot.shrink(18.0), step, time, self.assets.console.as_ref());
            // Right: where you are, the step, and the way on.
            let label = if step == 0 { "BEFORE YOU START".to_string() } else { format!("STEP {step} OF {}", GUIDE.len() - 1) };
            p.text(pos2(x, panel.top() + pad + 10.0), Align2::LEFT_CENTER, spaced(&label), semi(11.5), PINK);
            if button(ui, Id::new("guide-close"), Rect::from_min_size(pos2(panel.right() - pad - 76.0, panel.top() + pad - 6.0), vec2(76.0, 32.0)), "Close", Kind::Secondary, true)
            {
                close = true;
            }
            let heading = p.layout(title.to_string(), light(27.0), TEXT, w);
            let mut y = panel.top() + pad + 40.0;
            let hh = heading.size().y;
            p.galley(pos2(x, y), heading, TEXT);
            y += hh + 14.0;
            for part in text.split("\n\n") {
                let galley = p.layout(part.to_string(), body(14.5), white(200), w);
                let h = galley.size().y;
                p.galley(pos2(x, y), galley, white(200));
                y += h + 12.0;
            }

            // Dots: one per step, click to jump.
            let dots_y = panel.bottom() - pad - 74.0;
            for n in 0..GUIDE.len() {
                let c = pos2(x + 7.0 + n as f32 * 20.0, dots_y);
                let hit = ui.interact(Rect::from_center_size(c, vec2(18.0, 18.0)), Id::new(("guide-dot", n)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                p.circle_filled(
                    c,
                    if n == step { 5.5 } else { 4.0 },
                    if n == step {
                        PINK
                    } else if n < step {
                        alpha(PINK, 120)
                    } else {
                        white(60)
                    },
                );
                if hit.clicked() {
                    go = Some(n);
                }
            }
            let row = panel.bottom() - pad - 50.0;
            let last = step + 1 == GUIDE.len();
            if step > 0 && button(ui, Id::new("guide-prev"), Rect::from_min_size(pos2(x, row), vec2(96.0, 50.0)), "Back", Kind::Secondary, true) {
                go = Some(step - 1);
            }
            let next = Rect::from_min_max(pos2(x + if step > 0 { 108.0 } else { 0.0 }, row), pos2(panel.right() - pad, row + 50.0));
            if button(ui, Id::new("guide-next"), next, if last { "Done" } else { "Next      " }, Kind::Primary, true) {
                if last {
                    close = true;
                } else {
                    go = Some(step + 1);
                }
            }
            if !last {
                let lit = ui.ctx().animate_bool(Id::new("guide-next-arrow"), ui.rect_contains_pointer(next));
                arrow(&p, pos2(next.center().x + 40.0 + 4.0 * lit, next.center().y), 16.0, INK, 2.2);
            }
        });
        if let Some(n) = go {
            self.guide = Some(n);
        }
        if close {
            self.guide = None;
            // The save may have been unpacked while the guide was open.
            self.found = find_saves();
        }
    }

    fn workspace(&mut self, ui: &mut Ui, rect: Rect, mut l: Loaded) -> Option<Loaded> {
        let p = ui.painter().clone();
        vgrad(&p, rect, &[(0.0, BG1), (1.0, BG0)]);
        glow(&p, rect.right_top() + vec2(-60.0, -120.0), 760.0, PINK, 0.20);
        glow(&p, rect.left_bottom() + vec2(-40.0, 160.0), 620.0, PURPLE, 0.12);
        let stored = l.save.stored().clone();
        let dirty = l.edits != stored;

        // top bar
        let bar_y = rect.top() + TOP_BAR / 2.0;
        let label = match self.screen {
            Screen::Menu if dirty => "Discard and close",
            Screen::Menu => "Close save",
            _ => "Back",
        };
        // One control: the arrow lines up with the page content below it, the label follows it, and
        // the hover highlight covers both.
        let text = p.layout_no_wrap(label.to_owned(), semi(13.5), TEXT);
        let left = rect.left() + PAD;
        let back = Rect::from_min_max(pos2(left - 12.0, bar_y - 18.0), pos2(left + 22.0 + text.size().x + 14.0, bar_y + 18.0));
        let resp = ui.interact(back, Id::new("back"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let hov = ui.ctx().animate_bool(Id::new("back").with("hover"), resp.hovered());
        let tone = mix(white(170), TEXT, hov);
        p.rect_filled(back, Rounding::same(11.0), white((18.0 * hov) as u8));
        chevron(&p, pos2(left + 5.0, bar_y), 5.0, false, tone);
        p.galley(pos2(left + 22.0, bar_y - text.size().y / 2.0), text, tone);
        if resp.clicked() {
            if self.screen == Screen::Menu {
                self.status.clear();
                self.status_bad = false;
                self.failed = None;
                return None;
            }
            self.screen = Screen::Menu;
        }
        let crumb = match self.screen {
            Screen::Menu => String::new(),
            Screen::Character(c) => format!("  /  {}", CHARACTERS[c]),
            Screen::Bank => "  /  Buckme".to_string(),
            Screen::Garage => "  /  Garage".to_string(),
            Screen::Armory => "  /  Armory".to_string(),
            Screen::Wardrobe => "  /  Wardrobe".to_string(),
        };
        let title = if l.title.is_empty() { "Save".to_string() } else { l.title.clone() };
        // The save's title, with its slot name underneath.
        let lift = if l.slot.is_empty() { 0.0 } else { 9.0 };
        p.text(pos2(rect.center().x, bar_y - lift), Align2::CENTER_CENTER, format!("{title}{crumb}"), semi(15.0), TEXT);
        if !l.slot.is_empty() {
            p.text(pos2(rect.center().x, bar_y + 12.0), Align2::CENTER_CENTER, &l.slot, body(12.0), white(120));
        }
        p.line_segment([pos2(rect.left(), rect.top() + TOP_BAR), pos2(rect.right(), rect.top() + TOP_BAR)], Stroke::new(1.0_f32, white(14)));

        let area = Rect::from_min_max(pos2(rect.left() + PAD, rect.top() + TOP_BAR + 30.0), pos2(rect.right() - PAD, rect.bottom() - BOTTOM_BAR - 24.0));
        match self.screen {
            Screen::Menu => self.menu(ui, area, &mut l, &stored),
            Screen::Character(c) => character(ui, area, &mut l, &stored, c, self.assets.avatar[c].as_ref()),
            Screen::Bank => bank(ui, area, &mut l, &stored),
            Screen::Garage => garage(ui, area, &mut l, &stored, &mut self.garage),
            Screen::Armory => armory(ui, area, &mut l, &stored, &mut self.armory),
            Screen::Wardrobe => wardrobe_ui::wardrobe(ui, area, &mut l, &stored, &mut self.wardrobe),
        }

        // bottom bar
        let top = rect.bottom() - BOTTOM_BAR;
        p.rect_filled(Rect::from_min_max(pos2(rect.left(), top), rect.max), Rounding::ZERO, alpha(BG0, 200));
        p.line_segment([pos2(rect.left(), top), pos2(rect.right(), top)], Stroke::new(1.0_f32, white(14)));
        let cy = top + BOTTOM_BAR / 2.0;
        // Share sits right of the save button, as a round icon.
        let share_at = pos2(rect.right() - PAD - 23.0, cy);
        let save_rect = Rect::from_min_size(pos2(share_at.x - 23.0 - 12.0 - 190.0, cy - 23.0), vec2(190.0, 46.0));
        let discard = Rect::from_min_size(pos2(save_rect.left() - 166.0, cy - 23.0), vec2(154.0, 46.0));
        let changes = change_count(&l.edits, &stored);
        if button(ui, Id::new("discard"), discard, "Discard changes", Kind::Secondary, changes > 0) {
            l.edits = stored.clone();
        }
        let save_label = if l.unlocked { "Save for GarlicSaves" } else { "Encrypt and save" };
        if button(ui, Id::new("save"), save_rect, save_label, Kind::Primary, true) {
            match export(&mut l) {
                Ok(Some(msg)) => {
                    self.status = msg;
                    self.status_bad = false;
                    self.failed = None;
                }
                Ok(None) => self.failed = None,
                // Nothing was written, and the changes are still pending: the reason has to be
                // shown in the place of the "unsaved changes" line, or the button seems dead.
                Err(e) => self.failed = Some((e, l.edits.clone())),
            }
        }
        self.share_icon(ui, &p, share_at, top, &l);
        if self.failed.as_ref().is_some_and(|f| f.1 != l.edits) {
            self.failed = None;
        }
        // A strength level set by an older version of this tool can have left the muscle amount behind.
        let fixes =
            (0..2).filter(|&c| l.edits.levels[c][0] == stored.levels[c][0]).filter(|&c| l.save.muscle(c, stored.levels[c][0]).is_some_and(|(have, want)| have != want)).count();
        let (msg, col) = if let Some((why, _)) = &self.failed {
            (format!("Not saved. {why}"), ORANGE)
        } else if changes > 0 {
            (format!("{changes} unsaved change{}", if changes == 1 { "" } else { "s" }), ORANGE)
        } else if l.edits.restack {
            ("The checking balance sits in one overfull entry, which the game trims. Saving will spread it over stacks.".to_string(), ORANGE)
        } else if fixes > 0 {
            ("The muscle value is out of sync with the Strength level. Saving will correct it.".to_string(), ORANGE)
        } else if self.status.is_empty() {
            ("No unsaved changes.".to_string(), white(120))
        } else {
            (self.status.clone(), if self.status_bad { ORANGE } else { GREEN })
        };
        let width = discard.left() - 24.0 - (rect.left() + PAD);
        let galley = p.layout(msg, body(13.5), col, width);
        p.galley(pos2(rect.left() + PAD, cy - galley.size().y / 2.0), galley, col);
        Some(l)
    }

    /// Share: send the open save, as the game wrote it, to the community file on the project's
    /// site. A round icon right of the save button; it asks first, in a small card above it, and
    /// nothing connects until the user confirms. The answer shows in the status line.
    fn share_icon(&mut self, ui: &mut Ui, p: &Painter, c: Pos2, bar_top: f32, l: &Loaded) {
        use crate::share::State;
        let state = self.sharer.state();
        let refusal = crate::share::refusal(&l.raw, data_folder());
        let hint = match (&state, refusal) {
            (State::Sending, _) => "Sending this save's game data…",
            (_, Some(why)) => why,
            _ => "Share game data: adds this save's vehicle builds, weapon kits and item names to the community file. Nothing about you.",
        };
        let can = refusal.is_none() && !matches!(state, State::Sending | State::Confirm);
        if icon_button(ui, Id::new("share"), c, hint, can, matches!(state, State::Confirm | State::Sending), share_glyph) {
            self.sharer.set(State::Confirm);
        }
        match state {
            State::Confirm => {
                let card_rect = Rect::from_min_max(pos2(c.x + 23.0 - 420.0, bar_top - 136.0), pos2(c.x + 23.0, bar_top - 12.0));
                card(p, card_rect);
                let x = card_rect.left() + 18.0;
                p.text(pos2(x, card_rect.top() + 24.0), Align2::LEFT_CENTER, "Share this save's game data?", semi(15.0), TEXT);
                paragraph(
                    p,
                    pos2(x, card_rect.top() + 40.0),
                    card_rect.width() - 36.0,
                    &format!("Sends the save file to {} over HTTPS. The site checks it is the game's own, keeps only game data, and not the file.", crate::share::HOST),
                    white(140),
                );
                let row = card_rect.bottom() - 18.0 - 34.0;
                if button(ui, Id::new("share-send"), Rect::from_min_size(pos2(card_rect.right() - 18.0 - 96.0, row), vec2(96.0, 34.0)), "Send", Kind::Primary, true) {
                    self.sharer.start(l.raw.clone());
                }
                if button(
                    ui,
                    Id::new("share-cancel"),
                    Rect::from_min_size(pos2(card_rect.right() - 18.0 - 96.0 - 10.0 - 96.0, row), vec2(96.0, 34.0)),
                    "Cancel",
                    Kind::Secondary,
                    true,
                ) {
                    self.sharer.set(State::Idle);
                }
            }
            State::Sending => ui.ctx().request_repaint_after(std::time::Duration::from_millis(200)),
            State::Done(m) => {
                self.status = m;
                self.status_bad = false;
                self.sharer.set(State::Idle);
            }
            State::Failed(e) => {
                self.status = format!("Not shared. {e}");
                self.status_bad = true;
                self.sharer.set(State::Idle);
            }
            State::Idle => {}
        }
    }

    fn menu(&mut self, ui: &mut Ui, area: Rect, l: &mut Loaded, stored: &Edits) {
        let p = ui.painter().clone();
        p.text(area.left_top(), Align2::LEFT_TOP, "Select what to edit", light(38.0), TEXT);
        let folder = l.path.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
        // Short enough to end before the leftmost round button at the smallest window size.
        let folder: String = if folder.chars().count() > 46 {
            let tail: String = folder.chars().rev().take(43).collect::<Vec<_>>().into_iter().rev().collect();
            format!("...{tail}")
        } else {
            folder
        };
        p.text(area.left_top() + vec2(2.0, 58.0), Align2::LEFT_TOP, folder, body(13.5), white(120));

        // Lean and balanced: zero the calorie balance and body fat of both characters.
        let needed = l.save.body_off_balance();
        let on = l.edits.lean;
        let balance = |c: usize| match l.save.calories(c) {
            Some(_) if on => format!("{} 0", CHARACTERS[c]),
            Some(v) => format!("{} {}{}", CHARACTERS[c], if v > 0.0 { "+" } else { "" }, (v * 10.0).round() / 10.0),
            None => format!("{} unknown", CHARACTERS[c]),
        };
        let hint = if on || needed {
            format!("Reset physique to lean and balanced. Calorie balance: {}, {}", balance(0), balance(1))
        } else {
            "Both characters are already lean and balanced.".to_string()
        };
        let cy = area.top() + 29.0;
        if round_toggle(ui, Id::new("lean"), pos2(area.right() - 441.0, cy), "Fitness", &hint, on, on || needed, fit_icon) {
            l.edits.lean = !on;
        }

        // Armory: the weapons of both characters and their ammunition.
        let count: usize = (0..2).map(|c| l.save.weapons(c).len()).sum();
        let hint =
            if count == 0 { "No weapons could be read from this save.".to_string() } else { format!("View the {count} weapons of Lucia and Jason and set their ammunition.") };
        let edited = l.edits.ammo != stored.ammo || !l.edits.given.is_empty() || l.edits.meds || !l.edits.finishes.is_empty();
        // The two screens sit apart from the switches, behind a thin divider.
        ui.painter().line_segment([pos2(area.right() - 237.0, cy - 22.0), pos2(area.right() - 237.0, cy + 34.0)], Stroke::new(1.0_f32, white(26)));
        if round_toggle(ui, Id::new("armory"), pos2(area.right() - 107.0, cy), "Armory", &hint, edited, count > 0, gun_icon) {
            self.screen = Screen::Armory;
        }
        // Wardrobe: each character's clothes and outfits.
        let clothes: usize = (0..2).map(|c| l.save.clothes(c).map_or(0, <[_]>::len)).sum();
        let hint = if clothes == 0 {
            "The wardrobe could not be read from this save.".to_string()
        } else {
            "Add clothes, change outfits and choose what Lucia and Jason wear.".to_string()
        };
        let edited = !l.edits.new_garments.is_empty() || !l.edits.outfit_kits.is_empty() || l.edits.outfit != stored.outfit;
        if round_toggle(ui, Id::new("wardrobe"), pos2(area.right() - 29.0, cy), "Wardrobe", &hint, edited, clothes > 0, wardrobe_ui::hanger_icon) {
            self.screen = Screen::Wardrobe;
        }
        // Criminal profile: set both characters to Professional (level 0).
        let on = l.edits.professional;
        let levels = [l.save.profile(0), l.save.profile(1)];
        let needed = levels.iter().flatten().any(|p| p.0 != 0);
        let hint = if levels.iter().all(Option::is_none) {
            "No criminal profile was found in this save.".to_string()
        } else if !needed {
            "Criminal profile: both characters are already Professional.".to_string()
        } else {
            let part = |c: usize| match levels[c] {
                Some((0, _)) => format!("{} Professional", CHARACTERS[c]),
                Some((n, _)) if on => format!("{} level {} will be set to Professional", CHARACTERS[c], n + 1),
                Some((n, _)) => format!("{} level {} of 5", CHARACTERS[c], n + 1),
                None => format!("{} unknown", CHARACTERS[c]),
            };
            format!("Criminal profile: {}, {}", part(0), part(1))
        };
        // The game's own emoji for the Professional profile, or a drawn one when the picture is missing.
        let face = self.assets.temperament.clone();
        let centre = pos2(area.right() - 361.0, cy);
        if round_toggle(ui, Id::new("profile"), centre, "Professional", &hint, on, on || needed, if face.is_some() { no_icon } else { profile_icon }) {
            l.edits.professional = !on;
        }
        if let Some(face) = &face {
            let tint = if on || needed { Color32::WHITE } else { Color32::from_white_alpha(130) };
            egui::Image::from_texture(face).tint(tint).paint_at(ui, Rect::from_center_size(centre, vec2(30.0, 30.0)));
        }

        // Map: clear the fog of war from the map cells this tool knows. Nothing else changes.
        let on = l.edits.reveal_map;
        let (hint, enabled) = match l.save.map() {
            None => ("The map data in this save is not laid out as expected, so it is left alone.".to_string(), false),
            Some(m) if m.addable == 0 => (
                format!(
                    "Map: {} of {} cells are uncovered, and no other known cell is left to reveal.",
                    m.cells,
                    crate::fog::MAP_CELLS
                ),
                false,
            ),
            Some(m) => (
                format!(
                    "Reveal map: uncovers {} more cells, {} of {} after saving. Only the fog of war changes: no collectibles, visits, stats or progress. The rest stays covered, so the map is never completed and the exploration trophy is not earned by this.",
                    m.addable,
                    m.cells + m.addable,
                    crate::fog::MAP_CELLS
                ),
                true,
            ),
        };
        if round_toggle(ui, Id::new("map"), pos2(area.right() - 283.0, cy), "Map", &hint, on, on || enabled, map_icon) {
            l.edits.reveal_map = !on;
        }

        // Stats: one switch for the stat bars, the special ability meter, health and armour, and
        // the skill values behind them.
        let on = l.edits.max_stats && l.edits.skills;
        let needed = l.save.stats_below_max() || l.save.skills_below_max();
        let skills = |c: usize| match l.save.skills(c) {
            Some(_) if on => format!("{} all {SKILL_FULL}", CHARACTERS[c]),
            Some(s) => format!("{} {}", CHARACTERS[c], s.map(|v| v.to_string()).join(" / ")),
            None => format!("{} not available", CHARACTERS[c]),
        };
        let bars = |c: usize| match l.save.stat_bars(c) {
            Some(s) if on => format!("{} {}, special {}", CHARACTERS[c], s.core_max.map(|v| v.to_string()).join(" / "), 100),
            Some(s) => format!("{} {}, special {}", CHARACTERS[c], s.core.map(|v| v.to_string()).join(" / "), s.special),
            None => format!("{} not available", CHARACTERS[c]),
        };
        let health = match l.save.health() {
            Some((_, full)) if on => format!(" Health {full}."),
            Some((now, full)) => format!(" Health {now} of {full}."),
            None => String::new(),
        };
        // A worn vest is topped up with the rest; a character without one is not mentioned.
        let vests: Vec<String> =
            (0..2).filter_map(|c| l.save.armour(c).filter(|a| a.1 > 0.0).map(|a| format!("{} {} of {}", CHARACTERS[c], if on { a.1 } else { a.0 }, a.1))).collect();
        let health = if vests.is_empty() { health } else { format!("{health} Armour: {}.", vests.join(", ")) };
        let hint = if l.save.stat_bars(0).is_none() && l.save.stat_bars(1).is_none() && l.save.health().is_none() && l.save.skills(0).is_none() && l.save.skills(1).is_none() {
            "The stats in this save are not laid out as expected, so they are left alone.".to_string()
        } else if !on && !needed {
            format!("Stats and skills are already full. {}; {}.{health}", bars(0), bars(1))
        } else {
            format!(
                "Max stats: fills the four core stat bars, the special ability meter and health, tops up a worn armour vest, and raises the seven skill values to {SKILL_FULL}. {}: bars {}; {}.{health} Skills {}; {}. Values are only raised. Skill values above 60 are experimental: the game itself stops there. The skill levels are set on each character's page.",
                if on { "After saving" } else { "Now" },
                bars(0),
                bars(1),
                skills(0),
                skills(1)
            )
        };
        if round_toggle(ui, Id::new("stats"), pos2(area.right() - 519.0, cy), "Stats", &hint, on, on || needed, bars_icon) {
            l.edits.max_stats = !on;
            l.edits.skills = !on;
        }
        // Garage: opens the list of owned vehicles.
        let count = l.edits.plates.len();
        let hint = match count {
            0 => "No vehicles were found in this save.".to_string(),
            1 => "View the vehicle in this save and change its model.".to_string(),
            n => format!("View the {n} vehicles in this save and change their models."),
        };
        let edited = plate_changes(&l.edits, stored) > 0 || !l.edits.added.is_empty() || !l.edits.removed.is_empty();
        if round_toggle(ui, Id::new("garage"), pos2(area.right() - 185.0, cy), "Garage", &hint, edited, count > 0, car_icon) {
            self.screen = Screen::Garage;
        }

        let gap = 22.0;
        let top = area.top() + 112.0;
        let has_link = l.save.relationship_score().is_some();
        let h = (area.bottom() - top - if has_link { 108.0 } else { 0.0 }).min(if has_link { 326.0 } else { 372.0 });
        let w = (area.width() - 2.0 * gap) / 3.0;

        // Relationship: a line linking the two character cards, with one stop per level.
        if has_link {
            let (x1, x2) = (area.left() + w / 2.0, area.left() + w + gap + w / 2.0);
            let (y_top, y0) = (top + h, top + h + 40.0);
            let level = l.edits.relationship.min(3);
            let node_x = |k: usize| x1 + (x2 - x1) * (k as f32 + 1.0) / 5.0;
            let tint = |x: f32| mix(PINK, CYAN, (x - x1) / (x2 - x1));
            let dim = Stroke::new(2.0_f32, white(30));
            p.line_segment([pos2(x1, y_top + 2.0), pos2(x1, y0)], dim);
            p.line_segment([pos2(x1, y0), pos2(x2, y0)], dim);
            p.line_segment([pos2(x2, y0), pos2(x2, y_top + 2.0)], dim);
            // lit part: from Lucia's card to the current stop, all the way round at the top level
            let lit_end = if level == 3 { x2 } else { node_x(level as usize) };
            p.line_segment([pos2(x1, y_top + 2.0), pos2(x1, y0)], Stroke::new(2.5_f32, PINK));
            let steps = 40;
            for s in 0..steps {
                let (a, b) = (x1 + (lit_end - x1) * s as f32 / steps as f32, x1 + (lit_end - x1) * (s + 1) as f32 / steps as f32);
                p.line_segment([pos2(a, y0), pos2(b, y0)], Stroke::new(2.5_f32, tint((a + b) / 2.0)));
            }
            if level == 3 {
                p.line_segment([pos2(x2, y0), pos2(x2, y_top + 2.0)], Stroke::new(2.5_f32, CYAN));
            }
            for k in 0..4usize {
                let c = pos2(node_x(k), y0);
                let id = Id::new(("relationship", k));
                let hit = Rect::from_center_size(c, vec2(44.0, 44.0));
                let resp = ui.interact(hit, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                let hov = ui.ctx().animate_bool(id.with("hover"), resp.hovered());
                let lit = k as u8 <= level;
                let r = 15.0 + 2.0 * hov;
                if lit {
                    p.circle_filled(c, r + 5.0, alpha(tint(c.x), 40));
                    p.circle_filled(c, r, tint(c.x));
                } else {
                    p.circle_filled(c, r, SURFACE);
                    p.circle_stroke(c, r, Stroke::new(1.5_f32, mix(white(46), tint(c.x), hov)));
                }
                p.text(c, Align2::CENTER_CENTER, (k + 1).to_string(), semi(14.0), if lit { INK } else { white(170) });
                if resp.clicked() {
                    l.edits.relationship = k as u8;
                }
            }
            let name = RELATIONSHIP[level as usize];
            let mid = pos2((x1 + x2) / 2.0, y0 + 44.0);
            let title = p.layout_no_wrap(name.to_owned(), semi(15.0), TEXT);
            let half = (title.size().x + 26.0) / 2.0;
            icon(&p, 0, pos2(mid.x - half + 8.0, mid.y), 9.0, tint(node_x(level as usize)));
            p.galley(pos2(mid.x - half + 26.0, mid.y - title.size().y / 2.0), title, TEXT);
            let detail = if level != stored.relationship {
                (format!("Relationship level {} of 4 (previously {})", level + 1, stored.relationship + 1), ORANGE)
            } else {
                (format!("Relationship level {} of 4", level + 1), white(120))
            };
            p.text(pos2(mid.x, mid.y + 22.0), Align2::CENTER_CENTER, detail.0, body(13.0), detail.1);
        }
        for i in 0..3 {
            let rect = Rect::from_min_size(pos2(area.left() + i as f32 * (w + gap), top), vec2(w, h));
            let id = Id::new(("tile", i));
            let resp = ui.interact(rect, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let hov = ui.ctx().animate_bool(id.with("hover"), resp.hovered());
            let rect = rect.translate(vec2(0.0, -4.0 * hov));
            let accent = if i < 2 { CHARACTER_COLOR[i] } else { ORANGE };
            p.rect_filled(rect, Rounding::same(18.0), mix(SURFACE, SURFACE_HI, hov));
            p.rect_stroke(rect, Rounding::same(18.0), Stroke::new(1.0 + 0.5 * hov, mix(white(18), accent, hov)));

            let (letter, name, role) = match i {
                0 => ("L", CHARACTERS[0], "Skills, stats and cash"),
                1 => ("J", CHARACTERS[1], "Skills, stats and cash"),
                _ => ("$", "Buckme", "Checking and savings accounts"),
            };
            let square = Rect::from_min_size(rect.left_top() + vec2(24.0, 20.0), vec2(68.0, 68.0));
            let texture = if i < 2 { self.assets.avatar[i].as_ref() } else { self.assets.bank.as_ref() };
            avatar(ui, square, texture, letter, accent);
            p.text(pos2(rect.left() + 108.0, rect.top() + 44.0), Align2::LEFT_CENTER, name, semi(24.0), TEXT);
            p.text(pos2(rect.left() + 109.0, rect.top() + 70.0), Align2::LEFT_CENTER, role, body(13.5), white(130));
            let edited = match i {
                2 => l.edits.bank != stored.bank,
                c => l.edits.levels[c] != stored.levels[c] || l.edits.cash[c] != stored.cash[c],
            };
            if edited {
                badge(&p, pos2(rect.right() - 22.0, rect.top() + 34.0), "EDITED", ORANGE);
            }
            p.line_segment([pos2(rect.left() + 26.0, rect.top() + 108.0), pos2(rect.right() - 26.0, rect.top() + 108.0)], Stroke::new(1.0_f32, white(14)));

            let mut y = rect.top() + 138.0;
            let mut row = |label: &str, value: String, dot: Option<Color32>| {
                let mut x = rect.left() + 28.0;
                if let Some(c) = dot {
                    p.circle_filled(pos2(x + 4.0, y), 4.0, c);
                    x += 18.0;
                }
                p.text(pos2(x, y), Align2::LEFT_CENTER, label, body(14.5), white(160));
                p.text(pos2(rect.right() - 28.0, y), Align2::RIGHT_CENTER, value, semi(14.5), TEXT);
                y += 36.0;
            };
            if i < 2 {
                for s in 0..3 {
                    row(STATS[s], format!("{} / {STEPS}", shown(l.edits.levels[i][s])), Some(STAT_COLOR[s]));
                }
                row("Cash", if l.save.has_wallet(i) { money(l.edits.cash[i]) } else { "Not found".into() }, Some(ORANGE));
            } else {
                for (kind, label, dot) in [(CHECKING, "Checking", ORANGE), (SAVINGS, "Savings", GREEN)] {
                    let found = !l.save.account(kind).deposits.is_empty();
                    row(label, if found { money(l.edits.bank[kind]) } else { "Not found".into() }, Some(dot));
                }
            }
            p.text(pos2(rect.left() + 28.0, rect.bottom() - 32.0), Align2::LEFT_CENTER, "Edit", semi(14.0), mix(white(150), accent, hov));
            chevron(&p, pos2(rect.right() - 32.0 + 3.0 * hov, rect.bottom() - 32.0), 5.0, true, mix(white(150), accent, hov));
            if resp.clicked() {
                self.screen = if i < 2 { Screen::Character(i) } else { Screen::Bank };
            }
        }
    }
}

fn character(ui: &mut Ui, area: Rect, l: &mut Loaded, stored: &Edits, c: usize, picture: Option<&egui::TextureHandle>) {
    let p = ui.painter().clone();
    let accent = CHARACTER_COLOR[c];
    let mut x0 = area.left();
    if picture.is_some() {
        let square = Rect::from_min_size(area.left_top() + vec2(0.0, 2.0), vec2(78.0, 78.0));
        avatar(ui, square, picture, "", accent);
        x0 += 100.0;
    }
    p.text(pos2(x0, area.top()), Align2::LEFT_TOP, CHARACTERS[c], light(38.0), TEXT);
    p.text(pos2(x0 + 2.0, area.top() + 58.0), Align2::LEFT_TOP, "Edit skill levels, stats and cash on hand.", body(13.5), white(120));

    let top = area.top() + 108.0;
    let gap = 22.0;
    let lw = (area.width() - gap) * 0.60;
    let fit = Rect::from_min_max(pos2(area.left(), top), pos2(area.left() + lw, area.bottom()));
    let cash = Rect::from_min_max(pos2(fit.right() + gap, top), area.max);

    // fitness
    card(&p, fit);
    p.text(fit.left_top() + vec2(28.0, 34.0), Align2::LEFT_CENTER, "Skills", semi(17.0), TEXT);
    let all_max = l.edits.levels[c] == [MAX_LEVEL; 3];
    if button(ui, Id::new(("maxfit", c)), Rect::from_min_size(pos2(fit.right() - 122.0, fit.top() + 17.0), vec2(100.0, 34.0)), "Max all", Kind::Secondary, !all_max) {
        l.edits.levels[c] = [MAX_LEVEL; 3];
    }
    let r = ((fit.width() - 40.0) / 6.0 - 26.0).min((fit.height() - 230.0) / 2.0).clamp(34.0, 68.0);
    let block = 2.0 * r + 130.0;
    let cy = fit.top() + 70.0 + (fit.height() - 70.0 - block).max(0.0) / 2.0 + r;
    for s in 0..3 {
        let center = pos2(fit.left() + 20.0 + (fit.width() - 40.0) * (1.0 + 2.0 * s as f32) / 6.0, cy);
        l.edits.levels[c][s] = gauge(ui, Id::new(("gauge", c, s)), center, r, s, l.edits.levels[c][s], stored.levels[c][s]);
    }
    if let Some((have, want)) = l.save.muscle(c, l.edits.levels[c][0]) {
        let (text, col) =
            if have == want { (format!("Muscle {have} of {}", crate::save::MASS_FULL), white(110)) } else { (format!("Muscle {have}, will be set to {want} on save"), ORANGE) };
        p.text(pos2(fit.left() + 28.0, fit.bottom() - 28.0), Align2::LEFT_CENTER, text, body(13.0), col);
    }
    if let Some(v) = l.save.calories(c) {
        let (text, col) = if l.edits.lean && v != 0.0 {
            ("Calorie balance will be reset to 0 on save".to_string(), GREEN)
        } else {
            (format!("Calorie balance {}{}", if v > 0.0 { "+" } else { "" }, (v * 10.0).round() / 10.0), white(110))
        };
        p.text(pos2(fit.right() - 28.0, fit.bottom() - 28.0), Align2::RIGHT_CENTER, text, body(13.0), col);
    }

    // cash
    card(&p, cash);
    p.text(cash.left_top() + vec2(28.0, 34.0), Align2::LEFT_CENTER, "Cash on hand", semi(17.0), TEXT);
    let x = cash.left() + 28.0;
    let w = cash.width() - 56.0;
    if l.save.has_wallet(c) {
        // An amount above the wallet's limit that is already in the save stays until it is changed.
        let kept = l.save.stored().cash[c];
        let v = &mut l.edits.cash[c];
        money_field(ui, Rect::from_min_size(pos2(x, cash.top() + 68.0), vec2(w, 60.0)), v, CASH_MAX);
        slider(ui, Rect::from_min_size(pos2(x, cash.top() + 144.0), vec2(w, 22.0)), v, CASH_MAX, accent);
        let bw = (w - 20.0) / 3.0;
        let by = cash.top() + 186.0;
        if button(ui, Id::new(("c1", c)), Rect::from_min_size(pos2(x, by), vec2(bw, 36.0)), "+ $1,000", Kind::Secondary, *v < CASH_MAX) {
            *v = (*v + 1_000).min(CASH_MAX);
        }
        if button(ui, Id::new(("c5", c)), Rect::from_min_size(pos2(x + bw + 10.0, by), vec2(bw, 36.0)), "+ $5,000", Kind::Secondary, *v < CASH_MAX) {
            *v = (*v + 5_000).min(CASH_MAX);
        }
        if button(ui, Id::new(("cm", c)), Rect::from_min_size(pos2(x + 2.0 * (bw + 10.0), by), vec2(bw, 36.0)), "Max", Kind::Secondary, *v < CASH_MAX) {
            *v = CASH_MAX;
        }
        if *v != kept {
            *v = (*v).clamp(0, CASH_MAX);
        }
        let mut y = cash.top() + 246.0;
        if *v != stored.cash[c] {
            p.text(pos2(x, y), Align2::LEFT_TOP, format!("Previously {}", money(stored.cash[c])), body(13.5), ORANGE);
            y += 26.0;
        }
        paragraph(&p, pos2(x, y), w, &format!("The wallet holds a maximum of {}. Larger amounts are kept in Buckme.", money(CASH_MAX)), white(120));
    } else {
        paragraph(&p, pos2(x, cash.top() + 70.0), w, "No wallet was found for this character in this save.", white(140));
    }
}

/// What the Armory screen remembers between frames.
#[derive(Default)]
struct Armory {
    character: usize,
    selected: usize,
    /// A weapon being added from the catalog is selected instead of an owned one: its place in
    /// `Edits::new_weapons`.
    adding: Option<usize>,
    /// The catalog of weapons to add is open.
    catalog: bool,
    /// The page the card under the picture shows: 0 the weapon, 1 its fitted parts or mods.
    page: usize,
    /// Weapon id -> picture from `assets/weapons/<id without weaponspec_>.(png|jpg)`, loaded on first use.
    pictures: std::collections::HashMap<&'static str, Option<WeaponPicture>>,
    /// Weapon id (without weaponspec_) -> the source `assets/weapons/_credits.txt` gives its picture, read once.
    credits: Option<std::collections::HashMap<String, String>>,
    /// The icon of each kind of ammunition, in `crate::weapons::AMMO` order, rendered once.
    icons: Option<Vec<Option<egui::TextureHandle>>>,
    /// The pill (Zombix) and syringe (Adrenaline) icons of the healing items, rendered once.
    med_icons: Option<[Option<egui::TextureHandle>; 2]>,
    /// The icon of the fill-ammunition button, rendered once.
    fill_icon: Option<Option<egui::TextureHandle>>,
}

/// An icon of `assets/icons` rendered white at 96 pixels, so it can be tinted.
fn svg_icon(ctx: &egui::Context, stem: &str) -> Option<egui::TextureHandle> {
    let (data, _) = find_asset(&format!("icons/{stem}"), &["svg"])?;
    let tree = resvg::usvg::Tree::from_data(&data, &resvg::usvg::Options::default()).ok()?;
    let px = 96u32;
    let scale = px as f32 / tree.size().width().max(tree.size().height());
    let mut pixmap = resvg::tiny_skia::Pixmap::new(px, px)?;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    let color = egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], pixmap.data());
    Some(ctx.load_texture(format!("icon-{stem}"), color, egui::TextureOptions::LINEAR))
}

/// A weapon picture and the source to credit on it, as `assets/weapons/_credits.txt` lists it.
#[derive(Clone)]
struct WeaponPicture {
    tex: egui::TextureHandle,
    credit: Option<String>,
}

impl Armory {
    /// The icon of a kind of ammunition: `assets/icons/<ammo id>.svg` (game-icons.net, see the
    /// credits there), rendered white so it can be tinted.
    fn icon(&mut self, ctx: &egui::Context, kind: usize) -> Option<egui::TextureHandle> {
        let icons = self.icons.get_or_insert_with(|| crate::weapons::AMMO.iter().map(|a| svg_icon(ctx, a.0)).collect());
        icons.get(kind).cloned().flatten()
    }

    /// The icon of the fill-ammunition button.
    fn fill_icon(&mut self, ctx: &egui::Context) -> Option<egui::TextureHandle> {
        self.fill_icon.get_or_insert_with(|| svg_icon(ctx, "fill_ammo")).clone()
    }

    /// The icon of a healing item: a syringe for Adrenaline, a pill for Zombix.
    fn med_icon(&mut self, ctx: &egui::Context, name: &str) -> Option<egui::TextureHandle> {
        let icons = self.med_icons.get_or_insert_with(|| [svg_icon(ctx, "med_pill"), svg_icon(ctx, "med_syringe")]);
        icons[usize::from(name == "Adrenaline")].clone()
    }

    fn picture(&mut self, ctx: &egui::Context, id: Option<&'static str>) -> Option<WeaponPicture> {
        let id = id?;
        let credits = self.credits.get_or_insert_with(|| {
            let text = find_asset("weapons/_credits", &["txt"]).map(|f| String::from_utf8_lossy(&f.0).into_owned()).unwrap_or_default();
            text.lines()
                .filter_map(|l| {
                    let cols: Vec<&str> = l.split('\t').collect();
                    (cols.len() >= 3 && cols[0] != "weapon id").then(|| (cols[0].trim().to_string(), cols[2].trim().to_string()))
                })
                .collect()
        });
        let credit = credits.get(id.trim_start_matches("weaponspec_")).cloned();
        self.pictures
            .entry(id)
            .or_insert_with(|| {
                let (data, _) = find_asset(&format!("weapons/{}", id.trim_start_matches("weaponspec_")), &["png", "jpg", "jpeg"])?;
                let mut img = image::load_from_memory(&data).ok()?.to_rgba8();
                if img.width() > 800 {
                    let h = (img.height() as f32 * 800.0 / img.width() as f32).round().max(1.0) as u32;
                    img = image::imageops::resize(&img, 800, h, image::imageops::FilterType::Triangle);
                }
                let color = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                Some(WeaponPicture { tex: ctx.load_texture(format!("weapon-{id}"), color, egui::TextureOptions::LINEAR), credit })
            })
            .clone()
    }
}

/// The weapon id (`weaponspec_...`) and name of a weapon hash, when the weapon list has it.
fn weapon_entry(spec: u32) -> Option<(&'static str, &'static str)> {
    crate::weapons::WEAPONS.iter().find(|w| crate::save::joaat(w.0) == spec).copied()
}

/// A weapon picture fitted inside `rect`, with its source in a small label in the corner (the
/// condition its source gave for its use), or a large gun outline when there is none.
fn weapon_picture(ui: &Ui, rect: Rect, picture: Option<&WeaponPicture>, accent: Color32, round: impl Into<Rounding>, cover: bool) {
    let round: Rounding = round.into();
    if let Some(pic) = picture {
        // Just the picture. `cover`: it fills all of `rect`, cropped evenly where the shapes
        // differ; otherwise the frame takes the picture's own shape inside `rect`, shown whole.
        let size = pic.tex.size_vec2();
        let (rect, uv) = if cover {
            let (ta, ra) = (size.x / size.y, rect.width() / rect.height());
            let uv = if ta > ra {
                let f = ra / ta;
                Rect::from_min_max(pos2((1.0 - f) / 2.0, 0.0), pos2((1.0 + f) / 2.0, 1.0))
            } else {
                let f = ta / ra;
                Rect::from_min_max(pos2(0.0, (1.0 - f) / 2.0), pos2(1.0, (1.0 + f) / 2.0))
            };
            (rect, uv)
        } else {
            let scale = (rect.width() / size.x).min(rect.height() / size.y);
            (Rect::from_center_size(rect.center(), size * scale), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)))
        };
        egui::Image::from_texture(&pic.tex).uv(uv).rounding(round).paint_at(ui, rect);
        ui.painter().rect_stroke(rect, round, Stroke::new(1.0_f32, white(16)));
        // The credit goes on the large picture of the selected weapon; a thumbnail is too small.
        if let Some(credit) = pic.credit.as_ref().filter(|_| rect.height() >= 100.0) {
            let p = ui.painter();
            let text = p.layout_no_wrap(format!("© {credit}"), body(11.0), white(225));
            let pad = vec2(5.0, 2.0);
            let label = Rect::from_min_size(rect.right_bottom() - text.size() - pad * 2.0 - vec2(4.0, 4.0), text.size() + pad * 2.0);
            p.rect_filled(label, Rounding::same(4.0), Color32::from_black_alpha(170));
            p.galley(label.min + pad, text, white(225));
        }
        return;
    }
    let p = ui.painter();
    p.rect_filled(rect, round, Color32::from_rgb(15, 10, 26));
    glow(p, rect.center(), rect.width() * 0.5, accent, 0.10);
    gun_shape(p, rect.center(), (rect.height() / 26.0).min(rect.width() / 34.0).max(0.8), alpha(accent, 210));
    p.rect_stroke(rect, round, Stroke::new(1.0_f32, white(16)));
}

/// A part's slot name and the name of the part on a weapon: "Stock" for the stock part, the
/// mod's name for a mod in `crate::weapons::MODS`.
fn part_label(id: Option<&str>, slot: u32, part: u32) -> (&'static str, String) {
    use crate::weapons::{MODS, SLOTS, STOCK};
    let slot_name = SLOTS.iter().find(|s| s.0 == slot).map_or("Part", |s| s.1);
    let Some(id) = id else { return (slot_name, "Part".to_string()) };
    if STOCK.iter().any(|s| s.0 == id && s.3.iter().any(|p| p.0 == part)) {
        return (slot_name, "Stock".to_string());
    }
    (slot_name, MODS.iter().find(|m| m.0 == id && m.3 == part).map_or_else(|| "Other part".to_string(), |m| m.4.to_string()))
}

/// A whole-number field: click to type, or drag.
fn number_field(ui: &mut Ui, rect: Rect, value: &mut i64, min: i64, max: i64) {
    let p = ui.painter();
    // A small field is a pill: fully rounded ends.
    let round = if rect.height() < 30.0 { rect.height() / 2.0 } else { 9.0 };
    p.rect_filled(rect, Rounding::same(round), Color32::from_rgb(15, 10, 26));
    p.rect_stroke(rect, Rounding::same(round), Stroke::new(1.0_f32, white(30)));
    let small = rect.height() < 30.0;
    let inner = rect.shrink2(vec2(if small { 3.0 } else { 8.0 }, if small { 1.0 } else { 3.0 }));
    let font = if small { (rect.height() * 0.55).clamp(11.0, 14.0) } else { 16.0 };
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
        for style in [egui::TextStyle::Button, egui::TextStyle::Body, egui::TextStyle::Monospace] {
            ui.style_mut().text_styles.insert(style, semi(font));
        }
        let w = &mut ui.style_mut().visuals.widgets;
        for s in [&mut w.inactive, &mut w.hovered, &mut w.active] {
            s.bg_fill = Color32::TRANSPARENT;
            s.weak_bg_fill = Color32::TRANSPARENT;
            s.bg_stroke = Stroke::NONE;
            s.expansion = 0.0;
        }
        ui.add_sized(inner.size(), egui::DragValue::new(value).range(min..=max).speed(1.0)).on_hover_text("Click to enter an amount, or drag left or right to adjust it.");
    });
}

/// The Armory: a character's weapons on the left; the selected weapon and all ammunition on the
/// right. Ammunition is one amount per kind, shared by every weapon of that kind.
fn armory(ui: &mut Ui, area: Rect, l: &mut Loaded, stored: &Edits, state: &mut Armory) {
    use crate::save::AMMO_MAX;
    use crate::weapons::AMMO;
    let p = ui.painter().clone();
    p.text(area.left_top(), Align2::LEFT_TOP, "Armory", light(38.0), TEXT);
    p.text(area.left_top() + vec2(2.0, 58.0), Align2::LEFT_TOP, "Ammunition is one amount per kind of weapon: every weapon of that kind draws on it.", body(13.5), white(120));
    // Whose weapons
    let mut right = area.right();
    for c in (0..2).rev() {
        let text = p.layout_no_wrap(CHARACTERS[c].to_string(), semi(14.0), TEXT);
        let chip = Rect::from_min_size(pos2(right - text.size().x - 36.0, area.top() + 8.0), vec2(text.size().x + 36.0, 38.0));
        let resp = ui.interact(chip, Id::new(("armory-who", c)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let on = state.character == c;
        p.rect_filled(
            chip,
            Rounding::same(19.0),
            if on {
                alpha(ORANGE, 46)
            } else if resp.hovered() {
                white(18)
            } else {
                white(8)
            },
        );
        p.rect_stroke(chip, Rounding::same(19.0), Stroke::new(1.0_f32, if on { alpha(ORANGE, 200) } else { white(24) }));
        p.galley(pos2(chip.left() + 18.0, chip.center().y - text.size().y / 2.0), text, if on { ORANGE } else { TEXT });
        if resp.clicked() {
            state.character = c;
            state.selected = 0;
        }
        right = chip.left() - 8.0;
    }
    let fill_x = right - 12.0 - 19.0 - 46.0;
    {
        // Meds: one round switch beside the names fills the Zombix and Adrenaline both carry.
        // The fill-ammunition button sits left of it (drawn further down, where the weapons are known).
        let carried = (0..2).flat_map(|c| l.save.meds(c)).collect::<Vec<_>>();
        let on = l.edits.meds;
        let enabled = on || carried.iter().any(|m| m.1 < MEDS_FULL);
        let centre = pos2(right - 12.0 - 19.0, area.top() + 27.0);
        p.line_segment([pos2(right - 2.0, area.top() + 14.0), pos2(right - 2.0, area.top() + 40.0)], Stroke::new(1.0_f32, white(26)));
        let spot = Rect::from_center_size(centre, vec2(38.0, 38.0));
        let resp = ui.interact(spot, Id::new("armory-meds"), if enabled { Sense::click() } else { Sense::hover() });
        let resp = if enabled { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp };
        p.circle_filled(
            centre,
            19.0,
            if on {
                alpha(GREEN, 40)
            } else if resp.hovered() && enabled {
                white(18)
            } else {
                white(8)
            },
        );
        p.circle_stroke(centre, 19.0, Stroke::new(1.0_f32, if on { GREEN } else { white(if enabled { 34 } else { 16 }) }));
        pill_icon(
            &p,
            centre,
            if on {
                GREEN
            } else if enabled {
                TEXT
            } else {
                white(90)
            },
        );
        if enabled && resp.clicked() {
            l.edits.meds = !on;
        }
        let list = |c: usize| l.save.meds(c).iter().map(|(name, have)| format!("{name} {}", if on { MEDS_FULL.max(*have) } else { *have })).collect::<Vec<_>>().join(", ");
        resp.on_hover_text(if carried.is_empty() {
            "Meds: no Zombix or Adrenaline is carried in this save. Carry one of each in the game first.".to_string()
        } else if !enabled {
            format!("Meds are already full. Lucia: {}. Jason: {}.", list(0), list(1))
        } else {
            format!(
                "Fill meds: sets the Zombix and Adrenaline both characters already carry to {MEDS_FULL}. {}: Lucia {}; Jason {}. Experimental: the carry limit is not known, so the game may cut the amount back.",
                if on { "After saving" } else { "Now" },
                list(0),
                list(1)
            )
        });
    }
    let who = state.character.min(1);
    let other = 1 - who;
    let weapons = l.save.weapons(who);
    let fill_spot = pos2(fill_x, area.top() + 27.0);
    let top = area.top() + 104.0;
    if weapons.is_empty() {
        paragraph(&p, pos2(area.left(), top), area.width(), &format!("{}'s weapons could not be read from this save.", CHARACTERS[who]), white(140));
        return;
    }
    state.selected = state.selected.min(weapons.len() - 1);
    if state.adding.is_some_and(|k| l.edits.new_weapons.get(k).is_none_or(|n| n.character != who)) {
        state.adding = None;
    }
    let list_w = (area.width() * 0.36).clamp(320.0, 420.0);
    let list = Rect::from_min_max(pos2(area.left(), top), pos2(area.left() + list_w, area.bottom()));
    let right = Rect::from_min_max(pos2(list.right() + 22.0, top), area.max);
    // The ammunition in a column of two tiles across at the outer right; left of it the weapon's
    // picture, with a card of its details and its mods or parts under it.
    let ammo_w = (right.width() * 0.42).clamp(236.0, 300.0);
    let ammo_card = Rect::from_min_max(pos2(right.right() - ammo_w, right.top()), area.max);
    let mid = Rect::from_min_max(right.min, pos2(ammo_card.left() - 18.0, area.bottom()));
    // The selected weapon's picture spans the full width, as tall as its own shape asks.
    let selected_id = match state.adding.and_then(|k| l.edits.new_weapons.get(k)) {
        Some(new) => weapon_entry(new.spec).map(|e| e.0),
        None => weapon_entry(weapons[state.selected].spec).map(|e| e.0),
    };
    let aspect = state.picture(ui.ctx(), selected_id).map(|pic| pic.tex.size_vec2()).map(|s| s.x / s.y);
    let pic_h = aspect.map_or((mid.width() * 0.5).clamp(160.0, 280.0), |a| (mid.width() / a).clamp(140.0, 320.0));
    let pic_card = Rect::from_min_max(mid.min, pos2(mid.right(), mid.top() + pic_h));
    let detail = Rect::from_min_max(pos2(mid.left(), pic_card.bottom() + 16.0), mid.max);
    let addable = crate::weapons::STOCK
        .iter()
        .filter(|s| l.save.can_add_weapon(who, crate::save::joaat(s.0)) && !l.edits.new_weapons.iter().any(|n| n.character == who && n.spec == crate::save::joaat(s.0)))
        .count();

    // Left: the character's weapons, the ones on their way, and the button to the catalog.
    card(&p, list);
    let coming: Vec<(usize, String, &'static str)> = l
        .edits
        .given
        .iter()
        .enumerate()
        .filter(|(_, g)| g.0 == who)
        .filter_map(|(k, g)| l.save.weapons(other).into_iter().find(|w| w.spec == g.1).map(|w| (k, w.name, w.kind)))
        .collect();
    let mut remove = None;
    let add_button = Rect::from_min_size(pos2(list.left() + 12.0, list.bottom() - 54.0), vec2(list.width() - 24.0, 42.0));
    let scroll = Rect::from_min_max(list.min + vec2(10.0, 10.0), pos2(list.right() - 10.0, add_button.top() - 8.0));
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(scroll), |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 6.0);
        egui::ScrollArea::vertical().id_salt(("armory-list", who)).auto_shrink([false, false]).show(ui, |ui| {
            for (i, w) in weapons.iter().enumerate() {
                let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 12.0, 56.0), Sense::click());
                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                let hov = ui.ctx().animate_bool(Id::new(("weapon-row", who, i)), resp.hovered());
                let chosen = state.adding.is_none() && !state.catalog && state.selected == i;
                let accent = if w.owned { ORANGE } else { CYAN };
                let rp = ui.painter().clone();
                if chosen {
                    rp.rect_filled(row, Rounding::same(12.0), SURFACE_HI);
                    rp.rect_stroke(row, Rounding::same(12.0), Stroke::new(1.0_f32, alpha(accent, 190)));
                } else if hov > 0.0 {
                    rp.rect_filled(row, Rounding::same(12.0), white((12.0 * hov) as u8));
                }
                let thumb = Rect::from_min_size(row.left_top() + vec2(6.0, 6.0), vec2(62.0, 44.0));
                weapon_picture(ui, thumb, state.picture(ui.ctx(), weapon_entry(w.spec).map(|e| e.0)).as_ref(), accent, 9.0, false);
                let title = rp.layout_no_wrap(w.name.clone(), semi(14.5), TEXT);
                clipped(&rp, row.with_max_x(row.right() - 84.0)).galley(pos2(thumb.right() + 12.0, row.center().y - 18.0), title, TEXT);
                // The kind of ammunition as an icon with the amount carried, then the kind of weapon.
                let mut tx = thumb.right() + 12.0;
                if let Some(k) = w.ammo {
                    let icon = state.icon(ui.ctx(), k);
                    tx = ammo_count(ui, icon.as_ref(), tx - 2.0, row.center().y + 11.0, l.edits.ammo[who].get(k).copied().unwrap_or(0), white(185)) + 8.0;
                }
                rp.text(pos2(tx, row.center().y + 11.0), Align2::LEFT_CENTER, w.kind, body(12.0), white(115));
                if !w.owned && w.kind != "Tool" {
                    badge(&rp, pos2(row.right() - 12.0, row.center().y), "CARRIED", CYAN);
                }
                if resp.clicked() {
                    state.selected = i;
                    state.adding = None;
                    state.catalog = false;
                }
            }
            for (k, name, kind) in &coming {
                let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 12.0, 56.0), Sense::click());
                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                let rp = ui.painter().clone();
                rp.rect_filled(row, Rounding::same(12.0), white(if resp.hovered() { 16 } else { 6 }));
                rp.rect_stroke(row, Rounding::same(12.0), Stroke::new(1.0_f32, alpha(GREEN, 110)));
                let thumb = Rect::from_min_size(row.left_top() + vec2(6.0, 6.0), vec2(62.0, 44.0));
                let spec = l.edits.given[*k].1;
                weapon_picture(ui, thumb, state.picture(ui.ctx(), weapon_entry(spec).map(|e| e.0)).as_ref(), GREEN, 9.0, false);
                let title = rp.layout_no_wrap(name.clone(), semi(14.5), TEXT);
                clipped(&rp, row.with_max_x(row.right() - 84.0)).galley(pos2(thumb.right() + 12.0, row.center().y - 18.0), title, TEXT);
                rp.text(pos2(thumb.right() + 12.0, row.center().y + 11.0), Align2::LEFT_CENTER, format!("{kind}  ·  New, from {}", CHARACTERS[other]), body(12.0), white(120));
                rp.text(pos2(row.right() - 14.0, row.center().y), Align2::RIGHT_CENTER, "Remove", semi(12.0), if resp.hovered() { ORANGE } else { white(130) });
                if resp.clicked() {
                    remove = Some(*k);
                }
            }
            // Weapons being added from the catalog: click to choose their mods.
            for (k, new) in l.edits.new_weapons.iter().enumerate().filter(|(_, n)| n.character == who) {
                let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 12.0, 56.0), Sense::click());
                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                let rp = ui.painter().clone();
                let chosen = state.adding == Some(k) && !state.catalog;
                rp.rect_filled(row, Rounding::same(12.0), if chosen { SURFACE_HI } else { white(if resp.hovered() { 16 } else { 6 }) });
                rp.rect_stroke(row, Rounding::same(12.0), Stroke::new(1.0_f32, alpha(GREEN, if chosen { 200 } else { 110 })));
                let entry = weapon_entry(new.spec);
                let thumb = Rect::from_min_size(row.left_top() + vec2(6.0, 6.0), vec2(62.0, 44.0));
                weapon_picture(ui, thumb, state.picture(ui.ctx(), entry.map(|e| e.0)).as_ref(), GREEN, 9.0, false);
                let name = entry.map_or_else(|| format!("Weapon {:08X}", new.spec), |e| e.1.to_string());
                let title = rp.layout_no_wrap(name, semi(14.5), TEXT);
                clipped(&rp, row.with_max_x(row.right() - 70.0)).galley(pos2(thumb.right() + 12.0, row.center().y - 18.0), title, TEXT);
                let mods = match new.mods.len() {
                    0 => "stock".to_string(),
                    1 => "1 mod".to_string(),
                    n => format!("{n} mods"),
                };
                rp.text(pos2(thumb.right() + 12.0, row.center().y + 11.0), Align2::LEFT_CENTER, format!("New  ·  {mods}"), body(12.0), white(120));
                badge(&rp, pos2(row.right() - 12.0, row.center().y), "NEW", GREEN);
                if resp.clicked() {
                    state.adding = Some(k);
                    state.catalog = false;
                }
            }
        });
    });
    if let Some(k) = remove {
        l.edits.given.remove(k);
    }
    let add_label = if state.catalog {
        "Close the catalog".to_string()
    } else if addable == 0 {
        "All catalog weapons added".to_string()
    } else {
        format!("+  Add weapons  ({addable} available)")
    };
    if button(ui, Id::new(("armory-catalog", who)), add_button, &add_label, if state.catalog { Kind::Secondary } else { Kind::Primary }, state.catalog || addable > 0) {
        state.catalog = !state.catalog;
    }

    if state.catalog {
        weapon_catalog(ui, right, l, state, who);
        return;
    }

    // Right, top: the selected weapon: its picture, and its parts or the mods to build it with.
    card(&p, detail);
    let pic = pic_card;
    let (x, wd) = (detail.left() + 22.0, detail.width() - 44.0);
    // The card under the picture is a slider: page 0 the weapon, page 1 its fitted parts or mods.
    let mx = x;
    // A weapon being added has two pages (weapon, mods); an owned one three (weapon, parts, finishes).
    let pages = if state.adding.is_some() { 2 } else { 3 };
    let page = state.page.min(pages - 1);
    let rows = Rect::from_min_max(pos2(detail.left() + 14.0, detail.top() + 50.0), pos2(detail.right() - 10.0, detail.bottom() - 40.0));
    if let Some(k) = state.adding {
        let new = l.edits.new_weapons[k].clone();
        let entry = weapon_entry(new.spec);
        weapon_picture(ui, pic, state.picture(ui.ctx(), entry.map(|e| e.0)).as_ref(), GREEN, 18.0, true);
        let id = entry.map(|e| e.0);
        let stock = id.and_then(|id| crate::weapons::STOCK.iter().find(|s| s.0 == id));
        if page == 0 {
            let title = p.layout_no_wrap(entry.map_or("Weapon", |e| e.1).to_string(), light(26.0), TEXT);
            p.with_clip_rect(Rect::from_min_max(pos2(x, detail.top()), pos2(detail.right() - 14.0, detail.bottom()))).galley(pos2(x, detail.top() + 18.0), title, TEXT);
            let kind = id.map_or("Weapon", |id| crate::weapons::kind(id).0);
            p.text(pos2(x, detail.top() + 64.0), Align2::LEFT_CENTER, format!("{kind}  ·  New for {} when you save", CHARACTERS[who]), body(13.0), GREEN);
        }
        let trial = !stock.is_some_and(|s| s.4);
        let about = if trial {
            "Trial: built with its stock kit from the public part names. This kit has not been seen in a save the game wrote yet, so it may arrive differently."
        } else {
            "Built with its stock kit, exactly as the game writes it in a save."
        };
        let used = if page == 0 { paragraph(&p, pos2(x, detail.top() + 82.0), wd, about, white(140)) } else { 0.0 };
        // One row per slot that has mods: arrows step through stock and the mods of that slot.
        let mut slots: Vec<(u32, &'static str)> = Vec::new();
        for m in crate::weapons::MODS.iter().filter(|m| Some(m.0) == id) {
            if !slots.iter().any(|s| s.0 == m.1) {
                slots.push((m.1, m.2));
            }
        }
        let after = detail.top() + 92.0 + used;
        if page == 1 {
            p.text(pos2(mx, detail.top() + 26.0), Align2::LEFT_CENTER, "Mods", semi(15.0), TEXT);
            p.text(pos2(detail.right() - 18.0, detail.top() + 26.0), Align2::RIGHT_CENTER, "< > to choose", body(11.5), white(100));
        }
        let mut change: Option<(u32, Option<u32>)> = None;
        if page == 1 {
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rows), |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 4.0);
                egui::ScrollArea::vertical().id_salt(("armory-mods", who, k)).auto_shrink([false, false]).show(ui, |ui| {
                    if slots.is_empty() {
                        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, 30.0), Sense::hover());
                        ui.painter().text(row.left_center(), Align2::LEFT_CENTER, "No mods are known for this weapon yet.", body(12.5), white(110));
                    }
                    for &(slot, slot_name) in &slots {
                        let options: Vec<&(&str, u32, &str, u32, &str, bool)> = crate::weapons::MODS.iter().filter(|m| Some(m.0) == id && m.1 == slot).collect();
                        let has_stock = stock.is_some_and(|s| s.3.iter().any(|p| p.1 == slot));
                        let current = new.mods.iter().find(|m| m.0 == slot).map(|m| m.1);
                        let at = current.and_then(|c| options.iter().position(|o| o.3 == c));
                        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, 40.0), Sense::hover());
                        let rp = ui.painter().clone();
                        rp.rect_filled(row, Rounding::same(10.0), if current.is_some() { alpha(GREEN, 18) } else { white(5) });
                        rp.text(pos2(row.left() + 12.0, row.center().y), Align2::LEFT_CENTER, slot_name, semi(13.0), white(190));
                        let (label, seen) = match at {
                            Some(i) => (options[i].4.to_string(), options[i].5),
                            None => ((if has_stock { "Stock" } else { "None" }).to_string(), true),
                        };
                        let next = Rect::from_min_size(pos2(row.right() - 36.0, row.top() + 5.0), vec2(30.0, 30.0));
                        let prev = Rect::from_min_size(pos2(row.right() - 36.0 - 30.0 - 132.0 - 8.0, row.top() + 5.0), vec2(30.0, 30.0));
                        let mid = Rect::from_min_max(pos2(prev.right() + 4.0, row.top()), pos2(next.left() - 4.0, row.bottom()));
                        let text = rp.layout_no_wrap(label, semi(13.0), if current.is_some() { GREEN } else { TEXT });
                        clipped(&rp, mid).galley(
                            pos2(mid.center().x - text.size().x.min(mid.width()) / 2.0, mid.center().y - text.size().y / 2.0 - if seen { 0.0 } else { 5.0 }),
                            text,
                            TEXT,
                        );
                        if !seen {
                            rp.text(pos2(mid.center().x, mid.center().y + 10.0), Align2::CENTER_CENTER, "trial", body(10.5), white(110));
                        }
                        let count = options.len() + 1;
                        let pos = at.map_or(0, |i| i + 1);
                        let pick = |n: usize| if n == 0 { None } else { Some(options[n - 1].3) };
                        if button(ui, Id::new(("mod-prev", who, k, slot)), prev, "<", Kind::Secondary, true) {
                            change = Some((slot, pick((pos + count - 1) % count)));
                        }
                        if button(ui, Id::new(("mod-next", who, k, slot)), next, ">", Kind::Secondary, true) {
                            change = Some((slot, pick((pos + 1) % count)));
                        }
                    }
                });
            });
        }
        if let Some((slot, part)) = change {
            let mods = &mut l.edits.new_weapons[k].mods;
            mods.retain(|m| m.0 != slot);
            if let Some(part) = part {
                mods.push((slot, part));
            }
        }
        if page == 0 {
            let undo = Rect::from_min_size(pos2(x, after), vec2(150.0, 36.0));
            if button(ui, Id::new(("weapon-unadd", who, k)), undo, "Don't add", Kind::Secondary, true) {
                l.edits.new_weapons.remove(k);
                state.adding = None;
            }
            if !new.mods.is_empty() {
                let reset = Rect::from_min_size(pos2(undo.right() + 10.0, undo.top()), vec2(150.0, 36.0));
                if button(ui, Id::new(("weapon-stock", who, k)), reset, "Back to stock", Kind::Secondary, true) {
                    l.edits.new_weapons[k].mods.clear();
                }
            }
        }
    } else {
        let w = &weapons[state.selected];
        let accent = if w.owned { ORANGE } else { CYAN };
        let id = weapon_entry(w.spec).map(|e| e.0);
        weapon_picture(ui, pic, state.picture(ui.ctx(), id).as_ref(), accent, 18.0, true);
        let mut used = 0.0;
        if page == 0 {
            let title = p.layout_no_wrap(w.name.clone(), light(26.0), TEXT);
            p.with_clip_rect(Rect::from_min_max(pos2(x, detail.top()), pos2(detail.right() - 14.0, detail.bottom()))).galley(pos2(x, detail.top() + 18.0), title, TEXT);
            let place = if w.owned {
                "Owned"
            } else if w.kind == "Tool" {
                "Tool"
            } else {
                "Carried, not in the owned weapons"
            };
            let mut tx = x;
            if let Some(k) = w.ammo {
                let icon = state.icon(ui.ctx(), k);
                tx = ammo_count(ui, icon.as_ref(), x - 2.0, detail.top() + 64.0, l.edits.ammo[who][k], ORANGE) + 10.0;
            }
            p.text(pos2(tx, detail.top() + 64.0), Align2::LEFT_CENTER, format!("{}  ·  {place}", w.kind), body(13.0), white(130));
            let note = match w.ammo {
                Some(k) => {
                    let sharing: Vec<&str> = weapons.iter().filter(|o| o.ammo == Some(k) && o.spec != w.spec).map(|o| o.name.as_str()).collect();
                    let with = if sharing.is_empty() { "No other weapon of this character uses it.".to_string() } else { format!("Shared with {}.", sharing.join(", ")) };
                    format!("Uses {} ammunition: {} now. {with}", AMMO[k].1.to_lowercase(), l.edits.ammo[who][k])
                }
                None => "This weapon uses no ammunition.".to_string(),
            };
            used = paragraph(&p, pos2(x, detail.top() + 82.0), wd, &note, white(150));
        }
        let after = detail.top() + 92.0 + used;
        // The parts fitted to it, by slot, on the second page.
        if page == 1 {
            p.text(pos2(mx, detail.top() + 26.0), Align2::LEFT_CENTER, "Fitted parts", semi(15.0), TEXT);
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rows), |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
                egui::ScrollArea::vertical().id_salt(("armory-parts", who, state.selected)).auto_shrink([false, false]).show(ui, |ui| {
                    let (head, _) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, 24.0), Sense::hover());
                    let heading = match w.fitted.len() {
                        0 => "No parts fitted".to_string(),
                        1 => "1 part fitted".to_string(),
                        n => format!("{n} parts fitted"),
                    };
                    ui.painter().text(head.left_center(), Align2::LEFT_CENTER, heading, semi(13.0), white(180));
                    for &(slot, part) in &w.fitted {
                        let (slot_name, name) = part_label(id, slot, part);
                        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, 26.0), Sense::hover());
                        let rp = ui.painter();
                        rp.text(pos2(row.left() + 4.0, row.center().y), Align2::LEFT_CENTER, slot_name, body(12.5), white(130));
                        rp.text(pos2(row.right() - 4.0, row.center().y), Align2::RIGHT_CENTER, name.clone(), semi(12.5), if name == "Stock" { white(170) } else { ORANGE });
                    }
                });
            });
        }
        // The game's named finishes of this weapon, on the third page.
        if page == 2 {
            p.text(pos2(mx, detail.top() + 26.0), Align2::LEFT_CENTER, "Finishes", semi(15.0), TEXT);
            p.text(pos2(detail.right() - 18.0, detail.top() + 26.0), Align2::RIGHT_CENTER, "Trial: not tried in the game yet", body(11.5), white(95));
            let list = id.map(crate::weapons::finishes).unwrap_or_default();
            let spec = w.spec;
            let owned_kits = w.kits.clone();
            let mut action: Option<(u32, &str)> = None;
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rows), |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
                egui::ScrollArea::vertical().id_salt(("armory-finishes", who, state.selected)).auto_shrink([false, false]).show(ui, |ui| {
                    if list.is_empty() {
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new("The game names no finishes for this weapon.").font(body(13.0)).color(white(120)));
                    }
                    let pending_wear = l.edits.finishes.iter().find(|f| f.character == who && f.spec == spec && f.wear).map(|f| f.kit);
                    for k in &list {
                        let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, 36.0), Sense::hover());
                        let rp = ui.painter();
                        if resp.hovered() {
                            rp.rect_filled(row, Rounding::same(8.0), white(10));
                        }
                        let owned = owned_kits.iter().find(|o| o.0 == k.0);
                        let pending = l.edits.finishes.iter().find(|f| f.character == who && f.spec == spec && f.kit == k.0);
                        let in_use = match pending_wear {
                            Some(kit) => kit == k.0,
                            None => owned.is_some_and(|o| o.1),
                        };
                        let name = rp.layout_no_wrap(k.2.to_string(), semi(13.0), if in_use { GREEN } else { TEXT });
                        clipped(rp, row.with_max_x(row.right() - 160.0)).galley(pos2(row.left() + 6.0, row.center().y - name.size().y / 2.0), name, TEXT);
                        let small = |dx: f32, w: f32| Rect::from_min_size(pos2(row.right() - dx, row.center().y - 14.0), vec2(w, 28.0));
                        match (pending, owned, in_use) {
                            (Some(f), _, _) => {
                                badge(rp, pos2(row.right() - 70.0, row.center().y), if f.wear { "IN USE NEXT" } else { "ADDED" }, ORANGE);
                                if button(ui, Id::new(("finish-undo", who, k.0)), small(62.0, 60.0), "Undo", Kind::Secondary, true) {
                                    action = Some((k.0, "undo"));
                                }
                            }
                            (None, _, true) => badge(rp, pos2(row.right() - 6.0, row.center().y), "IN USE", GREEN),
                            (None, Some(_), false) => {
                                badge(rp, pos2(row.right() - 70.0, row.center().y), "OWNED", white(150));
                                if button(ui, Id::new(("finish-use", who, k.0)), small(62.0, 60.0), "Use", Kind::Secondary, l.save.can_finish(who, spec, k.0)) {
                                    action = Some((k.0, "use"));
                                }
                            }
                            (None, None, false) => {
                                let can = l.save.can_finish(who, spec, k.0);
                                if button(ui, Id::new(("finish-add", who, k.0)), small(132.0, 62.0), "Add", Kind::Secondary, can) {
                                    action = Some((k.0, "add"));
                                }
                                if button(ui, Id::new(("finish-use", who, k.0)), small(62.0, 60.0), "Use", Kind::Primary, can) {
                                    action = Some((k.0, "use"));
                                }
                            }
                        }
                    }
                });
            });
            if let Some((kit, what)) = action {
                let owned_kit = |k: u32| owned_kits.iter().any(|o| o.0 == k);
                let mine = |f: &crate::save::NewFinish| f.character == who && f.spec == spec;
                match what {
                    "undo" => l.edits.finishes.retain(|f| !(mine(f) && f.kit == kit)),
                    "add" => l.edits.finishes.push(crate::save::NewFinish { character: who, spec, kit, wear: false }),
                    _ => {
                        // One finish in use: another one being put in use is only added, a switch to an owned one is dropped.
                        l.edits.finishes.retain(|f| !(mine(f) && f.wear && owned_kit(f.kit)));
                        for f in l.edits.finishes.iter_mut().filter(|f| mine(f) && f.wear) {
                            f.wear = false;
                        }
                        match l.edits.finishes.iter_mut().find(|f| mine(f) && f.kit == kit) {
                            Some(f) => f.wear = true,
                            None => l.edits.finishes.push(crate::save::NewFinish { character: who, spec, kit, wear: true }),
                        }
                        // Back to the finish already in use: nothing to change.
                        if owned_kits.iter().any(|o| o.0 == kit && o.1) {
                            l.edits.finishes.retain(|f| !(mine(f) && f.kit == kit));
                        }
                    }
                }
            }
        }
        // Give a copy to the other character.
        if page == 0 {
            let slot = Rect::from_min_size(pos2(x, after), vec2(190.0, 36.0));
            let already = l.edits.given.iter().position(|g| *g == (other, w.spec));
            if let Some(k) = already {
                p.text(pos2(slot.right() + 14.0, slot.center().y), Align2::LEFT_CENTER, format!("{} gets a copy when you save.", CHARACTERS[other]), body(12.5), ORANGE);
                if button(ui, Id::new(("weapon-ungive", who, state.selected)), slot, "Undo", Kind::Secondary, true) {
                    l.edits.given.remove(k);
                }
            } else if w.can_give {
                if button(ui, Id::new(("weapon-give", who, state.selected)), slot, &format!("Give to {}", CHARACTERS[other]), Kind::Secondary, true) {
                    l.edits.given.push((other, w.spec));
                }
                p.text(pos2(slot.right() + 14.0, slot.center().y), Align2::LEFT_CENTER, "Copies it with its kit and parts.", body(12.5), white(110));
            } else if w.owned && w.kind != "Unarmed" {
                p.text(pos2(x, slot.center().y), Align2::LEFT_CENTER, format!("{} already has this weapon.", CHARACTERS[other]), body(12.5), white(100));
            }
        }
    }
    // The slider's dots and arrows at the bottom of the card.
    {
        let cy = detail.bottom() - 20.0;
        let names: &[&str] = if state.adding.is_some() { &["Weapon", "Mods"] } else { &["Weapon", "Fitted parts", "Finishes"] };
        for (n, name) in names.iter().enumerate() {
            let c = pos2(detail.center().x - 9.0 * (names.len() - 1) as f32 + 18.0 * n as f32, cy);
            let resp = ui
                .interact(Rect::from_center_size(c, vec2(16.0, 20.0)), Id::new(("armory-page", n)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(*name);
            if n == page {
                p.circle_filled(c, 4.5, ORANGE);
            } else {
                p.circle_filled(c, 4.0, if resp.hovered() { white(140) } else { white(60) });
            }
            if resp.clicked() {
                state.page = n;
            }
        }
        for (n, (label, dx)) in [("‹", -40.0), ("›", 40.0)].iter().enumerate() {
            let c = pos2(detail.center().x + dx, cy);
            let resp = ui.interact(Rect::from_center_size(c, vec2(26.0, 24.0)), Id::new(("armory-page-arrow", n)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            p.text(c, Align2::CENTER_CENTER, *label, semi(18.0), if resp.hovered() { TEXT } else { white(110) });
            if resp.clicked() {
                state.page = if n == 0 { (page + names.len() - 1) % names.len() } else { (page + 1) % names.len() };
            }
        }
        p.text(pos2(detail.right() - 18.0, cy), Align2::RIGHT_CENTER, names[(page + 1) % names.len()], body(11.5), white(90));
    }
    let w = &weapons[state.selected];

    // Right, bottom: every kind of ammunition.
    let (ax, aw) = (ammo_card.left() + 2.0, ammo_card.width() - 4.0);
    p.text(pos2(ax, ammo_card.top() + 10.0), Align2::LEFT_CENTER, "Ammunition", semi(16.0), TEXT);
    let can_add = l.save.can_add_ammo(who);
    let usable = |k: usize, stored: &Edits| stored.ammo[who][k] > 0 || can_add;
    {
        // Fill all: a round button with an ammunition icon beside the meds button.
        let wanted: Vec<usize> = (0..AMMO.len()).filter(|&k| (stored.ammo[who][k] > 0 || weapons.iter().any(|x| x.ammo == Some(k))) && usable(k, stored)).collect();
        let enabled = wanted.iter().any(|&k| l.edits.ammo[who][k] < AMMO[k].2);
        let resp = ui.interact(Rect::from_center_size(fill_spot, vec2(38.0, 38.0)), Id::new(("ammo-fill", who)), if enabled { Sense::click() } else { Sense::hover() });
        let resp = if enabled { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp };
        p.circle_filled(fill_spot, 19.0, if resp.hovered() && enabled { white(18) } else { white(8) });
        p.circle_stroke(fill_spot, 19.0, Stroke::new(1.0_f32, white(if enabled { 34 } else { 16 })));
        if let Some(tex) = state.fill_icon(ui.ctx()) {
            egui::Image::from_texture(&tex).tint(if enabled { TEXT } else { white(90) }).paint_at(ui, Rect::from_center_size(fill_spot, vec2(22.0, 22.0)));
        }
        if enabled && resp.clicked() {
            for &k in &wanted {
                l.edits.ammo[who][k] = l.edits.ammo[who][k].max(AMMO[k].2);
            }
        }
        resp.on_hover_text(if enabled {
            format!("Fill {}'s ammunition: every kind {} carries or has a weapon for, to a full load.", CHARACTERS[who], CHARACTERS[who])
        } else {
            format!("{}'s ammunition is already full.", CHARACTERS[who])
        });
    }
    // Every kind of ammunition as a tile in one bar: its icon and name, with the amount below.
    // All tiles share the width; their height follows, within the room the card has.
    // Two tiles across and seven down, sharing the column with the meds below them.
    // A wide gap between the two columns, a narrow one between the rows.
    let (gap, col_gap, per_row) = (8.0, 24.0, 2);
    let tile_w = (aw - col_gap) / 2.0;
    let rows_n = AMMO.len().div_ceil(per_row) as f32;
    let tile_h = ((ammo_card.height() - 32.0 - 84.0 - gap * (rows_n - 1.0)) / rows_n).clamp(44.0, 64.0);
    let bar = Rect::from_min_max(pos2(ax, ammo_card.top() + 32.0), pos2(ax + aw, ammo_card.top() + 32.0 + rows_n * tile_h + (rows_n - 1.0) * gap));
    let icons: Vec<Option<egui::TextureHandle>> = (0..AMMO.len()).map(|k| state.icon(ui.ctx(), k)).collect();
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(bar), |ui| {
        ui.spacing_mut().item_spacing = vec2(gap, gap);
        for row in AMMO.chunks(per_row).enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(col_gap, 0.0);
                for (i, a) in row.1.iter().enumerate() {
                    let k = row.0 * per_row + i;
                    let (tile, resp) = ui.allocate_exact_size(vec2(tile_w, tile_h), Sense::hover());
                    let users: Vec<&str> = weapons.iter().filter(|x| x.ammo == Some(k)).map(|x| x.name.as_str()).collect();
                    let selected = w.ammo == Some(k) && state.adding.is_none();
                    let changed = l.edits.ammo[who][k] != stored.ammo[who][k];
                    let can = usable(k, stored);
                    let tp = ui.painter().clone();
                    let tint = if !can {
                        white(60)
                    } else if changed || selected {
                        ORANGE
                    } else {
                        white(225)
                    };
                    // The icon, with a small pill for the amount right of it.
                    let fh = 20.0;
                    // Icon and amount as one group, centred in the tile.
                    let size = (tile_h - 8.0).min(46.0).min(tile_w * 0.42);
                    let field_w = (tile_w - size - 14.0).clamp(36.0, 54.0);
                    let start = tile.center().x - (size + 14.0 + field_w) / 2.0;
                    let icon = Rect::from_center_size(pos2(start + size / 2.0, tile.center().y), vec2(size, size));
                    if selected {
                        tp.circle_filled(icon.center(), size * 0.72, alpha(ORANGE, 22));
                    }
                    if let Some(tex) = &icons[k] {
                        egui::Image::from_texture(tex).tint(tint).paint_at(ui, icon);
                    }
                    let field = Rect::from_min_size(pos2(icon.right() + 14.0, tile.center().y - fh / 2.0), vec2(field_w, fh));
                    if can {
                        let min = if stored.ammo[who][k] > 0 { 1 } else { 0 };
                        number_field(ui, field, &mut l.edits.ammo[who][k], min, AMMO_MAX);
                        if changed {
                            tp.rect_stroke(field, Rounding::same(10.0), Stroke::new(1.0_f32, alpha(ORANGE, 160)));
                        }
                    } else {
                        tp.text(field.center(), Align2::CENTER_CENTER, "—", semi(13.0), white(70));
                    }
                    let used = match users.len() {
                        0 => "No weapon of this character uses it.".to_string(),
                        _ => format!("Used by {}.", users.join(", ")),
                    };
                    let note = if can { format!("Full load {}.", a.2) } else { "Not carried, and this save cannot take a new kind of ammunition.".to_string() };
                    resp.on_hover_text(format!("{}: {} now. {used} {note}", a.1, l.edits.ammo[who][k]));
                }
            });
        }
    });
    // Healing items below: a pill per item carried, its icon with the amount next to it.
    let meds = l.save.meds(who);
    let on = l.edits.meds;
    let top = bar.bottom() + 18.0;
    if top + 60.0 > ammo_card.bottom() {
        return;
    }
    p.text(pos2(ax, top + 8.0), Align2::LEFT_CENTER, "Healing", semi(13.5), white(190));
    if meds.is_empty() {
        p.text(pos2(ax, top + 34.0), Align2::LEFT_CENTER, "None carried yet.", body(12.0), white(110));
        return;
    }
    let mut x = ax;
    for (name, have) in meds.iter() {
        let after = if on { (*have).max(MEDS_FULL) } else { *have };
        let raised = after > *have;
        let label = if raised { format!("{have} → {after}") } else { after.to_string() };
        let text = p.layout_no_wrap(label, semi(13.5), if raised { GREEN } else { TEXT });
        let pill = Rect::from_min_size(pos2(x, top + 20.0), vec2(16.0 + 22.0 + 8.0 + text.size().x + 16.0, 34.0));
        let resp = ui.interact(pill, Id::new(("med-pill", who, *name)), Sense::hover());
        p.rect_filled(pill, Rounding::same(17.0), if raised { alpha(GREEN, 24) } else { white(8) });
        p.rect_stroke(pill, Rounding::same(17.0), Stroke::new(1.0_f32, if raised { alpha(GREEN, 150) } else { white(30) }));
        if let Some(tex) = state.med_icon(ui.ctx(), name) {
            egui::Image::from_texture(&tex)
                .tint(if raised { GREEN } else { white(225) })
                .paint_at(ui, Rect::from_center_size(pos2(pill.left() + 16.0 + 11.0, pill.center().y), vec2(22.0, 22.0)));
        }
        p.galley(pos2(pill.left() + 16.0 + 22.0 + 8.0, pill.center().y - text.size().y / 2.0), text, TEXT);
        resp.on_hover_text(if raised {
            format!("{name}: {have} carried, {after} after saving.")
        } else {
            format!("{name}: {have} carried. The round pill button at the top fills both characters' meds to {MEDS_FULL}.")
        });
        x = pill.right() + 8.0;
    }
}

/// The catalog of weapons to add for a character: every weapon of `crate::weapons::STOCK`, as
/// picture cards. A card adds the weapon with its stock kit; its mods are chosen afterwards.
fn weapon_catalog(ui: &mut Ui, rect: Rect, l: &mut Loaded, state: &mut Armory, who: usize) {
    use crate::save::{joaat, NewWeapon};
    use crate::weapons::STOCK;
    let p = ui.painter().clone();
    card(&p, rect);
    let (x, w) = (rect.left() + 22.0, rect.width() - 44.0);
    p.text(pos2(x, rect.top() + 30.0), Align2::LEFT_CENTER, format!("Add weapons for {}", CHARACTERS[who]), semi(18.0), TEXT);
    // The cards start below the text, however many lines it wraps to.
    let text_h = paragraph(
        &p,
        pos2(x, rect.top() + 48.0),
        w - 320.0,
        "Each weapon comes with its stock kit; choose its mods after adding it. TRIAL: not yet seen with exactly this kit in a save the game wrote.",
        white(130),
    );
    let owned: Vec<u32> = l.save.weapons(who).iter().map(|w| w.spec).collect();
    let queued = |l: &Loaded, spec: u32| l.edits.new_weapons.iter().position(|n| n.character == who && n.spec == spec);
    let open: Vec<u32> = STOCK.iter().map(|s| joaat(s.0)).filter(|&spec| l.save.can_add_weapon(who, spec) && queued(l, spec).is_none()).collect();
    let done = Rect::from_min_size(pos2(rect.right() - 22.0 - 100.0, rect.top() + 12.0), vec2(100.0, 38.0));
    let all = Rect::from_min_size(pos2(done.left() - 10.0 - 140.0, rect.top() + 12.0), vec2(140.0, 38.0));
    if button(ui, Id::new(("weapon-catalog-all", who)), all, &format!("Add all ({})", open.len()), Kind::Secondary, !open.is_empty()) {
        for spec in &open {
            l.edits.new_weapons.push(NewWeapon { character: who, spec: *spec, mods: Vec::new() });
        }
    }
    if button(ui, Id::new(("weapon-catalog-done", who)), done, "Done", Kind::Primary, true) {
        state.catalog = false;
    }
    let grid = Rect::from_min_max(pos2(x, (rect.top() + 96.0).max(rect.top() + 48.0 + text_h + 16.0)), pos2(rect.right() - 12.0, rect.bottom() - 12.0));
    let card_w = 196.0;
    let columns = (((grid.width() - 12.0) + 12.0) / (card_w + 12.0)).floor().max(1.0) as usize;
    let mut toggle: Option<u32> = None;
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(grid), |ui| {
        egui::ScrollArea::vertical().id_salt(("weapon-catalog", who)).auto_shrink([false, false]).show(ui, |ui| {
            for chunk in STOCK.chunks(columns) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
                    for s in chunk {
                        let spec = joaat(s.0);
                        let have = owned.contains(&spec);
                        let added = queued(l, spec).is_some();
                        let can = l.save.can_add_weapon(who, spec);
                        let (cell, resp) = ui.allocate_exact_size(vec2(card_w, 158.0), if have || !can && !added { Sense::hover() } else { Sense::click() });
                        let resp = if have || !can && !added { resp } else { resp.on_hover_cursor(CursorIcon::PointingHand) };
                        let hov = ui.ctx().animate_bool(Id::new(("weapon-card", who, spec)), resp.hovered() && !have);
                        let accent = if added {
                            GREEN
                        } else if s.4 {
                            ORANGE
                        } else {
                            PURPLE
                        };
                        let cp = ui.painter().clone();
                        cp.rect_filled(cell, Rounding::same(14.0), mix(SURFACE_HI, white(20), hov * 0.5));
                        cp.rect_stroke(cell, Rounding::same(14.0), Stroke::new(1.0_f32, if added { alpha(GREEN, 200) } else { mix(white(22), accent, hov) }));
                        let pic = Rect::from_min_size(cell.left_top(), vec2(card_w, 100.0));
                        let top = Rounding { nw: 14.0, ne: 14.0, sw: 0.0, se: 0.0 };
                        weapon_picture(ui, pic, state.picture(ui.ctx(), Some(s.0)).as_ref(), accent, top, true);
                        // The card's edge again, over the picture, so hover and "added" still show all round.
                        cp.rect_stroke(cell, Rounding::same(14.0), Stroke::new(1.0_f32, if added { alpha(GREEN, 200) } else { mix(white(22), accent, hov) }));
                        let name = weapon_entry(spec).map_or(s.0, |e| e.1);
                        let title = cp.layout_no_wrap(name.to_string(), semi(13.5), if have { white(120) } else { TEXT });
                        clipped(&cp, cell.shrink(8.0)).galley(pos2(cell.left() + 10.0, pic.bottom() + 8.0), title, TEXT);
                        let status = if have {
                            "Already owned"
                        } else if added {
                            "Added  ·  click to remove"
                        } else if !can {
                            "Cannot be added here"
                        } else {
                            crate::weapons::kind(s.0).0
                        };
                        cp.text(pos2(cell.left() + 10.0, cell.bottom() - 16.0), Align2::LEFT_CENTER, status, body(11.5), if added { GREEN } else { white(115) });
                        if added {
                            badge(&cp, pos2(pic.right() - 6.0, pic.top() + 14.0), "ADDED", GREEN);
                        } else if !s.4 && !have {
                            badge(&cp, pos2(pic.right() - 6.0, pic.top() + 14.0), "TRIAL", PURPLE);
                        }
                        if resp.clicked() && !have {
                            toggle = Some(spec);
                        }
                    }
                });
                ui.add_space(12.0);
            }
        });
    });
    if let Some(spec) = toggle {
        match queued(l, spec) {
            Some(k) => {
                l.edits.new_weapons.remove(k);
                state.adding = None;
            }
            None if l.save.can_add_weapon(who, spec) => l.edits.new_weapons.push(NewWeapon { character: who, spec, mods: Vec::new() }),
            None => {}
        }
    }
}

/// What the Garage screen remembers between frames.
#[derive(Default)]
struct Garage {
    selected: usize,
    search: String,
    /// `--shot ... garage-models`: render with the model list open.
    preview_models: bool,
    /// The catalog of vehicles to add is open (`--shot ... garage-catalog` opens it too).
    catalog: bool,
    /// The kind of vehicle the catalog shows: an index into `CATALOG_GROUPS`.
    group: usize,
    catalog_search: String,
    /// The model whose special versions the catalog is showing, when it is.
    versions: Option<u32>,
    /// Another save whose vehicles the catalog is showing, when it is.
    donor: Option<Donor>,
    /// A vehicle without a record that is selected instead of an owned one: (true and its place
    /// among the vehicles being added, or false and its place among the ones not delivered yet).
    extra: Option<(bool, usize)>,
    /// Scroll the list to the selected vehicle once (after adding one from the catalog).
    reveal: bool,
    /// Models whose picture the credits file lists as coming from the GTA Wiki, read once.
    credited: Option<std::collections::HashSet<String>>,
    /// Model id -> picture from `assets/vehicles/<id>.(png|jpg)`, loaded on first use.
    pictures: std::collections::HashMap<&'static str, Option<egui::TextureHandle>>,
}

impl Garage {
    fn picture(&mut self, ctx: &egui::Context, id: Option<&'static str>) -> Option<egui::TextureHandle> {
        let id = id?;
        self.pictures
            .entry(id)
            .or_insert_with(|| {
                let (data, _) = find_asset(&format!("vehicles/{id}"), &["png", "jpg", "jpeg"])?;
                let mut img = image::load_from_memory(&data).ok()?.to_rgba8();
                if img.width() > 800 {
                    let h = (img.height() as f32 * 800.0 / img.width() as f32).round().max(1.0) as u32;
                    img = image::imageops::resize(&img, 800, h, image::imageops::FilterType::Triangle);
                }
                let color = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                Some(ctx.load_texture(format!("vehicle-{id}"), color, egui::TextureOptions::LINEAR))
            })
            .clone()
    }
}

/// A vehicle picture fitted inside `rect`, or the car outline when there is none.
fn vehicle_picture(ui: &Ui, rect: Rect, picture: Option<&egui::TextureHandle>, accent: Color32, round: f32) {
    let p = ui.painter();
    let back = Color32::from_rgb(15, 10, 26);
    p.rect_filled(rect, Rounding::same(round), back);
    match picture {
        Some(tex) => {
            // The picture cropped to fill the frame. A small frame shows just that; a large one
            // shows it dimmed, with the whole picture on top, so nothing of the car is cut off.
            let size = tex.size_vec2();
            let (ta, ra) = (size.x / size.y, rect.width() / rect.height());
            let uv = if ta > ra {
                let f = ra / ta;
                Rect::from_min_max(pos2((1.0 - f) / 2.0, 0.0), pos2((1.0 + f) / 2.0, 1.0))
            } else {
                let f = ta / ra;
                Rect::from_min_max(pos2(0.0, (1.0 - f) / 2.0), pos2(1.0, (1.0 + f) / 2.0))
            };
            let fill = egui::Image::from_texture(tex).uv(uv).rounding(Rounding::same(round));
            if rect.height() < 80.0 || (ta - ra).abs() < 0.12 {
                fill.paint_at(ui, rect);
            } else {
                fill.tint(Color32::from_gray(46)).paint_at(ui, rect);
                let scale = (rect.width() / size.x).min(rect.height() / size.y);
                egui::Image::from_texture(tex).paint_at(ui, Rect::from_center_size(rect.center(), size * scale));
            }
        }
        None => {
            glow(p, rect.center() + vec2(0.0, rect.height() * 0.2), rect.width() * 0.55, accent, 0.10);
            car_shape(p, rect.center(), (rect.height() / 44.0).min(rect.width() / 60.0), alpha(accent, 210), back);
        }
    }
    p.rect_stroke(rect, Rounding::same(round), Stroke::new(1.0_f32, white(16)));
}

/// Name and class of the model a vehicle is set to.
fn vehicle_label(info: &crate::save::VehicleInfo, model: u32, stored: u32) -> (String, &'static str, Option<&'static str>) {
    match vehicles::model(model).filter(|_| model != stored) {
        Some(m) => (m.name.to_string(), m.class, Some(m.id)),
        None => (info.name.clone(), info.class, info.id),
    }
}

/// Drop-down that picks a road vehicle model. Returns the chosen model hash.
fn model_picker(ui: &mut Ui, rect: Rect, id: Id, label: &str, search: &mut String) -> Option<u32> {
    let resp = ui.interact(rect, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let hov = ui.ctx().animate_bool(id.with("hover"), resp.hovered());
    let popup = id.with("popup");
    let open = ui.memory(|m| m.is_popup_open(popup));
    let p = ui.painter().clone();
    p.rect_filled(rect, Rounding::same(10.0), mix(Color32::from_rgb(15, 10, 26), SURFACE_HI, 0.5 * hov));
    p.rect_stroke(rect, Rounding::same(10.0), Stroke::new(1.0_f32, if open { ORANGE } else { white(30 + (20.0 * hov) as u8) }));
    let text = p.layout_no_wrap(label.to_owned(), semi(15.0), TEXT);
    p.with_clip_rect(rect.shrink2(vec2(14.0, 0.0)).with_max_x(rect.right() - 36.0)).galley(pos2(rect.left() + 14.0, rect.center().y - text.size().y / 2.0), text, TEXT);
    let c = pos2(rect.right() - 22.0, rect.center().y + if open { -1.0 } else { 1.0 });
    let dir = if open { -1.0 } else { 1.0 };
    let tick = Stroke::new(1.8_f32, white(170));
    p.line_segment([c + vec2(-5.0, -2.5 * dir), c + vec2(0.0, 2.5 * dir)], tick);
    p.line_segment([c + vec2(0.0, 2.5 * dir), c + vec2(5.0, -2.5 * dir)], tick);
    if resp.clicked() {
        search.clear();
        ui.memory_mut(|m| m.toggle_popup(popup));
    }

    let mut picked = None;
    let side = if rect.bottom() + 330.0 > ui.ctx().screen_rect().bottom() { egui::AboveOrBelow::Above } else { egui::AboveOrBelow::Below };
    egui::popup::popup_above_or_below_widget(ui, popup, &resp, side, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
        ui.set_min_width(rect.width() - 14.0);
        ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
        let find = ui.add(egui::TextEdit::singleline(search).hint_text("Search models").font(body(14.0)).desired_width(f32::INFINITY).margin(vec2(10.0, 8.0)));
        if resp.clicked() {
            find.request_focus();
        }
        ui.add_space(6.0);
        let needle = search.trim().to_lowercase();
        let mut list: Vec<&vehicles::Model> = vehicles::MODELS
            .iter()
            .filter(|m| m.road)
            .filter(|m| needle.is_empty() || m.name.to_lowercase().contains(&needle) || m.id.contains(&needle) || m.class.to_lowercase().contains(&needle))
            .collect();
        list.sort_by_key(|m| m.name.trim_start_matches(|c: char| !c.is_alphabetic()).to_lowercase());
        if list.is_empty() {
            ui.add_space(8.0);
            ui.label(egui::RichText::new("No model matches that search.").font(body(13.5)).color(white(130)));
            ui.add_space(8.0);
        }
        egui::ScrollArea::vertical().max_height(250.0).show_rows(ui, 32.0, list.len(), |ui, range| {
            for m in &list[range] {
                let (row, r) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
                let r = r.on_hover_cursor(CursorIcon::PointingHand);
                let rp = ui.painter();
                let current = m.name == label;
                if r.hovered() || current {
                    rp.rect_filled(row, Rounding::same(7.0), if r.hovered() { alpha(ORANGE, 46) } else { white(14) });
                }
                rp.text(pos2(row.left() + 10.0, row.center().y), Align2::LEFT_CENTER, m.name, semi(14.0), TEXT);
                rp.text(pos2(row.right() - 10.0, row.center().y), Align2::RIGHT_CENTER, m.class, body(12.5), white(120));
                if r.clicked() {
                    picked = Some(m.hash);
                }
            }
        });
    });
    if picked.is_some() {
        ui.memory_mut(|m| m.close_popup());
    }
    picked
}

/// A round button of radius `r` with an import sign (an arrow coming down into a tray), centred
/// on `c`. It is drawn like the buttons it stands beside.
fn import_button(ui: &Ui, id: Id, c: Pos2, r: f32, hint: &str) -> bool {
    let resp = ui.interact(Rect::from_center_size(c, vec2(2.0 * r, 2.0 * r)), id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(hint);
    let hov = ui.ctx().animate_bool(id.with("hover"), resp.hovered());
    let p = ui.painter();
    p.circle_filled(c, r, mix(SURFACE_HI, white(60), 0.35 * hov));
    p.circle_stroke(c, r, Stroke::new(1.0_f32, mix(white(30), ORANGE, hov)));
    let k = r / 19.0 * 0.82;
    let stroke = Stroke::new(1.7_f32, mix(TEXT, ORANGE, hov));
    let tip = c + vec2(0.0, 2.5) * k;
    p.line_segment([c + vec2(0.0, -8.5) * k, tip], stroke);
    p.line_segment([tip + vec2(-4.5, -4.5) * k, tip], stroke);
    p.line_segment([tip + vec2(4.5, -4.5) * k, tip], stroke);
    p.add(egui::Shape::line(vec![c + vec2(-8.0, 2.0) * k, c + vec2(-8.0, 8.0) * k, c + vec2(8.0, 8.0) * k, c + vec2(8.0, 2.0) * k], stroke));
    resp.clicked()
}

/// A search box drawn like the buttons beside it: a magnifying glass, then what is typed.
fn search_field(ui: &mut Ui, field: Rect, text: &mut String, hint: &str) {
    let id = Id::new(("search-field", hint));
    let focused = ui.memory(|m| m.has_focus(id));
    // A click anywhere in the box, the glass included, puts the cursor in it.
    let around = ui.interact(field, id.with("box"), Sense::click()).on_hover_cursor(CursorIcon::Text);
    if around.clicked() {
        ui.memory_mut(|m| m.request_focus(id));
    }
    let p = ui.painter().clone();
    p.rect_filled(field, Rounding::same(11.0), Color32::from_rgb(15, 10, 26));
    p.rect_stroke(field, Rounding::same(11.0), Stroke::new(1.0_f32, if focused { alpha(ORANGE, 190) } else { white(30) }));
    let glass = pos2(field.left() + 19.0, field.center().y - 1.0);
    let stroke = Stroke::new(1.6_f32, if focused { TEXT } else { white(130) });
    p.circle_stroke(glass, 5.0, stroke);
    p.line_segment([glass + vec2(3.7, 3.7), glass + vec2(7.6, 7.6)], stroke);
    let area = Rect::from_min_max(pos2(field.left() + 36.0, field.top() + 2.0), pos2(field.right() - 12.0, field.bottom() - 2.0));
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(area), |ui| {
        ui.add_sized(
            area.size(),
            egui::TextEdit::singleline(text).id(id).frame(false).margin(egui::Margin::ZERO).vertical_align(egui::Align::Center).hint_text(hint).font(body(14.0)),
        );
    });
}

/// A round button with a plus sign, centred on `c`. Returns true when clicked.
fn plus_button(ui: &Ui, id: Id, c: Pos2, hint: &str) -> bool {
    let r = 23.0;
    let resp = ui.interact(Rect::from_center_size(c, vec2(2.0 * r, 2.0 * r)), id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(hint);
    let hov = ui.ctx().animate_bool(id.with("hover"), resp.hovered());
    let p = ui.painter();
    glow(p, c, r * (2.0 + 0.5 * hov), PINK, 0.10 + 0.10 * hov);
    p.circle_filled(c, r + hov, mix(PINK, ORANGE, 0.35 + 0.35 * hov));
    let arm = 9.0 + hov;
    let stroke = Stroke::new(2.6_f32, INK);
    p.line_segment([c - vec2(arm, 0.0), c + vec2(arm, 0.0)], stroke);
    p.line_segment([c - vec2(0.0, arm), c + vec2(0.0, arm)], stroke);
    resp.clicked()
}

/// The kinds of vehicle the catalog can be narrowed to, with the classes each one covers.
const CATALOG_GROUPS: [(&str, &[&str]); 8] = [
    ("All", &[]),
    ("Cars", &["Sports classic", "Sports", "Sedan", "SUV", "Super", "Coupe", "Muscle", "Compact", "Pickup", "Off-road", "Van"]),
    ("Bikes", &["Motorcycle", "Bicycle"]),
    ("Aircraft", &["Plane", "Helicopter"]),
    ("Emergency", &["Emergency"]),
    ("Military", &["Military"]),
    ("Work", &["Industrial", "Utility", "Commercial", "Service"]),
    // Police vehicles: the game's own police builds first, then the conversions of civilian cars,
    // which are built on a guess. Not a class of its own: see `catalog`.
    ("Police", &["Police"]),
];

/// The catalog: every vehicle that can be added, as picture cards over the Garage screen. A click
/// on a card adds that vehicle as it comes; a livery or kit known for the model has its own button.
fn catalog(ui: &mut Ui, l: &mut Loaded, state: &mut Garage, room: usize) {
    let ctx = ui.ctx().clone();
    let screen = ctx.screen_rect();
    let panel = Rect::from_center_size(screen.center(), vec2((screen.width() - 120.0).min(1120.0), screen.height() - 110.0));
    let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    egui::Area::new(Id::new("vehicle-catalog")).order(egui::Order::Foreground).fixed_pos(screen.min).show(&ctx, |ui| {
        // Everything behind the catalog is dimmed and takes no clicks; a click there closes it.
        let back = ui.interact(screen, Id::new("vehicle-catalog-back"), Sense::click());
        ui.painter().rect_filled(screen, Rounding::ZERO, Color32::from_black_alpha(190));
        let p = ui.painter().clone();
        p.rect_filled(panel, Rounding::same(20.0), SURFACE);
        p.rect_stroke(panel, Rounding::same(20.0), Stroke::new(1.0_f32, white(26)));
        // Clicks on the panel itself are not clicks on the backdrop.
        let inside = ui.interact(panel, Id::new("vehicle-catalog-panel"), Sense::click());
        close |= back.clicked() && !inside.hovered();

        let pad = 26.0;
        let (x, w) = (panel.left() + pad, panel.width() - 2.0 * pad);
        // The header is one row on one centre line: the title on the left; on the right the search
        // box with the import button beside it, then Done, all three of one height.
        let (mid, tall) = (panel.top() + 40.0, 38.0);
        p.text(pos2(x, mid - 1.0), Align2::LEFT_CENTER, "Add a vehicle", light(28.0), TEXT);
        let left = match room {
            0 => "The vehicle list is full.".to_string(),
            1 => "Room for 1 more.".to_string(),
            n => format!("Room for {n} more."),
        };
        p.text(
            pos2(x + 1.0, panel.top() + 73.0),
            Align2::LEFT_CENTER,
            format!("{left} Click a vehicle to add it. In the game, order it from the phone and let it arrive before ordering the next."),
            body(13.0),
            white(120),
        );
        let done = Rect::from_min_size(pos2(x + w - 96.0, mid - tall / 2.0), vec2(96.0, tall));
        if button(ui, Id::new("vehicle-catalog-done"), done, "Done", Kind::Secondary, true) {
            close = true;
        }
        let import_at = pos2(done.left() - 10.0 - tall / 2.0, mid);
        let find = Rect::from_min_max(pos2(import_at.x - tall / 2.0 - 10.0 - 290.0, mid - tall / 2.0), pos2(import_at.x - tall / 2.0 - 10.0, mid + tall / 2.0));
        search_field(ui, find, &mut state.catalog_search, "Search vehicles");

        // Another save to copy a vehicle from. Its vehicles take the place of the grid.
        if import_button(ui, Id::new("vehicle-catalog-donor"), import_at, tall / 2.0, "Import a vehicle from another save") {
            let mut dialog = rfd::FileDialog::new().set_title("Select the SARC file of the save to copy a vehicle from");
            if let Some(folder) = l.path.parent() {
                dialog = dialog.set_directory(folder);
            }
            if let Some(path) = dialog.pick_file() {
                state.donor = Some(load_donor(&path));
                state.versions = None;
            }
        }
        if state.donor.is_some() {
            let list = Rect::from_min_max(pos2(x, panel.top() + 92.0), pos2(x + w, panel.bottom() - 18.0));
            donor_list(ui, &p, l, state, room, list);
            return;
        }

        // A model's special versions take the place of the grid while they are open.
        if let Some(hash) = state.versions {
            let list = Rect::from_min_max(pos2(x, panel.top() + 92.0), pos2(x + w, panel.bottom() - 18.0));
            versions(ui, &p, l, state, hash, room, list);
            return;
        }

        // Kinds of vehicle
        let mut cx = x;
        let cy = panel.top() + 108.0;
        for (g, (name, _)) in CATALOG_GROUPS.iter().enumerate() {
            let text = p.layout_no_wrap(name.to_string(), semi(13.0), TEXT);
            let chip = Rect::from_min_size(pos2(cx, cy - 16.0), vec2(text.size().x + 28.0, 32.0));
            let resp = ui.interact(chip, Id::new(("vehicle-catalog-group", g)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let on = state.group == g;
            p.rect_filled(
                chip,
                Rounding::same(16.0),
                if on {
                    alpha(ORANGE, 46)
                } else if resp.hovered() {
                    white(18)
                } else {
                    white(8)
                },
            );
            p.rect_stroke(chip, Rounding::same(16.0), Stroke::new(1.0_f32, if on { alpha(ORANGE, 200) } else { white(24) }));
            p.galley(pos2(chip.left() + 14.0, chip.center().y - text.size().y / 2.0), text, if on { ORANGE } else { TEXT });
            if resp.clicked() {
                state.group = g;
            }
            cx = chip.right() + 8.0;
        }

        let needle = state.catalog_search.trim().to_lowercase();
        let classes = CATALOG_GROUPS[state.group.min(CATALOG_GROUPS.len() - 1)].1;
        let police = classes == ["Police"];
        if police {
            p.text(pos2(panel.right() - pad, cy), Align2::RIGHT_CENTER, "A conversion has the civilian parts: expect a plain car.", body(12.5), white(130));
        }
        let mut list: Vec<&vehicles::Model> = vehicles::MODELS
            .iter()
            .filter(|m| m.addable())
            .filter(|m| match (police, classes.is_empty()) {
                // Police: the vehicles that are police as they come, and every car with a police
                // conversion.
                (true, _) => m.police_built() || l.save.looks(m.hash).iter().any(|look| look.0.service().is_some()),
                (false, true) => m.class != "Police",
                (false, false) => classes.contains(&m.class),
            })
            .filter(|m| needle.is_empty() || m.name.to_lowercase().contains(&needle) || m.id.contains(&needle) || m.class.to_lowercase().contains(&needle))
            .collect();
        // By name; on the Police tab the game's own police builds come before the conversions.
        list.sort_by_key(|m| (police && !m.police_built() && !crate::save::police_known(m.hash), m.name.trim_start_matches(|c: char| !c.is_alphabetic()).to_lowercase()));

        let grid = Rect::from_min_max(pos2(x, cy + 30.0), pos2(x + w, panel.bottom() - 18.0));
        if list.is_empty() {
            p.text(grid.center(), Align2::CENTER_CENTER, "No vehicle matches that search.", body(14.0), white(130));
            return;
        }
        let gap = 14.0;
        let columns = (((grid.width() - 12.0 + gap) / (196.0 + gap)).floor() as usize).max(1);
        let card_w = (grid.width() - 12.0 - gap * (columns as f32 - 1.0)) / columns as f32;
        let card_h = card_w * 0.56 + 62.0;
        let rows = list.len().div_ceil(columns);
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(grid), |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, gap);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, card_h, rows, |ui, range| {
                for row in range {
                    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width() - 12.0, card_h), Sense::hover());
                    for (c, m) in list[row * columns..].iter().take(columns).enumerate() {
                        let card = Rect::from_min_size(pos2(line.left() + c as f32 * (card_w + gap), line.top()), vec2(card_w, card_h));
                        let id = Id::new(("vehicle-card", m.hash));
                        let resp = ui.interact(card, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                        let hov = ui.ctx().animate_bool(id.with("hover"), resp.hovered());
                        let rp = ui.painter().clone();
                        rp.rect_filled(card, Rounding::same(14.0), mix(Color32::from_rgb(15, 10, 26), SURFACE_HI, hov));
                        rp.rect_stroke(card, Rounding::same(14.0), Stroke::new(1.0_f32, mix(white(22), ORANGE, hov)));
                        let photo = Rect::from_min_size(card.min + vec2(8.0, 8.0), vec2(card_w - 16.0, card_w * 0.56 - 8.0));
                        // The police build's own picture when there is one, else the plain vehicle's.
                        // The police car's own picture when there is one, else the civilian car's.
                        let own = if police {
                            vehicles::SERVICE
                                .iter()
                                .find(|s| s.1 == "police" && (s.0 == m.id || m.id.strip_suffix("_police") == Some(s.0)))
                                .and_then(|s| state.picture(&ctx, Some(s.2)))
                        } else {
                            None
                        };
                        let picture = own.or_else(|| state.picture(&ctx, Some(m.id)));
                        vehicle_picture(ui, photo, picture.as_ref(), if police { CYAN } else { ORANGE }, 9.0);
                        // The police version a click adds: the conversion, or for a known police
                        // build the markings it was read with. The others are chosen once it is added.
                        let build = if police && !m.police_built() { l.save.looks(m.hash).first().map(|look| look.0) } else { None };
                        let count = l.edits.added.iter().filter(|v| v.model == m.hash && (!police || v.look.is_some())).count();
                        if count > 0 {
                            badge(&rp, pos2(photo.right() - 8.0, photo.top() + 16.0), &format!("ADDED {count}"), GREEN);
                        }
                        let shown = if build.is_some() { format!("{} (police)", m.name) } else { m.name.to_string() };
                        let title = rp.layout_no_wrap(shown, semi(14.0), TEXT);
                        clipped(&rp, card.shrink2(vec2(12.0, 0.0))).galley(pos2(card.left() + 12.0, photo.bottom() + 9.0), title, TEXT);
                        // A shared car that is one of the game's special versions says which, in place of its class.
                        let named = if police { m.name.to_string() } else { crate::save::new_vehicle_name(&crate::save::NewVehicle { model: m.hash, look: None, saved: None }) };
                        let under = rp.layout_no_wrap(if named != m.name { named } else { m.class.to_string() }, body(12.0), white(120));
                        clipped(&rp, card.with_max_x(card.right() - 84.0)).galley(pos2(card.left() + 12.0, card.bottom() - 17.0 - under.size().y / 2.0), under, white(120));
                        // Special versions of this model open in a list of their own.
                        let mut on_look = false;
                        let special = if police { 0 } else { l.save.looks(m.hash).len() };
                        if special > 0 {
                            let text = rp.layout_no_wrap(format!("{special} special"), semi(11.5), TEXT);
                            let pill = Rect::from_min_size(pos2(card.right() - 10.0 - text.size().x - 16.0, card.bottom() - 29.0), vec2(text.size().x + 16.0, 24.0));
                            let pr = ui.interact(pill, id.with("versions"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(
                                if crate::builds::specials(m.hash).next().is_some() {
                                    "Special versions of this vehicle can be built: one of the game's own special versions, read from a save, and any police version."
                                } else if crate::save::police_known(m.hash) {
                                    "Special versions of this vehicle can be built: the game's own police build of it, in the markings of each department."
                                } else {
                                    "A special version of this vehicle can be built: its police conversion."
                                },
                            );
                            on_look = pr.hovered();
                            rp.rect_filled(pill, Rounding::same(12.0), if pr.hovered() { alpha(CYAN, 70) } else { alpha(CYAN, 28) });
                            rp.rect_stroke(pill, Rounding::same(12.0), Stroke::new(1.0_f32, alpha(CYAN, 170)));
                            rp.galley(pos2(pill.left() + 8.0, pill.center().y - text.size().y / 2.0), text, CYAN);
                            if pr.clicked() {
                                state.versions = Some(m.hash);
                            }
                        }
                        // One of each: a model the save has, or one already picked, is not added again.
                        let owned = l.save.owns_model(m.hash);
                        let picked = l.edits.added.iter().any(|v| listed_as(v) == m.hash);
                        if owned {
                            rp.rect_filled(card, Rounding::same(14.0), Color32::from_black_alpha(120));
                            badge(&rp, pos2(photo.right() - 8.0, photo.top() + 16.0), "OWNED", white(190));
                        }
                        let trial = build.is_some() || crate::builds::find(m.hash).is_some_and(|b| !b.sure);
                        // A police build with the game's own police parts is a trial, not a guess.
                        let real = build.is_some() && crate::save::police_known(m.hash);
                        if trial && !owned {
                            let about = if real {
                                "TRIAL"
                            } else if build.is_some() {
                                "CONVERSION"
                            } else if crate::builds::find(m.hash).is_some_and(|b| b.air) {
                                "AIRCRAFT"
                            } else if crate::builds::find(m.hash).is_some_and(|b| b.donor) {
                                "SHARED"
                            } else {
                                "TRIAL"
                            };
                            badge(
                                &rp,
                                pos2(card.right() - 10.0, card.bottom() - 17.0),
                                about,
                                if about == "CONVERSION" {
                                    ORANGE
                                } else if about == "SHARED" {
                                    PURPLE
                                } else {
                                    CYAN
                                },
                            );
                        }
                        if resp.clicked() && !on_look && room > 0 && !owned && !picked {
                            l.edits.added.push(crate::save::NewVehicle { model: m.hash, look: build, saved: None });
                            state.extra = Some((true, l.edits.added.len() - 1));
                            state.reveal = true;
                        }
                    }
                }
            });
        });
    });
    if close {
        state.catalog = false;
    }
}

/// The right-hand panel for a vehicle that has no record yet: one being added now, whose version
/// can still be chosen and which can be taken off again, or one already on the list and waiting
/// to be delivered.
#[allow(clippy::too_many_arguments)]
fn extra_vehicle(ui: &mut Ui, p: &Painter, detail: Rect, l: &mut Loaded, state: &mut Garage, new: bool, at: usize, pending: &[crate::save::PendingVehicle]) {
    use crate::save::Look;
    card(p, detail);
    let ctx = ui.ctx().clone();
    let pad = 18.0;
    let (x, w) = (detail.left() + pad, detail.width() - 2.0 * pad);
    let accent = if new { GREEN } else { PURPLE };
    // A vehicle copied from another save keeps the name it had there.
    let copy = if new { l.edits.added[at].saved.clone() } else { None };
    let model = if new {
        copy.as_ref().and_then(|c| c.base()).or_else(|| vehicles::model(l.edits.added[at].model))
    } else {
        pending[at].id.and_then(|id| vehicles::MODELS.iter().find(|m| m.id == id))
    };
    let look = if new { l.edits.added[at].look } else { None };
    let (name, class, id) = match (new, model) {
        (true, Some(m)) => (crate::save::new_vehicle_name(&l.edits.added[at]), m.class, Some(m.id)),
        (true, None) => ("Unknown model".to_string(), "Vehicle", None),
        (false, _) => (pending[at].name.clone(), pending[at].class, pending[at].id),
    };
    let photo = Rect::from_min_max(pos2(x, detail.top() + pad), pos2(x + w, detail.top() + pad + (detail.height() * 0.40).clamp(110.0, 300.0)));
    // A service build shows its own picture when there is one.
    let own = match (look.and_then(Look::service), id) {
        (Some(kind), Some(id)) => vehicles::SERVICE.iter().find(|s| s.0 == id && s.1 == kind).and_then(|s| state.picture(&ctx, Some(s.2))),
        _ => None,
    };
    let picture = own.or_else(|| state.picture(&ctx, id));
    vehicle_picture(ui, photo, picture.as_ref(), accent, 12.0);
    let mut y = photo.bottom() + 14.0;
    let title = p.layout_no_wrap(name, light(26.0), TEXT);
    car_shape(p, pos2(x + 17.0, y + 15.0), 1.2, accent, SURFACE);
    p.with_clip_rect(Rect::from_min_max(pos2(x, y - 4.0), pos2(x + w - 110.0, y + 42.0))).galley(pos2(x + 44.0, y - 3.0), title, TEXT);
    badge(p, pos2(x + w, y + 14.0), if new { "NEW" } else { "NO VEHICLE" }, accent);
    y += 34.0;
    let status = if new { "Added when you save, then ordered from the phone" } else { "A row without a vehicle" };
    p.text(pos2(x, y + 8.0), Align2::LEFT_CENTER, format!("{class}  ·  {status}"), body(13.0), white(130));
    y += 30.0;
    if !new {
        let guid = l.save.pending_guid(at);
        let leaving = guid.is_some_and(|g| l.edits.removed.contains(&g));
        let text = if leaving {
            "This entry is taken off the vehicle list when you save. Nothing else changes."
        } else {
            "This entry has no vehicle behind it, so the game cannot deliver it. Either the game granted it and has not built it yet, or an earlier version of this tool added it. Remove takes it off the list."
        };
        paragraph(p, pos2(x, y), w, text, if leaving { RED } else { white(120) });
        if let Some(g) = guid {
            let spot = Rect::from_min_size(pos2(x + w - 112.0, photo.bottom() - 46.0), vec2(100.0, 34.0));
            if button(ui, Id::new(("pending-remove", at)), spot, if leaving { "Keep" } else { "Remove" }, Kind::Secondary, true) {
                if leaving {
                    l.edits.removed.retain(|x| *x != g);
                } else {
                    l.edits.removed.push(g);
                }
            }
        }
        return;
    }
    // Remove sits on the picture, as Undo model does for an owned vehicle.
    if button(ui, Id::new(("vehicle-remove", at)), Rect::from_min_size(pos2(x + w - 112.0, photo.bottom() - 46.0), vec2(100.0, 34.0)), "Remove", Kind::Secondary, true) {
        l.edits.added.remove(at);
        state.extra = None;
        return;
    }
    let Some(model) = model else { return };
    if let Some(copy) = &copy {
        let note = format!(
            "Copied from another save ({}). It is added as the game stored it there, with its parts and what is fitted to it, and it gets a new plate. Experimental: order it from the phone, and let it arrive before ordering the next one. If it does not arrive, load the save here again, select it and remove it.",
            copy.about().replace("  ·  ", ", ")
        );
        paragraph(p, pos2(x, y), w, &note, white(130));
        return;
    }
    // An aircraft is listed on the phone under a made-up name; a trial build is said to be one.
    let phone = l.save.phone_names(&l.edits.added).get(at).cloned().flatten();
    let trial = crate::builds::find(model.hash).is_some_and(|b| !b.sure);
    let note = match (phone, trial) {
        (Some(name), _) => format!("The phone lists this aircraft as \"{name}\". Order it somewhere wide open: it is dropped on the nearest road."),
        (None, _) if matches!(look, Some(Look::Police(_))) => "The parts come from one street patrol car. Each department choice sets the paint, and the no-roof-bar choice also removes the light bar. Not confirmed in the game yet: listed under the police car's own name it did not show up there at all.".to_string(),
        (None, _) if look.and_then(Look::service) == Some("police") && crate::save::police_known(model.hash) => "The game's own police build of this vehicle: the siren bar, the police parts and the markings of a patrol car the game put on the street, as read from a save. A trial build: order it from the phone, and if it does not arrive, load the save here again, select it and remove it.".to_string(),
        (None, _) if look == Some(Look::PoliceParts) => "TRIAL: the parts of the game's own police build (markings, light bar) on the normal car, so the game should not treat it as a police vehicle. Order it, then check its look, the lights and siren, a gas station and a mod shop, and save.".to_string(),
        (None, _) if look == Some(Look::Equipped) => "A police conversion with police parts: this vehicle's civilian build under the game's police spec, plus the five police parts that the game's own Police Montagne and patrol Buffalo share (the roof light bar is one of them). Untried on this model: the game may fit them, leave them off, or not deliver the car. If it does not arrive, load the save here again, select it and remove it.".to_string(),
        (None, _) if look.and_then(Look::service) == Some("police") => "A police conversion: this vehicle's civilian build under the game's police spec. Its own police parts (siren bar, partition, markings) are not known. Tried in the game with the Stanier G2 and the '07 Buffalo: both were delivered and kept, and the game added no police parts, so expect a plain car. If it does not arrive, load the save here again, select it and remove it.".to_string(),
        (None, _) if model.id == "riot" => "The armoured truck of the game's SWAT units, built with the game's own police parts, siren bar included. A trial build: heavy and emergency vehicles are built the same way as cars, but fewer of them have been tried in the game.".to_string(),
        (None, _) if model.id == "montagne_police" => "The game's own police build of this vehicle: the siren bar, the cargo partition, the bull bar and the service rims are part of it. Tried in the game: it arrives as a police car, and its siren and lights work.".to_string(),
        (None, _) if model.police_built() => "The game's own police build of this vehicle, police parts included. A trial build: fewer emergency vehicles have been tried in the game than cars.".to_string(),
        (None, _) if crate::builds::find(model.hash).is_some_and(|b| b.donor) => {
            let named = crate::save::new_vehicle_name(&l.edits.added[at]);
            let what = if named != model.name {
                format!("It is the {named}, one of the game's special versions of the {}.", model.name)
            } else {
                "It comes as that player had it, so it may carry a paint job and mod shop parts.".to_string()
            };
            format!("Built as a car another player shared with an open community library: no stock build of this model is public. {what} A trial build: order it from the phone, and if it does not arrive, load the save here again, select it and remove it.")
        }
        (None, true) => "A trial build: heavy and emergency vehicles are built the same way as cars, but fewer of them have been tried in the game.".to_string(),
        (None, false) => "Built with its stock parts and a full tank. Order it from the phone, and let it arrive before ordering the next one.".to_string(),
    };
    // A police build of a model whose police item the game is not known to list goes on the
    // list as the civilian car, and is built from its police record when it is delivered.
    let as_civilian = look.and_then(Look::service) == Some("police") && !crate::save::POLICE_ITEM_SEEN.contains(&model.id);
    let note = if as_civilian { format!("{note} On the phone, look for it under the name of the plain {}: that is how it is listed.", model.name) } else { note };
    y += paragraph(p, pos2(x, y), w, &note, white(130)) + 12.0;
    // The version: the plain vehicle, or one of its special versions.
    let mut options: Vec<(Option<Look>, String, String)> = vec![(None, "Standard".to_string(), "The vehicle as it comes.".to_string())];
    options.extend(l.save.looks(model.hash).into_iter().map(|(look, name, text)| (Some(look), name, text)));
    p.text(pos2(x, y + 6.0), Align2::LEFT_CENTER, "Version", body(12.0), white(120));
    if options.len() == 1 {
        p.text(pos2(x + 62.0, y + 6.0), Align2::LEFT_CENTER, "No special version of this vehicle can be built.", body(12.0), white(90));
    }
    let list = Rect::from_min_max(pos2(x, y + 20.0), pos2(x + w, detail.bottom() - 12.0));
    let mut pick = None;
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(list), |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 6.0);
        egui::ScrollArea::vertical().id_salt(("vehicle-version-list", at)).auto_shrink([false, false]).show(ui, |ui| {
            for (n, (option, name, text)) in options.iter().enumerate() {
                let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 12.0, 50.0), Sense::click());
                let resp = resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(text.as_str());
                let hov = ui.ctx().animate_bool(Id::new(("vehicle-version-row", at, n)), resp.hovered());
                let on = *option == look;
                let rp = ui.painter().clone();
                rp.rect_filled(row, Rounding::same(11.0), if on { alpha(GREEN, 26) } else { mix(Color32::from_rgb(15, 10, 26), SURFACE_HI, hov) });
                rp.rect_stroke(row, Rounding::same(11.0), Stroke::new(1.0_f32, if on { alpha(GREEN, 190) } else { mix(white(22), ORANGE, hov) }));
                // A radio dot.
                let dot = pos2(row.left() + 20.0, row.center().y);
                rp.circle_stroke(dot, 7.0, Stroke::new(1.5_f32, if on { GREEN } else { white(90) }));
                if on {
                    rp.circle_filled(dot, 3.6, GREEN);
                }
                let tag = match option {
                    None => "",
                    Some(Look::Preset(_)) => "PRESET",
                    Some(Look::Livery(_)) => "LIVERY",
                    Some(Look::Kit(_)) => "KIT",
                    Some(Look::Service("police") | Look::Police(_) | Look::Equipped) => "POLICE",
                    Some(Look::Service(_)) => "SERVICE",
                    Some(Look::PoliceParts) => "TRIAL",
                };
                let right = row.right() - if tag.is_empty() { 12.0 } else { 86.0 };
                let title = rp.layout_no_wrap(name.clone(), semi(14.0), TEXT);
                clipped(&rp, row.with_max_x(right)).galley(pos2(row.left() + 40.0, row.center().y - 17.0), title, TEXT);
                let about = rp.layout_no_wrap(text.clone(), body(11.5), white(120));
                clipped(&rp, row.with_max_x(right)).galley(pos2(row.left() + 40.0, row.center().y + 3.0), about, white(120));
                if !tag.is_empty() {
                    badge(&rp, pos2(row.right() - 12.0, row.center().y), tag, if on { GREEN } else { CYAN });
                }
                if resp.clicked() {
                    pick = Some(*option);
                }
            }
        });
    });
    if let Some(option) = pick {
        l.edits.added[at].look = option;
    }
}

/// The model a vehicle being added is listed under: a copied body variant counts as its base model.
fn listed_as(v: &crate::save::NewVehicle) -> u32 {
    v.saved.as_ref().and_then(|s| s.base()).map_or(v.model, |m| m.hash)
}

/// Another save opened to copy vehicles from.
struct Donor {
    file: String,
    builds: Vec<std::sync::Arc<crate::save::SavedBuild>>,
    /// Vehicles of that save that cannot be copied as they are stored there.
    left_out: usize,
    problem: Option<String>,
}

/// Read the vehicles that can be copied out of another save. That save is only read.
fn load_donor(path: &Path) -> Donor {
    let read = || -> Result<(Vec<std::sync::Arc<crate::save::SavedBuild>>, usize), String> {
        if let Some(problem) = not_a_save(path) {
            return Err(problem);
        }
        let raw = std::fs::read(path).map_err(|e| format!("Could not read {}: {e}", file_name(path)))?;
        let save = Save::parse(open_save(path, &raw)?.jsav)?;
        let builds = save.saved_builds()?;
        let left_out = save.vehicles().len().saturating_sub(builds.len());
        Ok((builds.into_iter().map(std::sync::Arc::new).collect(), left_out))
    };
    match read() {
        Ok((builds, left_out)) => Donor { file: file_name(path), builds, left_out, problem: None },
        Err(problem) => Donor { file: file_name(path), builds: Vec::new(), left_out: 0, problem: Some(problem) },
    }
}

/// The vehicles of another save, inside the catalog. Each is copied as the game stored it there:
/// the parts in its record and what is fitted to it, which is all a special version or a car from
/// a mod shop is. A click on a row adds it.
fn donor_list(ui: &mut Ui, p: &Painter, l: &mut Loaded, state: &mut Garage, room: usize, area: Rect) {
    let ctx = ui.ctx().clone();
    if button(ui, Id::new("vehicle-donor-back"), Rect::from_min_size(area.left_top(), vec2(96.0, 36.0)), "Back", Kind::Secondary, true) {
        state.donor = None;
        return;
    }
    let Some(donor) = &state.donor else { return };
    let (mut builds, file, left_out, problem) = (donor.builds.clone(), donor.file.clone(), donor.left_out, donor.problem.clone());
    p.text(pos2(area.left() + 114.0, area.top() + 10.0), Align2::LEFT_CENTER, format!("Vehicles in {file}"), semi(17.0), TEXT);
    let list = Rect::from_min_max(pos2(area.left(), area.top() + 52.0), area.max);
    if let Some(problem) = problem {
        p.text(pos2(area.left() + 114.0, area.top() + 29.0), Align2::LEFT_CENTER, "That file could not be used.", body(12.0), RED);
        paragraph(p, list.left_top() + vec2(2.0, 8.0), list.width() - 4.0, &problem, white(150));
        return;
    }
    let stored = "A vehicle is copied as it stands in a garage: store it in the game, save, and open that save here.";
    let about = match (builds.len(), left_out) {
        (0, _) => format!("No vehicle in that save can be copied. {stored}"),
        (_, 0) => "A copy is the vehicle as the game stored it: its parts and what is fitted to it, with a new plate. Experimental.".to_string(),
        (_, n) => format!("Each is copied as the game stored it, with a new plate. Experimental. {n} left out: in use, a boat or an aircraft."),
    };
    p.text(pos2(area.left() + 114.0, area.top() + 29.0), Align2::LEFT_CENTER, about, body(12.0), white(120));
    // The search box narrows this list as it does the catalog.
    let needle = state.catalog_search.trim().to_lowercase();
    builds.retain(|b| needle.is_empty() || b.name().to_lowercase().contains(&needle) || b.about().to_lowercase().contains(&needle));
    if builds.is_empty() && !needle.is_empty() {
        p.text(list.center(), Align2::CENTER_CENTER, "No vehicle in that save matches the search.", body(14.0), white(130));
        return;
    }
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(list), |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 8.0);
        egui::ScrollArea::vertical().id_salt("vehicle-donor-list").auto_shrink([false, false]).show(ui, |ui| {
            for (n, build) in builds.iter().enumerate() {
                let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 12.0, 72.0), Sense::click());
                let base = build.base();
                let added = l.edits.added.iter().any(|v| v.saved.as_ref().is_some_and(|s| std::sync::Arc::ptr_eq(s, build)));
                let owned = l.save.copy_blocked(build).is_some();
                let picked = !added && base.is_some_and(|m| l.edits.added.iter().any(|v| listed_as(v) == m.hash));
                let free = !added && !owned && !picked && room > 0;
                let resp = if free { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp };
                let _ = n;
                let hov = ui.ctx().animate_bool(Id::new(("vehicle-donor", std::sync::Arc::as_ptr(build) as usize)), free && resp.hovered());
                let rp = ui.painter().clone();
                rp.rect_filled(row, Rounding::same(12.0), mix(Color32::from_rgb(15, 10, 26), SURFACE_HI, hov));
                rp.rect_stroke(row, Rounding::same(12.0), Stroke::new(1.0_f32, if added { alpha(GREEN, 170) } else { mix(white(22), ORANGE, hov) }));
                let thumb = Rect::from_min_size(row.left_top() + vec2(8.0, 8.0), vec2(100.0, 56.0));
                vehicle_picture(ui, thumb, state.picture(&ctx, base.map(|m| m.id)).as_ref(), ORANGE, 8.0);
                let x = thumb.right() + 16.0;
                let text_right = row.right() - 150.0;
                let title = rp.layout_no_wrap(build.name(), semi(15.0), TEXT);
                clipped(&rp, row.with_max_x(text_right)).galley(pos2(x, row.top() + 14.0), title, TEXT);
                let line = rp.layout_no_wrap(build.about(), body(12.5), white(130));
                clipped(&rp, row.with_max_x(text_right)).galley(pos2(x, row.top() + 40.0), line, white(130));
                if !free && !added {
                    rp.rect_filled(row, Rounding::same(12.0), Color32::from_black_alpha(110));
                }
                let (hint, tone) = match (added, owned, picked, room) {
                    (true, ..) => ("Added", GREEN),
                    (_, true, ..) => ("This save has one", white(150)),
                    (_, _, true, _) => ("Already picked", white(150)),
                    (.., 0) => ("List is full", white(150)),
                    _ => ("Click to add", white(170)),
                };
                rp.text(pos2(row.right() - 14.0, row.center().y), Align2::RIGHT_CENTER, hint, semi(12.0), tone);
                if resp.clicked() && free {
                    l.edits.added.push(crate::save::NewVehicle { model: build.model, look: None, saved: Some(build.clone()) });
                    state.extra = Some((true, l.edits.added.len() - 1));
                    state.reveal = true;
                }
            }
        });
    });
}

/// The special versions of one model, inside the catalog: the plain vehicle first, then the game's/// named presets and any livery or kit seen in a save. A click on a row adds that version.
fn versions(ui: &mut Ui, p: &Painter, l: &mut Loaded, state: &mut Garage, hash: u32, room: usize, area: Rect) {
    use crate::save::{Look, NewVehicle};
    let Some(model) = vehicles::model(hash) else {
        state.versions = None;
        return;
    };
    let ctx = ui.ctx().clone();
    if button(ui, Id::new("vehicle-versions-back"), Rect::from_min_size(area.left_top(), vec2(96.0, 36.0)), "Back", Kind::Secondary, true) {
        state.versions = None;
    }
    p.text(pos2(area.left() + 114.0, area.top() + 10.0), Align2::LEFT_CENTER, model.name, semi(17.0), TEXT);
    p.text(
        pos2(area.left() + 114.0, area.top() + 29.0),
        Align2::LEFT_CENTER,
        if crate::builds::markings(hash).is_empty() {
            "A police conversion is experimental: the save names it the way the game names its police build, with the civilian parts."
        } else {
            "One captured patrol build with experimental department markings."
        },
        body(12.0),
        white(120),
    );
    let mut rows: Vec<(Option<Look>, String, String)> = vec![(None, "Standard".to_string(), "The vehicle as it comes.".to_string())];
    rows.extend(l.save.looks(hash).into_iter().map(|(look, name, text)| (Some(look), name, text)));
    let picture = state.picture(&ctx, Some(model.id));
    // One of each: the save takes a single vehicle of a model, whatever its version. A model the
    // save has is not added again, and choosing another version of one that is being added
    // changes that one instead of adding a second (which the save would refuse).
    let owned = l.save.owns_model(hash);
    let pending = l.edits.added.iter().position(|v| listed_as(v) == hash);
    let switchable = pending.filter(|&i| l.edits.added[i].saved.is_none());
    let list = Rect::from_min_max(pos2(area.left(), area.top() + 52.0), area.max);
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(list), |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 8.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for (n, (look, name, text)) in rows.iter().enumerate() {
                let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 12.0, 72.0), Sense::click());
                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                let hov = ui.ctx().animate_bool(Id::new(("vehicle-version", hash, n)), resp.hovered());
                let rp = ui.painter().clone();
                rp.rect_filled(row, Rounding::same(12.0), mix(Color32::from_rgb(15, 10, 26), SURFACE_HI, hov));
                rp.rect_stroke(row, Rounding::same(12.0), Stroke::new(1.0_f32, mix(white(22), ORANGE, hov)));
                let thumb = Rect::from_min_size(row.left_top() + vec2(8.0, 8.0), vec2(100.0, 56.0));
                // A service build shows its own picture when there is one.
                let own = match look.and_then(Look::service) {
                    Some(kind) => vehicles::SERVICE.iter().find(|s| s.0 == model.id && s.1 == kind).and_then(|s| state.picture(&ctx, Some(s.2))),
                    None => None,
                };
                vehicle_picture(ui, thumb, own.as_ref().or(picture.as_ref()), ORANGE, 8.0);
                let x = thumb.right() + 16.0;
                let (kind, tone) = match look {
                    None => ("", white(120)),
                    Some(Look::Preset(_)) => ("PRESET", CYAN),
                    Some(Look::Livery(_)) => ("LIVERY", PURPLE),
                    Some(Look::Kit(_)) => ("KIT", PURPLE),
                    Some(Look::Service("police") | Look::Police(_) | Look::Equipped) => ("POLICE", CYAN),
                    Some(Look::Service(_)) => ("SERVICE", GREEN),
                    Some(Look::PoliceParts) => ("TRIAL", ORANGE),
                };
                let text_right = row.right() - 150.0;
                let title = rp.layout_no_wrap(name.clone(), semi(15.0), TEXT);
                clipped(&rp, row.with_max_x(text_right)).galley(pos2(x, row.top() + 12.0), title, TEXT);
                let about = rp.layout(text.clone(), body(12.5), white(130), text_right - x);
                clipped(&rp, Rect::from_min_max(pos2(x, row.top() + 34.0), pos2(text_right, row.bottom() - 6.0))).galley(pos2(x, row.top() + 34.0), about, white(130));
                if !kind.is_empty() {
                    badge(&rp, pos2(row.right() - 14.0, row.top() + 20.0), kind, tone);
                }
                let on = switchable.is_some_and(|i| l.edits.added[i].look == *look);
                let hint = if owned {
                    "In this save already"
                } else if on {
                    "Added"
                } else if switchable.is_some() {
                    "Click to switch to this one"
                } else if pending.is_some() {
                    "Being added as a copy"
                } else if room > 0 {
                    "Click to add"
                } else {
                    "List is full"
                };
                rp.text(pos2(row.right() - 14.0, row.bottom() - 18.0), Align2::RIGHT_CENTER, hint, semi(12.0), if on { GREEN } else { white(110) });
                if resp.clicked() && !owned {
                    match (switchable, pending) {
                        (Some(i), _) => {
                            l.edits.added[i].look = *look;
                            state.extra = Some((true, i));
                            state.reveal = true;
                        }
                        (None, None) if room > 0 => {
                            l.edits.added.push(NewVehicle { model: hash, look: *look, saved: None });
                            state.extra = Some((true, l.edits.added.len() - 1));
                            state.reveal = true;
                        }
                        _ => {}
                    }
                }
            }
        });
    });
}

fn garage(ui: &mut Ui, area: Rect, l: &mut Loaded, stored: &Edits, state: &mut Garage) {
    let p = ui.painter().clone();
    let infos = l.save.vehicles();
    p.text(area.left_top(), Align2::LEFT_TOP, "Garage", light(38.0), TEXT);
    let summary = match infos.len() {
        0 => "No vehicles were found in this save.".to_string(),
        1 => "1 vehicle in this save.".to_string(),
        n => format!("{n} vehicles in this save. Select one to view it or change its model."),
    };
    // New vehicles: the list ScooterBros delivers from takes 40, whatever the kind of vehicle.
    let pending = l.save.pending();
    let room = l.save.garage_room().map(|r| r.saturating_sub(l.edits.added.len()));
    let leaving = l.edits.removed.len();
    let (summary, tone) = match (l.edits.added.len(), room) {
        (0, _) if leaving > 0 => (format!("{leaving} vehicle{} will be removed from the save when you save.", if leaving == 1 { "" } else { "s" }), RED),
        (0, Some(r)) => (format!("{summary} The vehicle list takes {r} more of its {}.", crate::save::VEHICLE_LIMIT), white(120)),
        (0, None) => (summary, white(120)),
        (n, _) => (format!("{n} new vehicle{} will be added when you save. Order them from the phone in the game, one at a time.", if n == 1 { "" } else { "s" }), ORANGE),
    };
    p.text(area.left_top() + vec2(2.0, 58.0), Align2::LEFT_TOP, summary, body(13.5), tone);
    if infos.is_empty() {
        return;
    }
    if let Some(r) = room {
        if r == 0 {
            p.text(pos2(area.right(), area.top() + 27.0), Align2::RIGHT_CENTER, "The vehicle list is full", semi(14.0), white(110));
        } else if plus_button(ui, Id::new("add-vehicle"), pos2(area.right() - 27.0, area.top() + 27.0), "Add a vehicle") {
            state.catalog = true;
            state.versions = None;
            state.donor = None;
            state.catalog_search.clear();
        }
    } else {
        state.catalog = false;
    }
    if state.catalog {
        catalog(ui, l, state, room.unwrap_or(0));
    }
    state.selected = state.selected.min(infos.len() - 1);
    let ctx = ui.ctx().clone();
    let top = area.top() + 104.0;
    let list_w = (area.width() * 0.40).clamp(340.0, 440.0);
    let list = Rect::from_min_max(pos2(area.left(), top), pos2(area.left() + list_w, area.bottom()));
    let detail = Rect::from_min_max(pos2(list.right() + 22.0, top), area.max);
    let plate_changed = |i: usize, e: &Edits| infos[i].plate_editable && e.plates[i].trim_end() != stored.plates[i].trim_end();

    // Left: every vehicle, one row each.
    card(&p, list);
    let inner = list.shrink2(vec2(10.0, 10.0));
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 6.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for (i, info) in infos.iter().enumerate() {
                // Rows stop short of the scroll bar.
                let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 12.0, 60.0), Sense::click());
                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                let hov = ui.ctx().animate_bool(Id::new(("vehicle-row", i)), resp.hovered());
                let chosen = state.selected == i && state.extra.is_none();
                let leaving = l.save.vehicle_guid(i).is_some_and(|g| l.edits.removed.contains(&g));
                let accent = if leaving {
                    RED
                } else if info.in_use {
                    CYAN
                } else {
                    ORANGE
                };
                let (name, class, id) = vehicle_label(info, l.edits.models[i], stored.models[i]);
                let rp = ui.painter().clone();
                if chosen {
                    rp.rect_filled(row, Rounding::same(12.0), SURFACE_HI);
                    rp.rect_stroke(row, Rounding::same(12.0), Stroke::new(1.0_f32, alpha(accent, 190)));
                } else if hov > 0.0 {
                    rp.rect_filled(row, Rounding::same(12.0), white((12.0 * hov) as u8));
                }
                let thumb = Rect::from_min_size(row.left_top() + vec2(8.0, 8.0), vec2(74.0, 44.0));
                vehicle_picture(ui, thumb, state.picture(&ctx, id).as_ref(), accent, 8.0);
                let x = thumb.right() + 14.0;
                let edited = plate_changed(i, &l.edits) || l.edits.models[i] != stored.models[i];
                let title = rp.layout_no_wrap(name, semi(14.5), TEXT);
                // Orange car: stored in a garage. Blue car: in use.
                car_shape(&rp, pos2(x + 10.0, row.center().y - 9.0), 0.72, accent, if chosen { SURFACE_HI } else { SURFACE });
                clipped(&rp, row.with_max_x(row.right() - 96.0)).galley(pos2(x + 27.0, row.center().y - 18.0), title, TEXT);
                let status = format!("{class}  ·  {}", if leaving { "Will be removed" } else { info.garage_status() });
                rp.text(pos2(x, row.center().y + 11.0), Align2::LEFT_CENTER, status, body(12.0), if leaving { alpha(RED, 220) } else { white(120) });
                if leaving {
                    badge(&rp, pos2(row.right() - 12.0, row.center().y), "REMOVING", RED);
                } else if info.plate_editable {
                    let plate = rp.layout_no_wrap(l.edits.plates[i].clone(), semi(12.0), if edited { ORANGE } else { white(190) });
                    let chip = Rect::from_min_size(pos2(row.right() - 12.0 - plate.size().x - 16.0, row.center().y - 12.0), plate.size() + vec2(16.0, 0.0))
                        .with_max_y(row.center().y + 12.0);
                    rp.rect_filled(chip, Rounding::same(6.0), Color32::from_rgb(15, 10, 26));
                    rp.rect_stroke(chip, Rounding::same(6.0), Stroke::new(1.0_f32, if edited { alpha(ORANGE, 160) } else { white(24) }));
                    rp.galley(pos2(chip.left() + 8.0, chip.center().y - plate.size().y / 2.0), plate, TEXT);
                } else if edited {
                    rp.circle_filled(pos2(row.right() - 18.0, row.center().y), 4.0, ORANGE);
                }
                if resp.clicked() {
                    state.selected = i;
                    state.extra = None;
                }
            }
            // Below them: vehicles on the list the game has not built yet, then the ones being
            // added now. A click selects one like any other vehicle; only "Remove" takes it off.
            let waiting = pending.iter().enumerate().map(|(n, v)| (v.name.clone(), v.class, v.id, (false, n)));
            let phone = l.save.phone_names(&l.edits.added);
            let adding = l.edits.added.iter().enumerate().map(|(k, new)| match (new.saved.as_deref(), vehicles::model(new.model)) {
                (Some(copy), _) => (copy.name(), copy.base().map_or("Vehicle", |m| m.class), copy.base().map(|m| m.id), (true, k)),
                (None, Some(m)) => {
                    let named = phone.get(k).cloned().flatten();
                    let _ = m;
                    let name = crate::save::new_vehicle_name(new);
                    (named.map_or(name.clone(), |x| format!("{name}  ·  {x}")), m.class, Some(m.id), (true, k))
                }
                (None, None) => (format!("Unknown model {:08X}", new.model), "Vehicle", None, (true, k)),
            });
            let extras: Vec<(String, &'static str, Option<&'static str>, (bool, usize))> = waiting.chain(adding).collect();
            for (n, (name, class, id, which)) in extras.iter().enumerate() {
                let new = which.0;
                let leaving = !new && l.save.pending_guid(which.1).is_some_and(|g| l.edits.removed.contains(&g));
                let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 12.0, 60.0), Sense::click());
                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                let hov = ui.ctx().animate_bool(Id::new(("vehicle-extra", n)), resp.hovered());
                let chosen = state.extra == Some(*which);
                if chosen && std::mem::take(&mut state.reveal) {
                    ui.scroll_to_rect(row, Some(egui::Align::Center));
                }
                let accent = if leaving {
                    RED
                } else if new {
                    GREEN
                } else {
                    PURPLE
                };
                let rp = ui.painter().clone();
                if chosen {
                    rp.rect_filled(row, Rounding::same(12.0), SURFACE_HI);
                    rp.rect_stroke(row, Rounding::same(12.0), Stroke::new(1.0_f32, alpha(accent, 200)));
                } else {
                    rp.rect_filled(row, Rounding::same(12.0), white(4 + (10.0 * hov) as u8));
                    rp.rect_stroke(row, Rounding::same(12.0), Stroke::new(1.0_f32, alpha(accent, 70)));
                }
                let thumb = Rect::from_min_size(row.left_top() + vec2(8.0, 8.0), vec2(74.0, 44.0));
                vehicle_picture(ui, thumb, state.picture(&ctx, *id).as_ref(), accent, 8.0);
                let x = thumb.right() + 14.0;
                let title = rp.layout_no_wrap(name.clone(), semi(14.5), TEXT);
                car_shape(&rp, pos2(x + 10.0, row.center().y - 9.0), 0.72, accent, if chosen { SURFACE_HI } else { SURFACE });
                clipped(&rp, row.with_max_x(row.right() - if new { 76.0 } else { 136.0 })).galley(pos2(x + 27.0, row.center().y - 18.0), title, TEXT);
                let status = format!(
                    "{class}  ·  {}",
                    if leaving {
                        "Will be removed"
                    } else if new {
                        "New"
                    } else {
                        "Cannot be delivered"
                    }
                );
                rp.text(pos2(x, row.center().y + 11.0), Align2::LEFT_CENTER, status, body(12.0), white(120));
                badge(
                    &rp,
                    pos2(row.right() - 12.0, row.center().y),
                    if leaving {
                        "REMOVING"
                    } else if new {
                        "NEW"
                    } else {
                        "NO VEHICLE"
                    },
                    accent,
                );
                if resp.clicked() {
                    state.extra = Some(*which);
                }
            }
        });
    });

    // A vehicle without a record has its own panel on the right.
    if let Some((new, at)) = state.extra {
        if (new && at < l.edits.added.len()) || (!new && at < pending.len()) {
            extra_vehicle(ui, &p, detail, l, state, new, at, &pending);
            return;
        }
        state.extra = None;
    }
    // Right: the selected vehicle.
    let i = state.selected;
    let info = &infos[i];
    let guid = l.save.vehicle_guid(i);
    let leaving = guid.is_some_and(|g| l.edits.removed.contains(&g));
    let accent = if leaving {
        RED
    } else if info.in_use {
        CYAN
    } else {
        ORANGE
    };
    let (name, class, id) = vehicle_label(info, l.edits.models[i], stored.models[i]);
    let model_changed = l.edits.models[i] != stored.models[i];
    card(&p, detail);
    let pad = 18.0;
    let (x, w) = (detail.left() + pad, detail.width() - 2.0 * pad);
    let fields_h = 150.0;
    let photo = Rect::from_min_max(pos2(x, detail.top() + pad), pos2(x + w, (detail.bottom() - fields_h - 62.0).max(detail.top() + pad + 90.0)));
    let picture = state.picture(&ctx, id);
    vehicle_picture(ui, photo, picture.as_ref(), accent, 12.0);
    if let (None, Some(id)) = (&picture, id) {
        let hint = format!("No picture for this model. Add one as assets\\vehicles\\{id}.png or .jpg next to the program.");
        p.text(photo.left_bottom() + vec2(12.0, -12.0), Align2::LEFT_BOTTOM, hint, body(11.5), white(80));
    } else if picture.is_some()
        && id.is_some_and(|id| {
            state
                .credited
                .get_or_insert_with(|| {
                    // One line per picture: model, vehicle, file, page. Only GTA Wiki pages count.
                    let text = find_asset("vehicles/_credits", &["txt"]).map(|f| String::from_utf8_lossy(&f.0).into_owned()).unwrap_or_default();
                    text.lines().filter(|line| line.contains("gta.wiki/")).filter_map(|line| line.split('\t').next()).map(str::to_string).collect()
                })
                .contains(id)
        })
    {
        let credit = p.layout_no_wrap("Picture: GTA Wiki (gta.wiki), CC BY-NC-SA 3.0".to_owned(), body(11.0), white(190));
        let tag = Rect::from_min_size(photo.right_bottom() - credit.size() - vec2(22.0, 16.0), credit.size() + vec2(14.0, 8.0));
        p.rect_filled(tag, Rounding::same(6.0), Color32::from_black_alpha(150));
        p.galley(tag.min + vec2(7.0, 4.0), credit, white(190));
    }

    let mut y = photo.bottom() + 16.0;
    let title = p.layout_no_wrap(name.clone(), light(28.0), TEXT);
    car_shape(&p, pos2(x + 17.0, y + 16.0), 1.2, accent, SURFACE);
    p.with_clip_rect(Rect::from_min_max(pos2(x, y - 4.0), pos2(x + w - 90.0, y + 44.0))).galley(pos2(x + 44.0, y - 3.0), title, TEXT);
    if leaving {
        badge(&p, pos2(x + w, y + 14.0), "REMOVING", RED);
    } else if model_changed || plate_changed(i, &l.edits) {
        badge(&p, pos2(x + w, y + 14.0), "EDITED", ORANGE);
    }
    // Remove sits on the picture, on the left; Undo model has the right.
    if let Some(g) = guid {
        let spot = Rect::from_min_size(pos2(x + 12.0, photo.bottom() - 46.0), vec2(100.0, 34.0));
        let hit = button(ui, Id::new(("owned-remove", i)), spot, if leaving { "Keep" } else { "Remove" }, Kind::Secondary, true);
        ui.interact(spot, Id::new(("owned-remove-hint", i)), Sense::hover()).on_hover_text(
            "Takes this vehicle out of the save when you save: its place on the vehicle list, its parts and paint, whatever is in its trunk, and the vehicle itself. It cannot be brought back afterwards, except from the backup of the save.",
        );
        if hit {
            if leaving {
                l.edits.removed.retain(|x| *x != g);
            } else {
                l.edits.removed.push(g);
            }
        }
    }
    y += 34.0;
    p.text(pos2(x, y + 8.0), Align2::LEFT_CENTER, format!("{class}  ·  {}", info.garage_status()), body(13.0), white(130));
    y += 30.0;

    // Licence plate
    let plate_w = 190.0_f32.min(w * 0.36);
    p.text(pos2(x, y + 6.0), Align2::LEFT_CENTER, "Licence plate", body(12.0), white(120));
    p.text(pos2(x + plate_w + 16.0, y + 6.0), Align2::LEFT_CENTER, "Model", body(12.0), white(120));
    y += 20.0;
    let field = Rect::from_min_size(pos2(x, y), vec2(plate_w, 44.0));
    let dark = Color32::from_rgb(15, 10, 26);
    if info.plate_writable && !leaving {
        // A personal vehicle: its record is the live one, so a typed plate stays. Above the field:
        // how many of the 8 places are used, and a way to put a shorter text in the middle.
        let edited = plate_changed(i, &l.edits);
        let used = l.edits.plates[i].trim_end().chars().count();
        let centred = crate::save::centre_plate(&l.edits.plates[i]);
        let count = p.layout_no_wrap(format!("{used} of {}", crate::save::PLATE_LEN), body(12.0), white(90));
        if used > 0 && centred != l.edits.plates[i].trim_end() {
            let link = p.layout_no_wrap("Centre".to_string(), semi(12.0), Color32::PLACEHOLDER);
            let spot = Rect::from_min_size(pos2(x + plate_w - link.size().x - 4.0, y - 25.0), link.size() + vec2(8.0, 6.0));
            let resp = ui
                .interact(spot, Id::new(("plate-centre", i)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Put the text in the middle of the plate's 8 places.");
            p.galley(pos2(spot.left() - count.size().x - 6.0, y - 22.0), count, white(90));
            p.galley(spot.min + vec2(4.0, 3.0), link, if resp.hovered() { ORANGE } else { PINK });
            if resp.clicked() {
                l.edits.plates[i] = centred;
            }
        } else {
            p.galley(pos2(x + plate_w - count.size().x, y - 22.0), count, white(90));
        }
        plate_field(ui, field, &mut l.edits.plates[i], &stored.plates[i], edited);
    } else if info.plate_editable {
        // Shown only: the game writes its own plate on a vehicle it delivers from the list.
        plate_shown(ui, field, &stored.plates[i]);
    } else {
        p.rect_filled(field, Rounding::same(10.0), alpha(dark, 120));
        p.rect_stroke(field, Rounding::same(10.0), Stroke::new(1.0_f32, white(16)));
        p.text(field.center(), Align2::CENTER_CENTER, "Not available", body(13.0), white(80));
    }

    // Model
    let picker = Rect::from_min_max(pos2(field.right() + 16.0, y), pos2(x + w, y + 44.0));
    if info.model_editable {
        if state.preview_models {
            ui.memory_mut(|m| m.open_popup(Id::new(("model", i)).with("popup")));
        }
        if let Some(hash) = model_picker(ui, picker, Id::new(("model", i)), &name, &mut state.search) {
            l.edits.models[i] = hash;
        }
    } else {
        p.rect_stroke(picker, Rounding::same(10.0), Stroke::new(1.0_f32, white(16)));
        p.text(pos2(picker.left() + 14.0, picker.center().y), Align2::LEFT_CENTER, &name, semi(15.0), white(110));
    }
    y += 56.0;

    let (note, tone) = if leaving {
        (
            format!(
                "{} is removed from the save when you save, with its parts, paint and whatever is in its trunk. Experimental: not confirmed in the game yet, so keep the backup. If it is the vehicle you were last driving, park it and save the game first.",
                info.name
            ),
            RED,
        )
    } else if model_changed {
        (
            format!(
                "Was {}. Changing the model is experimental: it has not been confirmed in the game yet, and the paint and parts stay those of the old model. Test on a spare save.",
                info.name
            ),
            ORANGE,
        )
    } else if plate_changed(i, &l.edits) {
        (format!("Plate was {}. Experimental: check in the game that the new plate shows, and keep the backup.", stored.plates[i]), ORANGE)
    } else if !info.owned {
        (
            format!(
                "The save holds this vehicle but it is not on your vehicle list: a vehicle the game keeps the record of, such as one a character drove and never owned. It has no place in a garage and cannot be removed here.{}",
                if info.plate_writable { " Its licence plate can be typed over." } else { "" }
            ),
            white(110),
        )
    } else if info.plate_writable {
        ("This is a personal vehicle: its licence plate can be typed over. A plate has 8 places, for capitals, digits and spaces. Its model cannot be changed while it is in use.".to_string(), white(110))
    } else if !info.model_editable {
        ("This vehicle is in use, so its model cannot be changed. Park it in a garage and save the game first.".to_string(), white(110))
    } else {
        ("The licence plate is shown only: the game writes its own plate on a vehicle it delivers, so only a personal vehicle's plate can be changed. Changing the model is experimental.".to_string(), white(110))
    };
    paragraph(&p, pos2(x, y), w, &note, tone);
    if model_changed
        && button(ui, Id::new(("model-undo", i)), Rect::from_min_size(pos2(x + w - 124.0, photo.bottom() - 46.0), vec2(112.0, 34.0)), "Undo model", Kind::Secondary, true)
    {
        l.edits.models[i] = stored.models[i];
    }
}

fn bank(ui: &mut Ui, area: Rect, l: &mut Loaded, stored: &Edits) {
    let p = ui.painter().clone();
    p.text(area.left_top(), Align2::LEFT_TOP, "Buckme", light(38.0), TEXT);
    p.text(
        area.left_top() + vec2(2.0, 58.0),
        Align2::LEFT_TOP,
        "Edit checking and savings balances. Each account consists of deposit boxes, one per Buckme tier.",
        body(13.5),
        white(120),
    );

    let top = area.top() + 108.0;
    let gap = 22.0;
    let w = (area.width() - gap) / 2.0;
    for (i, kind) in [CHECKING, SAVINGS].into_iter().enumerate() {
        let rect = Rect::from_min_max(pos2(area.left() + i as f32 * (w + gap), top), pos2(area.left() + i as f32 * (w + gap) + w, area.bottom()));
        let accent = if kind == CHECKING { ORANGE } else { GREEN };
        let info = l.save.account(kind);
        card(&p, rect);
        p.text(rect.left_top() + vec2(28.0, 34.0), Align2::LEFT_CENTER, if kind == CHECKING { "Checking" } else { "Savings" }, semi(17.0), TEXT);
        let (x, iw) = (rect.left() + 28.0, rect.width() - 56.0);

        if info.deposits.is_empty() {
            paragraph(&p, pos2(x, rect.top() + 70.0), iw, "This account was not found in this save.", white(140));
            continue;
        }
        let mut y = rect.top() + 62.0;
        if info.editable {
            let v = &mut l.edits.bank[kind];
            // Skull (checking only): go far past the limit of the deposit boxes.
            let mut over = kind == CHECKING && *v > info.capacity;
            let possible = kind == CHECKING && l.save.can_overdrive();
            if kind == CHECKING {
                let c = pos2(rect.right() - 42.0, rect.top() + 34.0);
                let id = Id::new("overdrive");
                let resp = ui.interact(Rect::from_center_size(c, vec2(32.0, 32.0)), id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                let hov = ui.ctx().animate_bool(id.with("hover"), resp.hovered());
                let fill = if over { mix(SURFACE, ORANGE, 0.22) } else { mix(SURFACE_HI, white(70), 0.4 * hov) };
                p.circle_filled(c, 16.0, fill);
                p.circle_stroke(c, 16.0, Stroke::new(1.0_f32, if over { ORANGE } else { white(44) }));
                skull_icon(&p, c, if over { ORANGE } else { mix(white(170), TEXT, hov) }, fill);
                if resp.clicked() && (over || possible) {
                    *v = if over { stored.bank[kind].min(info.capacity) } else { OVERDRIVE };
                    over = !over;
                }
                if over || possible {
                    resp.on_hover_text(format!("Exceed the account limit: {}", money(OVERDRIVE)));
                } else {
                    resp.on_hover_text("This save's checking boxes are too small for that. Raise the Buckme limit in the game first.");
                }
            }
            let max = if over { OVERDRIVE } else { info.capacity };
            money_field(ui, Rect::from_min_size(pos2(x, y), vec2(iw, 56.0)), v, max);
            slider(ui, Rect::from_min_size(pos2(x, y + 68.0), vec2(iw - 96.0, 22.0)), v, max, accent);
            if button(ui, Id::new(("bankmax", kind)), Rect::from_min_size(pos2(x + iw - 84.0, y + 62.0), vec2(84.0, 32.0)), "Max", Kind::Secondary, *v != info.capacity) {
                *v = info.capacity;
            }
            // Past the limit there is only the one skull amount; anything else is a normal edit.
            if !(kind == CHECKING && (*v == OVERDRIVE || *v == stored.bank[kind])) {
                *v = (*v).clamp(0, info.capacity);
            }
            y += 112.0;
        } else {
            badge(&p, pos2(rect.right() - 24.0, rect.top() + 34.0), "READ ONLY", white(150));
            p.text(pos2(x, y + 28.0), Align2::LEFT_CENTER, money(stored.bank[kind]), light(32.0), TEXT);
            y += 70.0;
        }

        let value = l.edits.bank[kind];
        let limit = format!("Current account limit: {}", money(info.capacity));
        p.text(pos2(x, y), Align2::LEFT_CENTER, limit, body(13.5), white(170));
        if value != stored.bank[kind] {
            p.text(pos2(x + iw, y), Align2::RIGHT_CENTER, format!("Previously {}", money(stored.bank[kind])), body(13.5), ORANGE);
        }
        y += 24.0;

        // deposit boxes, showing where the money would sit after the edit
        let shown = l.save.distribute(kind, value);
        for (j, &(_, cap, known)) in info.deposits.iter().enumerate() {
            let label = format!("Box {}", j + 1);
            p.text(pos2(x, y + 8.0), Align2::LEFT_CENTER, label, body(13.0), white(150));
            let bar = Rect::from_min_size(pos2(x + 54.0, y + 4.0), vec2(iw - 54.0 - 176.0, 8.0));
            p.rect_filled(bar, Rounding::same(4.0), white(16));
            let f = if cap > 0 { (shown[j] as f32 / cap as f32).min(1.0) } else { 0.0 };
            if f > 0.0 {
                p.rect_filled(Rect::from_min_size(bar.min, vec2((bar.width() * f).max(8.0), 8.0)), Rounding::same(4.0), accent);
            }
            let text = if known { format!("{} / {}", money(shown[j]), money(cap)) } else { format!("{} (limit unknown)", money(shown[j])) };
            p.text(pos2(x + iw, y + 8.0), Align2::RIGHT_CENTER, text, body(13.0), TEXT);
            y += 26.0;
        }
        let (extra, entries) = if kind == CHECKING { l.save.stacks(value) } else { (0, 0) };
        if extra > 0 {
            p.text(pos2(x, y + 8.0), Align2::LEFT_CENTER, "Stacks", body(13.0), ORANGE);
            p.text(pos2(x + iw, y + 8.0), Align2::RIGHT_CENTER, format!("{} in {} extra entries", money(extra), entries), body(13.0), TEXT);
            y += 26.0;
        }
        y += 8.0;
        let note = if kind == CHECKING && extra > 0 {
            "Above the limit: the game trims every money entry to its box, so the excess is written as extra entries of at most one box each, 85,000 entries first and the rest in the largest box. Experimental: keep a backup, and check in game that the balance shows and can be spent.".to_string()
        } else if kind == CHECKING {
            "As in the game, new funds fill the smallest box first. A box that is empty in the save receives a new cash entry when it is filled.".to_string()
        } else if info.deposits.len() < 5 {
            format!(
                "This save has {} of 5 savings tiers. The top tier adds a $1,000,000 box for a $2,000,000 limit; that box is not yet present in this save.",
                info.deposits.len()
            )
        } else {
            "All five savings tiers are present.".to_string()
        };
        paragraph(&p, pos2(x, y), iw, &note, white(120));
    }
}

// ---------------------------------------------------------------------------------------------
// Window chrome: the window has no system title bar, so the app draws its own controls
// ---------------------------------------------------------------------------------------------

/// Width taken by the minimise / maximise / close buttons.
const WINDOW_BUTTONS: f32 = 138.0;

/// Ask Windows 11 for rounded corners (and the shadow that comes with them).
fn round_window(frame: &eframe::Frame) {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        #[link(name = "dwmapi", kind = "raw-dylib")]
        extern "system" {
            fn DwmSetWindowAttribute(hwnd: isize, attribute: u32, value: *const core::ffi::c_void, size: u32) -> i32;
        }
        if let Ok(handle) = frame.window_handle() {
            if let RawWindowHandle::Win32(win) = handle.as_raw() {
                let round: u32 = 2; // DWMWCP_ROUND
                                    // 33 = DWMWA_WINDOW_CORNER_PREFERENCE. Older Windows versions ignore it.
                unsafe { DwmSetWindowAttribute(win.hwnd.get(), 33, &round as *const u32 as *const _, 4) };
            }
        }
    }
    #[cfg(not(windows))]
    let _ = frame;
}

/// Dragging the top strip moves the window; a double click maximises it.
fn title_drag(ui: &Ui, rect: Rect) {
    let strip = Rect::from_min_max(rect.min, pos2(rect.right() - WINDOW_BUTTONS, rect.top() + 40.0));
    let resp = ui.interact(strip, Id::new("title-drag"), Sense::click_and_drag());
    if resp.double_clicked() {
        let maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    } else if resp.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
}

fn window_buttons(ui: &Ui, rect: Rect) {
    let (w, h) = (WINDOW_BUTTONS / 3.0, 34.0);
    let maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
    for i in 0..3 {
        let r = Rect::from_min_size(pos2(rect.right() - WINDOW_BUTTONS + i as f32 * w, rect.top()), vec2(w, h));
        let id = Id::new(("window-button", i));
        let resp = ui.interact(r, id, Sense::click());
        let hov = ui.ctx().animate_bool(id.with("hover"), resp.hovered());
        let p = ui.painter();
        let fill = if i == 2 { alpha(Color32::from_rgb(232, 17, 35), (255.0 * hov) as u8) } else { white((30.0 * hov) as u8) };
        p.rect_filled(r, Rounding::ZERO, fill);
        let c = r.center();
        let ink = Stroke::new(1.2_f32, mix(white(170), Color32::WHITE, hov));
        match i {
            0 => {
                p.line_segment([c + vec2(-5.0, 0.5), c + vec2(5.0, 0.5)], ink);
            }
            1 => {
                if maximized {
                    p.rect_stroke(Rect::from_center_size(c + vec2(-1.0, 1.0), vec2(8.0, 8.0)), Rounding::same(1.5), ink);
                    p.line_segment([c + vec2(-2.0, -5.0), c + vec2(5.0, -5.0)], ink);
                    p.line_segment([c + vec2(5.0, -5.0), c + vec2(5.0, 2.0)], ink);
                } else {
                    p.rect_stroke(Rect::from_center_size(c, vec2(10.0, 10.0)), Rounding::same(1.5), ink);
                }
            }
            _ => {
                p.line_segment([c + vec2(-5.0, -5.0), c + vec2(5.0, 5.0)], ink);
                p.line_segment([c + vec2(-5.0, 5.0), c + vec2(5.0, -5.0)], ink);
            }
        }
        if resp.clicked() {
            ui.ctx().send_viewport_cmd(match i {
                0 => egui::ViewportCommand::Minimized(true),
                1 => egui::ViewportCommand::Maximized(!maximized),
                _ => egui::ViewportCommand::Close,
            });
        }
    }
}

/// Resize by dragging the window edges, as a system frame would allow.
fn resize_edges(ui: &Ui, rect: Rect) {
    use egui::ResizeDirection as D;
    if ui.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let Some(pos) = ui.ctx().pointer_hover_pos() else { return };
    let m = 6.0;
    let (l, r) = (pos.x < rect.left() + m, pos.x > rect.right() - m);
    let (t, b) = (pos.y < rect.top() + m, pos.y > rect.bottom() - m);
    let (dir, cursor) = match (l, r, t, b) {
        (true, _, true, _) => (D::NorthWest, CursorIcon::ResizeNwSe),
        (_, true, true, _) => (D::NorthEast, CursorIcon::ResizeNeSw),
        (true, _, _, true) => (D::SouthWest, CursorIcon::ResizeNeSw),
        (_, true, _, true) => (D::SouthEast, CursorIcon::ResizeNwSe),
        (true, ..) => (D::West, CursorIcon::ResizeHorizontal),
        (_, true, ..) => (D::East, CursorIcon::ResizeHorizontal),
        (_, _, true, _) => (D::North, CursorIcon::ResizeVertical),
        (_, _, _, true) => (D::South, CursorIcon::ResizeVertical),
        _ => return,
    };
    ui.ctx().set_cursor_icon(cursor);
    if ui.input(|i| i.pointer.primary_pressed()) {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if self.frames == 0 && self.shot.is_none() {
            round_window(frame);
        }
        if self.shot.is_none() {
            self.frames = self.frames.max(1);
        }
        egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
            let rect = ui.max_rect();
            let t = ui.input(|i| i.time) as f32;
            // The drag area goes first so that buttons drawn later sit on top of it.
            title_drag(ui, rect);
            match self.loaded.take() {
                Some(l) => self.loaded = self.workspace(ui, rect, l),
                None => self.home(ui, rect, t),
            }
            window_buttons(ui, rect);
            resize_edges(ui, rect);
        });
        ctx.request_repaint_after(std::time::Duration::from_millis(33));

        if let Some(out) = self.shot.clone() {
            self.frames += 1;
            if self.frames == 12 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
            }
            let image = ctx.input(|i| {
                i.events.iter().find_map(|e| match e {
                    egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(img) = image {
                let _ = image::save_buffer(&out, img.as_raw(), img.width() as u32, img.height() as u32, image::ColorType::Rgba8);
                self.shot = None;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}
