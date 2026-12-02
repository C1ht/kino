//! Films / Series libraries and collection contents (designs 03, 06, 09):
//! grid or list, quick filters, genre multi-select, year menu, sort menu,
//! infinite scroll.

use crate::app::{Action, Cx, Route, Screen, Tab};
use crate::jf::{self, Item, ItemsResult};
use crate::task::Task;
use crate::ui::chrome;
use crate::ui::icons::{self, Icon};
use crate::ui::theme::*;
use crate::ui::widgets::{self, Chevron, MenuItem, PosterState};
use eframe::egui::{self, Color32, Key, Rect, Sense, Ui, pos2, vec2};

// ---- small shared helpers for Home / Library / Collections ----------------------

/// A fetch that keeps showing its last data while a reload is in flight.
pub(super) struct Fetch<T> {
    pub data: Option<T>,
    pub err: Option<String>,
    task: Option<Task<Result<T, String>>>,
}

impl<T: Send + 'static> Fetch<T> {
    pub fn new() -> Self {
        Fetch { data: None, err: None, task: None }
    }
    pub fn start(&mut self, ctx: &egui::Context, f: impl FnOnce() -> Result<T, String> + Send + 'static) {
        self.task = Some(Task::spawn(ctx, f));
    }
    pub fn set(&mut self, v: T) {
        self.data = Some(v);
        self.err = None;
        self.task = None;
    }
    /// Returns true when a result just landed.
    pub fn poll(&mut self) -> bool {
        let Some(t) = &mut self.task else { return false };
        let Some(r) = t.poll() else { return false };
        self.task = None;
        match r {
            Ok(v) => {
                self.data = Some(v);
                self.err = None;
            }
            Err(e) => self.err = Some(e),
        }
        true
    }
    pub fn loading(&self) -> bool {
        self.task.is_some()
    }
}

/// Vertically scrolling page with the header in flow. Like `chrome::page`, but the
/// header goes in a non-allocating child Ui so its height is only counted once.
pub(super) fn page(ui: &mut Ui, cx: &mut Cx, id: &str, tab: Tab, back: bool, body: impl FnOnce(&mut Ui, &mut Cx, f32)) {
    let pad = side_pad(ui.max_rect().width());
    egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show(ui, |ui| {
        let top = ui.max_rect().top();
        let hr = Rect::from_min_size(pos2(ui.max_rect().left(), top), vec2(ui.max_rect().width(), chrome::HEADER_H));
        chrome::header(&mut ui.new_child(egui::UiBuilder::new().max_rect(hr)), cx, tab, back, top);
        ui.add_space(chrome::HEADER_H);
        body(ui, cx, pad);
        ui.add_space(72.0);
    });
}

/// "48 min left" (or "Under a minute left").
pub(super) fn left_label(secs: f64) -> String {
    if secs < 60.0 { "Under a minute left".into() } else { format!("{} left", jf::fmt_runtime(secs)) }
}

/// "2019 · Thriller" / "2022 to 2025 · Crime".
pub(super) fn item_caption(it: &Item) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(y) = it.year_range() {
        parts.push(y);
    }
    if let Some(g) = it.first_genre() {
        parts.push(g.to_string());
    }
    parts.join(" · ")
}

fn quality_label(it: &Item) -> Option<&'static str> {
    let b = it.quality_badges();
    if b.iter().any(|x| x == "4K") || it.width.unwrap_or(0) >= 3200 {
        Some("4K")
    } else if b.iter().any(|x| x == "HD") || it.is_hd == Some(true) || it.width.unwrap_or(0) >= 1200 {
        Some("HD")
    } else {
        None
    }
}

// ---- state ------------------------------------------------------------------------

#[derive(Clone)]
enum Kind {
    Films,
    Series,
    Collection(Item),
}

