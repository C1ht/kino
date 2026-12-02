//! App shell: owns config, the signed-in client, image cache, navigation stack,
//! overlays, toasts and the player. Screens talk back through `Action`s.

use crate::config::{Config, SavedServer, SavedUser};
use crate::images::Images;
use crate::jf::{self, Client, Item, UserDto, discovery};
use crate::player::{Engine, PlayReq, Session};
use crate::task::Task;
use crate::ui::screens;
use crate::ui::theme::*;
use crate::ui::{overlays, widgets};
use eframe::egui::{self, Color32, Key, Pos2, Ui, pos2};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Home,
    Films,
    Series,
    Search,
    /// Settings: no nav item selected, avatar highlighted.
    Settings,
    None,
}

#[derive(Clone, Debug)]
pub enum Route {
    Connect,
    Users,
    Home,
    Films,
    Series,
    Collections,
    Collection(Item),
    Title(String),
    SeriesDetail(String),
    Person(String),
    Search(String),
    Settings,
}

pub enum Action {
    Go(Route),
    /// Replace the whole stack (top-level tabs, sign-in).
    Root(Route),
    Back,
    Play(PlayReq),
    /// Item id, new played state. The screen patches its own copy optimistically.
    SetPlayed(String, bool, String),
    SetFavorite(String, bool),
    MediaInfo(Item),
    ContextMenu(Item, Pos2),
    Shortcuts,
    Toast(String),
    ToastWarn(String),
    /// Connected to a server: save it and go to "Who's watching".
    ServerConnected(SavedServer),
    SignedIn(SavedUser, UserDto),
    SignOut,
    SwitchUser,
    ChangeServer,
    ConfirmDelete(Item),
    AddToCollection(Item),
    ToggleView,
    /// Ask the current screen to refetch (after a mutation).
    Refresh,
    /// Run a server write in the background; the current screen refetches once it lands.
    Run(Box<dyn FnOnce() -> Result<(), String> + Send>),
}

pub struct Toast {
    pub text: String,
    pub action: Option<(String, Box<dyn Fn() -> Action>)>,
    pub dot: Option<Color32>,
    pub until: f64,
}

/// What screens get access to.
pub struct Cx<'a> {
    pub egui: egui::Context,
    pub client: Option<&'a Client>,
    pub cfg: &'a mut Config,
    pub images: &'a mut Images,
    pub actions: &'a mut Vec<Action>,
    pub views: &'a [Item],
    pub user: Option<&'a UserDto>,
    /// The title under the pointer / keyboard focus, for title shortcuts (P, W, A, I).
    pub selected: &'a mut Option<Item>,
    pub discovery: &'a discovery::Shared,
    /// A server URL handed over from the connect screen before sign-in.
    pub pending_server: &'a Option<SavedServer>,
    pub time: f64,
}

impl Cx<'_> {
    pub fn act(&mut self, a: Action) {
        self.actions.push(a);
    }
    pub fn go(&mut self, r: Route) {
        self.actions.push(Action::Go(r));
    }
    /// Library id for films / series, if the user has one.
    pub fn view_id(&self, collection_type: &str) -> Option<String> {
        self.views.iter().find(|v| v.collection_type.as_deref() == Some(collection_type)).map(|v| v.id.clone())
    }
    pub fn open(&mut self, it: &Item) {
        let r = match it.kind.as_str() {
            "Series" => Route::SeriesDetail(it.id.clone()),
            "Season" => Route::SeriesDetail(it.series_id.clone().unwrap_or_else(|| it.id.clone())),
            "Person" => Route::Person(it.id.clone()),
            "BoxSet" => Route::Collection(it.clone()),
            "Episode" => {
                self.actions.push(Action::Play(PlayReq::new(it.clone())));
                return;
            }
            _ => Route::Title(it.id.clone()),
        };
        self.actions.push(Action::Go(r));
    }
    pub fn play(&mut self, it: &Item, from_start: bool) {
        let mut r = PlayReq::new(it.clone());
        r.from_start = from_start;
        self.actions.push(Action::Play(r));
    }
    pub fn mark_selected(&mut self, it: &Item, resp: &egui::Response) {
        if resp.hovered() || resp.has_focus() {
            *self.selected = Some(it.clone());
        }
        if resp.secondary_clicked() {
            let pos = resp.interact_pointer_pos().unwrap_or(resp.rect.center());
            self.actions.push(Action::ContextMenu(it.clone(), pos));
        }
    }
}

