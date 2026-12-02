//! Home (design 00): featured hero, Continue watching, Recently added shelves.

use super::library::{Fetch, item_caption, left_label};
use crate::app::{Action, Cx, Route, Screen, Tab};
use crate::jf::{self, Item};
use crate::ui::chrome;
use crate::ui::icons::Icon;
use crate::ui::theme::*;
use crate::ui::widgets::{self, Btn, Kind, PosterState};
use eframe::egui::{self, Color32, Rect, Sense, Ui, pos2, vec2};

pub struct Home {
    resume: Fetch<Vec<Item>>,
    next_up: Fetch<Vec<Item>>,
    films: Fetch<Vec<Item>>,
    series: Fetch<Vec<Item>>,
    /// The views the latest-shelves were fetched for (they load async).
    views_seen: usize,
}

impl Home {
    pub fn new(cx: &mut Cx) -> Self {
        let mut h = Home { resume: Fetch::new(), next_up: Fetch::new(), films: Fetch::new(), series: Fetch::new(), views_seen: 0 };
        h.load(cx);
        h
    }

    fn load(&mut self, cx: &mut Cx) {
        let Some(c) = cx.client.cloned() else { return };
        let c1 = c.clone();
        self.resume.start(&cx.egui, move || c1.resume(16).map(|r| r.items).map_err(|e| e.to_string()));
        let c2 = c.clone();
        self.next_up.start(&cx.egui, move || c2.next_up(16, None).map(|r| r.items).map_err(|e| e.to_string()));
        self.load_latest(cx);
    }

    fn load_latest(&mut self, cx: &mut Cx) {
        let Some(c) = cx.client.cloned() else { return };
        self.views_seen = cx.views.len();
        if cx.views.is_empty() {
            return;
        }
        let fid = cx.view_id("movies");
        let sid = cx.view_id("tvshows");
        if let Some(fid) = fid {
            let c1 = c.clone();
            self.films.start(&cx.egui, move || c1.latest(&fid, "Movie", 20).map_err(|e| e.to_string()));
        } else {
            self.films.set(Vec::new());
        }
        if let Some(sid) = sid {
            let c2 = c.clone();
            self.series.start(&cx.egui, move || c2.latest(&sid, "Series", 20).map_err(|e| e.to_string()));
        } else {
            self.series.set(Vec::new());
        }
    }

    /// Resume first, then next-up episodes that aren't already in progress.
    fn continue_items(&self) -> Vec<Item> {
        let mut out: Vec<Item> = self.resume.data.clone().unwrap_or_default();
        if let Some(nu) = &self.next_up.data {
            for e in nu {
                let dup = out.iter().any(|o| o.id == e.id || (o.series_id.is_some() && o.series_id == e.series_id));
                if !dup {
                    out.push(e.clone());
                }
            }
        }
        out
    }

    fn hero_item(&self) -> Option<Item> {
        if let Some(r) = self.resume.data.as_ref().and_then(|v| v.first()) {
            return Some(r.clone());
        }
        self.films.data.as_ref().and_then(|v| v.first()).cloned()
    }

    fn patch(&mut self, id: &str, f: impl Fn(&mut Item)) {
        for list in [&mut self.resume.data, &mut self.next_up.data, &mut self.films.data, &mut self.series.data].into_iter().flatten() {
            for it in list.iter_mut().filter(|i| i.id == id) {
                f(it);
            }
        }
    }
}

impl Screen for Home {
    fn tab(&self) -> Tab {
        Tab::Home
    }

    fn refresh(&mut self, cx: &mut Cx) {
        self.load(cx);
    }

    fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        self.resume.poll();
        self.next_up.poll();
        self.films.poll();
        self.series.poll();
        if cx.views.len() != self.views_seen {
            self.load_latest(cx);
        }

        let full = ui.max_rect();
        let pad = side_pad(full.width());
        let offline = self.resume.err.is_some() && self.resume.data.is_none() && self.films.data.is_none();

        egui::ScrollArea::vertical().id_salt("home").auto_shrink([false, false]).show(ui, |ui| {
            let top = ui.max_rect().top();
            let width = ui.max_rect().width();

            if offline {
                let mut hdr = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(pos2(ui.max_rect().left(), top), vec2(width, chrome::HEADER_H))));
                chrome::header(&mut hdr, cx, Tab::Home, false, top);
                ui.add_space(chrome::HEADER_H + 120.0);
                let err = self.resume.err.clone().unwrap_or_default();
                if offline_state(ui, &err) {
                    self.load(cx);
                }
                return;
            }

