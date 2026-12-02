//! Components from the design system, painted directly so they match the
//! mockups: buttons (with hover 1.03 / press 0.97 / focus ring), pills,
//! poster & landscape cards, person circles, inputs, toggles, segmented
//! controls, menus, badges and empty states.

#![allow(dead_code)]

use super::icons::{self, Icon};
use super::theme::*;
use crate::images::Images;
use eframe::egui::{self, Color32, Id, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2, pos2, vec2};

// ---- interaction helpers -------------------------------------------------------

/// Smoothed 0..1 hover and press values for a widget.
pub fn anim(ui: &Ui, resp: &Response) -> (f32, f32) {
    let h = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered() || resp.has_focus(), 0.12);
    let p = ui.ctx().animate_bool_with_time(resp.id.with("p"), resp.is_pointer_button_down_on(), 0.06);
    (h, p)
}

pub fn pointer(resp: Response) -> Response {
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn scale_for(h: f32, p: f32) -> f32 {
    1.0 + 0.03 * h - 0.06 * p
}

// ---- buttons ---------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// White, black text.
    Primary,
    /// #2C2C2E solid.
    Secondary,
    /// rgba(60,60,64,0.6) over artwork.
    Glass,
    /// Text only, underlined on hover.
    Link,
    /// Red text on surface (Sign out, Delete).
    Danger,
}

pub struct Btn<'a> {
    pub label: &'a str,
    pub icon: Option<Icon>,
    pub kind: Kind,
    pub h: f32,
    pub font: f32,
    pub pad: f32,
    pub width: Option<f32>,
    pub enabled: bool,
    pub radius: f32,
}

impl<'a> Btn<'a> {
    pub fn new(label: &'a str, kind: Kind) -> Self {
        Btn { label, icon: None, kind, h: 52.0, font: 17.0, pad: 28.0, width: None, enabled: true, radius: R_BUTTON }
    }
    pub fn primary(label: &'a str) -> Self {
        Self::new(label, Kind::Primary)
    }
    pub fn secondary(label: &'a str) -> Self {
        Self::new(label, Kind::Secondary).pad(24.0)
    }
    pub fn glass(label: &'a str) -> Self {
        Self::new(label, Kind::Glass).pad(24.0)
    }
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    pub fn small(mut self) -> Self {
        self.h = 44.0;
        self.font = 15.0;
        self.pad = 18.0;
        self.radius = 12.0;
        self
    }
    pub fn medium(mut self) -> Self {
        self.h = 48.0;
        self.font = 15.0;
        self.pad = 24.0;
        self
    }
    pub fn pad(mut self, p: f32) -> Self {
        self.pad = p;
        self
    }
    pub fn h(mut self, h: f32) -> Self {
        self.h = h;
        self
    }
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
    pub fn enabled(mut self, e: bool) -> Self {
        self.enabled = e;
        self
    }
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = r;
        self
    }

    pub fn measure(&self, ctx: &egui::Context) -> Vec2 {
        let ts = Ts::new(self.font, W::Semi, TEXT);
        let tw = text_width(ctx, self.label, ts);
        let iw = if self.icon.is_some() { 16.0 + 10.0 } else { 0.0 };
        vec2(self.width.unwrap_or(tw + iw + self.pad * 2.0), self.h)
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let size = self.measure(ui.ctx());
        let sense = if self.enabled { Sense::click() } else { Sense::hover() };
        let (rect, resp) = ui.allocate_exact_size(size, sense);
        self.paint(ui, rect, &resp);
        if self.enabled { pointer(resp) } else { resp }
    }

    pub fn show_at(self, ui: &mut Ui, rect: Rect) -> Response {
        let sense = if self.enabled { Sense::click() } else { Sense::hover() };
        let resp = ui.interact(rect, ui.id().with(("btn", self.label, rect.min.x as i32, rect.min.y as i32)), sense);
        self.paint(ui, rect, &resp);
        if self.enabled { pointer(resp) } else { resp }
    }

    fn paint(&self, ui: &Ui, rect: Rect, resp: &Response) {
        let (h, p) = anim(ui, resp);
        let r = scale_rect(rect, if self.enabled { scale_for(h, p) } else { 1.0 });
        let painter = ui.painter();
        let (bg, fg) = if !self.enabled {
            (RAISED, TEXT3)
        } else {
            match self.kind {
                Kind::Primary => (lerp_color(lerp_color(ACTION, TEXT_HI, h), hex(0xC2C2C8), p), Color32::BLACK),
                Kind::Secondary => (lerp_color(RAISED, hex(0x3A3A3C), h), TEXT),
                Kind::Glass => (lerp_color(glass_button(), rgba(80, 80, 86, 0.7), h), TEXT),
                Kind::Link => (Color32::TRANSPARENT, TEXT),
                Kind::Danger => (lerp_color(Color32::TRANSPARENT, RAISED, h), DANGER),
            }
        };
        if bg != Color32::TRANSPARENT {
            fill(painter, r, self.radius * r.height() / rect.height(), bg);
            if self.kind == Kind::Glass {
                painter.rect_stroke(r.shrink(0.5), cr(self.radius), Stroke::new(1.0, white(0.08)), egui::StrokeKind::Inside);
            }
        }
        let ts = Ts::new(self.font * r.height() / rect.height(), W::Semi, fg);
        let g = galley1(ui.ctx(), self.label, ts, r.width());
        let iw = if self.icon.is_some() { 16.0 + 10.0 } else { 0.0 };
        let total = g.size().x + iw;
        let mut x = r.center().x - total / 2.0;
        if let Some(i) = self.icon {
            icons::draw(painter, i, pos2(x + 8.0, r.center().y), 16.0, fg);
            x += iw;
        }
        let ty = r.center().y - g.size().y / 2.0;
        if self.kind == Kind::Link {
            painter.hline(x..=x + g.size().x, ty + g.size().y - 1.0, Stroke::new(1.0, fg.gamma_multiply(0.6 + 0.4 * h)));
        }
        painter.galley(pos2(x, ty), g, fg);
        if resp.has_focus() {
            focus_ring(painter, rect, self.radius);
        }
    }
}