pub trait Screen {
    fn ui(&mut self, ui: &mut Ui, cx: &mut Cx);
    fn tab(&self) -> Tab {
        Tab::None
    }
    /// Called when the screen becomes visible again (after Back) or after a mutation.
    fn refresh(&mut self, _cx: &mut Cx) {}
    /// Screen-specific keys; return true if handled.
    fn key(&mut self, _k: Key, _m: egui::Modifiers, _cx: &mut Cx) -> bool {
        false
    }
    /// Screens with text fields return true while one is focused, to suppress single-key shortcuts.
    fn wants_keyboard(&self) -> bool {
        false
    }
}

pub struct App {
    pub cfg: Config,
    pub client: Option<Client>,
    pub user: Option<UserDto>,
    pub images: Images,
    nav: Vec<Box<dyn Screen>>,
    pub overlay: Option<overlays::Overlay>,
    toasts: Vec<Toast>,
    views: Vec<Item>,
    views_task: Option<Task<Result<Vec<Item>, String>>>,
    actions: Vec<Action>,
    selected: Option<Item>,
    discovery: discovery::Shared,
    pending_server: Option<SavedServer>,
    engine: Engine,
    session: Option<Session>,
    restore_task: Option<Task<Result<UserDto, jf::api::ApiError>>>,
    retry_at: Option<f64>,
    writes: Vec<Task<Result<(), String>>>,
    script: Option<DevScript>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext) -> Self {
        install_fonts(&cc.egui_ctx);
        style(&cc.egui_ctx);
        let cfg = Config::load();
        let images = Images::new(&cc.egui_ctx);
        let engine = Engine::new(cc, &cfg);
        let mut app = App {
            cfg,
            client: None,
            user: None,
            images,
            nav: Vec::new(),
            overlay: None,
            toasts: Vec::new(),
            views: Vec::new(),
            views_task: None,
            actions: Vec::new(),
            selected: None,
            discovery: Arc::new(Mutex::new(discovery::Discovery::default())),
            pending_server: None,
            engine,
            session: None,
            restore_task: None,
            retry_at: None,
            writes: Vec::new(),
            script: DevScript::from_env(),
        };
        app.start(&cc.egui_ctx);
        app
    }

    /// Restore the last session if we have a saved token, else show Connect / Users.
    fn start(&mut self, ctx: &egui::Context) {
        let saved = self.cfg.server().cloned();
        match saved {
            Some(s) => {
                let user = s.last_user.as_ref().and_then(|id| s.users.iter().find(|u| &u.id == id)).cloned();
                if let Some(u) = user {
                    let c = Client::new(&s.url, &self.cfg.device_id, &crate::config::device_name()).with_auth(&u.token, &u.id);
                    self.client = Some(c.clone());
                    self.images.set_client(Some(c.clone()));
                    self.restore_task = Some(Task::spawn(ctx, move || c.me()));
                    self.nav = vec![self.make(Route::Home, ctx)];
                    self.load_views(ctx);
                } else {
                    self.pending_server = Some(s);
                    self.nav = vec![self.make(Route::Users, ctx)];
                }
            }
            None => self.nav = vec![self.make(Route::Connect, ctx)],
        }
        // Development aid: KINO_ROUTE=films|series|collections|settings|connect|users|search:<q>|title:<id>|series:<id>|person:<id>
        if let Ok(r) = std::env::var("KINO_ROUTE") {
            let (k, v) = r.split_once(':').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((r.clone(), String::new()));
            let route = match k.as_str() {
                "films" => Some(Route::Films),
                "series" if v.is_empty() => Some(Route::Series),
                "series" => Some(Route::SeriesDetail(v)),
                "collections" => Some(Route::Collections),
                "settings" => Some(Route::Settings),
                "connect" => Some(Route::Connect),
                "users" => Some(Route::Users),
                "search" => Some(Route::Search(v)),
                "title" => Some(Route::Title(v)),
                "person" => Some(Route::Person(v)),
                "collection" => Some(Route::Collection(Item { id: v, kind: "BoxSet".into(), ..Default::default() })),
                _ => None,
            };
            if let Some(route) = route {
                let s = self.make(route, ctx);
                self.nav.push(s);
            }
        }
        // Development aid: KINO_OVERLAY=shortcuts|info:<item id>
        if let Ok(o) = std::env::var("KINO_OVERLAY") {
            match o.split_once(':') {
                Some(("info", id)) => self.actions.push(Action::MediaInfo(Item { id: id.to_string(), ..Default::default() })),
                _ => self.actions.push(Action::Shortcuts),
            }
        }
        // Development aid: KINO_PLAY=<item id> starts playback right away.
        if let Ok(id) = std::env::var("KINO_PLAY") {
            let item = Item { id, ..Default::default() };
            let mut req = PlayReq::new(item);
            req.transcode = std::env::var_os("KINO_TRANSCODE").is_some();
            self.actions.push(Action::Play(req));
        }
    }

    fn load_views(&mut self, ctx: &egui::Context) {
        if let Some(c) = self.client.clone() {
            self.views_task = Some(Task::spawn(ctx, move || c.views().map(|r| r.items).map_err(|e| e.to_string())));
        }
    }

    fn make(&mut self, r: Route, ctx: &egui::Context) -> Box<dyn Screen> {
        let mut cx = Cx {
            egui: ctx.clone(),
            client: self.client.as_ref(),
            cfg: &mut self.cfg,
            images: &mut self.images,
            actions: &mut self.actions,
            views: &self.views,
            user: self.user.as_ref(),
            selected: &mut self.selected,
            discovery: &self.discovery,
            pending_server: &self.pending_server,
            time: ctx.input(|i| i.time),
        };
        screens::make(r, &mut cx)
    }

    pub fn toast(&mut self, ctx: &egui::Context, text: impl Into<String>, dot: Option<Color32>) {
        let t = ctx.input(|i| i.time);
        self.toasts.retain(|x| x.action.is_some());
        self.toasts.push(Toast { text: text.into(), action: None, dot, until: t + 3.5 });
    }

    fn process(&mut self, ctx: &egui::Context) {
        let acts: Vec<Action> = std::mem::take(&mut self.actions);
        for a in acts {
            match a {
                Action::Go(r) => {
                    let s = self.make(r, ctx);
                    self.nav.push(s);
                    self.overlay = None;
                }
                Action::Root(r) => {
                    let s = self.make(r, ctx);
                    self.nav = vec![s];
                    self.overlay = None;
                }
                Action::Back => {
                    if self.overlay.is_some() {
                        self.overlay = None;
                    } else if self.nav.len() > 1 {
                        self.nav.pop();
                        self.refresh_top(ctx);
                    }
                }
                Action::Refresh => self.refresh_top(ctx),
                Action::Play(req) => {
                    if let Some(c) = self.client.clone() {
                        self.overlay = None;
                        self.session = Some(Session::start(ctx, &mut self.engine, c, req, &self.cfg.prefs));
                    }
                }
                Action::SetPlayed(id, played, name) => {
                    if let Some(c) = self.client.clone() {
                        let id2 = id.clone();
                        self.writes.push(Task::spawn(ctx, move || c.set_played(&id2, played).map_err(|e| e.to_string())));
                        let t = ctx.input(|i| i.time);
                        let label = if played { "Marked as watched" } else { "Marked as unwatched" };
                        let _ = name;
                        self.toasts.clear();
                        self.toasts.push(Toast {
                            text: label.into(),
                            action: Some(("Undo".into(), Box::new(move || Action::SetPlayed(id.clone(), !played, String::new())))),
                            dot: None,
                            until: t + 5.0,
                        });
                    }
                }
                Action::SetFavorite(id, fav) => {
                    if let Some(c) = self.client.clone() {
                        self.writes.push(Task::spawn(ctx, move || c.set_favorite(&id, fav).map_err(|e| e.to_string())));
                        self.toast(ctx, if fav { "Added to watchlist" } else { "Removed from watchlist" }, None);
                    }
                }
                Action::Run(f) => self.writes.push(Task::spawn(ctx, f)),
                Action::MediaInfo(it) => self.overlay = Some(overlays::Overlay::media_info(ctx, self.client.as_ref(), it)),
                Action::ContextMenu(it, pos) => self.overlay = Some(overlays::Overlay::context(it, pos)),
                Action::Shortcuts => self.overlay = Some(overlays::Overlay::Shortcuts),
                Action::ConfirmDelete(it) => self.overlay = Some(overlays::Overlay::ConfirmDelete(it)),
                Action::AddToCollection(it) => self.overlay = Some(overlays::Overlay::collections(ctx, self.client.as_ref(), it)),
                Action::Toast(t) => self.toast(ctx, t, None),
                Action::ToastWarn(t) => self.toast(ctx, t, Some(WARNING)),
                Action::ToggleView => {
                    self.cfg.prefs.list_view = !self.cfg.prefs.list_view;
                    self.cfg.save();
                }
                Action::ServerConnected(s) => {
                    self.cfg.upsert_server(s.clone());
                    self.cfg.save();
                    self.pending_server = Some(s);
                    let scr = self.make(Route::Users, ctx);
                    self.nav = vec![scr];
                }
                Action::SignedIn(u, dto) => {
                    let Some(server) = self.pending_server.clone().or_else(|| self.cfg.server().cloned()) else { continue };
                    self.cfg.upsert_server(server.clone());
                    if let Some(s) = self.cfg.server_mut() {
                        s.users.retain(|x| x.id != u.id);
                        s.users.push(u.clone());
                        s.last_user = Some(u.id.clone());
                    }
                    self.cfg.save();
                    let c = Client::new(&server.url, &self.cfg.device_id, &crate::config::device_name()).with_auth(&u.token, &u.id);
                    self.images.set_client(Some(c.clone()));
                    self.client = Some(c);
                    self.user = Some(dto);
                    self.views.clear();
                    self.load_views(ctx);
                    let scr = self.make(Route::Home, ctx);
                    self.nav = vec![scr];
                }
                Action::SignOut => {
                    if let Some(c) = self.client.take() {
                        crate::task::bg(move || {
                            let _ = c.logout();
                        });
                    }
                    let uid = self.user.take().map(|u| u.id);
                    if let Some(s) = self.cfg.server_mut() {
                        if let Some(uid) = uid {
                            s.users.retain(|x| x.id != uid);
                        }
                        s.last_user = None;
                    }
                    self.cfg.save();
                    self.pending_server = self.cfg.server().cloned();
                    let scr = self.make(Route::Users, ctx);
                    self.nav = vec![scr];
                }
                Action::SwitchUser => {
                    if let Some(s) = self.cfg.server_mut() {
                        s.last_user = None;
                    }
                    self.cfg.save();
                    self.client = None;
                    self.user = None;
                    self.pending_server = self.cfg.server().cloned();
                    let scr = self.make(Route::Users, ctx);
                    self.nav = vec![scr];
                }
                Action::ChangeServer => {
                    self.client = None;
                    self.user = None;
                    self.cfg.active_server = None;
                    self.cfg.save();
                    self.pending_server = None;
                    let scr = self.make(Route::Connect, ctx);
                    self.nav = vec![scr];
                }
            }
        }
    }

    fn refresh_top(&mut self, ctx: &egui::Context) {
        let Some(mut top) = self.nav.pop() else { return };
        {
            let mut cx = Cx {
                egui: ctx.clone(),
                client: self.client.as_ref(),
                cfg: &mut self.cfg,
                images: &mut self.images,
                actions: &mut self.actions,
                views: &self.views,
                user: self.user.as_ref(),
                selected: &mut self.selected,
                discovery: &self.discovery,
                pending_server: &self.pending_server,
                time: ctx.input(|i| i.time),
            };
            top.refresh(&mut cx);
        }
        self.nav.push(top);
    }

    fn global_keys(&mut self, ctx: &egui::Context, typing: bool) {
        let events: Vec<(Key, egui::Modifiers)> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)),
                    _ => None,
                })
                .collect()
        });
        let texts: Vec<String> = ctx.input(|i| i.events.iter().filter_map(|e| if let egui::Event::Text(t) = e { Some(t.clone()) } else { None }).collect());
        let signed_in = self.client.is_some() && self.user.is_some() || self.client.is_some();
        for (k, m) in events {
            if self.overlay.is_some() {
                if k == Key::Escape {
                    self.overlay = None;
                }
                continue;
            }
            // Let the screen handle it first.
            if let Some(mut top) = self.nav.pop() {
                let handled = {
                    let mut cx = Cx {
                        egui: ctx.clone(),
                        client: self.client.as_ref(),
                        cfg: &mut self.cfg,
                        images: &mut self.images,
                        actions: &mut self.actions,
                        views: &self.views,
                        user: self.user.as_ref(),
                        selected: &mut self.selected,
                        discovery: &self.discovery,
                        pending_server: &self.pending_server,
                        time: 0.0,
                    };
                    top.key(k, m, &mut cx)
                };
                self.nav.push(top);
                if handled {
                    continue;
                }
            }
            if typing {
                if k == Key::Escape {
                    ctx.memory_mut(|mem| mem.surrender_focus(mem.focused().unwrap_or(egui::Id::NULL)));
                }
                continue;
            }
            if !signed_in {
                continue;
            }
            let sel = self.selected.clone();
            match k {
                Key::Backspace | Key::BrowserBack => self.actions.push(Action::Back),
                Key::Escape if self.nav.len() > 1 => self.actions.push(Action::Back),
                Key::Slash if !m.shift => self.actions.push(Action::Root(Route::Search(String::new()))),
                Key::Num1 => self.actions.push(Action::Root(Route::Home)),
                Key::Num2 => self.actions.push(Action::Root(Route::Films)),
                Key::Num3 => self.actions.push(Action::Root(Route::Series)),
                Key::Comma => self.actions.push(Action::Go(Route::Settings)),
                Key::V => self.actions.push(Action::ToggleView),
                Key::P => {
                    if let Some(it) = sel {
                        let mut r = PlayReq::new(it);
                        r.from_start = m.shift;
                        self.actions.push(Action::Play(r));
                    }
                }
                Key::W => {
                    if let Some(it) = sel {
                        self.actions.push(Action::SetPlayed(it.id.clone(), !it.played(), it.name.clone()));
                    }
                }
                Key::A => {
                    if let Some(it) = sel {
                        self.actions.push(Action::SetFavorite(it.id.clone(), !it.favorite()));
                    }
                }
                Key::I => {
                    if let Some(it) = sel {
                        self.actions.push(Action::MediaInfo(it));
                    }
                }
                _ => {}
            }
        }
        if !typing && signed_in && self.overlay.is_none() && texts.iter().any(|t| t == "?") {
            self.actions.push(Action::Shortcuts);
        }
    }

    fn draw_toasts(&mut self, ui: &mut Ui) {
        let t = ui.input(|i| i.time);
        self.toasts.retain(|x| x.until > t);
        let screen = ui.ctx().content_rect();
        let mut y = screen.bottom() - 48.0;
        let mut fire = None;
        for (i, toast) in self.toasts.iter().enumerate().rev() {
            let (_, clicked) = widgets::toast(ui, pos2(screen.center().x, y), &toast.text, toast.action.as_ref().map(|a| a.0.as_str()), toast.dot);
            if clicked {
                fire = Some(i);
            }
            y -= 56.0;
        }
        if let Some(i) = fire {
            let toast = self.toasts.remove(i);
            if let Some((_, f)) = toast.action {
                self.actions.push(f());
            }
        }
        if !self.toasts.is_empty() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        dev_screenshot(&ctx);
        if self.script.is_some() {
            // Keep frames coming so the input script advances (requests made in the input hook are cleared).
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        self.images.begin_frame(&ctx);
        self.engine.frame_begin(&ctx, frame);

        if let Some(t) = &mut self.views_task {
            if let Some(r) = t.poll() {
                match r {
                    Ok(v) => {
                        self.views = v;
                        self.refresh_top(&ctx);
                    }
                    Err(e) => self.toast(&ctx, format!("Couldn't load libraries. {e}"), Some(WARNING)),
                }
                self.views_task = None;
            }
        }
        if let Some(t) = &mut self.restore_task {
            if let Some(r) = t.poll() {
                match r {
                    Ok(u) => {
                        let was_offline = self.toasts.iter().any(|t| t.text.starts_with("Connection lost"));
                        self.user = Some(u);
                        if was_offline {
                            self.toasts.retain(|t| !t.text.starts_with("Connection lost"));
                            self.load_views(&ctx);
                            self.refresh_top(&ctx);
                        }
                    }
                    Err(jf::api::ApiError::Status(401)) => {
                        // Token revoked: back to Who's watching.
                        self.actions.push(Action::SignOut);
                    }
                    Err(_) => {
                        let now = ctx.input(|i| i.time);
                        self.toasts.retain(|t| !t.text.starts_with("Connection lost"));
                        self.toasts.push(Toast { text: "Connection lost. Reconnecting.".into(), action: None, dot: Some(WARNING), until: now + 6.0 });
                        self.retry_at = Some(now + 5.0);
                    }
                }
                self.restore_task = None;
            }
        }
        if let Some(t) = self.retry_at {
            if ctx.input(|i| i.time) >= t {
                self.retry_at = None;
                if let Some(c) = self.client.clone() {
                    self.restore_task = Some(Task::spawn(&ctx, move || c.me()));
                    if self.views.is_empty() {
                        self.load_views(&ctx);
                    }
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(500));
            }
        }

        // Server writes: refetch the visible screen only after the server has the change.
        let mut landed = false;
        let mut failures = Vec::new();
        self.writes.retain_mut(|t| match t.poll() {
            Some(r) => {
                landed = true;
                if let Err(e) = r {
                    failures.push(e);
                }
                false
            }
            None => true,
        });
        for e in failures {
            self.toast(&ctx, format!("The server didn't save that. {e}"), Some(WARNING));
        }
        if landed && self.session.is_none() {
            self.refresh_top(&ctx);
        }

        // ---- player takes over the whole window ----
        if let Some(sess) = &mut self.session {
            sess.suppress_keys = self.overlay.is_some();
            let done = sess.ui(ui, &mut self.engine, &mut self.cfg, &mut self.actions, &mut self.images);
            if let Some(ov) = &mut self.overlay {
                let esc = ui.input(|i| i.key_pressed(Key::Escape));
                if ov.ui(ui, self.client.as_ref(), &mut self.images, &mut self.actions) || esc {
                    self.overlay = None;
                }
            }
            if done {
                self.session = None;
                self.engine.stop();
                self.refresh_top(&ctx);
            }
            self.draw_toasts(ui);
            self.process(&ctx);
            return;
        }

        self.selected = None;
        let typing = ctx.egui_wants_keyboard_input() || self.nav.last().is_some_and(|s| s.wants_keyboard());

        egui::Frame::NONE.fill(GROUND).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            if let Some(mut top) = self.nav.pop() {
                {
                    let mut cx = Cx {
                        egui: ctx.clone(),
                        client: self.client.as_ref(),
                        cfg: &mut self.cfg,
                        images: &mut self.images,
                        actions: &mut self.actions,
                        views: &self.views,
                        user: self.user.as_ref(),
                        selected: &mut self.selected,
                        discovery: &self.discovery,
                        pending_server: &self.pending_server,
                        time: ctx.input(|i| i.time),
                    };
                    top.ui(ui, &mut cx);
                }
                self.nav.push(top);
            }
        });

        if let Some(ov) = &mut self.overlay {
            let close = ov.ui(ui, self.client.as_ref(), &mut self.images, &mut self.actions);
            if close {
                self.overlay = None;
            }
        }
        self.global_keys(&ctx, typing);
        self.draw_toasts(ui);
        self.process(&ctx);
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if let Some(s) = &mut self.script {
            s.drive(ctx, raw);
        }
    }

    fn on_exit(&mut self, _gl: Option<&glow::Context>) {
        if let Some(s) = &mut self.session {
            s.stop(&mut self.engine);
        }
        self.session = None;
        self.engine.shutdown();
    }
}

