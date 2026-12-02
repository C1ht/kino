//! Search (design 05): one field, debounced queries for titles and people,
//! grouped results with a top result.

use crate::app::{Cx, Screen, Tab};
use crate::jf::{self, Item};
use crate::task::Load;
use crate::ui::chrome;
use crate::ui::icons::{self, Icon};
use crate::ui::theme::*;
use crate::ui::widgets::{self, Btn, Field, PosterState};
use eframe::egui::{self, Color32, Rect, Sense, Ui, pos2, vec2};

#[derive(Clone)]
struct Results {
    q: String,
    films: Vec<Item>,
    series: Vec<Item>,
    episodes: Vec<Item>,
    people: Vec<Item>,
}

impl Results {
    fn is_empty(&self) -> bool {
        self.films.is_empty() && self.series.is_empty() && self.episodes.is_empty() && self.people.is_empty()
    }
    /// Best match: a title starting with the query, else the first film or series.
    fn top(&self) -> Option<&Item> {
        let q = self.q.to_lowercase();
        let titles = self.films.iter().chain(self.series.iter());
        titles
            .clone()
            .find(|i| i.name.to_lowercase().starts_with(&q))
            .or_else(|| titles.clone().find(|i| i.name.to_lowercase().split_whitespace().any(|w| w.starts_with(&q))))
            .or_else(|| self.films.first())
            .or_else(|| self.series.first())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Top,
    Films,
    Series,
    Episodes,
    People,
}

pub struct Search {
    query: String,
    edited_at: f64,
    issued: String,
    results: Load<Results>,
    tab: Kind,
    first: bool,
    typing: bool,
}

impl Search {
    pub fn new(_cx: &mut Cx, q: String) -> Self {
        Search { query: q, edited_at: f64::NEG_INFINITY, issued: String::new(), results: Load::Idle, tab: Kind::Top, first: true, typing: true }
    }