            // ---- hero ----
            let hero_h = (full.height() * 0.92).clamp(520.0, 760.0);
            let (hero_rect, _) = ui.allocate_exact_size(vec2(width, hero_h), Sense::hover());
            let hero = self.hero_item();
            let loading = hero.is_none() && (self.resume.loading() || self.films.loading() || cx.views.is_empty());
            match &hero {
                Some(it) => {
                    if let Some(a) = hero_ui(ui, cx, it, hero_rect, pad) {
                        match a {
                            HeroAct::Fav(id, v) => self.patch(&id, |i| {
                                if let Some(u) = &mut i.user_data {
                                    u.is_favorite = v;
                                }
                            }),
                        }
                    }
                }
                None => {
                    let p = ui.painter();
                    vgradient(p, hero_rect, 0.0, &Stops(vec![(0.0, hex(0x0E1220)), (1.0, GROUND)]));
                    if loading {
                        let x = hero_rect.left() + pad;
                        let b = hero_rect.bottom() - 56.0;
                        widgets::skeleton(ui, widgets::rect_xywh(x, b - 52.0, 300.0, 52.0), R_BUTTON);
                        widgets::skeleton(ui, widgets::rect_xywh(x, b - 52.0 - 30.0 - 70.0, 520.0, 70.0), 12.0);
                        widgets::skeleton(ui, widgets::rect_xywh(x, b - 52.0 - 30.0 - 70.0 - 24.0 - 84.0, 460.0, 84.0), 14.0);
                    }
                }
            }
            // Header over the hero art, in a child Ui so it doesn't move the cursor.
            let mut hdr = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(pos2(ui.max_rect().left(), top), vec2(width, chrome::HEADER_H))));
            chrome::header(&mut hdr, cx, Tab::Home, false, top);

            let all_empty = !loading
                && self.continue_items().is_empty()
                && self.films.data.as_ref().is_none_or(|v| v.is_empty())
                && self.series.data.as_ref().is_none_or(|v| v.is_empty())
                && !self.films.loading()
                && !self.series.loading();
            if all_empty && hero.is_none() {
                ui.add_space(-hero_h * 0.55);
                ui.vertical_centered(|ui| {
                    ui.set_max_width(420.0);
                    let (a, _) = widgets::empty_state(
                        ui,
                        Icon::Library,
                        TEXT2,
                        "Nothing here yet",
                        "Titles appear here once your server has scanned a library.",
                        Some("Refresh"),
                        None,
                    );
                    if a {
                        self.load(cx);
                    }
                });
                return;
            }

            // ---- Continue watching ----
            let cont = self.continue_items();
            if cx.cfg.prefs.show_continue && !cont.is_empty() {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(pad);
                    widgets::shelf_heading(ui, "Continue watching", false);
                });
                ui.add_space(16.0);
                let cw = 340.0f32.min(width * 0.78);
                widgets::shelf(ui, "home-continue", pad, |ui| {
                    for it in &cont {
                        let (title, l1, l2) = continue_lines(it);
                        let url = cx.client.and_then(|c| c.landscape_url(it, 680));
                        let resp = widgets::landscape(ui, cx.images, &it.id, url.as_deref(), &title, &l1, &l2, cw, it.progress());
                        cx.mark_selected(it, &resp);
                        if resp.clicked() {
                            cx.play(it, false);
                        }
                    }
                });
                ui.add_space(44.0);
            }

            // ---- Recently added ----
            if cx.cfg.prefs.show_latest {
                let pw = 200.0f32.min(width * 0.44);
                for (label, key, fetch, route) in [
                    ("Recently added films", "home-films", &self.films, Route::Films),
                    ("Recently added series", "home-series", &self.series, Route::Series),
                ] {
                    let Some(items) = fetch.data.as_ref() else {
                        if fetch.loading() {
                            ui.horizontal(|ui| {
                                ui.add_space(pad);
                                widgets::shelf_heading(ui, label, false);
                            });
                            ui.add_space(16.0);
                            ui.horizontal(|ui| {
                                ui.add_space(pad);
                                for _ in 0..((width - pad) / (pw + 20.0)).ceil() as usize {
                                    let (r, _) = ui.allocate_exact_size(vec2(pw, pw * 1.5), Sense::hover());
                                    widgets::skeleton(ui, r, R_POSTER);
                                    ui.add_space(20.0);
                                }
                            });
                            ui.add_space(72.0);
                        }
                        continue;
                    };
                    if items.is_empty() {
                        continue;
                    }
                    ui.horizontal(|ui| {
                        ui.add_space(pad);
                        if widgets::shelf_heading(ui, label, true).clicked() {
                            cx.act(Action::Root(route.clone()));
                        }
                    });
                    ui.add_space(16.0);
                    widgets::shelf(ui, key, pad, |ui| {
                        for it in items {
                            let url = cx.client.and_then(|c| c.poster_url(it, 400));
                            let st = PosterState { progress: it.progress(), watched: it.played(), unwatched: it.unplayed_count() };
                            let resp = widgets::poster(ui, cx.images, &it.id, url.as_deref(), &it.name, &item_caption(it), None, pw, &st);
                            cx.mark_selected(it, &resp);
                            if resp.clicked() {
                                cx.open(it);
                            }
                        }
                    });
                    ui.add_space(72.0);
                }
            }
        });
    }
}

