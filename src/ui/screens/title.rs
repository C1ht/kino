//! Film detail (design 01_Film_detail): backdrop hero, play / trailer /
//! watchlist / watched, playback choices (version, audio, subtitles, stream),
//! cast and crew, and more from the director (or similar titles).

use crate::app::{Action, Cx, Route, Screen, Tab};
use crate::jf::{self, Item, MediaSource};
use crate::player::PlayReq;
use crate::task::Load;
use crate::ui::chrome;
use crate::ui::icons::{self, Icon};
use crate::ui::theme::*;
use crate::ui::widgets::{self, Btn, Kind, MenuItem, PosterState};
use eframe::egui::{self, Color32, Rect, Sense, Ui, pos2, vec2};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Picker {
    None,
    Version,
    Audio,
    Subs,
}

pub struct Title {
    id: String,
    item: Load<Item>,
    related: Load<(String, Vec<Item>)>,
    source_idx: usize,
    audio: Option<i64>,
    /// None = automatic (player prefs), Some(-1) = off.
    sub: Option<i64>,
    picker: Picker,
    picker_anchor: Rect,
    picker_opened: bool,
    picker_entries: Vec<(String, Option<i64>, bool)>,
    picker_item: Option<Item>,
    refreshing: Option<Load<Item>>,
}

impl Title {
    pub fn new(cx: &mut Cx, id: String) -> Self {
        let mut t = Title {
            id,
            item: Load::Idle,
            related: Load::Idle,
            source_idx: 0,
            audio: None,
            sub: None,
            picker: Picker::None,
            picker_anchor: Rect::NOTHING,
            picker_opened: false,
            picker_entries: vec![],
            picker_item: None,
            refreshing: None,
        };
        t.load(cx);
        t
    }

    fn load(&mut self, cx: &mut Cx) {
        if let Some(c) = cx.client.cloned() {
            let id = self.id.clone();
            self.item = Load::start(&cx.egui, move || c.item(&id).map_err(|e| e.to_string()));
        } else {
            self.item = Load::Failed("Not signed in".into());
        }
    }

    fn load_related(&mut self, cx: &mut Cx, it: &Item) {
        let Some(c) = cx.client.cloned() else { return };
        let id = it.id.clone();
        let director = it.people_of("Director").first().map(|p| (p.id.clone(), p.name.clone()));
        self.related = Load::start(&cx.egui, move || {
            if let Some((pid, name)) = director {
                let r = c
                    .items(&[
                        ("personIds", pid),
                        ("recursive", "true".into()),
                        ("includeItemTypes", "Movie,Series".into()),
                        ("excludeItemIds", id.clone()),
                        ("sortBy", "ProductionYear".into()),
                        ("sortOrder", "Descending".into()),
                        ("limit", "16".into()),
                    ])
                    .map_err(|e| e.to_string())?;
                if !r.items.is_empty() {
                    return Ok((format!("More from {name}"), r.items));
                }
            }
            let r = c.similar(&id, 16).map_err(|e| e.to_string())?;
            Ok(("More like this".to_string(), r.items))
        });
    }

    fn source<'a>(&self, it: &'a Item) -> Option<&'a MediaSource> {
        it.media_sources.get(self.source_idx).or_else(|| it.media_sources.first())
    }

    fn reset_tracks(&mut self, it: &Item) {
        let src = self.source(it).cloned();
        self.audio = src.as_ref().and_then(|s| {
            s.default_audio_stream_index
                .filter(|i| s.audio().any(|a| a.index == *i))
                .or_else(|| s.audio().find(|a| a.is_default).map(|a| a.index))
                .or_else(|| s.audio().next().map(|a| a.index))
        });
        self.sub = None;
    }
}

impl Screen for Title {
    fn tab(&self) -> Tab {
        Tab::Films
    }

    fn refresh(&mut self, cx: &mut Cx) {
        // Refetch quietly: keep showing the current copy until the new one lands.
        if self.item.ready().is_none() {
            self.load(cx);
            return;
        }
        if let Some(c) = cx.client.cloned() {
            let id = self.id.clone();
            self.refreshing = Some(Load::start(&cx.egui, move || c.item(&id).map_err(|e| e.to_string())));
        }
    }

    fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        if self.item.update() {
            if let Some(it) = self.item.ready().cloned() {
                self.reset_tracks(&it);
                self.load_related(cx, &it);
            }
        }
        self.related.update();
        if let Some(r) = &mut self.refreshing {
            r.update();
            match std::mem::replace(r, Load::Idle) {
                Load::Ready(it) => {
                    self.item = Load::Ready(it);
                    self.refreshing = None;
                }
                Load::Failed(_) => self.refreshing = None,
                other => *r = other,
            }
        }