/// Round icon button (52 / 44 px). `on` = white fill, black icon.
pub fn icon_button(ui: &mut Ui, icon: Icon, size: f32, kind: Kind, on: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    paint_icon_button(ui, rect, &resp, icon, kind, on);
    pointer(resp)
}

pub fn icon_button_at(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash + std::fmt::Debug, icon: Icon, kind: Kind, on: bool) -> Response {
    let resp = ui.interact(rect, ui.id().with(id), Sense::click());
    paint_icon_button(ui, rect, &resp, icon, kind, on);
    pointer(resp)
}

fn paint_icon_button(ui: &Ui, rect: Rect, resp: &Response, icon: Icon, kind: Kind, on: bool) {
    let (h, p) = anim(ui, resp);
    let r = scale_rect(rect, scale_for(h, p));
    let painter = ui.painter();
    let (bg, fg) = if on {
        (lerp_color(TEXT, TEXT_HI, h), Color32::BLACK)
    } else {
        match kind {
            Kind::Glass => (lerp_color(glass_button(), rgba(80, 80, 86, 0.7), h), TEXT),
            Kind::Link => (lerp_color(Color32::TRANSPARENT, white(0.1), h), TEXT),
            _ => (lerp_color(RAISED, hex(0x3A3A3C), h), TEXT),
        }
    };
    painter.circle_filled(r.center(), r.width() / 2.0, bg);
    let isz = if rect.width() >= 50.0 { 18.0 } else { 18.0 };
    icons::draw(painter, icon, r.center(), isz, fg);
    if resp.has_focus() {
        focus_ring(painter, rect, rect.width() / 2.0);
    }
}

// ---- pills -----------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Chevron {
    None,
    Down,
    Up,
}

/// Filter pill: 44px, radius full, #1C1C1E (or white when selected/active).
pub fn pill(ui: &mut Ui, label: &str, selected: bool, chevron: Chevron) -> Response {
    pill_ex(ui, label, None, selected, chevron, SURFACE)
}