impl PartialEq for Kind {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (Kind::Films, Kind::Films) | (Kind::Series, Kind::Series) => true,
            (Kind::Collection(a), Kind::Collection(b)) => a.id == b.id,
            _ => false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Quick {
    All,
    Unwatched,
    Watchlist,
    K4,
}

#[derive(Clone, PartialEq)]
enum Years {
    Any,
    Decade(i64),
    Old,
    Custom(i64, i64),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sort {
    Added,
    Title,
    Released,
    Runtime,
    Played,
}

impl Sort {
    const ALL: [Sort; 5] = [Sort::Added, Sort::Title, Sort::Released, Sort::Runtime, Sort::Played];
    fn label(self) -> &'static str {
        match self {
            Sort::Added => "Recently added",
            Sort::Title => "Title",
            Sort::Released => "Release date",
            Sort::Runtime => "Runtime",
            Sort::Played => "Last played",
        }
    }
    fn param(self) -> &'static str {
        match self {
            Sort::Added => "DateCreated,SortName",
            Sort::Title => "SortName",
            Sort::Released => "PremiereDate,ProductionYear,SortName",
            Sort::Runtime => "Runtime,SortName",
            Sort::Played => "DatePlayed,SortName",
        }
    }
    fn default_desc(self) -> bool {
        !matches!(self, Sort::Title)
    }
    fn order_label(self, desc: bool) -> &'static str {
        match (self, desc) {
            (Sort::Title, false) => "A to Z",
            (Sort::Title, true) => "Z to A",
            (Sort::Runtime, true) => "Longest first",
            (Sort::Runtime, false) => "Shortest first",
            (_, true) => "Newest first",
            (_, false) => "Oldest first",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Popup {
    None,
    Genre,
    Year,
    Sort,
}

const PAGE: usize = 60;

pub struct Library {
    kind: Kind,
    quick: Quick,
    genres: Vec<String>,
    years: Years,
    sort: Sort,
    desc: bool,

    items: Vec<Item>,
    total: i64,
    loaded_once: bool,
    err: Option<String>,
    /// (generation, append, task)
    page: Option<(u64, bool, Task<Result<ItemsResult, String>>)>,
    generation: u64,
    all_total: Fetch<i64>,
    genre_list: Fetch<Vec<(String, Option<i64>)>>,
    parent_seen: Option<String>,

    popup: Popup,
    escaped: bool,
    genre_query: String,
    year_from: String,
    year_to: String,
    pill_genre: Rect,
    pill_year: Rect,
    pill_sort: Rect,
}

impl Library {
    fn with_kind(cx: &mut Cx, kind: Kind) -> Self {
        let sort = if matches!(kind, Kind::Collection(_)) { Sort::Released } else { Sort::Added };
        let mut l = Library {
            kind,
            quick: Quick::All,
            genres: vec![],
            years: Years::Any,
            sort,
            desc: if matches!(sort, Sort::Released) { false } else { sort.default_desc() },
            items: vec![],
            total: 0,
            loaded_once: false,
            err: None,
            page: None,
            generation: 0,
            all_total: Fetch::new(),
            genre_list: Fetch::new(),
            parent_seen: None,
            popup: Popup::None,
            escaped: false,
            genre_query: String::new(),
            year_from: String::new(),
            year_to: String::new(),
            pill_genre: Rect::NOTHING,
            pill_year: Rect::NOTHING,
            pill_sort: Rect::NOTHING,
        };
        l.reload(cx, PAGE);
        l
    }

    pub fn films(cx: &mut Cx) -> Self {
        Self::with_kind(cx, Kind::Films)
    }
    pub fn series(cx: &mut Cx) -> Self {
        Self::with_kind(cx, Kind::Series)
    }
    pub fn collection(cx: &mut Cx, it: Item) -> Self {
        Self::with_kind(cx, Kind::Collection(it))
    }

    fn title(&self) -> String {
        match &self.kind {
            Kind::Films => "Films".into(),
            Kind::Series => "Series".into(),
            Kind::Collection(c) => c.name.clone(),
        }
    }

    fn item_type(&self) -> &'static str {
        match self.kind {
            Kind::Films => "Movie",
            Kind::Series => "Series",
            Kind::Collection(_) => "",
        }
    }

    fn parent(&self, cx: &Cx) -> Option<String> {
        match &self.kind {
            Kind::Films => cx.view_id("movies"),
            Kind::Series => cx.view_id("tvshows"),
            Kind::Collection(c) => Some(c.id.clone()),
        }
    }

    fn filtered(&self) -> bool {
        self.quick != Quick::All || !self.genres.is_empty() || self.years != Years::Any
    }

    fn year_list(&self) -> String {
        let now = 2026i64.max(current_year());
        let (a, b) = match self.years {
            Years::Any => return String::new(),
            Years::Decade(d) => (d, (d + 9).min(now + 1)),
            Years::Old => (1900, 1999),
            Years::Custom(a, b) => (a.min(b), a.max(b).min(a.min(b) + 150)),
        };
        (a..=b).map(|y| y.to_string()).collect::<Vec<_>>().join(",")
    }

    fn base_query(&self, cx: &Cx) -> Vec<(&'static str, String)> {
        let mut q: Vec<(&'static str, String)> = vec![
            ("fields", "PrimaryImageAspectRatio,Genres,DateCreated,Width,Height,IsHD,ChildCount,RecursiveItemCount".into()),
        ];
        if let Some(p) = self.parent(cx) {
            q.push(("parentId", p));
        }
        if !matches!(self.kind, Kind::Collection(_)) {
            q.push(("recursive", "true".into()));
            q.push(("includeItemTypes", self.item_type().into()));
        }
        q
    }

    /// Restart the query from the top. `limit` lets a refresh keep what was loaded.
    fn reload(&mut self, cx: &mut Cx, limit: usize) {
        let Some(c) = cx.client.cloned() else { return };
        self.generation += 1;
        self.parent_seen = self.parent(cx);
        let mut q = self.base_query(cx);
        q.push(("sortBy", self.sort.param().into()));
        q.push(("sortOrder", if self.desc { "Descending" } else { "Ascending" }.into()));
        match self.quick {
            Quick::Unwatched => q.push(("isPlayed", "false".into())),
            Quick::Watchlist => q.push(("isFavorite", "true".into())),
            Quick::K4 => q.push(("is4K", "true".into())),
            Quick::All => {}
        }
        if !self.genres.is_empty() {
            q.push(("genres", self.genres.join("|")));
        }
        let yl = self.year_list();
        if !yl.is_empty() {
            q.push(("years", yl));
        }
        let mut q0 = q.clone();
        q0.push(("startIndex", "0".into()));
        q0.push(("limit", limit.max(PAGE).to_string()));
        let c1 = c.clone();
        self.page = Some((self.generation, false, Task::spawn(&cx.egui, move || c1.items(&q0).map_err(|e| e.to_string()))));

        // Unfiltered total for "34 of 248 match", and the genre list.
        if self.all_total.data.is_none() || self.filtered() {
            let mut qa = self.base_query(cx);
            qa.push(("limit", "0".into()));
            let c2 = c.clone();
            self.all_total.start(&cx.egui, move || c2.items(&qa).map(|r| r.total_record_count).map_err(|e| e.to_string()));
        }
        if self.genre_list.data.is_none() && !self.genre_list.loading() {
            let parent = self.parent(cx).unwrap_or_default();
            let types = self.item_type().to_string();
            let c3 = c.clone();
            self.genre_list.start(&cx.egui, move || {
                let r: Result<ItemsResult, _> = c3.get(
                    "/Genres",
                    &[
                        ("userId", c3.uid().to_string()),
                        ("parentId", parent.clone()),
                        ("includeItemTypes", types.clone()),
                        ("recursive", "true".into()),
                        ("fields", "ItemCounts".into()),
                        ("sortBy", "SortName".into()),
                    ],
                );
                match r {
                    Ok(r) => Ok(r
                        .items
                        .into_iter()
                        .map(|g| {
                            let n = if types == "Series" { g.series_count } else { g.movie_count }.or(g.child_count).filter(|n| *n > 0);
                            (g.name, n)
                        })
                        .collect()),
                    Err(_) => c3.filters(&parent, &types).map(|f| f.genres.into_iter().map(|g| (g.name, None)).collect()).map_err(|e| e.to_string()),
                }
            });
        }
    }

    fn load_more(&mut self, cx: &mut Cx) {
        if self.page.is_some() || self.items.len() as i64 >= self.total {
            return;
        }
        let Some(c) = cx.client.cloned() else { return };
        let mut q = self.base_query(cx);
        q.push(("sortBy", self.sort.param().into()));
        q.push(("sortOrder", if self.desc { "Descending" } else { "Ascending" }.into()));
        match self.quick {
            Quick::Unwatched => q.push(("isPlayed", "false".into())),
            Quick::Watchlist => q.push(("isFavorite", "true".into())),
            Quick::K4 => q.push(("is4K", "true".into())),
            Quick::All => {}
        }
        if !self.genres.is_empty() {
            q.push(("genres", self.genres.join("|")));
        }
        let yl = self.year_list();
        if !yl.is_empty() {
            q.push(("years", yl));
        }
        q.push(("startIndex", self.items.len().to_string()));
        q.push(("limit", PAGE.to_string()));
        self.page = Some((self.generation, true, Task::spawn(&cx.egui, move || c.items(&q).map_err(|e| e.to_string()))));
    }

    fn poll(&mut self) {
        self.all_total.poll();
        self.genre_list.poll();
        let Some((g, append, t)) = &mut self.page else { return };
        let Some(r) = t.poll() else { return };
        let (g, append) = (*g, *append);
        self.page = None;
        if g != self.generation {
            return;
        }
        match r {
            Ok(r) => {
                if append {
                    self.items.extend(r.items);
                } else {
                    self.items = r.items;
                }
                self.total = r.total_record_count.max(self.items.len() as i64);
                self.loaded_once = true;
                self.err = None;
            }
            Err(e) => {
                self.err = Some(e);
                self.loaded_once = true;
            }
        }
    }

    fn count_label(&self) -> Option<String> {
        if !self.loaded_once || self.err.is_some() {
            return None;
        }
        let noun = match (&self.kind, self.total) {
            (Kind::Films, 1) => " film",
            (Kind::Films, _) => " films",
            (Kind::Series, _) => " series",
            (Kind::Collection(_), 1) => " title",
            (Kind::Collection(_), _) => " titles",
        };
        if self.filtered() {
            let all = self.all_total.data.unwrap_or(self.total);
            Some(format!("{} of {} match", self.total, all))
        } else if (self.items.len() as i64) < self.total {
            Some(format!("{} of {}", self.items.len(), self.total))
        } else {
            Some(format!("{}{}", self.total, noun))
        }
    }

    fn genre_pill_label(&self) -> String {
        match self.genres.len() {
            0 => "Genre".into(),
            1 => self.genres[0].clone(),
            n => format!("Genre · {n}"),
        }
    }

    fn year_pill_label(&self) -> String {
        match self.years {
            Years::Any => "Year".into(),
            Years::Decade(d) => format!("{d}s"),
            Years::Old => "1990s and earlier".into(),
            Years::Custom(a, b) if a == b => a.to_string(),
            Years::Custom(a, b) => format!("{} to {}", a.min(b), a.max(b)),
        }
    }
}

fn current_year() -> i64 {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    1970 + secs / 31_556_952
}

impl Screen for Library {
    fn tab(&self) -> Tab {
        match self.kind {
            Kind::Series => Tab::Series,
            _ => Tab::Films,
        }
    }

