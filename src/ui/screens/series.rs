//! Series detail (design 04_Series_detail): hero with resume / watchlist /
//! shuffle, meta row, season tabs, mark-season-watched and episode rows.

use super::title::{hero_height, loading_hero, paint_hero, pad_row, patch_user};
use crate::app::{Action, Cx, Screen, Tab};
use crate::jf::{self, Item};
use crate::player::PlayReq;
use crate::task::{Load, Task};
use crate::ui::chrome;
use crate::ui::icons::{self, Icon};
use crate::ui::theme::*;
use crate::ui::widgets::{self, Btn, Kind};
use eframe::egui::{self, Color32, Rect, Sense, Ui, pos2, vec2};

struct Head {
    series: Item,
    seasons: Vec<Item>,
    next: Option<Item>,
}

pub struct Series {
    id: String,
    head: Load<Head>,
    season: usize,
    episodes: Load<Vec<Item>>,
    episodes_for: Option<String>,
    shuffle: Option<Task<Option<Item>>>,
    refreshing: Option<Load<Head>>,
}

impl Series {
    pub fn new(cx: &mut Cx, id: String) -> Self {
        let mut s = Series { id, head: Load::Idle, season: 0, episodes: Load::Idle, episodes_for: None, shuffle: None, refreshing: None };
        s.head = s.fetch_head(cx);
        s
    }

    fn fetch_head(&self, cx: &mut Cx) -> Load<Head> {
        let Some(c) = cx.client.cloned() else { return Load::Failed("Not signed in".into()) };
        let id = self.id.clone();
        Load::start(&cx.egui, move || {
            let series = c.item(&id).map_err(|e| e.to_string())?;
            let seasons = c.seasons(&id).map_err(|e| e.to_string())?.items;
            // A half-watched episode wins over Jellyfin's next-up (which counts from the last *finished* one).
            let resuming = c
                .items(&[
                    ("parentId", id.clone()),
                    ("recursive", "true".into()),
                    ("includeItemTypes", "Episode".into()),
                    ("filters", "IsResumable".into()),
                    ("sortBy", "DatePlayed".into()),
                    ("sortOrder", "Descending".into()),
                    ("limit", "1".into()),
                ])
                .ok()
                .and_then(|r| r.items.into_iter().next());
            let next = resuming.or_else(|| c.next_up(1, Some(&id)).ok().and_then(|r| r.items.into_iter().next()));
            Ok(Head { series, seasons, next })
        })
    }

    fn load_episodes(&mut self, cx: &mut Cx) {
        let Some(h) = self.head.ready() else { return };
        let Some(season) = h.seasons.get(self.season) else {
            self.episodes = Load::Ready(vec![]);
            return;
        };
        let Some(c) = cx.client.cloned() else { return };
        let (sid, season_id) = (self.id.clone(), season.id.clone());
        self.episodes_for = Some(season_id.clone());
        self.episodes = Load::start(&cx.egui, move || c.episodes(&sid, &season_id).map(|r| r.items).map_err(|e| e.to_string()));
    }

    fn pick_default_season(&mut self) {
        if let Some(h) = self.head.ready() {
            // The season of the next-up episode; otherwise the first non-special season.
            let by_next = h.next.as_ref().and_then(|n| h.seasons.iter().position(|s| Some(&s.id) == n.season_id.as_ref()));
            let first_regular = h.seasons.iter().position(|s| s.index_number.unwrap_or(1) != 0);
            self.season = by_next.or(first_regular).unwrap_or(0);
        }
    }
}

impl Screen for Series {
    fn tab(&self) -> Tab {
        Tab::Series
    }

    fn refresh(&mut self, cx: &mut Cx) {
        if self.head.ready().is_none() {
            self.head = self.fetch_head(cx);
            return;
        }
        self.refreshing = Some(self.fetch_head(cx));
        // Episodes refetch too (watched state).
        let keep = self.season;
        self.load_episodes(cx);
        self.season = keep;
    }

    fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        if self.head.update() && self.head.ready().is_some() {
            self.pick_default_season();
            self.load_episodes(cx);
        }
        if let Some(r) = &mut self.refreshing {
            r.update();
            match std::mem::replace(r, Load::Idle) {
                Load::Ready(h) => {
                    self.head = Load::Ready(h);
                    self.refreshing = None;
                }
                Load::Failed(_) => self.refreshing = None,
                other => *r = other,
            }
        }
        self.episodes.update();
        if let Some(t) = &mut self.shuffle {
            if let Some(r) = t.poll() {
                match r {
                    Some(ep) => cx.act(Action::Play(PlayReq { from_start: true, ..PlayReq::new(ep) })),
                    None => cx.act(Action::Toast("Every episode has been watched".into())),
                }
                self.shuffle = None;
            }
        }

        let (series, seasons, next) = match &self.head {
            Load::Ready(h) => (h.series.clone(), h.seasons.clone(), h.next.clone()),
            Load::Failed(e) => {
                let e = e.clone();
                chrome::page(ui, cx, "series-err", Tab::Series, true, |ui, cx, _| {
                    ui.add_space(80.0);
                    if widgets::empty_state(ui, Icon::ServerOff, TEXT2, "Couldn't load this series", &e, Some("Try again"), None).0 {
                        cx.act(Action::Refresh);
                    }
                });
                return;
            }
            _ => {
                loading_hero(ui, cx, Tab::Series);
                return;
            }
        };