pub fn pill_ex(ui: &mut Ui, label: &str, prefix: Option<&str>, selected: bool, chevron: Chevron, base: Color32) -> Response {
    let w = if selected { W::Semi } else { W::Medium };
    let ts = Ts::new(15.0, w, TEXT);
    let pre_w = prefix.map(|p| text_width(ui.ctx(), p, Ts::new(15.0, W::Medium, TEXT2)) + 8.0).unwrap_or(0.0);
    let tw = text_width(ui.ctx(), label, ts);
    let cw = if chevron != Chevron::None { 8.0 + 14.0 } else { 0.0 };
    let size = vec2(18.0 * 2.0 + pre_w + tw + cw, 44.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let (h, p) = anim(ui, &resp);
    let painter = ui.painter();
    let r = scale_rect(rect, 1.0 + 0.02 * h - 0.04 * p);
    let (bg, fg) = if selected { (lerp_color(TEXT, TEXT_HI, h), Color32::BLACK) } else { (lerp_color(base, hex(0x3A3A3C), h * 0.6), TEXT) };
    fill(painter, r, 22.0, bg);
    let mut x = r.left() + 18.0;
    if let Some(pf) = prefix {
        let g = galley1(ui.ctx(), pf, Ts::new(15.0, W::Medium, if selected { hex(0x48484A) } else { TEXT2 }), 400.0);
        painter.galley(pos2(x, r.center().y - g.size().y / 2.0), g.clone(), TEXT2);
        x += pre_w;
    }
    let g = galley1(ui.ctx(), label, ts.color(fg), 600.0);
    painter.galley(pos2(x, r.center().y - g.size().y / 2.0), g, fg);
    x += tw + 8.0;
    match chevron {
        Chevron::Down => icons::draw(painter, Icon::ChevronDown, pos2(x + 7.0, r.center().y), 14.0, if selected { Color32::BLACK } else { TEXT2 }),
        Chevron::Up => icons::draw(painter, Icon::ChevronUp, pos2(x + 7.0, r.center().y), 14.0, if selected { Color32::BLACK } else { TEXT2 }),
        Chevron::None => {}
    }
    if resp.has_focus() {
        focus_ring(painter, rect, 22.0);
    }
    pointer(resp)
}

/// Segmented tab group inside a glass/surface pill (nav bar, season tabs, All films/Collections).
/// Returns the index clicked this frame.
pub fn tabs(ui: &mut Ui, items: &[&str], selected: usize, glass_bg: bool, trailing_search: Option<bool>) -> Option<usize> {
    let ts = Ts::new(15.0, W::Medium, TEXT);
    let widths: Vec<f32> = items.iter().map(|s| text_width(ui.ctx(), s, ts.w(W::Semi)) + 36.0).collect();
    let search_w = if trailing_search.is_some() { 48.0 } else { 0.0 };
    let total = widths.iter().sum::<f32>() + 2.0 * (items.len().saturating_sub(1)) as f32 + 8.0 + search_w + if search_w > 0.0 { 2.0 } else { 0.0 };
    let (rect, _) = ui.allocate_exact_size(vec2(total, 52.0), Sense::hover());
    let painter = ui.painter().clone();
    if glass_bg {
        glass_fill(&painter, rect, 26.0, glass());
    } else {
        fill(&painter, rect, 26.0, SURFACE);
    }
    let mut x = rect.left() + 4.0;
    let mut clicked = None;
    for (i, (label, w)) in items.iter().zip(&widths).enumerate() {
        let r = Rect::from_min_size(pos2(x, rect.top() + 4.0), vec2(*w, 44.0));
        let resp = pointer(ui.interact(r, ui.id().with(("tab", label, i)), Sense::click()));
        let (h, _) = anim(ui, &resp);
        let sel = i == selected && trailing_search != Some(true);
        if sel {
            fill(&painter, r, 22.0, if glass_bg { white(0.18) } else { hex(0x3A3A3C) });
        } else if h > 0.0 {
            fill(&painter, r, 22.0, white(0.08 * h));
        }
        let g = galley1(ui.ctx(), label, ts.w(if sel { W::Semi } else { W::Medium }), 400.0);
        painter.galley(pos2(r.center().x - g.size().x / 2.0, r.center().y - g.size().y / 2.0), g, TEXT);
        if resp.has_focus() {
            focus_ring(&painter, r, 22.0);
        }
        if resp.clicked() {
            clicked = Some(i);
        }
        x += w + 2.0;
    }
    if let Some(active) = trailing_search {
        let r = Rect::from_min_size(pos2(x, rect.top() + 4.0), vec2(44.0, 44.0));
        let resp = pointer(ui.interact(r, ui.id().with("tab-search"), Sense::click()));
        let (h, _) = anim(ui, &resp);
        if active {
            painter.circle_filled(r.center(), 22.0, white(0.18));
        } else if h > 0.0 {
            painter.circle_filled(r.center(), 22.0, white(0.08 * h));
        }
        icons::draw(&painter, Icon::Search, r.center(), 18.0, TEXT);
        if resp.clicked() {
            clicked = Some(items.len());
        }
    }
    clicked
}

/// Segmented control (Skip buttons 5/10/30 s, subtitle size).
pub fn segmented(ui: &mut Ui, items: &[&str], selected: usize) -> Option<usize> {
    let ts = Ts::new(15.0, W::Regular, TEXT);
    let widths: Vec<f32> = items.iter().map(|s| text_width(ui.ctx(), s, ts.w(W::Semi)) + 28.0).collect();
    let total = widths.iter().sum::<f32>() + 2.0 * (items.len() - 1) as f32 + 6.0;
    let (rect, _) = ui.allocate_exact_size(vec2(total, 50.0), Sense::hover());
    let painter = ui.painter().clone();
    fill(&painter, rect, 12.0, RAISED);
    let mut x = rect.left() + 3.0;
    let mut out = None;
    for (i, (s, w)) in items.iter().zip(&widths).enumerate() {
        let r = Rect::from_min_size(pos2(x, rect.top() + 3.0), vec2(*w, 44.0));
        let resp = pointer(ui.interact(r, ui.id().with(("seg", s, i)), Sense::click()));
        let (h, _) = anim(ui, &resp);
        if i == selected {
            fill(&painter, r, 9.0, hex(0x636366));
        } else if h > 0.0 {
            fill(&painter, r, 9.0, white(0.06 * h));
        }
        let g = galley1(ui.ctx(), s, ts.w(if i == selected { W::Semi } else { W::Regular }), 300.0);
        painter.galley(pos2(r.center().x - g.size().x / 2.0, r.center().y - g.size().y / 2.0), g, TEXT);
        if resp.has_focus() {
            focus_ring(&painter, r, 9.0);
        }
        if resp.clicked() {
            out = Some(i);
        }
        x += w + 2.0;
    }
    out
}

/// iOS-style switch, 52×32.
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(52.0, 44.0), Sense::click());
    let resp = pointer(resp);
    if resp.clicked() {
        *on = !*on;
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.15);
    let track = Rect::from_center_size(rect.center(), vec2(52.0, 32.0));
    let painter = ui.painter();
    fill(painter, track, 16.0, lerp_color(hex(0x48484A), POSITIVE, t));
    let cx = track.left() + 16.0 + (track.width() - 32.0) * t;
    painter.circle_filled(pos2(cx, track.center().y), 14.0, Color32::WHITE);
    if resp.has_focus() {
        focus_ring(painter, track, 16.0);
    }
    resp
}