    fn refresh(&mut self, cx: &mut Cx) {
        let n = self.items.len().max(PAGE);
        self.reload(cx, n);
    }

    fn key(&mut self, k: Key, _m: egui::Modifiers, _cx: &mut Cx) -> bool {
        if k == Key::Escape && (self.popup != Popup::None || self.escaped) {
            self.popup = Popup::None;
            self.escaped = false;
            return true;
        }
        false
    }

    fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        self.poll();
        self.escaped = false;
        // Views arrive asynchronously; requery once we know the library id.
        if self.parent(cx) != self.parent_seen {
            self.reload(cx, PAGE);
        }
        let back = matches!(self.kind, Kind::Collection(_));
        let tab = self.tab();
        let mut changed = false;
        let mut want_more = false;
        let list_view = cx.cfg.prefs.list_view;

        page(ui, cx, "library", tab, back, |ui, cx, pad| {
            let w = ui.max_rect().width() - pad * 2.0;
            ui.add_space(24.0);

            // ---- title row ----
            let (row, _) = ui.allocate_exact_size(vec2(ui.max_rect().width(), 52.0), Sense::hover());
            let count = self.count_label();
            let left = Rect::from_min_max(pos2(row.left() + pad, row.top() + 3.0), pos2(row.right() - pad, row.bottom()));
            chrome::page_title(&mut ui.new_child(egui::UiBuilder::new().max_rect(left)), &self.title(), count.as_deref());
            if self.kind == Kind::Films && w > 560.0 {
                let tw = text_width(&cx.egui, "All films", BODY_SEMI) + text_width(&cx.egui, "Collections", BODY_SEMI) + 36.0 * 2.0 + 2.0 + 8.0;
                let tr = Rect::from_min_size(pos2(row.right() - pad - tw, row.top()), vec2(tw, 52.0));
                let clicked = widgets::tabs(&mut ui.new_child(egui::UiBuilder::new().max_rect(tr)), &["All films", "Collections"], 0, false, None);
                if clicked == Some(1) {
                    cx.act(Action::Root(Route::Collections));
                }
            }
            ui.add_space(24.0);

            // ---- filter bar ----
            changed |= self.filter_bar(ui, cx, pad, w);
            ui.add_space(24.0);

            // ---- content ----
            if self.items.is_empty() && self.err.is_some() {
                let e: String = self.err.clone().unwrap_or_default();
                ui.add_space(60.0);
                if super::home::offline_state(ui, &e) {
                    changed = true;
                }
                return;
            }
            if !self.loaded_once {
                skeleton_grid(ui, pad, w, list_view);
                return;
            }
            if self.items.is_empty() {
                ui.add_space(60.0);
                ui.vertical_centered(|ui| {
                    ui.set_max_width(420.0);
                    if self.filtered() {
                        let (a, _) = widgets::empty_state(ui, Icon::SearchBig, TEXT2, "No matches", "Nothing here fits these filters. Try removing one.", Some("Clear filters"), None);
                        if a {
                            self.quick = Quick::All;
                            self.genres.clear();
                            self.years = Years::Any;
                            changed = true;
                        }
                    } else {
                        let what = self.title();
                        let body = match self.kind {
                            Kind::Collection(_) => "Add titles to this collection from any poster's menu.".to_string(),
                            _ => "Titles appear here once your server has scanned this library.".to_string(),
                        };
                        let (a, _) = widgets::empty_state(ui, Icon::Library, TEXT2, &format!("Nothing in {what} yet"), &body, Some("Refresh"), None);
                        if a {
                            changed = true;
                        }
                    }
                });
                return;
            }
            if list_view {
                want_more = self.list(ui, cx, pad, w);
            } else {
                want_more = self.grid(ui, cx, pad, w);
            }
            if (self.items.len() as i64) < self.total {
                ui.add_space(24.0);
                ui.vertical_centered(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(200.0, 24.0), Sense::hover());
                    if self.page.is_some() {
                        icons::spinner(ui.painter(), r.center(), 20.0, TEXT2, ui.input(|i| i.time));
                        ui.ctx().request_repaint();
                    } else {
                        draw_text_aligned(ui.painter(), r.center(), egui::Align2::CENTER_CENTER, "Scroll to load more", CAPTION, 200.0);
                    }
                });
            }
        });

        self.popups(ui, cx, &mut changed);

        if changed {
            self.reload(cx, PAGE);
        } else if want_more {
            self.load_more(cx);
        }
    }
}

