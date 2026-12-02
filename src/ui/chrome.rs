//! Shared page chrome: the top bar (logo or back, nav pill, avatar) and the
//! standard page scaffolding.

use super::icons::Icon;
use super::theme::*;
use super::widgets::{self, Kind};
use crate::app::{Action, Cx, Route, Tab};
use eframe::egui::{self, Rect, Sense, Ui, pos2, vec2};

/// Top bar. `glass`: draw the nav pill as glass (over hero art) vs. solid.
/// Occupies 20px top padding + 52px row. Draws at `top` within `ui`'s max rect.
pub fn header(ui: &mut Ui, cx: &mut Cx, tab: Tab, back: bool, top: f32) {
    let full = ui.max_rect();
    let pad = side_pad(full.width());
    let row = Rect::from_min_size(pos2(full.left(), top + 20.0), vec2(full.width(), 52.0));

    // Left: Kino wordmark or back button.
    if back {
        let r = Rect::from_center_size(pos2(row.left() + pad + 22.0, row.center().y), vec2(44.0, 44.0));
        if widgets::icon_button_at(ui, r, "hdr-back", Icon::ChevronLeft, Kind::Glass, false).clicked() {
            cx.act(Action::Back);
        }
    } else {
        let r = Rect::from_min_size(pos2(row.left() + pad, row.center().y - 12.0), vec2(60.0, 24.0));
        let resp = widgets::pointer(ui.interact(r, ui.id().with("hdr-logo"), Sense::click()));
        draw_text_aligned(ui.painter(), pos2(row.left() + pad, row.center().y), egui::Align2::LEFT_CENTER, "Kino", Ts::new(19.0, W::Bold, TEXT).track(-0.03), 200.0);
        if resp.clicked() {
            cx.act(Action::Root(Route::Home));
        }
    }

    // Centre: nav pill.
    let items = ["Home", "Films", "Series"];
    let sel = match tab {
        Tab::Home => 0,
        Tab::Films => 1,
        Tab::Series => 2,
        _ => usize::MAX,
    };
    let ts = Ts::new(15.0, W::Semi, TEXT);
    let w: f32 = items.iter().map(|s| text_width(&cx.egui, s, ts) + 36.0).sum::<f32>() + 2.0 * 3.0 + 8.0 + 44.0;
    let nav_rect = Rect::from_center_size(pos2(row.center().x, row.center().y), vec2(w, 52.0));
    // A child Ui so placing the pill doesn't move the parent's layout cursor.
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(nav_rect));
    let clicked = widgets::tabs(&mut child, &items, sel, true, Some(tab == Tab::Search));
    match clicked {
        Some(0) => cx.act(Action::Root(Route::Home)),
        Some(1) => cx.act(Action::Root(Route::Films)),
        Some(2) => cx.act(Action::Root(Route::Series)),
        Some(3) => cx.act(Action::Root(Route::Search(String::new()))),
        _ => {}
    }

    // Right: avatar → settings.
    let ar = Rect::from_center_size(pos2(row.right() - pad - 22.0, row.center().y), vec2(44.0, 44.0));
    let resp = widgets::pointer(ui.interact(ar, ui.id().with("hdr-avatar"), Sense::click()));
    let (h, _) = widgets::anim(ui, &resp);
    let on_settings = tab == Tab::Settings;
    let p = ui.painter();
    let name = cx.user.map(|u| u.name.clone()).unwrap_or_default();
    let avatar_url = match (cx.client, cx.user) {
        (Some(c), Some(u)) => u.primary_image_tag.as_ref().map(|t| c.user_image_url(&u.id, t)),
        _ => None,
    };
    let tex = avatar_url.as_deref().and_then(|u| cx.images.get(u).map(|t| t.id()));
    let rr = scale_rect(ar, 1.0 + 0.03 * h);
    match tex {
        Some(id) => widgets::image_rounded(p, id, rr, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), 22.0, egui::Color32::WHITE),
        None => {
            p.circle_filled(rr.center(), 22.0, if on_settings { TEXT } else { lerp_color(glass(), rgba(80, 80, 86, 0.7), h) });
            let ch: String = name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "·".into());
            draw_text_aligned(p, rr.center(), egui::Align2::CENTER_CENTER, &ch, Ts::new(15.0, W::Semi, if on_settings { egui::Color32::BLACK } else { TEXT }), 40.0);
        }
    }
    if resp.has_focus() {
        focus_ring(p, ar, 22.0);
    }
    if resp.clicked() && !on_settings {
        cx.act(Action::Go(Route::Settings));
    }
}

/// Height taken by the header row including its top padding.
pub const HEADER_H: f32 = 72.0;

/// Standard vertically scrolling page with the header in flow.
pub fn page(ui: &mut Ui, cx: &mut Cx, id: &str, tab: Tab, back: bool, body: impl FnOnce(&mut Ui, &mut Cx, f32)) {
    let pad = side_pad(ui.max_rect().width());
    egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show(ui, |ui| {
        let top = ui.max_rect().top();
        header(ui, cx, tab, back, top);
        ui.add_space(HEADER_H);
        body(ui, cx, pad);
        ui.add_space(72.0);
    });
}

/// Page title row: "Films  18 of 248".
pub fn page_title(ui: &mut Ui, title: &str, count: Option<&str>) {
    let g = galley1(ui.ctx(), title, PAGE_TITLE, 2000.0);
    let tw = g.size().x;
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y), Sense::hover());
    ui.painter().galley(r.min, g.clone(), TEXT);
    if let Some(c) = count {
        // baseline-aligned caption
        let cg = galley1(ui.ctx(), c, BODY.color(TEXT2), 400.0);
        let base = r.top() + g.rows.first().map(|row| row.max_y()).unwrap_or(g.size().y) - 6.0;
        ui.painter().galley(pos2(r.left() + tw + 16.0, base - cg.size().y + 2.0), cg, TEXT2);
    }
}