enum HeroAct {
    Fav(String, bool),
}

fn continue_lines(it: &Item) -> (String, String, String) {
    let left = it.remaining_secs().map(left_label);
    if it.is_episode() {
        let title = it.series_name.clone().unwrap_or_else(|| it.name.clone());
        let l1 = match it.episode_code() {
            Some(c) => format!("{c} · {}", it.name),
            None => it.name.clone(),
        };
        let l2 = if it.position_ticks() > 0 {
            left.unwrap_or_default()
        } else {
            let rt = it.runtime_secs().map(|s| format!(" · {}", jf::fmt_runtime(s))).unwrap_or_default();
            let kind = if it.index_number == Some(1) { "New season" } else { "Next episode" };
            format!("{kind}{rt}")
        };
        (title, l1, l2)
    } else {
        let l1 = match it.production_year {
            Some(y) => format!("Film · {y}"),
            None => "Film".into(),
        };
        (it.name.clone(), l1, left.unwrap_or_default())
    }
}

fn hero_ui(ui: &mut Ui, cx: &mut Cx, it: &Item, r: Rect, pad: f32) -> Option<HeroAct> {
    let mut act = None;
    let p = ui.painter().clone();
    let url = cx.client.and_then(|c| c.backdrop_url(it, 1920));
    let seed = it.series_id.clone().unwrap_or_else(|| it.id.clone());
    widgets::artwork(&p, cx.images, url.as_deref(), &seed, r, 0.0);
    // linear-gradient(180deg, rgba(0,0,0,.45) 0%, transparent 22%, transparent 48%, #000 100%)
    vgradient(&p, r, 0.0, &Stops(vec![(0.0, black(0.45)), (0.22, black(0.0)), (0.48, black(0.0)), (1.0, GROUND)]));
    // linear-gradient(90deg, rgba(0,0,0,.62) 0%, transparent 62%)
    hgradient(&p, r, 0.0, &Stops(vec![(0.0, black(0.62)), (0.62, black(0.0)), (1.0, black(0.0))]));

    let ctx = ui.ctx().clone();
    let max_w = 560.0f32.min(r.width() - pad * 2.0);
    let x = r.left() + pad;
    let mut y = r.bottom() - 56.0;

    // Progress row (bottom-most).
    let prog = it.progress();
    if let Some(f) = prog {
        let row_h = 18.0;
        let bar = Rect::from_min_size(pos2(x, y - row_h / 2.0 - 2.0), vec2(244.0f32.min(max_w - 76.0), 4.0));
        progress(&p, bar, f);
        let left = it.remaining_secs().map(left_label).unwrap_or_default();
        draw_text_aligned(&p, pos2(bar.right() + 12.0, bar.center().y), egui::Align2::LEFT_CENTER, &left, CAPTION.color(TEXT_HI), 140.0);
        y -= row_h + 18.0;
    }

    // Buttons.
    let resumable = it.position_ticks() > 0;
    let primary = Btn::primary(if resumable { "Resume" } else { "Play" }).icon(Icon::Play);
    let ps = primary.measure(&ctx);
    let details = Btn::glass("Details");
    let ds = details.measure(&ctx);
    let by = y - 52.0;
    if primary.show_at(ui, Rect::from_min_size(pos2(x, by), ps)).clicked() {
        cx.play(it, false);
    }
    let dr = Rect::from_min_size(pos2(x + ps.x + 12.0, by), ds);
    if details.show_at(ui, dr).clicked() {
        cx.open_details(it);
    }
    let fav = it.favorite();
    let fr = Rect::from_min_size(pos2(dr.right() + 12.0, by), vec2(52.0, 52.0));
    if widgets::icon_button_at(ui, fr, ("hero-fav", &it.id), if fav { Icon::Check } else { Icon::Plus }, Kind::Glass, fav).clicked() {
        cx.act(Action::SetFavorite(it.id.clone(), !fav));
        act = Some(HeroAct::Fav(it.id.clone(), !fav));
    }
    y = by - 6.0 - 18.0;

    // Overview.
    if let Some(ov) = it.overview.as_deref().filter(|s| !s.is_empty()) {
        let g = galley(&ctx, ov, LEAD, max_w, 3);
        y -= g.size().y;
        p.galley(pos2(x, y), g, TEXT_HI);
        y -= 18.0;
    }

    // Title: clamp(44px, 6vw, 84px).
    let size = (r.width() * 0.06).clamp(44.0, 84.0);
    let title = if it.is_episode() { it.series_name.clone().unwrap_or_else(|| it.name.clone()) } else { it.name.clone() };
    let ts = HERO.lh(0.98);
    let ts = Ts { size, ..ts };
    let g = galley(&ctx, &title, ts, (r.width() - pad * 2.0).min(900.0), 2);
    y -= g.size().y;
    p.galley(pos2(x, y), g, TEXT);
    y -= 18.0;

    // Meta row: Drama · 2021 · 2 h 14 min [4K] [HDR]   (episodes: S2, E4 · Name)
    let mut parts: Vec<String> = Vec::new();
    if it.is_episode() {
        if let Some(c) = it.episode_code() {
            parts.push(c);
        }
        parts.push(it.name.clone());
    } else {
        if let Some(g) = it.first_genre() {
            parts.push(g.to_string());
        }
        if let Some(yr) = it.production_year {
            parts.push(yr.to_string());
        }
        if let Some(s) = it.runtime_secs() {
            parts.push(jf::fmt_runtime(s));
        }
    }
    let badges = it.quality_badges().into_iter().filter(|b| b == "4K" || b == "HD" || b == "HDR" || b == "Dolby Vision").collect::<Vec<_>>();
    let meta_ts = Ts::new(13.0, W::Semi, TEXT_HI);
    let mut mx = x;
    let my = y - 9.0;
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            let d = draw_text_aligned(&p, pos2(mx, my), egui::Align2::LEFT_CENTER, "·", meta_ts, 20.0);
            mx = d.right() + 10.0;
        }
        let rr = draw_text_aligned(&p, pos2(mx, my), egui::Align2::LEFT_CENTER, part, meta_ts, max_w);
        mx = rr.right() + 10.0;
    }
    for b in badges {
        let w = widgets::badge(&p, pos2(mx, my - 9.0), &b, TEXT);
        mx += w + 10.0;
    }
    let _ = Color32::WHITE;
    act
}

/// "Can't reach your server" state. Returns true when Try again is pressed.
pub(super) fn offline_state(ui: &mut Ui, err: &str) -> bool {
    let mut retry = false;
    ui.vertical_centered(|ui| {
        ui.set_max_width(420.0);
        let body = format!("It may be off or on another network. Kino will keep trying.\n{err}");
        let (a, _) = widgets::empty_state(ui, Icon::ServerOff, TEXT2, "Can't reach your server", &body, Some("Try again"), None);
        retry = a;
    });
    retry
}

trait OpenDetails {
    fn open_details(&mut self, it: &Item);
}

impl OpenDetails for Cx<'_> {
    /// "Details" on an episode goes to its series page rather than playing it.
    fn open_details(&mut self, it: &Item) {
        if it.is_episode() {
            if let Some(sid) = &it.series_id {
                self.go(Route::SeriesDetail(sid.clone()));
                return;
            }
        }
        self.open(it);
    }
}