        let it = match &self.item {
            Load::Ready(it) => it.clone(),
            Load::Failed(e) => {
                let e = e.clone();
                chrome::page(ui, cx, "title-err", Tab::Films, true, |ui, cx, _pad| {
                    ui.add_space(80.0);
                    let (retry, _) = widgets::empty_state(ui, Icon::ServerOff, TEXT2, "Couldn't load this title", &e, Some("Try again"), None);
                    if retry {
                        cx.act(Action::Refresh);
                    }
                });
                return;
            }
            _ => {
                loading_hero(ui, cx, Tab::Films);
                return;
            }
        };

        let mut clicked_related: Option<Item> = None;
        egui::ScrollArea::vertical().id_salt(("title", &self.id)).auto_shrink([false, false]).show(ui, |ui| {
            let full = ui.max_rect();
            let w = full.width();
            let pad = side_pad(w);
            let hero_h = hero_height(ui);
            let (hero, _) = ui.allocate_exact_size(vec2(w, hero_h), Sense::hover());
            paint_hero(ui, cx, &it, hero);
            // Everything inside the hero lives in a child Ui so it doesn't move the page cursor.
            let mut hui = ui.new_child(egui::UiBuilder::new().max_rect(hero));
            {
            let ui = &mut hui;
            chrome::header(ui, cx, Tab::Films, true, hero.top());

            // ---- hero content, anchored to the bottom ----
            let right_w = if w > 980.0 { 300.0 } else { 0.0 };
            let left_w = (w - pad * 2.0 - if right_w > 0.0 { right_w + 64.0 } else { 0.0 }).min(600.0);
            let title_size = (w * 0.06).clamp(44.0, 84.0);
            let title_ts = HERO.track(-0.045);
            let title_ts = Ts { size: title_size, ..title_ts };
            let tg = galley(ui.ctx(), &it.name, title_ts, left_w.max(200.0), 2);
            let ov = it.overview.clone().unwrap_or_default();
            let og = galley(ui.ctx(), &ov, LEAD, left_w.max(200.0), 4);
            let meta_h = 20.0;
            let content_h = tg.size().y + 18.0 + 52.0 + 18.0 + if ov.is_empty() { 0.0 } else { og.size().y + 18.0 } + meta_h;
            let top = (hero.bottom() - 48.0 - content_h).max(hero.top() + chrome::HEADER_H + 24.0);
            let x = hero.left() + pad;
            ui.painter().galley(pos2(x, top), tg.clone(), TEXT);
            let mut y = top + tg.size().y + 18.0;

            let btn_rect = Rect::from_min_size(pos2(x, y), vec2(w - pad * 2.0, 52.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(btn_rect).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let label = match it.remaining_secs().filter(|_| it.position_ticks() > 0) {
                    Some(r) => format!("Resume · {} left", jf::fmt_runtime(r)),
                    None => "Play".to_string(),
                };
                let resp = Btn::primary(&label).icon(Icon::Play).show(ui);
                if resp.clicked() {
                    let mut req = PlayReq::new(it.clone());
                    req.media_source = self.source(&it).map(|s| s.id.clone());
                    req.audio = self.audio;
                    req.sub = self.sub;
                    cx.act(Action::Play(req));
                }
                if let Some(url) = it.remote_trailers.iter().find_map(|t| t.url.clone()) {
                    if Btn::glass("Trailer").show(ui).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                    }
                }
                let fav = it.favorite();
                let r = widgets::icon_button(ui, if fav { Icon::Check } else { Icon::Plus }, 52.0, Kind::Glass, fav)
                    .on_hover_text(if fav { "In watchlist" } else { "Add to watchlist" });
                if r.clicked() {
                    if let Some(i) = self.item.ready_mut() {
                        patch_user(i, |u| u.is_favorite = !fav);
                    }
                    cx.act(Action::SetFavorite(it.id.clone(), !fav));
                }
                let played = it.played();
                let r = widgets::icon_button(ui, Icon::Check, 52.0, Kind::Glass, played).on_hover_text(if played { "Watched" } else { "Mark as watched" });
                if r.clicked() {
                    if let Some(i) = self.item.ready_mut() {
                        patch_user(i, |u| {
                            u.played = !played;
                            if !played {
                                u.playback_position_ticks = 0;
                            }
                        });
                    }
                    cx.act(Action::SetPlayed(it.id.clone(), !played, it.name.clone()));
                }
            });
            y += 52.0 + 18.0;
            if !ov.is_empty() {
                ui.painter().galley(pos2(x, y), og, TEXT_HI);
                y += og_height(ui, &ov, left_w) + 18.0;
            }
            let meta_rect = Rect::from_min_size(pos2(x, y), vec2(left_w.max(200.0) + 200.0, meta_h));
            ui.scope_builder(egui::UiBuilder::new().max_rect(meta_rect), |ui| {
                let mut parts = vec![];
                if let Some(g) = it.first_genre() {
                    parts.push(g.to_string());
                }
                if let Some(y) = it.production_year {
                    parts.push(y.to_string());
                }
                if let Some(r) = it.runtime_secs() {
                    parts.push(jf::fmt_runtime(r));
                }
                if let Some(r) = &it.official_rating {
                    parts.push(r.clone());
                }
                widgets::meta_row(ui, &parts, &it.quality_badges());
            });

            // Starring / Director on the right.
            if right_w > 0.0 {
                let mut lines: Vec<(&str, String)> = vec![];
                let actors: Vec<String> = it.people_of("Actor").iter().take(3).map(|p| p.name.clone()).collect();
                if !actors.is_empty() {
                    lines.push(("Starring", actors.join(", ")));
                }
                let dirs: Vec<String> = it.people_of("Director").iter().map(|p| p.name.clone()).collect();
                if !dirs.is_empty() {
                    lines.push(("Director", dirs.join(", ")));
                }
                let mut galleys = vec![];
                for (k, v) in &lines {
                    let mut j = egui::text::LayoutJob::default();
                    let f = |c: Color32| egui::TextFormat { font_id: font(14.0, W::Regular), color: c, extra_letter_spacing: -0.14, line_height: Some(20.0), ..Default::default() };
                    j.append(k, 0.0, f(hex(0xC2C2C8)));
                    j.append(" ", 0.0, f(TEXT_HI));
                    j.append(v, 0.0, f(TEXT_HI));
                    j.wrap.max_width = right_w;
                    j.wrap.max_rows = 3;
                    galleys.push(ui.ctx().fonts_mut(|fo| fo.layout_job(j)));
                }
                let total: f32 = galleys.iter().map(|g| g.size().y).sum::<f32>() + 8.0 * galleys.len().saturating_sub(1) as f32;
                let mut ry = hero.bottom() - 48.0 - total;
                let rx = hero.right() - pad - right_w;
                for g in galleys {
                    let h = g.size().y;
                    ui.painter().galley(pos2(rx, ry), g, TEXT_HI);
                    ry += h + 8.0;
                }
            }
            }

            // ---- Playback ----
            ui.add_space(8.0);
            pad_row(ui, pad, |ui| {
                widgets::shelf_heading(ui, "Playback", false);
            });
            ui.add_space(16.0);
            self.playback_cards(ui, cx, &it, pad);
            ui.add_space(48.0);

            // ---- Cast and crew ----
            let people: Vec<jf::Person> = it.people.iter().take(24).cloned().collect();
            if !people.is_empty() {
                pad_row(ui, pad, |ui| {
                    widgets::shelf_heading(ui, "Cast and crew", false);
                });
                ui.add_space(16.0);
                let c = cx.client.cloned();
                let mut go: Option<String> = None;
                widgets::shelf(ui, ("cast", &self.id), pad, |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for p in &people {
                        let url = c.as_ref().and_then(|c| c.person_url(p, 240));
                        let role = person_role(p);
                        let r = widgets::person(ui, cx.images, &p.id, url.as_deref(), &p.name, &role, 120.0);
                        if r.clicked() {
                            go = Some(p.id.clone());
                        }
                    }
                });
                if let Some(id) = go {
                    cx.go(Route::Person(id));
                }
                ui.add_space(48.0);
            }