        let mut season_click: Option<usize> = None;
        egui::ScrollArea::vertical().id_salt(("series", &self.id)).auto_shrink([false, false]).show(ui, |ui| {
            let w = ui.max_rect().width();
            let pad = side_pad(w);
            let (hero, _) = ui.allocate_exact_size(vec2(w, hero_height(ui)), Sense::hover());
            paint_hero(ui, cx, &series, hero);
            let mut hui = ui.new_child(egui::UiBuilder::new().max_rect(hero));
            {
                let ui = &mut hui;
                chrome::header(ui, cx, Tab::Series, true, hero.top());
                let left_w = (w - pad * 2.0).min(620.0).max(200.0);
                let title_ts = Ts { size: (w * 0.06).clamp(44.0, 84.0), ..HERO };
                let tg = galley(ui.ctx(), &series.name, title_ts, left_w, 2);
                let ov = series.overview.clone().unwrap_or_default();
                let og = galley(ui.ctx(), &ov, LEAD, left_w, 3);
                let content_h = tg.size().y + 18.0 + 52.0 + 18.0 + if ov.is_empty() { 0.0 } else { og.size().y + 18.0 } + 20.0;
                let top = (hero.bottom() - 48.0 - content_h).max(hero.top() + chrome::HEADER_H + 24.0);
                let x = hero.left() + pad;
                let th = tg.size().y;
                ui.painter().galley(pos2(x, top), tg, TEXT);
                let mut y = top + th + 18.0;
                let br = Rect::from_min_size(pos2(x, y), vec2(w - pad * 2.0, 52.0));
                ui.scope_builder(egui::UiBuilder::new().max_rect(br).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    let label = match &next {
                        Some(n) => {
                            let code = n.episode_code().unwrap_or_else(|| n.name.clone());
                            if n.position_ticks() > 0 || n.parent_index_number.unwrap_or(1) > 1 || n.index_number.unwrap_or(1) > 1 {
                                format!("{} {code}", if n.position_ticks() > 0 { "Resume" } else { "Play" })
                            } else {
                                format!("Play {code}")
                            }
                        }
                        None => "Play S1, E1".to_string(),
                    };
                    if Btn::primary(&label).icon(Icon::Play).show(ui).clicked() {
                        match &next {
                            Some(n) => cx.play(n, false),
                            None => cx.play(&series, false), // the player resolves a series to its first episode
                        }
                    }
                    let fav = series.favorite();
                    if widgets::icon_button(ui, if fav { Icon::Check } else { Icon::Plus }, 52.0, Kind::Glass, fav)
                        .on_hover_text(if fav { "In watchlist" } else { "Add to watchlist" })
                        .clicked()
                    {
                        if let Some(h) = self.head.ready_mut() {
                            patch_user(&mut h.series, |u| u.is_favorite = !fav);
                        }
                        cx.act(Action::SetFavorite(series.id.clone(), !fav));
                    }
                    if widgets::icon_button(ui, Icon::Shuffle, 52.0, Kind::Glass, false).on_hover_text("Shuffle").clicked() && self.shuffle.is_none() {
                        if let Some(c) = cx.client.cloned() {
                            let sid = series.id.clone();
                            self.shuffle = Some(Task::spawn(&cx.egui, move || {
                                let eps = c.all_episodes(&sid).ok()?.items;
                                let pool: Vec<Item> = eps.iter().filter(|e| !e.played()).cloned().collect();
                                let pool = if pool.is_empty() { return None } else { pool };
                                let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(7) as usize;
                                pool.get(n % pool.len()).cloned()
                            }));
                        }
                    }
                });
                y += 52.0 + 18.0;
                if !ov.is_empty() {
                    let oh = og.size().y;
                    ui.painter().galley(pos2(x, y), og, TEXT_HI);
                    y += oh + 18.0;
                }
                let mr = Rect::from_min_size(pos2(x, y), vec2(w - pad * 2.0, 20.0));
                ui.scope_builder(egui::UiBuilder::new().max_rect(mr), |ui| {
                    let regular = seasons.iter().filter(|s| s.index_number.unwrap_or(1) != 0).count();
                    let mut parts = vec![];
                    if let Some(g) = series.first_genre() {
                        parts.push(g.to_string());
                    }
                    if let Some(yr) = series.year_range() {
                        parts.push(yr);
                    }
                    if regular > 0 {
                        parts.push(format!("{regular} season{}", if regular == 1 { "" } else { "s" }));
                    }
                    if let Some(n) = series.unplayed_count() {
                        parts.push(format!("{n} unwatched"));
                    }
                    let badges: Vec<String> = series.quality_badges().into_iter().filter(|b| b == "4K" || b == "HD" || b == "HDR").collect();
                    let badges = if badges.is_empty() && series.is_hd == Some(true) { vec!["HD".to_string()] } else { badges };
                    widgets::meta_row(ui, &parts, &badges);
                });
            }

            // ---- seasons + episodes ----
            ui.add_space(8.0);
            if seasons.is_empty() {
                ui.add_space(40.0);
                widgets::empty_state(ui, Icon::Library, TEXT2, "No episodes yet", "Episodes appear here once your server has scanned them.", None, None);
                return;
            }
            let labels: Vec<String> = seasons
                .iter()
                .map(|s| if s.index_number == Some(0) { "Specials".to_string() } else { s.name.clone() })
                .collect();
            let refs: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
            let row_rect = Rect::from_min_size(pos2(ui.max_rect().left() + pad, ui.cursor().top()), vec2(w - pad * 2.0, 52.0));
            let (_, _) = ui.allocate_exact_size(vec2(w, 52.0), Sense::hover());
            let mut rui = ui.new_child(egui::UiBuilder::new().max_rect(row_rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
            if let Some(i) = widgets::tabs(&mut rui, &refs, self.season, false, None) {
                season_click = Some(i);
            }
            let season_item = seasons.get(self.season).cloned();
            let all_watched = self.episodes.ready().is_some_and(|e| !e.is_empty() && e.iter().all(|x| x.played()));
            let mut rr = ui.new_child(egui::UiBuilder::new().max_rect(row_rect).layout(egui::Layout::right_to_left(egui::Align::Center)));
            if let Some(si) = &season_item {
                let label = if all_watched { "Mark season as unwatched" } else { "Mark season as watched" };
                if widgets::pill(&mut rr, label, false, widgets::Chevron::None).clicked() {
                    let target = !all_watched;
                    if let Some(eps) = self.episodes.ready_mut() {
                        for e in eps.iter_mut() {
                            patch_user(e, |u| {
                                u.played = target;
                                if target {
                                    u.playback_position_ticks = 0;
                                }
                            });
                        }
                    }
                    cx.act(Action::SetPlayed(si.id.clone(), target, si.name.clone()));
                }
            }
            ui.add_space(20.0);

            match &self.episodes {
                Load::Ready(eps) => {
                    let eps = eps.clone();
                    if eps.is_empty() {
                        ui.add_space(30.0);
                        widgets::empty_state(ui, Icon::Library, TEXT2, "No episodes in this season", "They appear here once your server has scanned them.", None, None);
                    }
                    for (i, ep) in eps.iter().enumerate() {
                        let resp = self.episode_row(ui, cx, ep, pad, i == 0);
                        cx.mark_selected(ep, &resp);
                        if resp.clicked() {
                            cx.play(ep, false);
                        }
                    }
                }
                Load::Failed(e) => {
                    let e = e.clone();
                    pad_row(ui, pad, |ui| {
                        draw_text(ui.painter(), ui.cursor().min, &e, BODY.color(DANGER), 600.0, 2);
                    });
                }
                _ => {
                    for _ in 0..4 {
                        let (r, _) = ui.allocate_exact_size(vec2(w, 167.0), Sense::hover());
                        widgets::skeleton(ui, Rect::from_min_size(pos2(r.left() + pad, r.top() + 16.0), vec2(240.0, 135.0)), 12.0);
                        widgets::skeleton(ui, Rect::from_min_size(pos2(r.left() + pad + 264.0, r.top() + 50.0), vec2(320.0, 18.0)), 6.0);
                        widgets::skeleton(ui, Rect::from_min_size(pos2(r.left() + pad + 264.0, r.top() + 80.0), vec2(460.0, 14.0)), 6.0);
                    }
                }
            }
            ui.add_space(72.0);
        });
        if let Some(i) = season_click {
            if i != self.season {
                self.season = i;
                self.load_episodes(cx);
            }
        }
    }
}