/// Settings select button: "Original, direct play ⌄" on #2C2C2E, radius 12.
pub fn select_button(ui: &mut Ui, label: &str) -> Response {
    let ts = Ts::new(15.0, W::Regular, TEXT);
    let tw = text_width(ui.ctx(), label, ts);
    let (rect, resp) = ui.allocate_exact_size(vec2(tw + 14.0 * 2.0 + 8.0 + 14.0, 44.0), Sense::click());
    let (h, _) = anim(ui, &resp);
    let painter = ui.painter();
    fill(painter, rect, 12.0, lerp_color(RAISED, hex(0x3A3A3C), h));
    let g = galley1(ui.ctx(), label, ts, 600.0);
    painter.galley(pos2(rect.left() + 14.0, rect.center().y - g.size().y / 2.0), g, TEXT);
    icons::draw(painter, Icon::ChevronDown, pos2(rect.right() - 14.0 - 7.0, rect.center().y), 14.0, TEXT2);
    if resp.has_focus() {
        focus_ring(painter, rect, 12.0);
    }
    pointer(resp)
}

/// Outlined quality badge ("4K", "HDR", "5.1", "CC").
pub fn badge(p: &egui::Painter, pos: Pos2, text: &str, color: Color32) -> f32 {
    let ts = Ts::new(11.0, W::Semi, color).track(0.0);
    let g = galley1(p.ctx(), text, ts, 200.0);
    let r = Rect::from_min_size(pos, vec2(g.size().x + 12.0, g.size().y + 4.0));
    p.rect_stroke(r, cr(5.0), Stroke::new(1.0, color.gamma_multiply(0.75)), egui::StrokeKind::Inside);
    p.galley(pos2(r.left() + 6.0, r.top() + 2.0), g, color);
    r.width()
}

/// "Drama · 2021 · 2 h 14 min [4K] [HDR]" meta row. Returns its height.
pub fn meta_row(ui: &mut Ui, parts: &[String], badges: &[String]) {
    let ts = Ts::new(13.0, W::Semi, TEXT_HI);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let mut first = true;
        for p in parts.iter().filter(|p| !p.is_empty()) {
            if !first {
                ui.label(egui::RichText::new("·").font(font(13.0, W::Semi)).color(TEXT_HI));
            }
            first = false;
            let g = galley1(ui.ctx(), p, ts, 400.0);
            let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover());
            ui.painter().galley(r.min, g, TEXT_HI);
        }
        for b in badges {
            let w = text_width(ui.ctx(), b, Ts::new(11.0, W::Semi, TEXT).track(0.0)) + 12.0;
            let (r, _) = ui.allocate_exact_size(vec2(w, 18.0), Sense::hover());
            badge(ui.painter(), r.min, b, TEXT);
        }
    });
}

// ---- text input ---------------------------------------------------------------

pub struct Field<'a> {
    pub text: &'a mut String,
    pub hint: &'a str,
    pub password: bool,
    pub error: bool,
    pub h: f32,
    pub font: f32,
    pub width: f32,
    pub radius: f32,
    pub icon: Option<Icon>,
    pub id: Id,
}

impl<'a> Field<'a> {
    pub fn new(id: impl std::hash::Hash + std::fmt::Debug, text: &'a mut String, width: f32) -> Self {
        Field { text, hint: "", password: false, error: false, h: 56.0, font: 17.0, width, radius: 16.0, icon: None, id: Id::new(id) }
    }
    pub fn hint(mut self, h: &'a str) -> Self {
        self.hint = h;
        self
    }
    pub fn password(mut self) -> Self {
        self.password = true;
        self
    }
    pub fn error(mut self, e: bool) -> Self {
        self.error = e;
        self
    }
    pub fn h(mut self, h: f32) -> Self {
        self.h = h;
        self
    }
    pub fn font(mut self, f: f32) -> Self {
        self.font = f;
        self
    }
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = r;
        self
    }
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let (rect, _) = ui.allocate_exact_size(vec2(self.width, self.h), Sense::hover());
        self.show_at(ui, rect)
    }

    pub fn show_at(self, ui: &mut Ui, rect: Rect) -> Response {
        let painter = ui.painter().clone();
        fill(&painter, rect, self.radius, SURFACE);
        let left = if self.icon.is_some() { 56.0 } else { 18.0 };
        if let Some(i) = self.icon {
            icons::draw(&painter, i, pos2(rect.left() + 32.0, rect.center().y), 22.0, TEXT2);
        }
        let inner = Rect::from_min_max(pos2(rect.left() + left, rect.top()), pos2(rect.right() - 18.0, rect.bottom()));
        let te = egui::TextEdit::singleline(self.text)
            .id(self.id)
            .frame(egui::Frame::NONE)
            .password(self.password)
            .font(font(self.font, W::Regular))
            .text_color(TEXT)
            .hint_text(egui::RichText::new(self.hint).color(TEXT3).font(font(self.font, W::Regular)))
            .vertical_align(egui::Align::Center)
            .margin(egui::Margin::ZERO)
            .desired_width(inner.width());
        let resp = ui.put(inner, te);
        let focused = resp.has_focus();
        if self.error {
            painter.rect_stroke(rect.shrink(1.0), cr(self.radius), Stroke::new(2.0, hex(0xFF6961)), egui::StrokeKind::Inside);
        } else if focused {
            painter.rect_stroke(rect.shrink(0.75), cr(self.radius), Stroke::new(1.5, white(0.45)), egui::StrokeKind::Inside);
        }
        resp
    }
}

// ---- menus --------------------------------------------------------------------

pub enum MenuItem<'a> {
    /// label, checked, trailing caption
    Item(&'a str, bool, Option<&'a str>),
    /// Two-line item (audio tracks): label, sub, checked.
    Item2(&'a str, &'a str, bool),
    Danger(&'a str),
    Sep,
}