impl Library {
    /// Returns true if any filter changed.
    fn filter_bar(&mut self, ui: &mut Ui, cx: &mut Cx, pad: f32, w: f32) -> bool {
        let mut changed = false;
        let ctx = cx.egui.clone();
        // Measure the right-hand group: Sort pill + grid + list buttons.
        let sort_label = self.sort.label();
        let sort_w = 36.0 + text_width(&ctx, "Sort", BODY_MED) + 8.0 + text_width(&ctx, sort_label, BODY_MED) + 8.0 + 14.0;
        let right_w = sort_w + 8.0 + 44.0 + 8.0 + 44.0;
        let quick: &[(&str, Quick)] = &[("All", Quick::All), ("Unwatched", Quick::Unwatched), ("Watchlist", Quick::Watchlist), ("4K", Quick::K4)];
        let gl = self.genre_pill_label();
        let yl = self.year_pill_label();
        let left_w: f32 = quick.iter().map(|(l, _)| text_width(&ctx, l, BODY_SEMI) + 36.0 + 8.0).sum::<f32>()
            + text_width(&ctx, &gl, BODY_SEMI) + 36.0 + 22.0 + 8.0
            + text_width(&ctx, &yl, BODY_SEMI) + 36.0 + 22.0 + 8.0
            + if self.filtered() { 130.0 } else { 0.0 };
        let stacked = left_w + 24.0 + right_w > w;

        let start = ui.cursor().min;
        let left_rect = Rect::from_min_size(pos2(start.x + pad, start.y), vec2(if stacked { w } else { w - right_w - 24.0 }, 44.0));
        let mut lui = ui.new_child(egui::UiBuilder::new().max_rect(left_rect).layout(egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true)));
        {
            let ui = &mut lui;
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            for (label, q) in quick {
                if widgets::pill(ui, label, self.quick == *q, Chevron::None).clicked() && self.quick != *q {
                    self.quick = *q;
                    changed = true;
                }
            }
            let open_g = self.popup == Popup::Genre;
            let r = widgets::pill(ui, &gl, !self.genres.is_empty(), if open_g { Chevron::Up } else { Chevron::Down });
            self.pill_genre = r.rect;
            if r.clicked() {
                self.popup = if open_g { Popup::None } else { Popup::Genre };
            }
            let open_y = self.popup == Popup::Year;
            let r = widgets::pill(ui, &yl, self.years != Years::Any, if open_y { Chevron::Up } else { Chevron::Down });
            self.pill_year = r.rect;
            if r.clicked() {
                self.popup = if open_y { Popup::None } else { Popup::Year };
                if let Years::Custom(a, b) = self.years {
                    self.year_from = a.to_string();
                    self.year_to = b.to_string();
                }
            }
            if self.filtered() {
                let g = galley1(ui.ctx(), "Clear filters", BODY.color(hex(0xC2C2C8)), 200.0);
                let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 24.0, 44.0), Sense::click());
                let resp = widgets::pointer(resp);
                let c = if resp.hovered() { TEXT } else { hex(0xC2C2C8) };
                let ty = r.center().y - g.size().y / 2.0;
                ui.painter().galley(pos2(r.left() + 12.0, ty), g.clone(), c);
                ui.painter().hline(r.left() + 12.0..=r.left() + 12.0 + g.size().x, ty + g.size().y + 1.0, egui::Stroke::new(1.0, c));
                if resp.clicked() {
                    self.quick = Quick::All;
                    self.genres.clear();
                    self.years = Years::Any;
                    changed = true;
                }
            }
        }
        let left_used = lui.min_rect();
        let right_top = if stacked { left_used.bottom() + 12.0 } else { left_used.top() + (left_used.height() - 44.0).max(0.0) * 0.0 };
        let right_x = if stacked { start.x + pad } else { start.x + pad + w - right_w };
        let right_rect = Rect::from_min_size(pos2(right_x, right_top), vec2(right_w, 44.0));
        let mut rui = ui.new_child(egui::UiBuilder::new().max_rect(right_rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
        {
            let ui = &mut rui;
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            let open_s = self.popup == Popup::Sort;
            let r = widgets::pill_ex(ui, sort_label, Some("Sort"), false, if open_s { Chevron::Up } else { Chevron::Down }, RAISED);
            self.pill_sort = r.rect;
            if r.clicked() {
                self.popup = if open_s { Popup::None } else { Popup::Sort };
            }
            let lv = cx.cfg.prefs.list_view;
            if view_button(ui, Icon::Grid, !lv).clicked() && lv {
                cx.act(Action::ToggleView);
            }
            if view_button(ui, Icon::List, lv).clicked() && !lv {
                cx.act(Action::ToggleView);
            }
        }
        let bottom = right_rect.bottom().max(left_used.bottom());
        let used = bottom - start.y;
        ui.allocate_exact_size(vec2(1.0, used.max(44.0)), Sense::hover());
        changed
    }

    fn grid(&mut self, ui: &mut Ui, cx: &mut Cx, pad: f32, w: f32) -> bool {
        let gap = 20.0;
        let cols = (((w + gap) / (180.0 + gap)).floor() as usize).max(2);
        let cw = (w - gap * (cols as f32 - 1.0)) / cols as f32;
        let series = self.kind == Kind::Series;
        let mut want_more = false;
        let n = self.items.len();
        for row in 0..n.div_ceil(cols) {
            ui.horizontal_top(|ui| {
                ui.add_space(pad);
                ui.spacing_mut().item_spacing.x = gap;
                for i in row * cols..((row + 1) * cols).min(n) {
                    let it = &self.items[i];
                    let url = cx.client.and_then(|c| c.poster_url(it, 400));
                    let st = PosterState {
                        progress: if series { None } else { it.progress() },
                        watched: it.played(),
                        unwatched: if it.is_series() || series { it.unplayed_count() } else { None },
                    };
                    let resp = widgets::poster(ui, cx.images, &it.id, url.as_deref(), &it.name, &item_caption(it), None, cw, &st);
                    cx.mark_selected(it, &resp);
                    if resp.clicked() {
                        cx.open(it);
                    }
                    if i + cols * 2 >= n && ui.is_rect_visible(resp.rect) {
                        want_more = true;
                    }
                }
            });
            ui.add_space(28.0);
        }
        want_more
    }

    fn list(&mut self, ui: &mut Ui, cx: &mut Cx, pad: f32, w: f32) -> bool {
        let mut want_more = false;
        let x0 = ui.max_rect().left() + pad;
        let x1 = x0 + w;
        let wide = w >= 760.0;
        let col_year = x1 - 526.0;
        let col_rt = x1 - 446.0;
        let col_q = x1 - 326.0;
        let col_added = x1 - 246.0;
        let narrow_year = x1 - 260.0;
        let narrow_rt = x1 - 180.0;
        let (yx, rx) = if wide { (col_year, col_rt) } else { (narrow_year, narrow_rt) };
        let head = LABEL;
        // Header row.
        let (hr, _) = ui.allocate_exact_size(vec2(ui.max_rect().width(), 40.0), Sense::hover());
        let p = ui.painter().clone();
        let hy = hr.top() + 16.0;
        draw_text_aligned(&p, pos2(x0, hy), egui::Align2::LEFT_CENTER, "Title", head, 200.0);
        draw_text_aligned(&p, pos2(yx, hy), egui::Align2::LEFT_CENTER, "Year", head, 80.0);
        draw_text_aligned(&p, pos2(rx, hy), egui::Align2::LEFT_CENTER, "Runtime", head, 120.0);
        if wide {
            draw_text_aligned(&p, pos2(col_q, hy), egui::Align2::LEFT_CENTER, "Quality", head, 80.0);
            draw_text_aligned(&p, pos2(col_added, hy), egui::Align2::LEFT_CENTER, "Added", head, 140.0);
        }
        draw_text_aligned(&p, pos2(x1, hy), egui::Align2::RIGHT_CENTER, "Status", head, 120.0);
        hairline(&p, x0, x1, hr.bottom() - 1.0);

        let n = self.items.len();
        let val = BODY.color(hex(0xC2C2C8));
        for i in 0..n {
            let it = &self.items[i];
            let (r, resp) = ui.allocate_exact_size(vec2(ui.max_rect().width(), 87.0), Sense::click());
            let resp = widgets::pointer(resp);
            if ui.is_rect_visible(r) {
                let row = Rect::from_min_max(pos2(x0 - 12.0, r.top()), pos2(x1 + 12.0, r.bottom()));
                let (h, _) = widgets::anim(ui, &resp);
                let p = ui.painter();
                if h > 0.0 {
                    fill(p, row, 0.0, lerp_color(Color32::TRANSPARENT, SURFACE, h));
                }
                if resp.has_focus() {
                    focus_ring(p, row, 8.0);
                }
                let thumb = Rect::from_min_size(pos2(x0, r.center().y - 33.0), vec2(44.0, 66.0));
                let url = cx.client.and_then(|c| c.poster_url(it, 120));
                widgets::artwork(p, cx.images, url.as_deref(), &it.id, thumb, 6.0);
                let tx = x0 + 60.0;
                let tmax = (yx - tx - 24.0).max(80.0);
                let genres = it.genres.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
                if genres.is_empty() {
                    draw_text_aligned(p, pos2(tx, r.center().y), egui::Align2::LEFT_CENTER, &it.name, BODY_SEMI, tmax);
                } else {
                    draw_text(p, pos2(tx, r.center().y - 20.0), &it.name, BODY_SEMI, tmax, 1);
                    draw_text(p, pos2(tx, r.center().y + 1.0), &genres, CAPTION, tmax, 1);
                }
                let cy = r.center().y;
                if let Some(y) = it.production_year {
                    draw_text_aligned(p, pos2(yx, cy), egui::Align2::LEFT_CENTER, &y.to_string(), val, 80.0);
                }
                let rt = it.runtime_secs().map(jf::fmt_runtime_list).unwrap_or_else(|| "—".into());
                draw_text_aligned(p, pos2(rx, cy), egui::Align2::LEFT_CENTER, &rt, val, 110.0);
                if wide {
                    if let Some(q) = quality_label(it) {
                        widgets::badge(p, pos2(col_q, cy - 9.0), q, TEXT);
                    }
                    let added = it.date_created.as_deref().map(jf::fmt_ago).unwrap_or_default();
                    draw_text_aligned(p, pos2(col_added, cy), egui::Align2::LEFT_CENTER, &added, val, 150.0);
                }
                let status = if it.is_series() {
                    match it.unplayed_count() {
                        Some(n) => format!("{n} unwatched"),
                        None if it.played() => "Watched".into(),
                        None => "Unwatched".into(),
                    }
                } else if it.played() {
                    "Watched".into()
                } else if let (Some(_), Some(left)) = (it.progress(), it.remaining_secs()) {
                    left_label(left)
                } else {
                    "Unwatched".into()
                };
                draw_text_aligned(p, pos2(x1, cy), egui::Align2::RIGHT_CENTER, &status, val, 160.0);
                if i + 1 < n {
                    hairline(p, x0, x1, r.bottom() - 1.0);
                }
                if i + 10 >= n {
                    want_more = true;
                }
            }
            cx.mark_selected(it, &resp);
            if resp.clicked() {
                cx.open(it);
            }
        }
        want_more
    }

    fn popups(&mut self, ui: &mut Ui, cx: &mut Cx, changed: &mut bool) {
        let esc = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        match self.popup {
            Popup::None => {}
            Popup::Sort => {
                let width = 248.0;
                let pos = pos2(self.pill_sort.right() - width, self.pill_sort.bottom() + 8.0);
                let mut items: Vec<MenuItem> = Sort::ALL.iter().map(|s| MenuItem::Item(s.label(), *s == self.sort, None)).collect();
                items.push(MenuItem::Sep);
                items.push(MenuItem::Item(self.sort.order_label(self.desc), false, Some("Reverse")));
                let (rect, clicked) = widgets::menu(ui, "sort-menu", pos, width, &items);
                match clicked {
                    Some(i) if i < Sort::ALL.len() => {
                        let s = Sort::ALL[i];
                        if s != self.sort {
                            self.sort = s;
                            self.desc = s.default_desc();
                            *changed = true;
                        }
                        self.popup = Popup::None;
                    }
                    Some(_) => {
                        self.desc = !self.desc;
                        *changed = true;
                        self.popup = Popup::None;
                    }
                    None => {
                        if widgets::dismissed(ui, rect, Some(self.pill_sort)) {
                            self.popup = Popup::None;
                        }
                    }
                }
            }
            Popup::Genre => {
                let rect = self.genre_menu(ui, changed);
                if widgets::dismissed(ui, rect, Some(self.pill_genre)) {
                    self.popup = Popup::None;
                }
            }
            Popup::Year => {
                let rect = self.year_menu(ui, changed);
                if widgets::dismissed(ui, rect, Some(self.pill_year)) {
                    self.popup = Popup::None;
                }
            }
        }
        if esc && self.popup == Popup::None {
            self.escaped = true;
        }
        let _ = cx;
    }

    fn genre_menu(&mut self, ui: &mut Ui, changed: &mut bool) -> Rect {
        let width = 320.0;
        let screen = ui.ctx().content_rect();
        let x = self.pill_genre.left().min(screen.right() - width - 8.0);
        let pos = pos2(x, self.pill_genre.bottom() + 8.0);
        let q = self.genre_query.to_lowercase();
        let all: Vec<(String, Option<i64>)> = self.genre_list.data.clone().unwrap_or_default();
        let list: Vec<&(String, Option<i64>)> = all.iter().filter(|(n, _)| q.is_empty() || n.to_lowercase().contains(&q)).collect();
        let max_rows = (((screen.bottom() - pos.y - 140.0) / 44.0).floor() as usize).clamp(3, 9);
        let rows = list.len().clamp(1, max_rows);
        let h = 6.0 + 48.0 + rows as f32 * 44.0 + 13.0 + 44.0 + 6.0;
        let rect = Rect::from_min_size(pos, vec2(width, h));
        egui::Area::new(egui::Id::new("genre-menu")).order(egui::Order::Foreground).fixed_pos(pos).show(ui.ctx(), |ui| {
            let p = ui.painter().clone();
            shadow(&p, rect, 16.0, 24.0, 60.0, 0.6);
            glass_fill(&p, rect, 16.0, RAISED);
            let _ = ui.allocate_exact_size(rect.size(), Sense::click());
            // Search field.
            let fr = Rect::from_min_size(pos2(rect.left() + 6.0, rect.top() + 6.0), vec2(width - 12.0, 44.0));
            fill(&p, fr, 10.0, SURFACE);
            icons::draw(&p, Icon::Search, pos2(fr.left() + 20.0, fr.center().y), 16.0, TEXT2);
            let inner = Rect::from_min_max(pos2(fr.left() + 38.0, fr.top()), pos2(fr.right() - 10.0, fr.bottom()));
            let te = egui::TextEdit::singleline(&mut self.genre_query)
                .id(egui::Id::new("genre-q"))
                .frame(egui::Frame::NONE)
                .font(font(15.0, W::Regular))
                .text_color(TEXT)
                .hint_text(egui::RichText::new("Find a genre").color(TEXT3).font(font(15.0, W::Regular)))
                .vertical_align(egui::Align::Center)
                .margin(egui::Margin::ZERO)
                .desired_width(inner.width());
            ui.put(inner, te);
            let list_rect = Rect::from_min_size(pos2(rect.left() + 6.0, fr.bottom() + 4.0), vec2(width - 12.0, rows as f32 * 44.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(list_rect), |ui| {
                egui::ScrollArea::vertical().id_salt("genre-list").max_height(list_rect.height()).auto_shrink([false, true]).show(ui, |ui| {
                    if list.is_empty() {
                        let (r, _) = ui.allocate_exact_size(vec2(list_rect.width(), 44.0), Sense::hover());
                        let msg = if self.genre_list.loading() { "Loading genres…" } else { "No genres" };
                        draw_text_aligned(ui.painter(), pos2(r.left() + 12.0, r.center().y), egui::Align2::LEFT_CENTER, msg, CAPTION, 260.0);
                    }
                    for (name, count) in &list {
                        let on = self.genres.contains(name);
                        let (r, resp) = ui.allocate_exact_size(vec2(list_rect.width(), 44.0), Sense::click());
                        let resp = widgets::pointer(resp);
                        let p = ui.painter();
                        if on {
                            fill(p, r, 10.0, white(0.12));
                        } else if resp.hovered() {
                            fill(p, r, 10.0, white(0.07));
                        }
                        let bx = Rect::from_min_size(pos2(r.left() + 12.0, r.center().y - 11.0), vec2(22.0, 22.0));
                        if on {
                            fill(p, bx, 7.0, TEXT);
                            icons::draw_w(p, Icon::Check, bx.center(), 14.0, Color32::BLACK, 1.5);
                        } else {
                            p.rect_stroke(bx, cr(7.0), egui::Stroke::new(2.0, white(0.5)), egui::StrokeKind::Inside);
                        }
                        draw_text_aligned(p, pos2(bx.right() + 12.0, r.center().y), egui::Align2::LEFT_CENTER, name, Ts::new(15.0, if on { W::Semi } else { W::Regular }, TEXT), r.width() - 100.0);
                        if let Some(c) = count {
                            draw_text_aligned(p, pos2(r.right() - 12.0, r.center().y), egui::Align2::RIGHT_CENTER, &c.to_string(), CAPTION.track(0.0), 60.0);
                        }
                        if resp.clicked() {
                            if on {
                                self.genres.retain(|g| g != name);
                            } else {
                                self.genres.push(name.clone());
                            }
                            *changed = true;
                        }
                    }
                });
            });
            let sy = list_rect.bottom() + 6.5;
            p.hline(rect.left() + 18.0..=rect.right() - 18.0, sy, egui::Stroke::new(1.0, white(0.14)));
            let fy = sy + 6.5 + 22.0;
            draw_text_aligned(&p, pos2(rect.left() + 18.0, fy), egui::Align2::LEFT_CENTER, "Match any selected", CAPTION, 200.0);
            let cr_ = Rect::from_min_size(pos2(rect.right() - 6.0 - 64.0, fy - 22.0), vec2(64.0, 44.0));
            let resp = widgets::pointer(ui.interact(cr_, egui::Id::new("genre-clear"), Sense::click()));
            if resp.hovered() {
                fill(&p, cr_, 10.0, white(0.07));
            }
            draw_text_aligned(&p, cr_.center(), egui::Align2::CENTER_CENTER, "Clear", BODY_SEMI.color(if self.genres.is_empty() { TEXT3 } else { TEXT }), 64.0);
            if resp.clicked() && !self.genres.is_empty() {
                self.genres.clear();
                *changed = true;
            }
        });
        rect
    }

    fn year_menu(&mut self, ui: &mut Ui, changed: &mut bool) -> Rect {
        let width = 320.0;
        let screen = ui.ctx().content_rect();
        let x = self.pill_year.left().min(screen.right() - width - 8.0);
        let pos = pos2(x, self.pill_year.bottom() + 8.0);
        let custom = matches!(self.years, Years::Custom(..));
        let custom_h = if custom { 10.0 + 22.0 + 10.0 + 20.0 + 44.0 + 12.0 } else { 44.0 };
        let h = 6.0 + 5.0 * 44.0 + 13.0 + custom_h + 6.0;
        let rect = Rect::from_min_size(pos, vec2(width, h));
        let now = current_year();
        let choices: [(&str, Years); 5] = [
            ("Any year", Years::Any),
            ("2020s", Years::Decade(2020)),
            ("2010s", Years::Decade(2010)),
            ("2000s", Years::Decade(2000)),
            ("1990s and earlier", Years::Old),
        ];
        egui::Area::new(egui::Id::new("year-menu")).order(egui::Order::Foreground).fixed_pos(pos).show(ui.ctx(), |ui| {
            let p = ui.painter().clone();
            shadow(&p, rect, 16.0, 24.0, 60.0, 0.6);
            glass_fill(&p, rect, 16.0, RAISED);
            let _ = ui.allocate_exact_size(rect.size(), Sense::click());
            let mut y = rect.top() + 6.0;
            for (label, val) in choices.iter() {
                let r = Rect::from_min_size(pos2(rect.left() + 6.0, y), vec2(width - 12.0, 44.0));
                let resp = widgets::pointer(ui.interact(r, egui::Id::new(("year", *label)), Sense::click()));
                let sel = &self.years == val;
                if sel {
                    fill(&p, r, 10.0, white(0.12));
                } else if resp.hovered() {
                    fill(&p, r, 10.0, white(0.07));
                }
                draw_text_aligned(&p, pos2(r.left() + 12.0, r.center().y), egui::Align2::LEFT_CENTER, label, Ts::new(15.0, if sel { W::Semi } else { W::Regular }, TEXT), 260.0);
                if sel {
                    icons::draw(&p, Icon::Check, pos2(r.right() - 20.0, r.center().y), 16.0, TEXT);
                }
                if resp.clicked() {
                    if !sel {
                        self.years = val.clone();
                        *changed = true;
                    }
                    self.popup = Popup::None;
                }
                y += 44.0;
            }
            p.hline(rect.left() + 18.0..=rect.right() - 18.0, y + 6.5, egui::Stroke::new(1.0, white(0.14)));
            y += 13.0;
            let cr_ = Rect::from_min_size(pos2(rect.left() + 6.0, y), vec2(width - 12.0, custom_h));
            if custom {
                fill(&p, cr_, 10.0, white(0.12));
            }
            let head = Rect::from_min_size(cr_.min, vec2(cr_.width(), if custom { 42.0 } else { 44.0 }));
            let resp = widgets::pointer(ui.interact(head, egui::Id::new("year-custom"), Sense::click()));
            if !custom && resp.hovered() {
                fill(&p, cr_, 10.0, white(0.07));
            }
            draw_text_aligned(&p, pos2(head.left() + 12.0, head.center().y), egui::Align2::LEFT_CENTER, "Custom range", Ts::new(15.0, if custom { W::Semi } else { W::Regular }, TEXT), 200.0);
            if custom {
                icons::draw(&p, Icon::Check, pos2(head.right() - 20.0, head.center().y), 16.0, TEXT);
            }
            if resp.clicked() && !custom {
                let (a, b) = match self.years {
                    Years::Decade(d) => (d, (d + 9).min(now)),
                    Years::Old => (1990, 1999),
                    _ => (now - 10, now),
                };
                self.year_from = a.to_string();
                self.year_to = b.to_string();
                self.years = Years::Custom(a, b);
                *changed = true;
                ui.memory_mut(|m| m.request_focus(egui::Id::new("year-from")));
            }
            if custom {
                let fw = (cr_.width() - 24.0 - 10.0) / 2.0;
                let ly = head.bottom();
                let fy = ly + 20.0;
                draw_text(&p, pos2(cr_.left() + 12.0, ly), "From", CAPTION.color(hex(0xC2C2C8)), fw, 1);
                draw_text(&p, pos2(cr_.left() + 12.0 + fw + 10.0, ly), "To", CAPTION.color(hex(0xC2C2C8)), fw, 1);
                let mut new_years = None;
                for (i, (id, buf)) in [("year-from", &mut self.year_from), ("year-to", &mut self.year_to)].into_iter().enumerate() {
                    let fr = Rect::from_min_size(pos2(cr_.left() + 12.0 + i as f32 * (fw + 10.0), fy), vec2(fw, 44.0));
                    fill(&p, fr, 10.0, SURFACE);
                    let inner = fr.shrink2(vec2(12.0, 0.0));
                    let te = egui::TextEdit::singleline(&mut *buf)
                        .id(egui::Id::new(id))
                        .frame(egui::Frame::NONE)
                        .font(font(15.0, W::Regular))
                        .text_color(TEXT)
                        .char_limit(4)
                        .vertical_align(egui::Align::Center)
                        .margin(egui::Margin::ZERO)
                        .desired_width(inner.width());
                    let r = ui.put(inner, te);
                    if r.has_focus() {
                        p.rect_stroke(fr.shrink(1.0), cr(10.0), egui::Stroke::new(2.0, white(0.5)), egui::StrokeKind::Inside);
                    }
                    if r.changed() {
                        buf.retain(|c| c.is_ascii_digit());
                        new_years = Some(());
                    }
                }
                if new_years.is_some() {
                    if let (Ok(a), Ok(b)) = (self.year_from.parse::<i64>(), self.year_to.parse::<i64>()) {
                        if (1880..=now + 2).contains(&a) && (1880..=now + 2).contains(&b) && self.years != Years::Custom(a, b) {
                            self.years = Years::Custom(a, b);
                            *changed = true;
                        }
                    }
                }
            }
        });
        rect
    }
}

/// Grid / list toggle: selected = #2C2C2E circle, unselected = text-2 icon only.
fn view_button(ui: &mut Ui, icon: Icon, on: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::click());
    let resp = widgets::pointer(resp);
    let (h, _) = widgets::anim(ui, &resp);
    let p = ui.painter();
    if on {
        p.circle_filled(r.center(), 22.0, RAISED);
    } else if h > 0.0 {
        p.circle_filled(r.center(), 22.0, white(0.08 * h));
    }
    icons::draw(p, icon, r.center(), 16.0, if on { TEXT } else { lerp_color(TEXT2, TEXT, h) });
    if resp.has_focus() {
        focus_ring(p, r, 22.0);
    }
    resp
}