impl Series {
    fn episode_row(&self, ui: &mut Ui, cx: &mut Cx, ep: &Item, pad: f32, _first: bool) -> egui::Response {
        let w = ui.max_rect().width();
        let narrow = w - pad * 2.0 < 620.0;
        let thumb_w = if narrow { (w - pad * 2.0).min(240.0) } else { 240.0 };
        let thumb_h = thumb_w * 9.0 / 16.0;
        let row_h = thumb_h + 32.0;
        let (rect, resp) = ui.allocate_exact_size(vec2(w, row_h), Sense::click());
        let resp = widgets::pointer(resp);
        if !ui.is_rect_visible(rect) {
            return resp;
        }
        let inner = Rect::from_min_max(pos2(rect.left() + pad, rect.top()), pos2(rect.right() - pad, rect.bottom()));
        let (h, _) = widgets::anim(ui, &resp);
        let p = ui.painter().clone();
        hairline(&p, inner.left(), inner.right(), inner.top());
        if h > 0.0 {
            fill(&p, inner.expand2(vec2(12.0, 0.0)).shrink2(vec2(0.0, 2.0)), 14.0, white(0.04 * h));
        }
        if resp.has_focus() {
            focus_ring(&p, inner.expand2(vec2(12.0, 0.0)).shrink2(vec2(0.0, 2.0)), 14.0);
        }
        let thumb = Rect::from_min_size(pos2(inner.left(), inner.top() + 16.0), vec2(thumb_w, thumb_h));
        let url = cx.client.and_then(|c| c.landscape_url(ep, 480));
        widgets::artwork(&p, cx.images, url.as_deref(), &ep.id, thumb, 12.0);
        if let Some(f) = ep.progress().filter(|_| !ep.played()) {
            progress(&p, Rect::from_min_size(pos2(thumb.left() + 12.0, thumb.bottom() - 13.0), vec2(thumb.width() - 24.0, 3.0)), f);
        }
        if h > 0.01 {
            p.circle_filled(thumb.center(), 22.0, glass().gamma_multiply(h));
            icons::draw(&p, Icon::Play, thumb.center() + vec2(1.5, 0.0), 18.0, white(h));
        }
        // Status on the right.
        let status = if ep.played() {
            ep.runtime_secs().map(jf::fmt_runtime).unwrap_or_default()
        } else if ep.position_ticks() > 0 {
            ep.remaining_secs().map(|s| format!("{} left", jf::fmt_runtime(s))).unwrap_or_default()
        } else {
            ep.runtime_secs().map(jf::fmt_runtime).unwrap_or_default()
        };
        let mut right = inner.right();
        if ep.played() {
            let c = pos2(right - 11.0, rect.center().y);
            p.circle_filled(c, 11.0, TEXT);
            icons::draw_w(&p, Icon::Check, c, 11.0, Color32::BLACK, 1.66);
            right -= 22.0 + 10.0;
        }
        let status_w = if narrow { 0.0 } else { 132.0 };
        if !narrow {
            draw_text_aligned(&p, pos2(right, rect.center().y), egui::Align2::RIGHT_CENTER, &status, CAPTION, status_w);
        }
        // Text.
        let tx = thumb.right() + 24.0;
        let tw = (inner.right() - status_w - 24.0 - tx).max(80.0);
        let n = ep.index_number.map(|n| format!("Episode {n}")).unwrap_or_else(|| "Special".into());
        let title = clean_episode_name(ep);
        let ov = ep.overview.clone().unwrap_or_default();
        let g1 = galley1(ui.ctx(), &n, LABEL, tw);
        let g2 = galley1(ui.ctx(), &title, Ts::new(17.0, W::Semi, TEXT).lh(1.3), tw);
        let g3 = galley(ui.ctx(), &ov, BODY.color(TEXT2), tw.min(640.0), 2);
        let total = g1.size().y + 4.0 + g2.size().y + if ov.is_empty() { 0.0 } else { 4.0 + g3.size().y };
        let mut y = thumb.center().y - total / 2.0;
        let (h1, h2) = (g1.size().y, g2.size().y);
        p.galley(pos2(tx, y), g1, TEXT2);
        y += h1 + 4.0;
        p.galley(pos2(tx, y), g2, TEXT);
        y += h2 + 4.0;
        if !ov.is_empty() {
            p.galley(pos2(tx, y), g3, TEXT2);
        } else if narrow && !status.is_empty() {
            draw_text(&p, pos2(tx, y), &status, CAPTION, tw, 1);
        }
        resp
    }
}

/// Unmatched files are named "Show - S02E04 - Title"; show just the title.
fn clean_episode_name(ep: &Item) -> String {
    let n = ep.name.trim();
    if let Some(series) = &ep.series_name {
        if let Some(rest) = n.strip_prefix(series.as_str()) {
            let rest = rest.trim_start_matches([' ', '-']);
            // Drop a leading SxxEyy token.
            let mut parts = rest.splitn(2, " - ");
            let first = parts.next().unwrap_or("");
            let is_code = first.len() >= 6 && first.to_ascii_uppercase().starts_with('S') && first.to_ascii_uppercase().contains('E');
            if is_code {
                return parts.next().map(|s| s.to_string()).unwrap_or_else(|| first.to_string());
            }
            if !rest.is_empty() {
                return rest.to_string();
            }
        }
    }
    n.to_string()
}
