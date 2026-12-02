//! Collections (design 07): BoxSets as three-panel artwork strips.

use super::library::Fetch;
use crate::app::{Action, Cx, Route, Screen, Tab};
use crate::jf::Item;
use crate::ui::chrome;
use crate::ui::icons::{self, Icon};
use crate::ui::theme::*;
use crate::ui::widgets::{self, Btn};
use eframe::egui::{self, Color32, Rect, Sense, Ui, pos2, vec2};
use std::collections::HashMap;

pub struct Collections {
    list: Fetch<Vec<Item>>,
    /// Children per collection (for the artwork strip and unwatched counts).
    children: HashMap<String, Fetch<Vec<Item>>>,
    creating: bool,
    new_name: String,
    create_task: Fetch<()>,
}

impl Collections {
    pub fn new(cx: &mut Cx) -> Self {
        let mut c = Collections { list: Fetch::new(), children: HashMap::new(), creating: false, new_name: String::new(), create_task: Fetch::new() };
        c.load(cx);
        c
    }

    fn load(&mut self, cx: &mut Cx) {
        let Some(c) = cx.client.cloned() else { return };
        self.list.start(&cx.egui, move || c.collections().map(|r| r.items).map_err(|e| e.to_string()));
        self.children.clear();
    }

    fn kids(&mut self, cx: &Cx, id: &str) -> Option<&Vec<Item>> {
        if !self.children.contains_key(id) {
            let mut f = Fetch::new();
            if let Some(c) = cx.client.cloned() {
                let id2 = id.to_string();
                f.start(&cx.egui, move || {
                    c.items(&[
                        ("parentId", id2),
                        ("sortBy", "PremiereDate,SortName".into()),
                        ("fields", "PrimaryImageAspectRatio".into()),
                        ("limit", "200".into()),
                    ])
                    .map(|r| r.items)
                    .map_err(|e| e.to_string())
                });
            }
            self.children.insert(id.to_string(), f);
        }
        let f = self.children.get_mut(id)?;
        f.poll();
        f.data.as_ref()
    }
}

impl Screen for Collections {
    fn tab(&self) -> Tab {
        Tab::Films
    }

    fn refresh(&mut self, cx: &mut Cx) {
        self.load(cx);
    }

    fn wants_keyboard(&self) -> bool {
        self.creating
    }

    fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        self.list.poll();
        if self.create_task.poll() {
            if let Some(e) = self.create_task.err.take() {
                cx.act(Action::ToastWarn(format!("Couldn't create the collection. {e}")));
            } else {
                cx.act(Action::Toast("Collection created".into()));
            }
            self.load(cx);
        }
        let mut reload = false;
        super::library::page(ui, cx, "collections", Tab::Films, false, |ui, cx, pad| {
            let w = ui.max_rect().width() - pad * 2.0;
            ui.add_space(24.0);

            // ---- title row: title + count | All films / Collections tabs + New collection ----
            let ctx = cx.egui.clone();
            let tabs_w = text_width(&ctx, "All films", BODY_SEMI) + text_width(&ctx, "Collections", BODY_SEMI) + 36.0 * 2.0 + 2.0 + 8.0;
            let new_btn = Btn::primary("New collection").icon(Icon::Plus).small().radius(22.0);
            let nb = new_btn.measure(&ctx);
            let right_w = tabs_w + 8.0 + nb.x;
            let stacked = w < 520.0 + right_w;
            let (row, _) = ui.allocate_exact_size(vec2(ui.max_rect().width(), 52.0), Sense::hover());
            let count = self.list.data.as_ref().map(|l| format!("{} collection{}", l.len(), if l.len() == 1 { "" } else { "s" }));
            let left = Rect::from_min_max(pos2(row.left() + pad, row.top() + 3.0), pos2(row.right() - pad, row.bottom()));
            chrome::page_title(&mut ui.new_child(egui::UiBuilder::new().max_rect(left)), "Collections", count.as_deref());
            let rrow = if stacked {
                ui.add_space(16.0);
                ui.allocate_exact_size(vec2(ui.max_rect().width(), 52.0), Sense::hover()).0
            } else {
                row
            };
            let rx = if stacked { rrow.left() + pad } else { rrow.right() - pad - right_w };
            let tr = Rect::from_min_size(pos2(rx, rrow.top()), vec2(tabs_w, 52.0));
            if widgets::tabs(&mut ui.new_child(egui::UiBuilder::new().max_rect(tr)), &["All films", "Collections"], 1, false, None) == Some(0) {
                cx.act(Action::Root(Route::Films));
            }
            let br = Rect::from_min_size(pos2(tr.right() + 8.0, rrow.top() + 4.0), nb);
            if new_btn.show_at(ui, br).clicked() {
                self.creating = !self.creating;
                if self.creating {
                    ui.memory_mut(|m| m.request_focus(egui::Id::new("new-collection")));
                }
            }

            // ---- inline create row ----
            if self.creating {
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.add_space(pad);
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let fw = (w - 200.0).clamp(160.0, 420.0);
                    let resp = widgets::Field::new("new-collection", &mut self.new_name, fw).hint("Collection name").h(48.0).font(15.0).radius(14.0).show(ui);
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let ok = !self.new_name.trim().is_empty() && !self.create_task.loading();
                    if (Btn::primary("Create").medium().enabled(ok).show(ui).clicked() || enter) && ok {
                        if let Some(c) = cx.client.cloned() {
                            let name = self.new_name.trim().to_string();
                            self.create_task.start(&cx.egui, move || c.create_collection(&name, &[]).map_err(|e| e.to_string()));
                        }
                        self.new_name.clear();
                        self.creating = false;
                    }
                    if Btn::secondary("Cancel").medium().show(ui).clicked() || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                        self.creating = false;
                        self.new_name.clear();
                    }
                });
            }
            ui.add_space(24.0);

            // ---- grid ----
            let Some(list) = self.list.data.clone() else {
                if let Some(e) = self.list.err.clone() {
                    ui.add_space(60.0);
                    if super::home::offline_state(ui, &e) {
                        reload = true;
                    }
                } else {
                    skeleton(ui, pad, w);
                }
                return;
            };
            if list.is_empty() {
                ui.add_space(60.0);
                ui.vertical_centered(|ui| {
                    ui.set_max_width(420.0);
                    let (a, _) = widgets::empty_state(
                        ui,
                        Icon::Library,
                        TEXT2,
                        "No collections yet",
                        "Group films you want to keep together. Add titles from any poster's menu.",
                        Some("New collection"),
                        None,
                    );
                    if a {
                        self.creating = true;
                        ui.memory_mut(|m| m.request_focus(egui::Id::new("new-collection")));
                    }
                });
                return;
            }
            let gap = 20.0;
            let cols = (((w + gap) / (300.0 + gap)).floor() as usize).max(1);
            let cw = (w - gap * (cols as f32 - 1.0)) / cols as f32;
            for row in list.chunks(cols) {
                ui.horizontal_top(|ui| {
                    ui.add_space(pad);
                    ui.spacing_mut().item_spacing.x = gap;
                    for col in row {
                        let resp = self.card(ui, cx, col, cw);
                        cx.mark_selected(col, &resp);
                        if resp.clicked() {
                            cx.open(col);
                        }
                    }
                });
                ui.add_space(32.0);
            }
        });
        if reload {
            self.load(cx);
        }
    }
}