            // ---- Related ----
            match &self.related {
                Load::Ready((heading, items)) if !items.is_empty() => {
                    pad_row(ui, pad, |ui| {
                        widgets::shelf_heading(ui, heading, false);
                    });
                    ui.add_space(16.0);
                    let items = items.clone();
                    let c = cx.client.cloned();
                    widgets::shelf(ui, ("related", &self.id), pad, |ui| {
                        for r in &items {
                            let url = c.as_ref().and_then(|c| c.poster_url(r, 400));
                            let cap = card_caption(r);
                            let st = PosterState { progress: r.progress(), watched: r.played(), unwatched: r.unplayed_count() };
                            let resp = widgets::poster(ui, cx.images, &r.id, url.as_deref(), &r.name, &cap, None, 200.0, &st);
                            cx.mark_selected(r, &resp);
                            if resp.clicked() {
                                clicked_related = Some(r.clone());
                            }
                        }
                    });
                    ui.add_space(24.0);
                }
                Load::Loading(_) => {
                    pad_row(ui, pad, |ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(220.0, 26.0), Sense::hover());
                        widgets::skeleton(ui, r, 8.0);
                    });
                }
                _ => {}
            }
            ui.add_space(72.0);
        });
        if let Some(r) = clicked_related {
            cx.open(&r);
        }
        self.picker_menu(ui);
    }
}

