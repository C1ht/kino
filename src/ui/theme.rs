//! Design tokens from the "Foundations, components and states" board, plus the
//! low-level drawing helpers every screen uses (text with tracking, gradients
//! clipped to rounded rects, glass fills, focus rings).

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Stroke, Vec2, pos2, vec2};
use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::text::{LayoutJob, TextFormat};
use std::sync::Arc;

// ---- Colour -------------------------------------------------------------
pub const GROUND: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
pub const SUNKEN: Color32 = Color32::from_rgb(0x0E, 0x0E, 0x10);
pub const SURFACE: Color32 = Color32::from_rgb(0x1C, 0x1C, 0x1E);
pub const RAISED: Color32 = Color32::from_rgb(0x2C, 0x2C, 0x2E);
pub const TEXT: Color32 = Color32::from_rgb(0xF5, 0xF5, 0xF7);
pub const TEXT_HI: Color32 = Color32::from_rgb(0xE3, 0xE3, 0xE8);
pub const TEXT2: Color32 = Color32::from_rgb(0xA1, 0xA1, 0xA6);
pub const TEXT3: Color32 = Color32::from_rgb(0x8E, 0x8E, 0x93);
pub const ACTION: Color32 = Color32::WHITE;
pub const POSITIVE: Color32 = Color32::from_rgb(0x5B, 0xD2, 0x7A);
pub const WARNING: Color32 = Color32::from_rgb(0xFF, 0xB3, 0x40);
pub const DANGER: Color32 = Color32::from_rgb(0xFF, 0x8A, 0x84);
pub const FOCUS: Color32 = Color32::from_rgb(0x6C, 0xB4, 0xFF);
pub const HAIRLINE: Color32 = Color32::from_rgba_premultiplied(31, 31, 31, 31); // rgba(255,255,255,0.12)

/// rgba(38,38,40,0.62): the nav pill / glass chip fill.
pub fn glass() -> Color32 {
    rgba(38, 38, 40, 0.62)
}
/// rgba(60,60,64,0.6): secondary buttons over artwork.
pub fn glass_button() -> Color32 {
    rgba(60, 60, 64, 0.6)
}
/// Menus and panels: 82% grey.
pub fn glass_menu() -> Color32 {
    rgba(44, 44, 46, 0.86)
}

pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, (a * 255.0).round() as u8)
}
pub fn white(a: f32) -> Color32 {
    rgba(255, 255, 255, a)
}
pub fn black(a: f32) -> Color32 {
    rgba(0, 0, 0, a)
}
pub fn hex(h: u32) -> Color32 {
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}

// ---- Radius & spacing ---------------------------------------------------
pub const R_POSTER: f32 = 12.0;
pub const R_BUTTON: f32 = 14.0;
pub const R_PANEL: f32 = 16.0;
pub const R_MENU: f32 = 18.0;

/// Page side padding: clamp(20px, 4.5vw, 64px).
pub fn side_pad(width: f32) -> f32 {
    (width * 0.045).clamp(20.0, 64.0)
}

// ---- Type ----------------------------------------------------------------
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum W {
    Regular,
    Medium,
    Semi,
    Bold,
}

pub fn family(w: W) -> FontFamily {
    FontFamily::Name(
        match w {
            W::Regular => "inter-400",
            W::Medium => "inter-500",
            W::Semi => "inter-600",
            W::Bold => "inter-700",
        }
        .into(),
    )
}

