//! Person (design 08_Person): portrait, roles, name, biography with More,
//! born/titles line, actions, "In your library" grid with role filters and
//! "Often works with".

use super::title::{card_caption, pad_row};
use crate::app::{Action, Cx, Route, Screen, Tab};
use crate::jf::{self, Item};
use crate::task::Load;
use crate::ui::chrome;
use crate::ui::icons::Icon;
use crate::ui::theme::*;
use crate::ui::widgets::{self, Btn, PosterState};
use eframe::egui::{self, Color32, Rect, Sense, Ui, pos2, vec2};
use std::collections::HashMap;

struct Data {
    person: Item,
    items: Vec<Item>,
}

pub struct Person {
    id: String,
    data: Load<Data>,
    filter: Option<String>,
    bio_open: bool,
}

/// Role kinds in the order the design lists them.
const KINDS: [&str; 6] = ["Director", "Writer", "Actor", "Producer", "Composer", "GuestStar"];

impl Person {
    pub fn new(cx: &mut Cx, id: String) -> Self {
        let mut p = Person { id, data: Load::Idle, filter: None, bio_open: false };
        p.load(cx);
        p
    }

    fn load(&mut self, cx: &mut Cx) {
        let Some(c) = cx.client.cloned() else {
            self.data = Load::Failed("Not signed in".into());
            return;
        };
        let id = self.id.clone();
        self.data = Load::start(&cx.egui, move || {
            let person = c.item(&id).map_err(|e| e.to_string())?;
            let items = c
                .items(&[
                    ("personIds", id.clone()),
                    ("recursive", "true".into()),
                    ("includeItemTypes", "Movie,Series".into()),
                    ("fields", "People,Genres,PrimaryImageAspectRatio,DateCreated".into()),
                    ("sortBy", "ProductionYear,SortName".into()),
                    ("sortOrder", "Descending,Ascending".into()),
                ])
                .map_err(|e| e.to_string())?
                .items;
            Ok(Data { person, items })
        });
    }

    /// Roles this person has on an item: ["Director", "Writer"].
    fn roles_on(&self, it: &Item) -> Vec<String> {
        let mut v: Vec<String> = it.people.iter().filter(|p| p.id == self.id).filter_map(|p| p.kind.clone()).collect();
        v.sort_by_key(|k| KINDS.iter().position(|x| x == k).unwrap_or(99));
        v.dedup();
        v
    }
}

fn kind_label(k: &str) -> &str {
    match k {
        "GuestStar" => "Guest star",
        other => other,
    }
}

fn join_roles(v: &[String]) -> String {
    let mut out = String::new();
    for (i, k) in v.iter().enumerate() {
        let l = kind_label(k);
        if i == 0 {
            out.push_str(l);
        } else {
            out.push_str(", ");
            out.push_str(&l.to_lowercase());
        }
    }
    out
}

fn fmt_date(iso: &str) -> String {
    const M: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let y = iso.get(0..4).unwrap_or("");
    let m = iso.get(5..7).and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
    let d = iso.get(8..10).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    if m >= 1 && m <= 12 && d > 0 { format!("{d} {} {y}", M[m - 1]) } else { y.to_string() }
}

impl Screen for Person {
    fn refresh(&mut self, cx: &mut Cx) {
        if self.data.ready().is_none() {
            self.load(cx);
        }
    }

    fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        self.data.update();
        let (person, items) = match &self.data {
            Load::Ready(d) => (d.person.clone(), d.items.clone()),
            Load::Failed(e) => {
                let e = e.clone();
                chrome::page(ui, cx, "person-err", Tab::None, true, |ui, cx, _| {
                    ui.add_space(80.0);
                    if widgets::empty_state(ui, Icon::ServerOff, TEXT2, "Couldn't load this person", &e, Some("Try again"), None).0 {
                        cx.act(Action::Refresh);
                    }
                });
                return;
            }
            _ => {
                chrome::page(ui, cx, "person-loading", Tab::None, true, |ui, _cx, pad| {
                    ui.add_space(40.0);
                    let (r, _) = ui.allocate_exact_size(vec2(ui.max_rect().width(), 220.0), Sense::hover());
                    let c = pos2(r.left() + pad + 100.0, r.top() + 100.0);
                    widgets::skeleton(ui, Rect::from_center_size(c, vec2(200.0, 200.0)), 100.0);
                    widgets::skeleton(ui, Rect::from_min_size(pos2(r.left() + pad + 240.0, r.top() + 30.0), vec2(380.0, 70.0)), 12.0);
                    widgets::skeleton(ui, Rect::from_min_size(pos2(r.left() + pad + 240.0, r.top() + 120.0), vec2(520.0, 18.0)), 6.0);
                });
                return;
            }
        };

        // Role counts across the library.
        let mut counts: HashMap<String, usize> = HashMap::new();
        for it in &items {
            for r in self.roles_on(it) {
                *counts.entry(r).or_default() += 1;
            }
        }
        let mut kinds: Vec<(String, usize)> = counts.into_iter().collect();
        kinds.sort_by_key(|(k, n)| (KINDS.iter().position(|x| x == k).unwrap_or(99), std::cmp::Reverse(*n)));
        let kicker = join_roles(&kinds.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>());