// ---- playback cards ------------------------------------------------------------------

impl Title {
    fn playback_cards(&mut self, ui: &mut Ui, cx: &mut Cx, it: &Item, pad: f32) {
        let w = ui.max_rect().width() - pad * 2.0;
        let cols = (((w + 16.0) / (260.0 + 16.0)).floor() as usize).clamp(1, 4);
        let card_w = (w - 16.0 * (cols as f32 - 1.0)) / cols as f32;
        let src = self.source(it).cloned();
        let version = src.as_ref().map(version_label).unwrap_or_else(|| "Unknown".into());
        let audio = src
            .as_ref()
            .and_then(|s| s.audio().find(|a| Some(a.index) == self.audio).or_else(|| s.audio().next()))
            .map(|a| audio_label(a))
            .unwrap_or_else(|| "None".into());
        let default_sub = src.as_ref().and_then(|s| s.default_subtitle_stream_index.and_then(|i| s.subs().find(|x| x.index == i)).map(|x| jf::track_label(x)));
        let subs = match self.sub {
            Some(-1) => "Off".to_string(),
            Some(i) => src.as_ref().and_then(|s| s.subs().find(|x| x.index == i)).map(jf::track_label).unwrap_or_else(|| "Off".into()),
            None => {
                if src.as_ref().is_some_and(|s| s.subs().next().is_none()) {
                    "None available".into()
                } else {
                    default_sub.unwrap_or_else(|| "Automatic".into())
                }
            }
        };
        let n_sources = it.media_sources.len();
        let n_audio = src.as_ref().map(|s| s.audio().count()).unwrap_or(0);
        let n_subs = src.as_ref().map(|s| s.subs().count()).unwrap_or(0);
        let direct = src.as_ref().map(|s| s.supports_direct_play || s.supports_direct_stream).unwrap_or(true);
        let cards: [(&str, String, Picker, bool); 4] = [
            ("Version", version, Picker::Version, n_sources > 1),
            ("Audio", audio, Picker::Audio, n_audio > 1),
            ("Subtitles", subs, Picker::Subs, n_subs > 0),
            ("Stream", if direct { "Direct play, no transcoding".into() } else { "Converted by the server".into() }, Picker::None, false),
        ];
        let rows = 4usize.div_ceil(cols);
        let total_h = rows as f32 * 76.0 + (rows as f32 - 1.0) * 16.0;
        let (area, _) = ui.allocate_exact_size(vec2(ui.max_rect().width(), total_h), Sense::hover());
        for (i, (label, value, picker, pickable)) in cards.iter().enumerate() {
            let (col, row) = (i % cols, i / cols);
            let r = Rect::from_min_size(pos2(area.left() + pad + col as f32 * (card_w + 16.0), area.top() + row as f32 * 92.0), vec2(card_w, 76.0));
            let resp = if *pickable {
                widgets::pointer(ui.interact(r, ui.id().with(("pbcard", i)), Sense::click()))
            } else {
                ui.interact(r, ui.id().with(("pbcard", i)), Sense::hover())
            };
            let (h, _) = widgets::anim(ui, &resp);
            let p = ui.painter();
            fill(p, r, 16.0, if *pickable { lerp_color(SURFACE, hex(0x26262A), h) } else { SURFACE });
            let mut tx = r.left() + 20.0;
            if *picker == Picker::None {
                p.circle_filled(pos2(r.left() + 25.0, r.center().y), 5.0, if direct { POSITIVE } else { WARNING });
                tx += 24.0;
            }
            let max_w = r.right() - tx - if *pickable { 44.0 } else { 16.0 };
            draw_text(p, pos2(tx, r.top() + 17.0), label, CAPTION, max_w, 1);
            draw_text(p, pos2(tx, r.top() + 37.0), value, BODY_SEMI, max_w, 1);
            if *pickable {
                icons::draw(p, if self.picker == *picker { Icon::ChevronUp } else { Icon::ChevronDown }, pos2(r.right() - 28.0, r.center().y), 16.0, TEXT2);
            }
            if resp.has_focus() {
                focus_ring(p, r, 16.0);
            }
            if resp.clicked() {
                if self.picker == *picker {
                    self.picker = Picker::None;
                } else {
                    self.picker = *picker;
                    self.picker_anchor = r;
                    self.picker_opened = true;
                }
            }
        }
        let _ = cx;
        // Build picker entries now (needs the item); drawn in picker_menu().
        self.picker_entries = match self.picker {
            Picker::Version => it
                .media_sources
                .iter()
                .enumerate()
                .map(|(i, s)| (version_label(s), Some(i as i64), i == self.source_idx))
                .collect(),
            Picker::Audio => src
                .as_ref()
                .map(|s| s.audio().map(|a| (audio_label(a), Some(a.index), Some(a.index) == self.audio)).collect())
                .unwrap_or_default(),
            Picker::Subs => {
                let mut v = vec![("Off".to_string(), Some(-1), self.sub == Some(-1))];
                if let Some(s) = &src {
                    for x in s.subs() {
                        let label = format!("{}{}", jf::track_label(x), if x.is_external { " · external" } else { "" });
                        v.push((format!("{label} · {}", jf::sub_format(x)), Some(x.index), self.sub == Some(x.index)));
                    }
                }
                v
            }
            Picker::None => vec![],
        };
        self.picker_item = Some(it.clone());
    }