    fn issue(&mut self, cx: &mut Cx) {
        let q = self.query.trim().to_string();
        self.issued = q.clone();
        if q.is_empty() {
            self.results = Load::Idle;
            return;
        }
        let Some(c) = cx.client.cloned() else { return };
        self.results = Load::start(&cx.egui, move || {
            let r = c
                .items(&[
                    ("searchTerm", q.clone()),
                    ("includeItemTypes", "Movie,Series,Episode".into()),
                    ("recursive", "true".into()),
                    ("limit", "40".into()),
                    ("fields", "PrimaryImageAspectRatio,Genres,ProductionYear,Overview".into()),
                ])
                .map_err(|e| e.to_string())?;
            let people = c.persons_search(&q, 12).map(|r| r.items).unwrap_or_default();
            let mut out = Results { q, films: vec![], series: vec![], episodes: vec![], people };
            for it in r.items {
                match it.kind.as_str() {
                    "Movie" => out.films.push(it),
                    "Series" => out.series.push(it),
                    "Episode" => out.episodes.push(it),
                    _ => {}
                }
            }
            Ok(out)
        });
    }
}

fn caption(it: &Item) -> String {
    let mut parts: Vec<String> = vec![];
    if let Some(y) = it.year_range() {
        parts.push(y);
    }
    if let Some(g) = it.first_genre() {
        parts.push(g.to_string());
    }
    parts.join(" · ")
}

/// Title with the matched part underlined (2px), like the design's <mark>.
fn highlighted(ctx: &egui::Context, text: &str, q: &str, ts: Ts, wrap: f32) -> std::sync::Arc<egui::Galley> {
    let lower = text.to_lowercase();
    let ql = q.to_lowercase();
    let fmt = |u: bool| egui::TextFormat {
        font_id: font(ts.size, ts.w),
        color: if u { Color32::WHITE } else { ts.color },
        extra_letter_spacing: ts.track * ts.size,
        line_height: Some((ts.size * ts.lh).round()),
        underline: if u { egui::Stroke::new(2.0, Color32::WHITE) } else { egui::Stroke::NONE },
        ..Default::default()
    };
    let mut j = egui::text::LayoutJob::default();
    match (lower.len() == text.len() && !ql.is_empty()).then(|| lower.find(&ql)).flatten() {
        Some(i) => {
            j.append(&text[..i], 0.0, fmt(false));
            j.append(&text[i..i + ql.len()], 0.0, fmt(true));
            j.append(&text[i + ql.len()..], 0.0, fmt(false));
        }
        None => j.append(text, 0.0, fmt(false)),
    }
    j.wrap.max_width = wrap;
    j.wrap.max_rows = 2;
    j.wrap.overflow_character = Some('…');
    ctx.fonts_mut(|f| f.layout_job(j))
}

impl Search {
    fn grid(ui: &mut Ui, cx: &mut Cx, items: &[Item], w: f32) {
        let gap = 20.0;
        let min = if w < 500.0 { 120.0 } else { 160.0 };
        let cols = (((w + gap) / (min + gap)).floor() as usize).max(1);
        let cw = (w - gap * (cols - 1) as f32) / cols as f32;
        for chunk in items.chunks(cols) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for it in chunk {
                    let url = cx.client.and_then(|c| c.poster_url(it, 360));
                    let st = PosterState { progress: it.progress(), watched: it.played() && !it.is_series(), unwatched: if it.is_series() { it.unplayed_count() } else { None } };
                    let resp = widgets::poster(ui, cx.images, &it.id, url.as_deref(), &it.name, &caption(it), None, cw, &st);
                    cx.mark_selected(it, &resp);
                    if resp.clicked() {
                        cx.open(it);
                    }
                }
            });
            ui.add_space(24.0);
        }
    }

    fn list(ui: &mut Ui, cx: &mut Cx, episodes: &[Item], people: &[Item], w: f32) {
        let p = ui.painter().clone();
        let rows: Vec<(&Item, bool)> = episodes.iter().map(|e| (e, false)).chain(people.iter().map(|e| (e, true))).collect();
        for (it, is_person) in rows {
            let (r, resp) = ui.allocate_exact_size(vec2(w, 77.0), Sense::click());
            let resp = widgets::pointer(resp);
            hairline(&p, r.left(), r.right(), r.top());
            widgets::row_bg(ui, &resp, r.shrink2(vec2(0.0, 1.0)).expand2(vec2(8.0, 0.0)), 10.0);
            let mid = r.center().y + 0.5;
            let text_x;
            if is_person {
                let c = pos2(r.left() + 53.0, mid);
                let url = cx.client.and_then(|cl| it.primary_tag().map(|t| cl.image_url(&it.id, "Primary", Some(t), 160)));
                let tex = url.as_deref().and_then(|u| cx.images.get(u).map(|t| (t.id(), t.resolution_vec2())));
                match tex {
                    Some((id, size)) => {
                        let ar = size.x / size.y.max(1.0);
                        let uv = if ar > 1.0 { Rect::from_min_max(pos2(0.5 - 0.5 / ar, 0.0), pos2(0.5 + 0.5 / ar, 1.0)) } else { Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, ar)) };
                        widgets::image_rounded(&p, id, Rect::from_center_size(c, vec2(60.0, 60.0)), uv, 30.0, Color32::WHITE);
                    }
                    None => {
                        p.circle_filled(c, 30.0, RAISED);
                        draw_text_aligned(&p, c, egui::Align2::CENTER_CENTER, &initials(&it.name), Ts::new(15.0, W::Semi, hex(0xC2C2C8)), 60.0);
                    }
                }
                text_x = r.left() + 106.0 + 16.0;
            } else {
                let tr = Rect::from_min_size(pos2(r.left(), mid - 30.0), vec2(106.0, 60.0));
                let url = cx.client.and_then(|c| c.landscape_url(it, 320));
                widgets::artwork(&p, cx.images, url.as_deref(), &it.id, tr, 8.0);
                if let Some(f) = it.progress() {
                    progress(&p, Rect::from_min_size(pos2(tr.left() + 8.0, tr.bottom() - 7.0), vec2(tr.width() - 16.0, 3.0)), f);
                }
                text_x = tr.right() + 16.0;
            }
            let right = if is_person {
                String::new()
            } else if it.played() {
                "Watched".into()
            } else if let Some(rem) = it.progress().and(it.remaining_secs()) {
                format!("{} left", jf::fmt_runtime(rem))
            } else {
                it.runtime_secs().map(jf::fmt_runtime).unwrap_or_default()
            };
            let rw = if right.is_empty() { 0.0 } else { text_width(ui.ctx(), &right, CAPTION) + 16.0 };
            let tw = r.right() - text_x - rw;
            let sub = if is_person {
                "Person".to_string()
            } else {
                let mut s = vec![];
                if let Some(n) = &it.series_name {
                    s.push(n.clone());
                }
                if let Some(c) = it.episode_code() {
                    s.push(c);
                }
                s.push("Episode".into());
                s.join(" · ")
            };
            draw_text(&p, pos2(text_x, mid - 20.0), &it.name, BODY_SEMI, tw, 1);
            draw_text(&p, pos2(text_x, mid + 1.0), &sub, CAPTION, tw, 1);
            if !right.is_empty() {
                draw_text_aligned(&p, pos2(r.right(), mid), egui::Align2::RIGHT_CENTER, &right, CAPTION, rw);
            }
            cx.mark_selected(it, &resp);
            if resp.clicked() {
                cx.open(it);
            }
        }
    }

    fn top_card(ui: &mut Ui, cx: &mut Cx, it: &Item, q: &str, w: f32) {
        let narrow = w < 640.0;
        let art_w = if narrow { w - 32.0 } else { 320.0 };
        let art_h = art_w * 9.0 / 16.0;
        let h = if narrow { 16.0 + art_h + 20.0 + 130.0 } else { art_h + 32.0 };
        let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
        let resp = widgets::pointer(resp);
        let p = ui.painter().clone();
        let (hv, _) = widgets::anim(ui, &resp);
        fill(&p, r, 20.0, lerp_color(SURFACE, hex(0x242426), hv));
        if resp.has_focus() {
            focus_ring(&p, r, 20.0);
        }
        let ar = Rect::from_min_size(r.min + vec2(16.0, 16.0), vec2(art_w, art_h));
        let url = cx.client.and_then(|c| c.landscape_url(it, 720));
        widgets::artwork(&p, cx.images, url.as_deref(), &it.id, ar, 12.0);
        let btn_label = if it.position_ticks() > 0 { "Resume" } else { "Play" };
        let bw = Btn::primary(btn_label).icon(Icon::Play).h(48.0).font_size(17.0).pad(22.0).measure(ui.ctx()).x;
        let (tx, ty0, text_w, btn_rect) = if narrow {
            let ty = ar.bottom() + 20.0;
            (r.left() + 16.0, ty, w - 32.0, Rect::from_min_size(pos2(r.left() + 16.0, r.bottom() - 16.0 - 48.0), vec2(bw, 48.0)))
        } else {
            let tx = ar.right() + 28.0;
            (tx, r.top(), r.right() - 16.0 - bw - 28.0 - tx, Rect::from_min_size(pos2(r.right() - 16.0 - bw, r.center().y - 24.0), vec2(bw, 48.0)))
        };
        let kind = match it.kind.as_str() {
            "Movie" => "Film",
            "Series" => "Series",
            "Episode" => "Episode",
            other => other,
        };
        let title_g = highlighted(ui.ctx(), &it.name, q, Ts::new(30.0, W::Bold, TEXT).track(-0.035).lh(1.1), text_w);
        let mut meta = vec![];
        if let Some(y) = it.year_range() {
            meta.push(y);
        }
        if let Some(g) = it.first_genre() {
            meta.push(g.to_string());
        }
        if let Some(rt) = it.runtime_secs().filter(|_| !it.is_series()) {
            meta.push(jf::fmt_runtime(rt));
        }
        if let Some(rem) = it.progress().and(it.remaining_secs()) {
            meta.push(format!("{} left", jf::fmt_runtime(rem)));
        }
        let meta = meta.join(" · ");
        let block_h = 18.0 + 6.0 + title_g.size().y + 6.0 + 21.0;
        let mut y = if narrow { ty0 } else { r.center().y - block_h / 2.0 };
        draw_text(&p, pos2(tx, y), kind, LABEL, text_w, 1);
        y += 24.0;
        let th = title_g.size().y;
        p.galley(pos2(tx, y), title_g, TEXT);
        y += th + 6.0;
        draw_text(&p, pos2(tx, y), &meta, BODY.color(TEXT2), text_w, 1);
        cx.mark_selected(it, &resp);
        if Btn::primary(btn_label).icon(Icon::Play).h(48.0).font_size(17.0).pad(22.0).show_at(ui, btn_rect).clicked() {
            cx.play(it, false);
        } else if resp.clicked() {
            cx.open(it);
        }
    }
}