fn skeleton_grid(ui: &mut Ui, pad: f32, w: f32, list: bool) {
    if list {
        for _ in 0..6 {
            let (r, _) = ui.allocate_exact_size(vec2(ui.max_rect().width(), 87.0), Sense::hover());
            let x = r.left() + pad;
            widgets::skeleton(ui, Rect::from_min_size(pos2(x, r.center().y - 33.0), vec2(44.0, 66.0)), 6.0);
            widgets::skeleton(ui, Rect::from_min_size(pos2(x + 60.0, r.center().y - 16.0), vec2((w * 0.3).min(260.0), 14.0)), 4.0);
            widgets::skeleton(ui, Rect::from_min_size(pos2(x + 60.0, r.center().y + 6.0), vec2((w * 0.18).min(140.0), 10.0)), 4.0);
        }
        return;
    }
    let gap = 20.0;
    let cols = (((w + gap) / (180.0 + gap)).floor() as usize).max(2);
    let cw = (w - gap * (cols as f32 - 1.0)) / cols as f32;
    for _ in 0..2 {
        ui.horizontal_top(|ui| {
            ui.add_space(pad);
            for _ in 0..cols {
                let (r, _) = ui.allocate_exact_size(vec2(cw, cw * 1.5 + 28.0), Sense::hover());
                widgets::skeleton(ui, Rect::from_min_size(r.min, vec2(cw, cw * 1.5)), R_POSTER);
                widgets::skeleton(ui, Rect::from_min_size(pos2(r.left(), r.top() + cw * 1.5 + 12.0), vec2(cw * 0.55, 10.0)), 4.0);
                ui.add_space(gap);
            }
        });
        ui.add_space(28.0);
    }
}