/// Paint a menu panel at `pos` (top-left) with `width`. Returns clicked index.
/// Glass: rgba(44,44,46,0.82) + 30px blur, radius 16, items 44px radius 10.
pub fn menu(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, pos: Pos2, width: f32, items: &[MenuItem]) -> (Rect, Option<usize>) {
    let id = Id::new(id);
    let mut h = 12.0;
    for it in items {
        h += match it {
            MenuItem::Sep => 13.0,
            MenuItem::Item2(..) => 48.0,
            _ => 44.0,
        };
    }
    let rect = Rect::from_min_size(pos, vec2(width, h));
    let mut clicked = None;
    egui::Area::new(id).order(egui::Order::Foreground).fixed_pos(pos).show(ui.ctx(), |ui| {
        let painter = ui.painter();
        shadow(painter, rect, 16.0, 24.0, 60.0, 0.6);
        glass_fill(painter, rect, 16.0, glass_menu());
        let (_, _) = ui.allocate_exact_size(rect.size(), Sense::click()); // swallow clicks on the panel
        let mut y = rect.top() + 6.0;
        for (i, it) in items.iter().enumerate() {
            match it {
                MenuItem::Sep => {
                    ui.painter().hline(rect.left() + 18.0..=rect.right() - 18.0, y + 6.5, Stroke::new(1.0, white(0.14)));
                    y += 13.0;
                }
                MenuItem::Item(label, checked, trailing) => {
                    let r = Rect::from_min_size(pos2(rect.left() + 6.0, y), vec2(width - 12.0, 44.0));
                    let resp = pointer(ui.interact(r, id.with(i), Sense::click()));
                    let p = ui.painter();
                    if *checked || resp.hovered() || resp.has_focus() {
                        fill(p, r, 10.0, white(if *checked { 0.12 } else { 0.08 }));
                    }
                    let ts = Ts::new(15.0, if *checked { W::Semi } else { W::Regular }, TEXT);
                    let g = galley1(ui.ctx(), label, ts, width - 60.0);
                    p.galley(pos2(r.left() + 12.0, r.center().y - g.size().y / 2.0), g, TEXT);
                    if *checked {
                        icons::draw(p, Icon::Check, pos2(r.right() - 20.0, r.center().y), 16.0, TEXT);
                    } else if let Some(t) = trailing {
                        draw_text_aligned(p, pos2(r.right() - 12.0, r.center().y), egui::Align2::RIGHT_CENTER, t, CAPTION, 200.0);
                    }
                    if resp.clicked() {
                        clicked = Some(i);
                    }
                    y += 44.0;
                }
                MenuItem::Item2(label, sub, checked) => {
                    let r = Rect::from_min_size(pos2(rect.left() + 6.0, y), vec2(width - 12.0, 48.0));
                    let resp = pointer(ui.interact(r, id.with(i), Sense::click()));
                    let p = ui.painter();
                    if *checked || resp.hovered() {
                        fill(p, r, 10.0, white(if *checked { 0.12 } else { 0.08 }));
                    }
                    draw_text(p, pos2(r.left() + 12.0, r.top() + 6.0), label, Ts::new(15.0, if *checked { W::Semi } else { W::Regular }, TEXT), width - 60.0, 1);
                    draw_text(p, pos2(r.left() + 12.0, r.top() + 26.0), sub, Ts::new(12.0, W::Regular, TEXT2), width - 60.0, 1);
                    if *checked {
                        icons::draw(p, Icon::Check, pos2(r.right() - 20.0, r.center().y), 16.0, TEXT);
                    }
                    if resp.clicked() {
                        clicked = Some(i);
                    }
                    y += 48.0;
                }
                MenuItem::Danger(label) => {
                    let r = Rect::from_min_size(pos2(rect.left() + 6.0, y), vec2(width - 12.0, 44.0));
                    let resp = pointer(ui.interact(r, id.with(i), Sense::click()));
                    let p = ui.painter();
                    if resp.hovered() {
                        fill(p, r, 10.0, white(0.08));
                    }
                    draw_text_aligned(p, pos2(r.left() + 12.0, r.center().y), egui::Align2::LEFT_CENTER, label, BODY.color(DANGER), width);
                    if resp.clicked() {
                        clicked = Some(i);
                    }
                    y += 44.0;
                }
            }
        }
    });
    (rect, clicked)
}

/// True if the user clicked outside `rect` this frame (or pressed Escape) — closes popups.
pub fn dismissed(ui: &Ui, rect: Rect, also_inside: Option<Rect>) -> bool {
    // Consume Escape so it closes only the popup, not the page behind it.
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        return true;
    }
    ui.input(|i| {
        if i.pointer.any_pressed() {
            if let Some(p) = i.pointer.interact_pos() {
                return !rect.contains(p) && !also_inside.is_some_and(|r| r.contains(p));
            }
        }
        false
    })
}

// ---- artwork ------------------------------------------------------------------