trait FontSize {
    fn font_size(self, f: f32) -> Self;
}
impl FontSize for Btn<'_> {
    fn font_size(mut self, f: f32) -> Self {
        self.font = f;
        self
    }
}

impl Screen for Search {
    fn tab(&self) -> Tab {
        Tab::Search
    }

    fn wants_keyboard(&self) -> bool {
        self.typing
    }

    fn refresh(&mut self, cx: &mut Cx) {
        // Watched state may have changed; refetch the current query quietly.
        if !self.issued.is_empty() && self.results.ready().is_some() {
            self.issue(cx);
        }
    }

    fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let now = cx.time;
        self.results.update();
        // Debounce.
        if self.query.trim() != self.issued && now - self.edited_at > 0.25 {
            self.issue(cx);
            self.tab = Kind::Top;
        }
        if self.query.trim() != self.issued {
            cx.egui.request_repaint_after(std::time::Duration::from_millis(80));
        }
        let mut typing = false;
        chrome::page(ui, cx, "search", Tab::Search, false, |ui, cx, pad| {
            let full = ui.available_width();
            let w = (full - pad * 2.0).min(1100.0 - 2.0 * pad.min(64.0)).max(200.0);
            let x0 = ui.max_rect().left() + (full - w) / 2.0;
            ui.add_space(24.0);

            // Search field.
            let (fr, _) = ui.allocate_exact_size(vec2(full, 64.0), Sense::hover());
            let fr = Rect::from_min_size(pos2(x0, fr.top()), vec2(w, 64.0));
            let field_w = w - 52.0;
            let resp = Field::new("search-q", &mut self.query, field_w)
                .hint("Films, series, episodes, people")
                .icon(Icon::Search)
                .h(64.0)
                .font(22.0)
                .radius(20.0)
                .show_at(ui, Rect::from_min_size(fr.min, vec2(w, 64.0)));
            if self.first {
                self.first = false;
                resp.request_focus();
            }
            if resp.changed() {
                self.edited_at = now;
            }
            typing = resp.has_focus();
            if !self.query.is_empty() {
                let cr_ = Rect::from_center_size(pos2(fr.right() - 32.0, fr.center().y), vec2(44.0, 44.0));
                // Paint over the field's right edge so long text doesn't run under the button.
                fill(ui.painter(), Rect::from_min_max(pos2(cr_.left() - 4.0, fr.top() + 3.0), pos2(fr.right() - 3.0, fr.bottom() - 3.0)), 17.0, SURFACE);
                let c = widgets::pointer(ui.interact(cr_, ui.scope_id().with("search-clear"), Sense::click()));
                icons::draw(ui.painter(), Icon::ClearCircle, cr_.center(), 20.0, if c.hovered() { TEXT } else { TEXT2 });
                if c.clicked() {
                    self.query.clear();
                    self.edited_at = f64::NEG_INFINITY;
                    ui.memory_mut(|m| m.request_focus(egui::Id::new("search-q")));
                }
            }
            ui.add_space(28.0);

            let res = self.results.ready().cloned();
            match (&self.results, res) {
                (Load::Idle, _) => {
                    let (r, _) = ui.allocate_exact_size(vec2(full, 40.0), Sense::hover());
                    draw_text(ui.painter(), pos2(x0 + 4.0, r.top()), "Search your library for films, series, episodes and people.", BODY.color(TEXT2), w, 2);
                }
                (Load::Loading(_), _) => {
                    let (r, _) = ui.allocate_exact_size(vec2(full, 80.0), Sense::hover());
                    icons::spinner(ui.painter(), pos2(x0 + w / 2.0, r.center().y), 28.0, TEXT2, now);
                    ui.ctx().request_repaint();
                }
                (Load::Failed(e), _) => {
                    let (r, _) = ui.allocate_exact_size(vec2(full, 40.0), Sense::hover());
                    draw_text(ui.painter(), pos2(x0 + 4.0, r.top()), &format!("Search failed. {e}"), BODY.color(DANGER), w, 2);
                }
                (Load::Ready(_), Some(res)) if res.is_empty() => {
                    ui.add_space(40.0);
                    let cw = 360.0f32.min(w);
                    let (r, _) = ui.allocate_exact_size(vec2(full, 240.0), Sense::hover());
                    let card = Rect::from_center_size(pos2(x0 + w / 2.0, r.center().y), vec2(cw, 240.0));
                    let mut clear = false;
                    ui.scope_builder(egui::UiBuilder::new().max_rect(card.shrink(16.0)), |ui| {
                        let (_, b) = widgets::empty_state(ui, Icon::SearchBig, TEXT2, &format!("No results for \"{}\"", res.q), "Check the spelling, or try a person or a genre.", None, Some("Clear search"));
                        clear = b;
                    });
                    if clear {
                        self.query.clear();
                        self.edited_at = f64::NEG_INFINITY;
                        ui.memory_mut(|m| m.request_focus(egui::Id::new("search-q")));
                    }
                }
                (Load::Ready(_), Some(res)) => {
                    // Type tabs.
                    let counts = [
                        (Kind::Top, "Top results".to_string(), 1),
                        (Kind::Films, format!("Films · {}", res.films.len()), res.films.len()),
                        (Kind::Series, format!("Series · {}", res.series.len()), res.series.len()),
                        (Kind::Episodes, format!("Episodes · {}", res.episodes.len()), res.episodes.len()),
                        (Kind::People, format!("People · {}", res.people.len()), res.people.len()),
                    ];
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(x0 - ui.max_rect().left());
                        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                        for (k, label, n) in counts.iter() {
                            if *n == 0 {
                                continue;
                            }
                            if widgets::pill(ui, label, self.tab == *k, widgets::Chevron::None).clicked() {
                                self.tab = *k;
                            }
                        }
                    });
                    ui.add_space(28.0);
                    let section = |ui: &mut Ui, title: &str| {
                        ui.horizontal(|ui| {
                            ui.add_space(x0 - ui.max_rect().left());
                            widgets::shelf_heading(ui, title, false);
                        });
                        ui.add_space(14.0);
                    };
                    let indent = |ui: &mut Ui, f: &mut dyn FnMut(&mut Ui)| {
                        ui.horizontal_top(|ui| {
                            ui.add_space(x0 - ui.max_rect().left());
                            ui.vertical(|ui| f(ui));
                        });
                    };
                    match self.tab {
                        Kind::Top => {
                            if let Some(top) = res.top().cloned() {
                                section(ui, "Top result");
                                indent(ui, &mut |ui| Self::top_card(ui, cx, &top, &res.q, w));
                                ui.add_space(28.0);
                            }
                            if !res.films.is_empty() {
                                section(ui, "Films");
                                indent(ui, &mut |ui| Self::grid(ui, cx, &res.films[..res.films.len().min(12)], w));
                                ui.add_space(4.0);
                            }
                            if !res.series.is_empty() {
                                section(ui, "Series");
                                indent(ui, &mut |ui| Self::grid(ui, cx, &res.series[..res.series.len().min(12)], w));
                                ui.add_space(4.0);
                            }
                            if !res.episodes.is_empty() || !res.people.is_empty() {
                                let t = match (res.episodes.is_empty(), res.people.is_empty()) {
                                    (false, false) => "Episodes and people",
                                    (false, true) => "Episodes",
                                    _ => "People",
                                };
                                section(ui, t);
                                let eps = &res.episodes[..res.episodes.len().min(8)];
                                let ppl = &res.people[..res.people.len().min(6)];
                                indent(ui, &mut |ui| Self::list(ui, cx, eps, ppl, w));
                            }
                        }
                        Kind::Films => indent(ui, &mut |ui| Self::grid(ui, cx, &res.films, w)),
                        Kind::Series => indent(ui, &mut |ui| Self::grid(ui, cx, &res.series, w)),
                        Kind::Episodes => indent(ui, &mut |ui| Self::list(ui, cx, &res.episodes, &[], w)),
                        Kind::People => indent(ui, &mut |ui| Self::list(ui, cx, &[], &res.people, w)),
                    }
                }
                _ => {}
            }
        });
        self.typing = typing;
    }
}