pub fn font(size: f32, w: W) -> FontId {
    FontId::new(size, family(w))
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = egui::FontDefinitions::empty();
    let faces: [(&str, &'static [u8]); 4] = [
        ("inter-400", include_bytes!("../../assets/fonts/Inter-Regular.ttf")),
        ("inter-500", include_bytes!("../../assets/fonts/Inter-Medium.ttf")),
        ("inter-600", include_bytes!("../../assets/fonts/Inter-SemiBold.ttf")),
        ("inter-700", include_bytes!("../../assets/fonts/Inter-Bold.ttf")),
    ];
    for (name, bytes) in faces {
        defs.font_data.insert(name.into(), Arc::new(egui::FontData::from_static(bytes)));
        defs.families.insert(FontFamily::Name(name.into()), vec![name.into()]);
    }
    defs.families.insert(FontFamily::Proportional, vec!["inter-400".into()]);
    defs.families.insert(FontFamily::Monospace, vec!["inter-400".into()]);
    ctx.set_fonts(defs);
}

/// Text style: size, weight, colour, letter-spacing (em), line-height (multiplier).
#[derive(Clone, Copy, Debug)]
pub struct Ts {
    pub size: f32,
    pub w: W,
    pub color: Color32,
    pub track: f32,
    pub lh: f32,
}

impl Ts {
    pub const fn new(size: f32, w: W, color: Color32) -> Self {
        // Body letter-spacing is -0.01em in every screen.
        Ts { size, w, color, track: -0.01, lh: 1.4 }
    }
    pub const fn track(mut self, em: f32) -> Self {
        self.track = em;
        self
    }
    pub const fn lh(mut self, lh: f32) -> Self {
        self.lh = lh;
        self
    }
    pub const fn color(mut self, c: Color32) -> Self {
        self.color = c;
        self
    }
    pub const fn w(mut self, w: W) -> Self {
        self.w = w;
        self
    }
}

pub const HERO: Ts = Ts::new(84.0, W::Bold, TEXT).track(-0.045).lh(0.98);
pub const PAGE_TITLE: Ts = Ts::new(44.0, W::Bold, TEXT).track(-0.04).lh(1.05);
pub const SHELF: Ts = Ts::new(22.0, W::Bold, TEXT).track(-0.02).lh(1.2);
pub const LEAD: Ts = Ts::new(17.0, W::Regular, TEXT_HI).lh(1.45);
pub const BUTTON: Ts = Ts::new(17.0, W::Semi, TEXT).lh(1.2);
pub const BODY: Ts = Ts::new(15.0, W::Regular, TEXT);
pub const BODY_SEMI: Ts = Ts::new(15.0, W::Semi, TEXT);
pub const BODY_MED: Ts = Ts::new(15.0, W::Medium, TEXT);
pub const CAPTION: Ts = Ts::new(13.0, W::Regular, TEXT2);
pub const CAPTION_SEMI: Ts = Ts::new(13.0, W::Semi, TEXT_HI);
pub const LABEL: Ts = Ts::new(13.0, W::Semi, TEXT2);
pub const CARD_TITLE: Ts = Ts::new(19.0, W::Bold, TEXT).track(-0.03).lh(1.05);

pub fn job(text: &str, ts: Ts, wrap: f32, max_rows: usize) -> LayoutJob {
    let mut j = LayoutJob::default();
    j.append(
        text,
        0.0,
        TextFormat {
            font_id: font(ts.size, ts.w),
            color: ts.color,
            extra_letter_spacing: ts.track * ts.size,
            line_height: Some((ts.size * ts.lh).round()),
            ..Default::default()
        },
    );
    j.wrap.max_width = wrap;
    if max_rows > 0 {
        j.wrap.max_rows = max_rows;
        j.wrap.break_anywhere = false;
        j.wrap.overflow_character = Some('…');
    }
    j
}

pub fn galley(ctx: &egui::Context, text: &str, ts: Ts, wrap: f32, max_rows: usize) -> Arc<egui::Galley> {
    ctx.fonts_mut(|f| f.layout_job(job(text, ts, wrap, max_rows)))
}

/// Single line, truncated with an ellipsis if wider than `max_w`.
pub fn galley1(ctx: &egui::Context, text: &str, ts: Ts, max_w: f32) -> Arc<egui::Galley> {
    galley(ctx, text, ts, max_w, 1)
}

pub fn text_width(ctx: &egui::Context, text: &str, ts: Ts) -> f32 {
    galley(ctx, text, ts, f32::INFINITY, 0).size().x
}

/// Draw text with its top-left at `pos`. Returns the size used.
pub fn draw_text(p: &egui::Painter, pos: Pos2, text: &str, ts: Ts, wrap: f32, max_rows: usize) -> Vec2 {
    let g = galley(p.ctx(), text, ts, wrap, max_rows);
    let s = g.size();
    p.galley(pos, g, ts.color);
    s
}

pub fn draw_text_aligned(p: &egui::Painter, anchor: Pos2, align: egui::Align2, text: &str, ts: Ts, max_w: f32) -> Rect {
    let g = galley1(p.ctx(), text, ts, max_w);
    let r = align.anchor_size(anchor, g.size());
    p.galley(r.min, g, ts.color);
    r
}

// ---- Gradients -------------------------------------------------------------

/// A CSS-like colour stop list for a vertical/horizontal gradient.
#[derive(Clone, Debug)]
pub struct Stops(pub Vec<(f32, Color32)>);

impl Stops {
    pub fn at(&self, t: f32) -> Color32 {
        let s = &self.0;
        if s.is_empty() {
            return Color32::TRANSPARENT;
        }
        if t <= s[0].0 {
            return s[0].1;
        }
        for w in s.windows(2) {
            let (a, ca) = w[0];
            let (b, cb) = w[1];
            if t <= b {
                let k = if b > a { (t - a) / (b - a) } else { 1.0 };
                return lerp_color(ca, cb, k);
            }
        }
        s[s.len() - 1].1
    }
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    // Interpolate unpremultiplied so transparent stops don't darken.
    let a = a.to_srgba_unmultiplied();
    let b = b.to_srgba_unmultiplied();
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(l(a[0], b[0]), l(a[1], b[1]), l(a[2], b[2]), l(a[3], b[3]))
}

/// x-extent of a rounded rect at height y.
fn rr_extent(r: Rect, rad: f32, y: f32) -> (f32, f32) {
    let rad = rad.min(r.width() / 2.0).min(r.height() / 2.0);
    let dy = if y < r.top() + rad {
        r.top() + rad - y
    } else if y > r.bottom() - rad {
        y - (r.bottom() - rad)
    } else {
        0.0
    };
    let inset = if dy > 0.0 { rad - (rad * rad - dy * dy).max(0.0).sqrt() } else { 0.0 };
    (r.left() + inset, r.right() - inset)
}

/// Fill a rounded rect where the colour is an arbitrary function of the
/// normalised position (u, v) in 0..1. A CPU "fragment shader" on a clipped grid;
/// used for CSS linear/radial gradients and artwork overlays.
pub fn paint_rrect_fn(p: &egui::Painter, r: Rect, rad: f32, cols: usize, f: impl Fn(f32, f32) -> Color32) {
    if r.width() <= 0.0 || r.height() <= 0.0 {
        return;
    }
    let rad = rad.min(r.width() / 2.0).min(r.height() / 2.0);
    // Rows: dense in the corner zones, sparse in the middle.
    let mut ys: Vec<f32> = Vec::new();
    let corner_steps = if rad > 0.0 { 6 } else { 0 };
    let mid_steps = 16;
    for i in 0..corner_steps {
        ys.push(r.top() + rad * (i as f32 / corner_steps as f32));
    }
    for i in 0..=mid_steps {
        ys.push(r.top() + rad + (r.height() - 2.0 * rad) * (i as f32 / mid_steps as f32));
    }
    for i in 1..=corner_steps {
        ys.push(r.bottom() - rad + rad * (i as f32 / corner_steps as f32));
    }
    let cols = cols.max(1);
    let mut mesh = Mesh::default();
    for (ri, &y) in ys.iter().enumerate() {
        let (x0, x1) = rr_extent(r, rad, y);
        let v = (y - r.top()) / r.height();
        for c in 0..=cols {
            let x = x0 + (x1 - x0) * (c as f32 / cols as f32);
            let u = (x - r.left()) / r.width();
            mesh.vertices.push(Vertex { pos: pos2(x, y), uv: WHITE_UV, color: f(u, v) });
        }
        if ri > 0 {
            let row = (cols + 1) as u32;
            let a0 = (ri as u32 - 1) * row;
            let b0 = ri as u32 * row;
            for c in 0..cols as u32 {
                mesh.add_triangle(a0 + c, a0 + c + 1, b0 + c);
                mesh.add_triangle(a0 + c + 1, b0 + c + 1, b0 + c);
            }
        }
    }
    p.add(mesh);
}

pub fn vgradient(p: &egui::Painter, r: Rect, rad: f32, stops: &Stops) {
    paint_rrect_fn(p, r, rad, 1, |_, v| stops.at(v));
}

pub fn hgradient(p: &egui::Painter, r: Rect, rad: f32, stops: &Stops) {
    paint_rrect_fn(p, r, rad, 24, |u, _| stops.at(u));
}

/// CSS `radial-gradient(W% H% at X% Y%, c 0%, transparent 100%)` composited
/// over a CSS linear gradient at `angle_deg` — the shape of every placeholder
/// artwork in the design.
#[derive(Clone, Debug)]
pub struct Art {
    pub angle: f32,
    pub base: Stops,
    pub glows: Vec<(f32, f32, f32, f32, Color32)>, // w, h, x, y (fractions), colour
}

impl Art {
    pub fn color(&self, u: f32, v: f32, aspect: f32) -> Color32 {
        let a = self.angle.to_radians();
        // CSS angle: 0deg = to top, 90deg = to right.
        let (dx, dy) = (a.sin(), -a.cos());
        let (cx, cy) = (u - 0.5, (v - 0.5) / aspect.max(0.01));
        let len = 0.5 * dx.abs() + 0.5 / aspect.max(0.01) * dy.abs();
        let t = ((cx * dx + cy * dy) / len.max(1e-3)) * 0.5 + 0.5;
        let mut c = self.base.at(t.clamp(0.0, 1.0));
        for &(w, h, x, y, g) in &self.glows {
            let d = (((u - x) / w).powi(2) + ((v - y) / h).powi(2)).sqrt();
            if d < 1.0 {
                let k = 1.0 - d;
                c = over(c, g.gamma_multiply(k));
            }
        }
        c
    }
}

/// Source-over for unmultiplied-ish colours.
pub fn over(dst: Color32, src: Color32) -> Color32 {
    let s = src.to_srgba_unmultiplied();
    let d = dst.to_srgba_unmultiplied();
    let a = s[3] as f32 / 255.0;
    let mix = |x: u8, y: u8| (x as f32 * a + y as f32 * (1.0 - a)).round() as u8;
    let out_a = (a + d[3] as f32 / 255.0 * (1.0 - a)).min(1.0);
    Color32::from_rgba_unmultiplied(mix(s[0], d[0]), mix(s[1], d[1]), mix(s[2], d[2]), (out_a * 255.0) as u8)
}

/// Placeholder artwork palettes, taken from the design's mock posters, picked
/// deterministically from an item id so missing art still looks intentional.
pub fn placeholder_art(seed: &str) -> Art {
    let mut h: u32 = 2166136261;
    for b in seed.bytes() {
        h = (h ^ b as u32).wrapping_mul(16777619);
    }
    let s = |v: &[(f32, u32)]| Stops(v.iter().map(|&(t, c)| (t, hex(c))).collect());
    let g = |w, hh, x, y, c: u32| (w, hh, x, y, hex(c));
    match h % 10 {
        0 => Art { angle: 180.0, base: s(&[(0.0, 0x0B1D3A), (0.6, 0x16345E), (1.0, 0x050A14)]), glows: vec![g(0.7, 0.36, 0.5, 0.6, 0xF4D58D)] },
        1 => Art { angle: 180.0, base: s(&[(0.0, 0x5A1A0E), (1.0, 0x1A0705)]), glows: vec![g(0.6, 0.4, 0.5, 0.38, 0xFFB36B)] },
        2 => Art { angle: 180.0, base: s(&[(0.0, 0xBFD8EE), (0.46, 0xE8E2B8), (0.54, 0x6E8B3D), (1.0, 0x2E4420)]), glows: vec![] },
        3 => Art {
            angle: 180.0,
            base: s(&[(0.0, 0x0A0A14), (1.0, 0x05050A)]),
            glows: vec![g(0.46, 0.3, 0.36, 0.34, 0xB9A6FF), g(0.46, 0.3, 0.66, 0.48, 0x5CE0D8)],
        },
        4 => Art { angle: 135.0, base: s(&[(0.0, 0x0F3D2E), (0.5, 0x2A9A72), (1.0, 0x0A1F18)]), glows: vec![] },
        5 => Art { angle: 180.0, base: s(&[(0.0, 0x5C1F33), (1.0, 0x12060B)]), glows: vec![g(0.5, 0.32, 0.5, 0.3, 0xF6C1C1)] },
        6 => Art { angle: 180.0, base: s(&[(0.0, 0xF2EFE8), (0.48, 0xD9C7A8), (1.0, 0x8A5A3C)]), glows: vec![] },
        7 => Art { angle: 160.0, base: s(&[(0.0, 0x0E2A3A), (0.55, 0x1F5A6B), (1.0, 0xC7D9D4)]), glows: vec![] },
        8 => Art { angle: 180.0, base: s(&[(0.0, 0xC9D6D3), (0.45, 0x7FA3A1), (1.0, 0x2B4A4C)]), glows: vec![] },
        _ => Art {
            angle: 180.0,
            base: s(&[(0.0, 0x2A2D5C), (0.55, 0x6B3F5E), (1.0, 0xC97B5A)]),
            glows: vec![g(0.5, 0.36, 0.72, 0.3, 0xF6C07A)],
        },
    }
}

pub fn paint_art(p: &egui::Painter, r: Rect, rad: f32, art: &Art) {
    let aspect = r.width() / r.height().max(1.0);
    paint_rrect_fn(p, r, rad, 16, |u, v| art.color(u, v, aspect));
}

// ---- Shapes ----------------------------------------------------------------

pub fn cr(r: f32) -> CornerRadius {
    CornerRadius::same(r.round().clamp(0.0, 255.0) as u8)
}

pub fn fill(p: &egui::Painter, r: Rect, rad: f32, c: Color32) {
    p.rect_filled(r, cr(rad), c);
}

/// Glass surface: grey fill plus the 1px inner highlight at 10% white.
pub fn glass_fill(p: &egui::Painter, r: Rect, rad: f32, c: Color32) {
    p.rect_filled(r, cr(rad), c);
    p.rect_stroke(r.shrink(0.5), cr(rad), Stroke::new(1.0, white(0.10)), egui::StrokeKind::Inside);
}

/// Soft drop shadow, as used under menus, dialogs and hovered posters.
pub fn shadow(p: &egui::Painter, r: Rect, rad: f32, offset_y: f32, blur: f32, alpha: f32) {
    let s = egui::epaint::Shadow {
        offset: [0, offset_y.round() as i8],
        blur: blur.min(255.0) as u8,
        spread: 0,
        color: black(alpha),
    };
    p.add(s.as_shape(r, cr(rad)));
}

/// Keyboard focus: `0 0 0 3px #000, 0 0 0 6px #6CB4FF`.
pub fn focus_ring(p: &egui::Painter, r: Rect, rad: f32) {
    p.rect_stroke(r.expand(1.5), cr(rad + 1.5), Stroke::new(3.0, GROUND), egui::StrokeKind::Middle);
    p.rect_stroke(r.expand(4.5), cr(rad + 4.5), Stroke::new(3.0, FOCUS), egui::StrokeKind::Middle);
}

pub fn hairline(p: &egui::Painter, x0: f32, x1: f32, y: f32) {
    p.hline(x0..=x1, y.round() + 0.5, Stroke::new(1.0, white(0.12)));
}

/// Progress bar: 3–4px, track 28–30% white, white fill.
pub fn progress(p: &egui::Painter, r: Rect, frac: f32) {
    let rad = r.height() / 2.0;
    p.rect_filled(r, cr(rad), white(0.3));
    let mut f = r;
    f.set_width(r.width() * frac.clamp(0.0, 1.0));
    if f.width() > 0.5 {
        p.rect_filled(f, cr(rad), Color32::WHITE);
    }
}

/// Scale a rect around its centre (hover 1.03 / press 0.97 / poster lift 1.04).
pub fn scale_rect(r: Rect, s: f32) -> Rect {
    Rect::from_center_size(r.center(), r.size() * s)
}

pub fn initials(name: &str) -> String {
    let mut out = String::new();
    for w in name.split_whitespace().take(2) {
        if let Some(c) = w.chars().next() {
            out.extend(c.to_uppercase());
        }
    }
    if out.is_empty() { "?".into() } else { out }
}

pub fn v(x: f32, y: f32) -> Vec2 {
    vec2(x, y)
}