/// Artwork in a rounded rect: the image if loaded, else the placeholder gradient.
pub fn artwork(p: &egui::Painter, images: &mut Images, url: Option<&str>, seed: &str, r: Rect, rad: f32) {
    let tex = url.and_then(|u| images.get(u).map(|t| (t.id(), t.size_vec2())));
    match tex {
        Some((id, size)) => {
            // object-fit: cover
            let ar = size.x / size.y.max(1.0);
            let rr = r.width() / r.height().max(1.0);
            let uv = if ar > rr {
                let w = rr / ar;
                Rect::from_min_max(pos2(0.5 - w / 2.0, 0.0), pos2(0.5 + w / 2.0, 1.0))
            } else {
                let h = ar / rr;
                Rect::from_min_max(pos2(0.0, 0.5 - h / 2.0), pos2(1.0, 0.5 + h / 2.0))
            };
            image_rounded(p, id, r, uv, rad, Color32::WHITE);
        }
        None => {
            paint_art(p, r, rad, &placeholder_art(seed));
        }
    }
}

/// Textured rounded rect (clipped by tessellating the rounded outline).
pub fn image_rounded(p: &egui::Painter, tex: egui::TextureId, r: Rect, uv: Rect, rad: f32, tint: Color32) {
    if rad <= 0.5 {
        p.image(tex, r, uv, tint);
        return;
    }
    let rad = rad.min(r.width() / 2.0).min(r.height() / 2.0);
    let mut mesh = egui::Mesh::with_texture(tex);
    let to_uv = |q: Pos2| pos2(uv.left() + (q.x - r.left()) / r.width() * uv.width(), uv.top() + (q.y - r.top()) / r.height() * uv.height());
    let c = r.center();
    mesh.vertices.push(egui::epaint::Vertex { pos: c, uv: to_uv(c), color: tint });
    let n = 8;
    let corners = [
        (pos2(r.right() - rad, r.top() + rad), -90.0f32),
        (pos2(r.right() - rad, r.bottom() - rad), 0.0),
        (pos2(r.left() + rad, r.bottom() - rad), 90.0),
        (pos2(r.left() + rad, r.top() + rad), 180.0),
    ];
    for (cc, a0) in corners {
        for k in 0..=n {
            let a = (a0 + 90.0 * k as f32 / n as f32).to_radians();
            let q = cc + vec2(a.cos(), a.sin()) * rad;
            mesh.vertices.push(egui::epaint::Vertex { pos: q, uv: to_uv(q), color: tint });
        }
    }
    let count = mesh.vertices.len() as u32;
    for i in 1..count {
        let j = if i + 1 < count { i + 1 } else { 1 };
        mesh.add_triangle(0, i, j);
    }
    p.add(mesh);
}

pub struct PosterState {
    pub progress: Option<f32>,
    pub watched: bool,
    pub unwatched: Option<i64>,
}