impl Collections {
    fn card(&mut self, ui: &mut Ui, cx: &mut Cx, col: &Item, w: f32) -> egui::Response {
        let art_h = w * 9.0 / 16.0;
        let (rect, resp) = ui.allocate_exact_size(vec2(w, art_h + 12.0 + 44.0), Sense::click());
        let resp = widgets::pointer(resp);
        if !ui.is_rect_visible(rect) {
            return resp;
        }
        let kids: Vec<Item> = self.kids(cx, &col.id).cloned().unwrap_or_default();
        let art = Rect::from_min_size(rect.min, vec2(w, art_h));
        let h = ui.ctx().animate_bool_with_time(resp.id.with("lift"), resp.hovered() || resp.has_focus(), 0.15);
        let r = scale_rect(art, 1.0 + 0.02 * h);
        let p = ui.painter().clone();
        if h > 0.0 {
            shadow(&p, r, R_BUTTON, 20.0 * h, 40.0, 0.5 * h);
        }
        // Three panels, flex 1.4 : 1 : 0.7 with 3px gaps, outer corners rounded.
        let flex = [1.4f32, 1.0, 0.7];
        let total: f32 = flex.iter().sum();
        let inner_w = r.width() - 6.0;
        let mut x = r.left();
        fill(&p, r, R_BUTTON, SURFACE);
        let clip = p.with_clip_rect(r);
        for (i, f) in flex.iter().enumerate() {
            let pw = inner_w * f / total;
            let pr = Rect::from_min_size(pos2(x, r.top()), vec2(pw, r.height()));
            // Only the outer corners are rounded: draw each panel inside a clipped,
            // slightly wider rounded rect so inner edges stay square.
            let draw_r = match i {
                0 => Rect::from_min_max(pr.min, pos2(pr.right() + R_BUTTON, pr.bottom())),
                2 => Rect::from_min_max(pos2(pr.left() - R_BUTTON, pr.top()), pr.max),
                _ => pr,
            };
            let rad = if i == 1 { 0.0 } else { R_BUTTON };
            let panel_clip = clip.with_clip_rect(pr);
            match kids.get(i) {
                Some(k) => {
                    let url = cx.client.and_then(|c| c.poster_url(k, 400));
                    widgets::artwork(&panel_clip, cx.images, url.as_deref(), &k.id, draw_r, rad);
                }
                None => {
                    let seed = format!("{}-{}", col.id, i);
                    widgets::artwork(&panel_clip, cx.images, None, &seed, draw_r, rad);
                }
            }
            x += pw + 3.0;
        }
        if h > 0.01 {
            p.rect_stroke(r.expand(1.5), cr(R_BUTTON + 1.5), egui::Stroke::new(3.0, white(h)), egui::StrokeKind::Middle);
        }
        if resp.has_focus() {
            focus_ring(&p, r, R_BUTTON);
        }
        let ty = art.bottom() + 12.0;
        draw_text(&p, pos2(rect.left(), ty), &col.name, Ts::new(17.0, W::Semi, TEXT), w, 1);
        let n = col.child_count.or(col.recursive_item_count).unwrap_or(kids.len() as i64);
        let noun = if kids.iter().all(|k| k.is_movie()) { "film" } else { "title" };
        let mut sub = format!("{n} {noun}{}", if n == 1 { "" } else { "s" });
        if !kids.is_empty() {
            let unwatched = kids.iter().filter(|k| !k.played()).count();
            sub.push_str(&if unwatched == 0 { " · all watched".to_string() } else { format!(" · {unwatched} unwatched") });
        }
        draw_text(&p, pos2(rect.left(), ty + 23.0), &sub, CAPTION, w, 1);
        let _ = (Color32::WHITE, icons::Icon::Play);
        resp
    }
}

fn skeleton(ui: &mut Ui, pad: f32, w: f32) {
    let gap = 20.0;
    let cols = (((w + gap) / (300.0 + gap)).floor() as usize).max(1);
    let cw = (w - gap * (cols as f32 - 1.0)) / cols as f32;
    ui.horizontal_top(|ui| {
        ui.add_space(pad);
        for _ in 0..cols {
            let (r, _) = ui.allocate_exact_size(vec2(cw, cw * 9.0 / 16.0 + 56.0), Sense::hover());
            widgets::skeleton(ui, Rect::from_min_size(r.min, vec2(cw, cw * 9.0 / 16.0)), R_BUTTON);
            widgets::skeleton(ui, Rect::from_min_size(pos2(r.left(), r.top() + cw * 9.0 / 16.0 + 14.0), vec2(cw * 0.5, 12.0)), 4.0);
            ui.add_space(gap);
        }
    });
}