        // Co-workers.
        let mut co: HashMap<String, (jf::Person, usize)> = HashMap::new();
        for it in &items {
            let mut seen = std::collections::HashSet::new();
            for p in &it.people {
                if p.id != self.id && seen.insert(p.id.clone()) {
                    co.entry(p.id.clone()).or_insert_with(|| (p.clone(), 0)).1 += 1;
                }
            }
        }
        let mut co: Vec<(jf::Person, usize)> = co.into_values().filter(|(_, n)| *n >= 2 || items.len() <= 1).collect();
        co.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.name.cmp(&b.0.name)));
        co.truncate(6);

        let filter = self.filter.clone();
        let shown: Vec<Item> = items.iter().filter(|it| filter.as_ref().is_none_or(|f| self.roles_on(it).contains(f))).cloned().collect();
        let roles_cache: Vec<String> = shown.iter().map(|it| join_roles(&self.roles_on(it))).collect();

        let mut new_filter: Option<Option<String>> = None;
        let mut open: Option<Item> = None;
        let mut go_person: Option<String> = None;
        let mut bio_toggle = false;
        let bio_open = self.bio_open;
        let pid = self.id.clone();

        chrome::page(ui, cx, &format!("person-{pid}"), Tab::None, true, |ui, cx, pad| {
            let w = ui.max_rect().width();
            let inner_w = w - pad * 2.0;
            let narrow = inner_w < 640.0;
            let d = if narrow { 120.0 } else { 200.0 };
            ui.add_space(if narrow { 24.0 } else { 52.0 });

            // ---- header block ----
            let text_x_off = if narrow { 0.0 } else { d + 40.0 };
            let text_w = (inner_w - text_x_off).min(680.0).max(200.0);
            let name_ts = Ts { size: (w * 0.058).clamp(40.0, 84.0), ..HERO };
            let ng = galley(ui.ctx(), &person.name, name_ts, text_w, 2);
            let bio = person.overview.clone().unwrap_or_default();
            let bio_rows = if bio_open { 0 } else { 3 };
            let bg = galley(ui.ctx(), &bio, LEAD.color(TEXT2), text_w, bio_rows);
            let bio_full_h = galley(ui.ctx(), &bio, LEAD.color(TEXT2), text_w, 0).size().y;
            let bio_clamped = !bio_open && bio_full_h > bg.size().y + 1.0;
            let kicker_h = if kicker.is_empty() { 0.0 } else { 22.0 };
            let block_h = kicker_h + ng.size().y + 14.0 + if bio.is_empty() { 0.0 } else { bg.size().y + if bio_clamped || bio_open { 26.0 } else { 0.0 } + 14.0 } + 20.0 + 24.0 + 48.0;
            let total_h = if narrow { d + 24.0 + block_h } else { block_h.max(d) };
            let (area, _) = ui.allocate_exact_size(vec2(w, total_h), Sense::hover());
            let p = ui.painter().clone();
            let x0 = area.left() + pad;
            // Portrait.
            let circle = Rect::from_min_size(pos2(x0, area.top() + if narrow { 0.0 } else { ((block_h - d) / 2.0).max(0.0).min(40.0) }), vec2(d, d));
            let url = cx.client.and_then(|c| person.primary_tag().map(|t| c.image_url(&person.id, "Primary", Some(t), 400)));
            let tex = url.as_deref().and_then(|u| cx.images.get(u).map(|t| (t.id(), t.size_vec2())));
            match tex {
                Some((tid, sz)) => {
                    let ar = sz.x / sz.y.max(1.0);
                    let uv = if ar > 1.0 {
                        Rect::from_min_max(pos2(0.5 - 0.5 / ar, 0.0), pos2(0.5 + 0.5 / ar, 1.0))
                    } else {
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, ar.max(0.01)))
                    };
                    widgets::image_rounded(&p, tid, circle, uv, d / 2.0, Color32::WHITE);
                }
                None => {
                    p.circle_filled(circle.center(), d / 2.0, RAISED);
                    draw_text_aligned(&p, circle.center(), egui::Align2::CENTER_CENTER, &initials(&person.name), Ts::new(d * 0.3, W::Bold, hex(0xC2C2C8)).track(-0.02), d);
                }
            }
            // Text block.
            let tx = x0 + text_x_off;
            let mut y = if narrow { area.top() + d + 24.0 } else { area.top() };
            if !kicker.is_empty() {
                draw_text(&p, pos2(tx, y), &kicker, LABEL, text_w, 1);
                y += kicker_h;
            }
            let nh = ng.size().y;
            p.galley(pos2(tx, y), ng, TEXT);
            y += nh + 14.0;
            if !bio.is_empty() {
                let bh = bg.size().y;
                p.galley(pos2(tx, y), bg, TEXT2);
                y += bh;
                if bio_clamped || bio_open {
                    let label = if bio_open { "Less" } else { "More" };
                    let lr = Rect::from_min_size(pos2(tx, y + 4.0), vec2(text_width(ui.ctx(), label, BODY_SEMI) + 4.0, 22.0));
                    let resp = widgets::pointer(ui.interact(lr, ui.id().with("bio-more"), Sense::click()));
                    draw_text(&p, lr.min, label, BODY_SEMI.color(if resp.hovered() { TEXT } else { TEXT_HI }), 100.0, 1);
                    if resp.clicked() {
                        bio_toggle = true;
                    }
                    y += 26.0;
                }
                y += 14.0;
            }
            let mut facts = vec![];
            if let Some(b) = &person.premiere_date {
                let place = person.production_locations.first().map(|p| format!(", {p}")).unwrap_or_default();
                facts.push(format!("Born {}{place}", fmt_date(b)));
            }
            facts.push(format!("{} title{} in your library", items.len(), if items.len() == 1 { "" } else { "s" }));
            let mut fx = tx;
            for f in &facts {
                let r = draw_text(&p, pos2(fx, y), f, CAPTION, text_w, 1);
                fx += r.x + 16.0;
            }
            y += 20.0 + 24.0;
            let br = Rect::from_min_size(pos2(tx, y), vec2(inner_w - text_x_off, 48.0));
            let mut bui = ui.new_child(egui::UiBuilder::new().max_rect(br).layout(egui::Layout::left_to_right(egui::Align::Center)));
            bui.spacing_mut().item_spacing.x = 12.0;
            let first_unwatched = items.iter().find(|i| !i.played()).cloned();
            if Btn::primary("Play all unwatched").icon(Icon::Play).medium().enabled(first_unwatched.is_some()).show(&mut bui).clicked() {
                if let Some(it) = &first_unwatched {
                    cx.play(it, false);
                }
            }
            if let Some(first) = items.first() {
                if Btn::secondary("Add all to a collection").medium().show(&mut bui).clicked() {
                    cx.act(Action::AddToCollection(first.clone()));
                }
            }

            // ---- In your library ----
            ui.add_space(52.0);
            let row_rect = Rect::from_min_size(pos2(area.left() + pad, ui.cursor().top()), vec2(inner_w, 44.0));
            ui.allocate_exact_size(vec2(w, 44.0), Sense::hover());
            {
                let mut hu = ui.new_child(egui::UiBuilder::new().max_rect(row_rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
                widgets::shelf_heading(&mut hu, "In your library", false);
            }
            if kinds.len() > 1 || (kinds.len() == 1 && narrow == false) {
                let mut fu = ui.new_child(egui::UiBuilder::new().max_rect(row_rect).layout(egui::Layout::right_to_left(egui::Align::Center)));
                fu.spacing_mut().item_spacing.x = 8.0;
                // Right-to-left: add in reverse so they read All, Director, Writer…
                for (k, n) in kinds.iter().rev() {
                    let sel = filter.as_deref() == Some(k.as_str());
                    if widgets::pill(&mut fu, &format!("{} · {n}", kind_label(k)), sel, widgets::Chevron::None).clicked() {
                        new_filter = Some(if sel { None } else { Some(k.clone()) });
                    }
                }
                if widgets::pill(&mut fu, &format!("All · {}", items.len()), filter.is_none(), widgets::Chevron::None).clicked() {
                    new_filter = Some(None);
                }
            }
            ui.add_space(16.0);
            if shown.is_empty() {
                ui.add_space(24.0);
                widgets::empty_state(ui, Icon::Library, TEXT2, "Nothing in your library yet", "Titles with this person appear here once your server has them.", None, None);
            } else {
                let cols = (((inner_w + 20.0) / 200.0).floor() as usize).max(2);
                let card_w = (inner_w - 20.0 * (cols as f32 - 1.0)) / cols as f32;
                for (row, chunk) in shown.chunks(cols).enumerate() {
                    pad_row(ui, pad, |ui| {
                        ui.spacing_mut().item_spacing.x = 20.0;
                        for (j, it) in chunk.iter().enumerate() {
                            let url = cx.client.and_then(|c| c.poster_url(it, 400));
                            let role = &roles_cache[row * cols + j];
                            let year = it.production_year.map(|y| y.to_string()).unwrap_or_else(|| card_caption(it));
                            let st = PosterState { progress: it.progress(), watched: it.played(), unwatched: it.unplayed_count() };
                            let (cap1, cap2) = if role.is_empty() { (year.clone(), None) } else { (role.clone(), Some(year.as_str())) };
                            let resp = widgets::poster(ui, cx.images, &it.id, url.as_deref(), &it.name, &cap1, cap2, card_w, &st);
                            cx.mark_selected(it, &resp);
                            if resp.clicked() {
                                open = Some(it.clone());
                            }
                        }
                    });
                    ui.add_space(28.0);
                }
            }

            // ---- Often works with ----
            if !co.is_empty() {
                ui.add_space(20.0);
                pad_row(ui, pad, |ui| {
                    widgets::shelf_heading(ui, "Often works with", false);
                });
                ui.add_space(16.0);
                let c = cx.client.cloned();
                widgets::shelf(ui, ("cowork", &pid), pad, |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for (pp, n) in &co {
                        let url = c.as_ref().and_then(|c| c.person_url(pp, 240));
                        let sub = format!("{n} title{} together", if *n == 1 { "" } else { "s" });
                        if widgets::person(ui, cx.images, &pp.id, url.as_deref(), &pp.name, &sub, 120.0).clicked() {
                            go_person = Some(pp.id.clone());
                        }
                    }
                });
            }
        });

        if bio_toggle {
            self.bio_open = !self.bio_open;
        }
        if let Some(f) = new_filter {
            self.filter = f;
        }
        if let Some(it) = open {
            cx.open(&it);
        }
        if let Some(id) = go_person {
            cx.go(Route::Person(id));
        }
    }
}