/// KINO_SHOT=/path/out.png [KINO_SHOT_AFTER=secs]: save a screenshot and exit (development aid).
fn dev_screenshot(ctx: &egui::Context) {
    static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let Ok(path) = std::env::var("KINO_SHOT") else { return };
    let after: f64 = std::env::var("KINO_SHOT_AFTER").ok().and_then(|s| s.parse().ok()).unwrap_or(4.0);
    let t = ctx.input(|i| i.time);
    if t < after {
        ctx.request_repaint_after(std::time::Duration::from_millis(200));
        return;
    }
    if DONE.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
        let [w, h] = img.resolution();
        if let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, img.as_raw().to_vec()) {
            let _ = buf.save(&path);
        }
        std::process::exit(0);
    })));
}

fn style(ctx: &egui::Context) {
    ctx.set_visuals(egui::Visuals::dark());
    ctx.all_styles_mut(|s| {
        s.visuals.panel_fill = GROUND;
        s.visuals.window_fill = SURFACE;
        s.visuals.extreme_bg_color = SURFACE;
        s.visuals.override_text_color = Some(TEXT);
        s.visuals.selection.bg_fill = rgba(108, 180, 255, 0.35);
        s.visuals.selection.stroke = egui::Stroke::new(1.0, FOCUS);
        s.visuals.text_cursor.stroke = egui::Stroke::new(2.0, TEXT);
        s.spacing.item_spacing = egui::vec2(0.0, 0.0);
        s.spacing.scroll = egui::style::ScrollStyle::floating();
        s.spacing.scroll.floating_allocated_width = 0.0;
        s.visuals.widgets.noninteractive.fg_stroke.color = TEXT;
        s.interaction.selectable_labels = false;
        s.text_styles.insert(egui::TextStyle::Body, font(15.0, W::Regular));
        s.text_styles.insert(egui::TextStyle::Button, font(15.0, W::Semi));
        s.text_styles.insert(egui::TextStyle::Small, font(13.0, W::Regular));
        s.text_styles.insert(egui::TextStyle::Heading, font(22.0, W::Bold));
        s.text_styles.insert(egui::TextStyle::Monospace, font(13.0, W::Regular));
    });
}