    fn picker_menu(&mut self, ui: &mut Ui) {
        if self.picker == Picker::None || self.picker_entries.is_empty() {
            return;
        }
        let entries = self.picker_entries.clone();
        let items: Vec<MenuItem> = entries.iter().map(|(l, _, sel)| MenuItem::Item(l.as_str(), *sel, None)).collect();
        let screen = ui.ctx().content_rect();
        let width = self.picker_anchor.width().max(260.0).min(screen.width() - 16.0);
        let h = 12.0 + 44.0 * items.len() as f32;
        let mut pos = pos2(self.picker_anchor.left(), self.picker_anchor.bottom() + 8.0);
        if pos.y + h > screen.bottom() - 8.0 {
            pos.y = (self.picker_anchor.top() - 8.0 - h).max(screen.top() + 8.0);
        }
        pos.x = pos.x.min(screen.right() - width - 8.0);
        let (rect, clicked) = widgets::menu(ui, "title-picker", pos, width, &items);
        if let Some(i) = clicked {
            let val = entries[i].1;
            match self.picker {
                Picker::Version => {
                    self.source_idx = val.unwrap_or(0) as usize;
                    if let Some(it) = self.picker_item.clone() {
                        self.reset_tracks(&it);
                    }
                }
                Picker::Audio => self.audio = val,
                Picker::Subs => self.sub = val,
                Picker::None => {}
            }
            self.picker = Picker::None;
            return;
        }
        if self.picker_opened {
            self.picker_opened = false;
            return;
        }
        if widgets::dismissed(ui, rect, Some(self.picker_anchor)) {
            self.picker = Picker::None;
        }
    }
}

// ---- shared helpers for the detail screens (also used by series.rs / person.rs) ----

pub(super) fn hero_height(ui: &Ui) -> f32 {
    let r = ui.ctx().content_rect();
    (r.height() * 0.8).clamp(480.0, 700.0).min(r.width() * 0.75).max(420.0)
}

/// Backdrop (or wide primary, or placeholder art) + the design's scrims.
pub(super) fn paint_hero(ui: &mut Ui, cx: &mut Cx, it: &Item, hero: Rect) {
    let url = cx.client.and_then(|c| {
        c.backdrop_url(it, 1920).or_else(|| {
            // Synthetic/unmatched items often only have a wide primary frame.
            let wide = it.primary_image_aspect_ratio.unwrap_or(0.0) > 1.2;
            if wide { it.primary_tag().map(|t| c.image_url(&it.id, "Primary", Some(t), 1920)) } else { None }
        })
    });
    let p = ui.painter().clone();
    widgets::artwork(&p, cx.images, url.as_deref(), &it.id, hero, 0.0);
    // linear-gradient(180deg, rgba(0,0,0,.45) 0%, transparent 22%, transparent 44%, #000 100%)
    vgradient(&p, hero, 0.0, &Stops(vec![(0.0, black(0.45)), (0.22, black(0.0)), (0.44, black(0.0)), (1.0, Color32::BLACK)]));
    // linear-gradient(90deg, rgba(0,0,0,.62) 0%, transparent 62%)
    hgradient(&p, hero, 0.0, &Stops(vec![(0.0, black(0.62)), (0.62, black(0.0)), (1.0, black(0.0))]));
}