/// Poster card (2:3) with title over a bottom scrim, optional progress,
/// watched check or unwatched-count badge, hover lift + white ring + play.
/// `show_title_overlay`: the design prints the title on the artwork.
pub fn poster(
    ui: &mut Ui,
    images: &mut Images,
    id: &str,
    url: Option<&str>,
    title: &str,
    caption: &str,
    caption2: Option<&str>,
    width: f32,
    st: &PosterState,
) -> Response {
    let art_h = width * 1.5;
    let cap_h = if caption.is_empty() { 0.0 } else { 10.0 + 18.0 } + if caption2.is_some() { 18.0 } else { 0.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(width, art_h + cap_h), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let art = Rect::from_min_size(rect.min, vec2(width, art_h));
    let art_resp = ui.interact(art, resp.id.with("art"), Sense::hover());
    let hover = resp.hovered() || art_resp.hovered() || resp.has_focus();
    let h = ui.ctx().animate_bool_with_time(resp.id.with("lift"), hover, 0.15);
    let r = scale_rect(art, 1.0 + 0.04 * h);
    let p = ui.painter();
    if h > 0.0 {
        shadow(p, r, R_POSTER, 24.0 * h, 48.0, 0.6 * h);
    }
    artwork(p, images, url, id, r, R_POSTER);
    // Scrim: linear-gradient(180deg, transparent 50%, rgba(0,0,0,0.82) 100%), title on top.
    vgradient(p, r, R_POSTER, &Stops(vec![(0.0, Color32::TRANSPARENT), (0.5, Color32::TRANSPARENT), (1.0, black(0.82))]));
    let title_bottom = if st.progress.is_some() { 18.0 } else { 14.0 };
    let g = galley(ui.ctx(), title, CARD_TITLE, r.width() - 28.0, 3);
    p.galley(pos2(r.left() + 14.0, r.bottom() - title_bottom - g.size().y), g, TEXT);
    if let Some(f) = st.progress {
        progress(p, Rect::from_min_size(pos2(r.left() + 14.0, r.bottom() - 11.0), vec2(r.width() - 28.0, 3.0)), f);
    }
    if st.watched {
        let c = pos2(r.right() - 22.0, r.top() + 22.0);
        p.circle_filled(c, 12.0, TEXT);
        icons::draw_w(p, Icon::Check, c, 12.0, Color32::BLACK, 1.66);
    } else if let Some(n) = st.unwatched {
        let t = n.to_string();
        let g = galley1(ui.ctx(), &t, Ts::new(13.0, W::Bold, Color32::BLACK), 80.0);
        let w = (g.size().x + 14.0).max(24.0);
        let br = Rect::from_min_size(pos2(r.right() - 10.0 - w, r.top() + 10.0), vec2(w, 24.0));
        fill(p, br, 12.0, TEXT);
        p.galley(pos2(br.center().x - g.size().x / 2.0, br.center().y - g.size().y / 2.0), g, Color32::BLACK);
    }
    if h > 0.01 {
        p.rect_stroke(r.expand(1.5), cr(R_POSTER + 1.5), Stroke::new(3.0, white(h)), egui::StrokeKind::Middle);
        let c = pos2(r.center().x, r.top() + r.height() * 0.4);
        p.circle_filled(c, 28.0, glass().gamma_multiply(h));
        icons::draw(p, Icon::Play, c + vec2(2.0, 0.0), 22.0, white(h));
    }
    if resp.has_focus() {
        focus_ring(p, r, R_POSTER);
    }
    let mut y = art.bottom() + 10.0;
    if !caption.is_empty() {
        draw_text(p, pos2(rect.left(), y), caption, CAPTION, width, 1);
        y += 18.0;
    }
    if let Some(c2) = caption2 {
        draw_text(p, pos2(rect.left(), y), c2, CAPTION, width, 1);
    }
    pointer(resp)
}

/// Landscape card (16:9) for Continue watching: title + progress on artwork,
/// two caption lines below.
pub fn landscape(
    ui: &mut Ui,
    images: &mut Images,
    id: &str,
    url: Option<&str>,
    title: &str,
    line1: &str,
    line2: &str,
    width: f32,
    prog: Option<f32>,
) -> Response {
    let art_h = width * 9.0 / 16.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, art_h + 10.0 + 40.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let art = Rect::from_min_size(rect.min, vec2(width, art_h));
    let h = ui.ctx().animate_bool_with_time(resp.id.with("lift"), resp.hovered() || resp.has_focus(), 0.15);
    let r = scale_rect(art, 1.0 + 0.03 * h);
    let p = ui.painter();
    if h > 0.0 {
        shadow(p, r, R_BUTTON, 20.0 * h, 40.0, 0.5 * h);
    }
    artwork(p, images, url, id, r, R_BUTTON);
    vgradient(p, r, R_BUTTON, &Stops(vec![(0.0, Color32::TRANSPARENT), (0.45, Color32::TRANSPARENT), (1.0, black(0.78))]));
    let bottom = if prog.is_some() { 22.0 } else { 16.0 };
    let g = galley1(ui.ctx(), title, Ts::new(20.0, W::Bold, TEXT).track(-0.03).lh(1.1), r.width() - 32.0);
    p.galley(pos2(r.left() + 16.0, r.bottom() - bottom - g.size().y), g, TEXT);
    if let Some(f) = prog {
        progress(p, Rect::from_min_size(pos2(r.left() + 16.0, r.bottom() - 15.0), vec2(r.width() - 32.0, 3.0)), f);
    }
    if h > 0.01 {
        p.rect_stroke(r.expand(1.5), cr(R_BUTTON + 1.5), Stroke::new(3.0, white(h)), egui::StrokeKind::Middle);
    }
    if resp.has_focus() {
        focus_ring(p, r, R_BUTTON);
    }
    draw_text(p, pos2(rect.left(), art.bottom() + 10.0), line1, BODY_SEMI, width, 1);
    draw_text(p, pos2(rect.left(), art.bottom() + 31.0), line2, CAPTION, width, 1);
    pointer(resp)
}

/// Person circle (120px) with initials fallback, name and role underneath.
pub fn person(ui: &mut Ui, images: &mut Images, id: &str, url: Option<&str>, name: &str, role: &str, d: f32) -> Response {
    let w = d + 28.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, d + 12.0 + 40.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let (h, _) = anim(ui, &resp);
    let c = pos2(rect.center().x, rect.top() + d / 2.0);
    let p = ui.painter();
    let circle = Rect::from_center_size(c, vec2(d, d) * (1.0 + 0.03 * h));
    let tex = url.and_then(|u| images.get(u).map(|t| (t.id(), t.size_vec2())));
    match tex {
        Some((tid, size)) => {
            let ar = size.x / size.y.max(1.0);
            let uv = if ar > 1.0 {
                Rect::from_min_max(pos2(0.5 - 0.5 / ar, 0.0), pos2(0.5 + 0.5 / ar, 1.0))
            } else {
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, ar.max(0.01)))
            };
            image_rounded(p, tid, circle, uv, circle.width() / 2.0, Color32::WHITE);
        }
        None => {
            p.circle_filled(c, circle.width() / 2.0, RAISED);
            let ts = Ts::new(d * 0.3, W::Bold, hex(0xC2C2C8)).track(-0.02);
            draw_text_aligned(p, c, egui::Align2::CENTER_CENTER, &initials(name), ts, d);
        }
    }
    if h > 0.01 {
        p.circle_stroke(c, circle.width() / 2.0 + 1.5, Stroke::new(3.0, white(h)));
    }
    if resp.has_focus() {
        focus_ring(p, circle, d / 2.0);
    }
    let ty = rect.top() + d + 12.0;
    draw_text_aligned(p, pos2(rect.center().x, ty), egui::Align2::CENTER_TOP, name, BODY_SEMI, w + 20.0);
    draw_text_aligned(p, pos2(rect.center().x, ty + 20.0), egui::Align2::CENTER_TOP, role, CAPTION, w + 20.0);
    pointer(resp)
}

// ---- states -------------------------------------------------------------------