/// KINO_SCRIPT=file: replay input for end-to-end testing. One command per line:
/// `wait S`, `move X Y`, `click X Y`, `rclick X Y`, `key [shift+]Name`, `text ...`, `shot PATH`, `quit`.
struct DevScript {
    lines: Vec<String>,
    idx: usize,
    next_at: f64,
    release: Option<(Pos2, egui::PointerButton)>,
    start: std::time::Instant,
}

impl DevScript {
    fn from_env() -> Option<Self> {
        let path = std::env::var("KINO_SCRIPT").ok()?;
        let text = std::fs::read_to_string(path).ok()?;
        let lines = text.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
        Some(DevScript { lines, idx: 0, next_at: 0.0, release: None, start: std::time::Instant::now() })
    }

    fn drive(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let now = self.start.elapsed().as_secs_f64();
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
        let m = egui::Modifiers::NONE;
        if let Some((pos, button)) = self.release.take() {
            raw.events.push(egui::Event::PointerButton { pos, button, pressed: false, modifiers: m });
            return;
        }
        if now < self.next_at || self.idx >= self.lines.len() {
            return;
        }
        let line = self.lines[self.idx].clone();
        self.idx += 1;
        eprintln!("[script] {line}");
        let mut parts = line.splitn(2, ' ');
        let cmd = parts.next().unwrap_or("");
        let arg = parts.next().unwrap_or("").to_string();
        let xy = |a: &str| -> Pos2 {
            let v: Vec<f32> = a.split_whitespace().filter_map(|x| x.parse().ok()).collect();
            pos2(*v.first().unwrap_or(&0.0), *v.get(1).unwrap_or(&0.0))
        };
        match cmd {
            "wait" => self.next_at = now + arg.parse::<f64>().unwrap_or(1.0),
            "move" => raw.events.push(egui::Event::PointerMoved(xy(&arg))),
            "click" | "rclick" | "clickc" => {
                // clickc: offset from the window centre (layout-independent for centred screens).
                let p = if cmd == "clickc" { ctx.content_rect().center() + xy(&arg).to_vec2() } else { xy(&arg) };
                let b = if cmd == "rclick" { egui::PointerButton::Secondary } else { egui::PointerButton::Primary };
                raw.events.push(egui::Event::PointerMoved(p));
                raw.events.push(egui::Event::PointerButton { pos: p, button: b, pressed: true, modifiers: m });
                self.release = Some((p, b));
                self.next_at = now + 0.3;
            }
            "key" => {
                let (shift, name) = match arg.strip_prefix("shift+") {
                    Some(n) => (true, n.to_string()),
                    None => (false, arg.clone()),
                };
                if let Some(key) = egui::Key::from_name(&name) {
                    let modifiers = egui::Modifiers { shift, ..Default::default() };
                    raw.events.push(egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers });
                    raw.events.push(egui::Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers });
                }
                self.next_at = now + 0.3;
            }
            "text" => {
                raw.events.push(egui::Event::Text(arg));
                self.next_at = now + 0.3;
            }
            "shot" => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                    let [w, h] = img.resolution();
                    if let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, img.as_raw().to_vec()) {
                        let _ = buf.save(&arg);
                    }
                })));
                self.next_at = now + 0.5;
            }
            "quit" => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            _ => {}
        }
    }
}