pub(super) fn loading_hero(ui: &mut Ui, cx: &mut Cx, tab: Tab) {
    let full = ui.max_rect();
    let pad = side_pad(full.width());
    let h = hero_height(ui);
    let hero = Rect::from_min_size(full.min, vec2(full.width(), h));
    vgradient(ui.painter(), hero, 0.0, &Stops(vec![(0.0, SUNKEN), (1.0, Color32::BLACK)]));
    chrome::header(ui, cx, tab, true, full.top());
    let x = full.left() + pad;
    widgets::skeleton(ui, Rect::from_min_size(pos2(x, hero.bottom() - 48.0 - 200.0), vec2(460.0, 70.0)), 12.0);
    widgets::skeleton(ui, Rect::from_min_size(pos2(x, hero.bottom() - 48.0 - 112.0), vec2(200.0, 52.0)), 14.0);
    widgets::skeleton(ui, Rect::from_min_size(pos2(x, hero.bottom() - 48.0 - 42.0), vec2(520.0, 18.0)), 6.0);
    widgets::skeleton(ui, Rect::from_min_size(pos2(x, hero.bottom() - 48.0 - 16.0), vec2(300.0, 16.0)), 6.0);
}

pub(super) fn pad_row(ui: &mut Ui, pad: f32, f: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_space(pad);
        f(ui);
    });
}

pub(super) fn patch_user(it: &mut Item, f: impl FnOnce(&mut jf::UserData)) {
    let mut u = it.user_data.take().unwrap_or_default();
    f(&mut u);
    it.user_data = Some(u);
}

pub(super) fn card_caption(it: &Item) -> String {
    let mut parts = vec![];
    if let Some(y) = it.production_year {
        parts.push(y.to_string());
    }
    if let Some(g) = it.first_genre() {
        parts.push(g.to_string());
    }
    parts.join(" · ")
}

fn person_role(p: &jf::Person) -> String {
    match p.kind.as_deref() {
        Some("Actor") | Some("GuestStar") => p.role.clone().filter(|r| !r.is_empty()).unwrap_or_else(|| "Actor".into()),
        Some(k) => {
            let mut s = k.to_string();
            if let Some(r) = p.role.as_ref().filter(|r| !r.is_empty() && r.as_str() != k) {
                s = format!("{k}, {}", r.to_lowercase());
            }
            s
        }
        None => p.role.clone().unwrap_or_default(),
    }
}

fn og_height(ui: &Ui, text: &str, w: f32) -> f32 {
    galley(ui.ctx(), text, LEAD, w.max(200.0), 4).size().y
}

/// "Spanish · DTS-HD MA 5.1", or just the codec when the language is unknown.
fn audio_label(a: &jf::MediaStream) -> String {
    let lang = a.language.as_deref().filter(|l| !l.is_empty() && *l != "und");
    match lang {
        Some(_) => format!("{} · {}", jf::track_label(a), jf::audio_desc(a)),
        None => jf::audio_desc(a),
    }
}

/// "4K HDR10 · HEVC · 58.2 GB"
fn version_label(s: &MediaSource) -> String {
    let mut parts = vec![];
    if let Some(v) = s.video() {
        let w = v.width.unwrap_or(0);
        let h = v.height.unwrap_or(0);
        let res = if w >= 3200 || h >= 2000 {
            "4K"
        } else if w >= 1800 || h >= 1000 {
            "1080p"
        } else if w >= 1200 || h >= 700 {
            "720p"
        } else {
            "SD"
        };
        let range = match v.video_range_type.as_deref().unwrap_or("") {
            t if t.starts_with("DOVI") => " Dolby Vision",
            "HDR10" => " HDR10",
            "HDR10Plus" => " HDR10+",
            "HLG" => " HLG",
            _ => "",
        };
        parts.push(format!("{res}{range}"));
        parts.push(jf::video_codec_desc(&jf::MediaStream { profile: None, ..v.clone() }));
    } else if let Some(n) = &s.name {
        parts.push(n.clone());
    }
    if let Some(sz) = s.size {
        parts.push(jf::fmt_size(sz));
    }
    parts.join(" · ")
}