/// Empty / error state card. Returns (primary clicked, secondary clicked).
pub fn empty_state(ui: &mut Ui, icon: Icon, icon_color: Color32, title: &str, body: &str, primary: Option<&str>, secondary: Option<&str>) -> (bool, bool) {
    let mut out = (false, false);
    ui.vertical_centered(|ui| {
        ui.add_space(8.0);
        let (r, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
        icons::draw(ui.painter(), icon, r.center(), 36.0, icon_color);
        ui.add_space(14.0);
        let g = galley(ui.ctx(), title, Ts::new(19.0, W::Bold, TEXT).track(-0.02), 360.0, 2);
        let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover());
        ui.painter().galley(r.min, g, TEXT);
        ui.add_space(8.0);
        let g = galley(ui.ctx(), body, Ts::new(15.0, W::Regular, TEXT2), 340.0, 4);
        let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover());
        let gw = g.size().x;
        ui.painter().galley(pos2(r.center().x - gw / 2.0, r.top()), g, TEXT2);
        ui.add_space(16.0);
        if let Some(pl) = primary {
            out.0 = Btn::primary(pl).small().show(ui).clicked();
            ui.add_space(8.0);
        }
        if let Some(sl) = secondary {
            out.1 = Btn::secondary(sl).small().show(ui).clicked();
        }
    });
    out
}

/// Loading skeleton block (soft pulse).
pub fn skeleton(ui: &Ui, r: Rect, rad: f32) {
    let t = ui.input(|i| i.time);
    let a = 0.5 + 0.5 * ((t * 2.4).sin() as f32);
    fill(ui.painter(), r, rad, lerp_color(SURFACE, hex(0x242426), a));
    ui.ctx().request_repaint();
}

/// Section heading (22/700/-2%), optionally with a chevron that links somewhere.
pub fn shelf_heading(ui: &mut Ui, text: &str, link: bool) -> Response {
    let g = galley1(ui.ctx(), text, SHELF, 1200.0);
    let w = g.size().x + if link { 6.0 + 16.0 } else { 0.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, g.size().y), if link { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    p.galley(rect.min, g, TEXT);
    if link {
        let (h, _) = anim(ui, &resp);
        icons::draw(p, Icon::ChevronRight, pos2(rect.right() - 8.0 + 3.0 * h, rect.center().y + 1.0), 16.0, lerp_color(TEXT2, TEXT, h));
    }
    if link { pointer(resp) } else { resp }
}

/// Horizontal scroller without a visible bar; mouse wheel scrolls it sideways.
pub fn shelf<R>(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, pad: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let out = egui::ScrollArea::horizontal()
        .id_salt(id)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.add_space(pad);
                ui.spacing_mut().item_spacing.x = 20.0;
                let r = add(ui);
                ui.add_space(pad - 20.0);
                r
            })
            .inner
        });
    out.inner
}

/// Hover/press feedback for a whole row (list views, menus).
pub fn row_bg(ui: &Ui, resp: &Response, r: Rect, rad: f32) {
    let (h, _) = anim(ui, resp);
    if h > 0.0 {
        fill(ui.painter(), r, rad, white(0.06 * h));
    }
    if resp.has_focus() {
        focus_ring(ui.painter(), r, rad);
    }
}

pub fn status_dot(p: &egui::Painter, c: Pos2, color: Color32) {
    p.circle_filled(c, 5.0, color);
}

/// A toast pill (bottom centre): text, optional action, dot colour.
pub fn toast(ui: &Ui, pos: Pos2, text: &str, action: Option<&str>, dot: Option<Color32>) -> (Rect, bool) {
    let ctx = ui.ctx();
    let ts = Ts::new(15.0, W::Regular, TEXT);
    let tw = text_width(ctx, text, ts);
    let aw = action.map(|a| text_width(ctx, a, ts.w(W::Semi)) + 26.0).unwrap_or(0.0);
    let dw = if dot.is_some() { 20.0 } else { 0.0 };
    let w = 18.0 + dw + tw + aw + 18.0;
    let rect = Rect::from_center_size(pos, vec2(w, 44.0));
    let mut clicked = false;
    egui::Area::new(Id::new(("toast", text))).order(egui::Order::Tooltip).fixed_pos(rect.min).show(ctx, |ui| {
        let p = ui.painter();
        shadow(p, rect, 22.0, 12.0, 30.0, 0.5);
        glass_fill(p, rect, 22.0, rgba(38, 38, 40, 0.92));
        let mut x = rect.left() + 18.0;
        if let Some(c) = dot {
            p.circle_filled(pos2(x + 4.0, rect.center().y), 4.0, c);
            x += dw;
        }
        draw_text_aligned(p, pos2(x, rect.center().y), egui::Align2::LEFT_CENTER, text, ts, tw + 2.0);
        if let Some(a) = action {
            let ar = Rect::from_min_max(pos2(rect.right() - aw - 6.0, rect.top() + 4.0), pos2(rect.right() - 4.0, rect.bottom() - 4.0));
            let (_, resp) = ui.allocate_exact_size(rect.size(), Sense::hover());
            let _ = resp;
            let r2 = pointer(ui.interact(ar, Id::new(("toast-a", text)), Sense::click()));
            if r2.hovered() {
                fill(ui.painter(), ar, 18.0, white(0.08));
            }
            draw_text_aligned(ui.painter(), ar.center(), egui::Align2::CENTER_CENTER, a, ts.w(W::Semi), aw);
            clicked = r2.clicked();
        }
    });
    (rect, clicked)
}

/// Rect helper.
pub fn rect_xywh(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
