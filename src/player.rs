//! Playback: a long-lived `Engine` (libmpv + GL render target) and a `Session`
//! per title (PlaybackInfo → direct-play URL → mpv, progress reporting, tracks,
//! chapters, trickplay scrubbing, intro skip, up-next).

use crate::app::Action;
use crate::config::{Config, Prefs, SubMode, SubSize};
use crate::images::Images;
use crate::jf::{self, Client, Item, MediaSource, TICKS_PER_SEC};
use crate::mpv::{self, Mpv, PropValue, RenderContext};
use crate::task::Task;
use crate::ui::icons::{self, Icon};
use crate::ui::theme::*;
use crate::ui::widgets::{self, Btn, Kind};
use crate::video::VideoSurface;
use eframe::egui::{self, Color32, Key, Pos2, Rect, Sense, Ui, pos2, vec2};
use serde::Deserialize;
use serde_json::json;
use std::time::{Duration, Instant};

// ---- request ----------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct PlayReq {
    pub item: Item,
    pub from_start: bool,
    pub media_source: Option<String>,
    /// Jellyfin stream indexes chosen on the detail page.
    pub audio: Option<i64>,
    pub sub: Option<i64>,
    /// Force a server conversion (used by "Play converted" after a failure).
    pub transcode: bool,
}

impl PlayReq {
    pub fn new(item: Item) -> Self {
        PlayReq { item, from_start: false, media_source: None, audio: None, sub: None, transcode: false }
    }
}

// ---- engine -----------------------------------------------------------------------

pub struct Engine {
    pub mpv: Option<Mpv>,
    render: Option<RenderContext>,
    surface: Option<VideoSurface>,
    gpa: Option<mpv::GetProcAddress>,
    wl_display: Option<usize>,
    x11_display: Option<usize>,
    pub error: Option<String>,
    active: bool,
    pub want_blur: bool,
    last_size: (i32, i32),
}

impl Drop for Engine {
    fn drop(&mut self) {
        // Never let the handle go before the render context (libmpv aborts).
        self.render = None;
        self.mpv = None;
    }
}

impl Engine {
    pub fn new(cc: &eframe::CreationContext, cfg: &Config) -> Self {
        use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
        let (mut wl, mut x11) = (None, None);
        if let Ok(h) = cc.display_handle() {
            match h.as_raw() {
                RawDisplayHandle::Wayland(w) => wl = Some(w.display.as_ptr() as usize),
                RawDisplayHandle::Xlib(x) => x11 = x.display.map(|d| d.as_ptr() as usize),
                _ => {}
            }
        }
        let verbose = std::env::var("KINO_MPV_LOG").is_ok();
        let hw = cfg.prefs.hwdec.mpv();
        let vol = format!("{}", cfg.prefs.volume);
        let opts: Vec<(&str, &str)> = vec![
            ("vo", "libmpv"),
            ("hwdec", hw),
            ("idle", "yes"),
            ("keep-open", "no"),
            ("input-default-bindings", "no"),
            ("load-scripts", "no"),
            ("load-auto-profiles", "no"),
            ("config", "no"),
            ("input-vo-keyboard", "no"),
            ("osc", "no"),
            ("ytdl", "no"),
            ("audio-display", "no"),
            ("cache", "yes"),
            ("demuxer-max-bytes", "256MiB"),
            ("demuxer-max-back-bytes", "64MiB"),
            ("sub-auto", "no"),
            ("sub-font", "Inter"),
            ("sub-border-size", "2.2"),
            ("sub-shadow-offset", "1"),
            ("sub-ass-override", "scale"),
            ("sub-use-margins", "no"),
            ("sub-ass-use-video-data", "all"),
            ("osd-level", "0"),
            ("terminal", if verbose { "yes" } else { "no" }),
            ("msg-level", if verbose { "all=v" } else { "all=warn" }),
            ("volume", &vol),
            ("volume-max", "150"),
            ("hr-seek", "yes"),
            ("tone-mapping", "auto"),
            ("target-colorspace-hint", "no"),
        ];
        let (mpv, error) = match Mpv::new(&opts) {
            Ok(mut m) => {
                let c = cc.egui_ctx.clone();
                m.set_waker(Box::new(move || c.request_repaint()));
                for (p, f) in [
                    ("time-pos", mpv::MPV_FORMAT_DOUBLE),
                    ("duration", mpv::MPV_FORMAT_DOUBLE),
                    ("pause", mpv::MPV_FORMAT_FLAG),
                    ("paused-for-cache", mpv::MPV_FORMAT_FLAG),
                    ("seeking", mpv::MPV_FORMAT_FLAG),
                    ("volume", mpv::MPV_FORMAT_DOUBLE),
                    ("mute", mpv::MPV_FORMAT_FLAG),
                    ("speed", mpv::MPV_FORMAT_DOUBLE),
                    ("sub-delay", mpv::MPV_FORMAT_DOUBLE),
                    ("demuxer-cache-time", mpv::MPV_FORMAT_DOUBLE),
                    ("track-list", mpv::MPV_FORMAT_STRING),
                    ("current-tracks/video/codec", mpv::MPV_FORMAT_STRING),
                    ("hwdec-current", mpv::MPV_FORMAT_STRING),
                ] {
                    m.observe(p, f);
                }
                (Some(m), None)
            }
            Err(e) => (None, Some(format!("libmpv could not start: {e}"))),
        };
        Engine {
            mpv,
            render: None,
            surface: None,
            gpa: cc.get_proc_address.clone(),
            wl_display: wl,
            x11_display: x11,
            error,
            active: false,
            want_blur: false,
            last_size: (0, 0),
        }
    }

    /// Lazily set up GL resources; render a new video frame if mpv has one.
    pub fn frame_begin(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let Some(m) = &self.mpv else { return };
        if self.surface.is_none() {
            let Some(gl) = frame.gl().cloned() else { return };
            let Some(gpa) = self.gpa.clone() else { return };
            self.surface = Some(VideoSurface::new(gl, frame));
            let c = ctx.clone();
            let display = match (self.wl_display, self.x11_display) {
                (Some(p), _) => mpv::NativeDisplay::Wayland(p as *mut _),
                (_, Some(p)) => mpv::NativeDisplay::X11(p as *mut _),
                _ => mpv::NativeDisplay::None,
            };
            match RenderContext::new(m, gpa, display, Box::new(move || c.request_repaint())) {
                Ok(r) => self.render = Some(r),
                Err(e) => self.error = Some(e),
            }
        }
        if !self.active {
            return;
        }
        let (Some(r), Some(s)) = (&self.render, &mut self.surface) else { return };
        let rect = ctx.content_rect();
        let ppp = ctx.pixels_per_point();
        let (w, h) = ((rect.width() * ppp).round() as i32, (rect.height() * ppp).round() as i32);
        let fbo = s.prepare(w, h);
        let resized = (w, h) != self.last_size;
        if r.wants_frame() || resized {
            r.render(fbo, w, h, false);
            if self.want_blur {
                s.blur();
            }
            r.report_swap();
            self.last_size = (w, h);
        }
    }

    pub fn textures(&self) -> Option<(egui::TextureId, egui::TextureId)> {
        self.surface.as_ref().map(|s| (s.main_id, s.blur_id))
    }

    /// Tear down in the order libmpv requires: render context (needs the GL
    /// context current, so call from `on_exit`), then GL targets, then the handle.
    pub fn shutdown(&mut self) {
        if let Some(m) = &self.mpv {
            let _ = m.command(&["stop"]);
        }
        self.render = None;
        self.surface = None;
        self.mpv = None;
    }

    pub fn stop(&mut self) {
        if let Some(m) = &self.mpv {
            let _ = m.command(&["stop"]);
        }
        self.active = false;
        if let Some(s) = &self.surface {
            s.clear();
        }
    }
}

// ---- mpv track list -------------------------------------------------------------------

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(default)]
struct MTrack {
    id: i64,
    #[serde(rename = "type")]
    kind: String,
    title: Option<String>,
    lang: Option<String>,
    codec: Option<String>,
    external: bool,
    selected: bool,
    forced: bool,
    #[serde(rename = "ff-index")]
    ff_index: Option<i64>,
    #[serde(rename = "demux-channel-count")]
    channels: Option<i64>,
    #[serde(rename = "hearing-impaired")]
    hearing_impaired: bool,
    #[serde(rename = "demux-w")]
    w: Option<i64>,
    #[serde(rename = "demux-h")]
    h: Option<i64>,
}

// ---- session ----------------------------------------------------------------------

struct Prepared {
    item: Item,
    source: MediaSource,
    url: String,
    play_session: String,
    direct: bool,
    segments: Vec<jf::MediaSegment>,
    next: Option<Item>,
}

enum Phase {
    Preparing(Task<Result<Prepared, String>>),
    Playing,
    Failed(String),
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Menu {
    None,
    Tracks,
}

pub struct Session {
    req: PlayReq,
    client: Client,
    phase: Phase,
    item: Item,
    source: Option<MediaSource>,
    play_session: String,
    stream_url: String,
    direct: bool,
    segments: Vec<jf::MediaSegment>,
    next: Option<Item>,

    pos: f64,
    dur: f64,
    paused: bool,
    buffering: bool,
    seeking: bool,
    volume: f64,
    muted: bool,
    speed: f64,
    sub_delay: f64,
    cache_ahead: f64,
    tracks: Vec<MTrack>,
    loaded: bool,
    started_reported: bool,
    last_report: Instant,
    pending_start: Option<f64>,
    subs_added: bool,
    defaults_applied: bool,

    last_activity: f64,
    last_mouse: Option<Pos2>,
    menu: Menu,
    scrub: Option<f32>,
    upnext_dismissed: bool,
    upnext_started: Option<f64>,
    intro_skipped: bool,
    mini: bool,
    fullscreen: bool,
    volume_flash: f64,
    ended: bool,
    exit: bool,
    last_click: f64,
    subs_lifted: bool,
    /// Set by the app while a dialog is open over the player.
    pub suppress_keys: bool,
    stats_tick: f64,
}

const UPNEXT_SECS: f64 = 15.0;

impl Session {
    pub fn start(ctx: &egui::Context, engine: &mut Engine, client: Client, req: PlayReq, prefs: &Prefs) -> Self {
        let phase = Self::prepare(ctx, &client, &req, prefs);
        engine.active = true;
        let t = ctx.input(|i| i.time);
        Session {
            item: req.item.clone(),
            req,
            client,
            phase,
            source: None,
            play_session: String::new(),
            stream_url: String::new(),
            direct: true,
            segments: vec![],
            next: None,
            pos: 0.0,
            dur: 0.0,
            paused: false,
            buffering: true,
            seeking: false,
            volume: prefs.volume,
            muted: false,
            speed: 1.0,
            sub_delay: 0.0,
            cache_ahead: 0.0,
            tracks: vec![],
            loaded: false,
            started_reported: false,
            last_report: Instant::now(),
            pending_start: None,
            subs_added: false,
            defaults_applied: false,
            last_activity: t,
            last_mouse: None,
            menu: Menu::None,
            scrub: None,
            upnext_dismissed: false,
            upnext_started: None,
            intro_skipped: false,
            mini: false,
            fullscreen: ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)),
            volume_flash: 0.0,
            ended: false,
            exit: false,
            last_click: 0.0,
            subs_lifted: false,
            suppress_keys: false,
            stats_tick: -1.0,
        }
        .with_dev_flags()
    }

    /// KINO_PLAYER_MENU=1 opens the tracks menu; KINO_SCRUB=0.4 shows the scrub preview (screenshots).
    fn with_dev_flags(mut self) -> Self {
        if std::env::var_os("KINO_PLAYER_MENU").is_some() {
            self.menu = Menu::Tracks;
        }
        if let Some(f) = std::env::var("KINO_SCRUB").ok().and_then(|v| v.parse::<f32>().ok()) {
            self.scrub = Some(f);
        }
        self
    }

    fn prepare(ctx: &egui::Context, client: &Client, req: &PlayReq, prefs: &Prefs) -> Phase {
        let c = client.clone();
        let req = req.clone();
        let mut max_bitrate = if prefs.max_bitrate > 0 { prefs.max_bitrate } else { 400_000_000 };
        // "Away from home": a server reached over a public address gets the remote cap.
        if prefs.remote_bitrate > 0 && !is_local_url(&client.base) {
            max_bitrate = max_bitrate.min(prefs.remote_bitrate);
        }
        Phase::Preparing(Task::spawn(ctx, move || {
            // Resolve containers to something playable.
            let mut item = c.item(&req.item.id).map_err(|e| e.to_string())?;
            if item.is_series() || item.kind == "Season" {
                let nu = c.next_up(1, Some(item.series_id.as_deref().unwrap_or(&item.id))).map_err(|e| e.to_string())?;
                let ep = match nu.items.into_iter().next() {
                    Some(e) => e,
                    None => c.all_episodes(item.series_id.as_deref().unwrap_or(&item.id)).map_err(|e| e.to_string())?.items.into_iter().next().ok_or("No episodes")?,
                };
                item = c.item(&ep.id).map_err(|e| e.to_string())?;
            }
            let start_ticks = if req.from_start { 0 } else { item.position_ticks() };
            let pi = c
                .playback_info(&item.id, req.media_source.as_deref(), req.audio, req.sub, if req.transcode { 20_000_000 } else { max_bitrate }, start_ticks, !req.transcode)
                .map_err(|e| e.to_string())?;
            if let Some(code) = &pi.error_code {
                return Err(match code.as_str() {
                    "NotAllowed" => "Your account isn't allowed to play this.".into(),
                    "NoCompatibleStream" => "The server found no way to play this file.".into(),
                    "RateLimitExceeded" => "The server is busy. Try again in a moment.".into(),
                    other => format!("The server refused playback ({other})."),
                });
            }
            let mut sources = pi.media_sources;
            let idx = req.media_source.as_ref().and_then(|m| sources.iter().position(|s| &s.id == m)).unwrap_or(0);
            if sources.is_empty() {
                return Err("This item has no playable media.".into());
            }
            let source = sources.swap_remove(idx);
            let play_session = pi.play_session_id.unwrap_or_default();
            let (url, direct) = if !req.transcode && (source.supports_direct_play || source.supports_direct_stream) {
                if source.protocol.as_deref() == Some("Http") && source.is_remote {
                    (source.path.clone().unwrap_or_default(), true)
                } else {
                    (c.direct_stream_url(&item.id, &source, &play_session), true)
                }
            } else if let Some(t) = &source.transcoding_url {
                (c.absolute(t), false)
            } else {
                (c.direct_stream_url(&item.id, &source, &play_session), true)
            };
            let segments = c.segments(&item.id).map(|r| r.items).unwrap_or_default();
            let next = if item.is_episode() {
                item.series_id.as_ref().and_then(|sid| {
                    let all = c.all_episodes(sid).ok()?.items;
                    let i = all.iter().position(|e| e.id == item.id)?;
                    all.get(i + 1).cloned()
                })
            } else {
                None
            };
            Ok(Prepared { item, source, url, play_session, direct, segments, next })
        }))
    }

    fn mpv<'e>(&self, engine: &'e Engine) -> Option<&'e Mpv> {
        engine.mpv.as_ref()
    }

    fn begin_playback(&mut self, engine: &mut Engine, p: Prepared, prefs: &Prefs) {
        self.item = p.item;
        self.stream_url = p.url;
        self.source = Some(p.source);
        self.play_session = p.play_session;
        self.direct = p.direct;
        self.segments = with_chapter_segments(p.segments, &self.item.chapters, self.item.run_time_ticks);
        self.next = p.next;
        self.loaded = false;
        self.started_reported = false;
        self.subs_added = false;
        self.defaults_applied = false;
        self.upnext_dismissed = false;
        self.upnext_started = None;
        self.intro_skipped = false;
        self.ended = false;
        self.tracks.clear();
        self.pos = 0.0;
        self.dur = self.item.runtime_secs().unwrap_or(0.0);
        let start = if self.req.from_start { 0.0 } else { self.item.position_ticks() as f64 / TICKS_PER_SEC };
        let Some(m) = engine.mpv.as_ref() else {
            self.phase = Phase::Failed(engine.error.clone().unwrap_or_else(|| "libmpv is not available.".into()));
            return;
        };
        // One list entry, appended verbatim (the header itself contains commas).
        let _ = m.command(&["change-list", "http-header-fields", "clr", ""]);
        let _ = m.command(&["change-list", "http-header-fields", "append", &format!("Authorization: {}", self.client.auth_header())]);
        m.set_str("start", &if start > 1.0 { format!("{start:.3}") } else { "none".into() });
        m.set_str("force-media-title", &self.item.name);
        m.set_str("hwdec", prefs.hwdec.mpv());
        m.set_str(
            "sub-scale",
            match prefs.sub_size {
                SubSize::Small => "0.8",
                SubSize::Medium => "1.0",
                SubSize::Large => "1.3",
            },
        );
        // Language preferences: mpv picks tracks by these; detail-page choices override after load.
        let alang = if prefs.audio_lang.is_empty() { String::new() } else { prefs.audio_lang.clone() };
        m.set_str("alang", &alang);
        m.set_str("slang", &prefs.sub_lang);
        m.set_str("sid", if prefs.sub_mode == SubMode::Off { "no" } else { "auto" });
        m.set_flag("pause", false);
        if let Err(e) = m.command(&["loadfile", &self.stream_url]) {
            self.phase = Phase::Failed(format!("Couldn't open the stream: {e}"));
            return;
        }
        self.pending_start = Some(start);
        self.phase = Phase::Playing;
        engine.active = true;
    }

    pub fn stop(&mut self, engine: &mut Engine) {
        self.report_stopped();
        if let Some(m) = &engine.mpv {
            let _ = m.command(&["stop"]);
        }
    }

    // ---- reporting -----------------------------------------------------------

    fn report_body(&self) -> serde_json::Value {
        let src = self.source.as_ref().map(|s| s.id.clone()).unwrap_or_default();
        let (a, s) = self.selected_jf_indexes();
        json!({
            "ItemId": self.item.id,
            "MediaSourceId": src,
            "PlaySessionId": self.play_session,
            "PositionTicks": (self.pos * TICKS_PER_SEC) as i64,
            "IsPaused": self.paused,
            "IsMuted": self.muted,
            "VolumeLevel": self.volume.round() as i64,
            "PlaybackRate": self.speed,
            "AudioStreamIndex": a,
            "SubtitleStreamIndex": s.unwrap_or(-1),
            "PlayMethod": if self.direct { "DirectPlay" } else { "Transcode" },
            "CanSeek": true,
        })
    }

    fn report(&mut self, kind: &'static str) {
        let c = self.client.clone();
        let body = self.report_body();
        self.last_report = Instant::now();
        crate::task::bg(move || {
            let _ = match kind {
                "start" => c.report_start(&body),
                _ => c.report_progress(&body),
            };
        });
    }

    fn report_stopped(&mut self) {
        if !self.started_reported {
            return;
        }
        self.started_reported = false;
        let c = self.client.clone();
        let body = self.report_body();
        crate::task::bg(move || {
            let _ = c.report_stopped(&body);
        });
    }

    /// Map mpv's selected tracks back to Jellyfin stream indexes via ff-index.
    fn selected_jf_indexes(&self) -> (Option<i64>, Option<i64>) {
        let a = self.tracks.iter().find(|t| t.kind == "audio" && t.selected).and_then(|t| self.jf_index_of(t));
        let s = self.tracks.iter().find(|t| t.kind == "sub" && t.selected).and_then(|t| self.jf_index_of(t));
        (a, s)
    }

    // ---- per-frame -------------------------------------------------------------

    fn pump(&mut self, engine: &mut Engine, prefs: &Prefs) {
        let Some(m) = engine.mpv.as_ref() else { return };
        for e in m.poll_events() {
            match e {
                mpv::Event::Prop(n, v) => match (n.as_str(), v) {
                    ("time-pos", PropValue::Double(x)) => self.pos = x,
                    ("duration", PropValue::Double(x)) if x > 0.0 => self.dur = x,
                    ("pause", PropValue::Flag(b)) => {
                        if self.paused != b && self.started_reported {
                            self.paused = b;
                            self.report("progress");
                        }
                        self.paused = b;
                    }
                    ("paused-for-cache", PropValue::Flag(b)) => self.buffering = b,
                    ("seeking", PropValue::Flag(b)) => self.seeking = b,
                    ("volume", PropValue::Double(x)) => self.volume = x,
                    ("mute", PropValue::Flag(b)) => self.muted = b,
                    ("speed", PropValue::Double(x)) => self.speed = x,
                    ("sub-delay", PropValue::Double(x)) => self.sub_delay = x,
                    ("demuxer-cache-time", PropValue::Double(x)) => self.cache_ahead = x,
                    ("track-list", PropValue::Str(s)) => {
                        let before = self.selected_jf_indexes();
                        self.tracks = serde_json::from_str(&s).unwrap_or_default();
                        // Track switches (and the first real track list) reach the server right away.
                        if self.started_reported && self.selected_jf_indexes() != before {
                            self.report("progress");
                        }
                    }
                    _ => {}
                },
                mpv::Event::FileLoaded => {
                    self.loaded = true;
                    self.buffering = false;
                    let _ = m.command(&["set", "start", "none"]);
                    if !self.subs_added {
                        self.subs_added = true;
                        if let Some(src) = &self.source {
                            for s in src.subs().filter(|s| s.is_external) {
                                if let Some(u) = &s.delivery_url {
                                    let url = self.client.absolute(u);
                                    let title = s.display_title.clone().unwrap_or_else(|| jf::track_label(s));
                                    let lang = s.language.clone().unwrap_or_default();
                                    m.command_async(&["sub-add", &url, "auto", &title, &lang]);
                                }
                            }
                        }
                    }
                    if !self.started_reported {
                        self.started_reported = true;
                        self.report("start");
                    }
                }
                mpv::Event::PlaybackRestart => {
                    self.buffering = false;
                    if !self.defaults_applied && self.loaded {
                        self.defaults_applied = true;
                        self.apply_track_defaults(m, prefs);
                    }
                }
                mpv::Event::EndFile { reason, error } => {
                    if reason == 4 && !self.loaded {
                        let msg = if error != 0 { mpv::error_string(error) } else { "unknown error".into() };
                        self.phase = Phase::Failed(format!("The server stopped the stream ({msg})."));
                    } else if reason == 0 {
                        self.ended = true;
                    }
                }
                _ => {}
            }
        }
        if self.started_reported && self.last_report.elapsed() > Duration::from_secs(10) {
            self.report("progress");
        }
    }

    fn apply_track_defaults(&mut self, m: &Mpv, prefs: &Prefs) {
        // Explicit choices from the detail page win.
        if let Some(a) = self.req.audio {
            if let Some(t) = self.tracks.iter().find(|t| t.kind == "audio" && self.jf_index_of(t) == Some(a)) {
                m.set_int("aid", t.id);
            }
        }
        match self.req.sub {
            Some(-1) => m.set_str("sid", "no"),
            Some(s) => {
                if let Some(t) = self.tracks.iter().find(|t| t.kind == "sub" && self.jf_index_of(t) == Some(s)) {
                    m.set_int("sid", t.id);
                }
            }
            None => {
                if prefs.sub_mode == SubMode::WhenNeeded {
                    // Only show subtitles when the audio isn't in the subtitle language.
                    let audio_lang = self.tracks.iter().find(|t| t.kind == "audio" && t.selected).and_then(|t| t.lang.clone()).unwrap_or_default();
                    let sl = prefs.sub_lang.to_ascii_lowercase();
                    let same = !audio_lang.is_empty() && (jf::lang_name(&audio_lang) == jf::lang_name(&sl));
                    let forced_only = self.tracks.iter().find(|t| t.kind == "sub" && t.forced);
                    if same {
                        match forced_only {
                            Some(f) => m.set_int("sid", f.id),
                            None => m.set_str("sid", "no"),
                        }
                    }
                }
            }
        }
    }

    fn seek_abs(&mut self, engine: &Engine, t: f64) {
        if let Some(m) = self.mpv(engine) {
            let t = t.clamp(0.0, (self.dur - 1.0).max(0.0));
            m.command_async(&["seek", &format!("{t:.3}"), "absolute+exact"]);
            self.pos = t;
        }
        self.report("progress");
    }

    fn seek_rel(&mut self, engine: &Engine, d: f64) {
        let t = self.pos + d;
        self.seek_abs(engine, t);
    }

    fn toggle_pause(&mut self, engine: &Engine) {
        if let Some(m) = self.mpv(engine) {
            m.set_flag("pause", !self.paused);
        }
    }

    fn chapter_at(&self, t: f64) -> Option<(usize, &jf::Chapter)> {
        let mut out = None;
        for (i, c) in self.item.chapters.iter().enumerate() {
            if c.start_position_ticks as f64 / TICKS_PER_SEC <= t + 0.5 {
                out = Some((i, c));
            }
        }
        out
    }

    fn segment_at(&self, kind: &str, t: f64) -> Option<&jf::MediaSegment> {
        self.segments.iter().find(|s| s.kind == kind && t >= s.start_ticks as f64 / TICKS_PER_SEC && t < s.end_ticks as f64 / TICKS_PER_SEC - 0.5)
    }

    fn play_next(&mut self, ctx: &egui::Context, engine: &mut Engine, prefs: &Prefs) {
        let Some(n) = self.next.take() else { return };
        self.report_stopped();
        let mut req = PlayReq::new(n);
        req.from_start = false;
        self.req = req;
        self.phase = Self::prepare(ctx, &self.client, &self.req, prefs);
        self.buffering = true;
        self.loaded = false;
        let _ = engine;
    }

    /// Draw and drive the player. Returns true when the player should close.
    pub fn ui(&mut self, ui: &mut Ui, engine: &mut Engine, cfg: &mut Config, actions: &mut Vec<Action>, images: &mut Images) -> bool {
        let ctx = ui.ctx().clone();
        let now = ui.input(|i| i.time);
        let screen = ctx.content_rect();

        // Phase transitions.
        if let Phase::Preparing(t) = &mut self.phase {
            if let Some(r) = t.poll() {
                match r {
                    Ok(p) => self.begin_playback(engine, p, &cfg.prefs),
                    Err(e) => self.phase = Phase::Failed(e),
                }
            }
        }
        self.pump(engine, &cfg.prefs);
        // KINO_STATS=1: print mpv's frame statistics every 5 s (performance checks).
        if std::env::var_os("KINO_STATS").is_some() && self.loaded {
            let t = ui.input(|i| i.time);
            if (t / 5.0).floor() != self.stats_tick {
                self.stats_tick = (t / 5.0).floor();
                if let Some(m) = engine.mpv.as_ref() {
                    let g = |p: &str| m.get_str(p).unwrap_or_else(|| "-".into());
                    eprintln!(
                        "[stats] pos={:.1} dropped={} decoder-dropped={} delayed={} fps={} hwdec={}",
                        self.pos,
                        g("frame-drop-count"),
                        g("decoder-frame-drop-count"),
                        g("vo-delayed-frame-count"),
                        g("estimated-vf-fps"),
                        g("hwdec-current")
                    );
                }
            }
        }

        // Background: the video, or the item's backdrop while preparing.
        let painter = ui.painter().clone();
        painter.rect_filled(screen, 0.0, Color32::BLACK);
        let video_ready = self.loaded && matches!(self.phase, Phase::Playing);
        if video_ready {
            if let Some((main, _)) = engine.textures() {
                painter.image(main, screen, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
        } else {
            let url = self.client.backdrop_url(&self.item, 1920);
            widgets::artwork(&painter, images, url.as_deref(), &self.item.id, screen, 0.0);
            painter.rect_filled(screen, 0.0, black(0.45));
        }

        // Activity → controls visibility. The controls hide after HIDE_AFTER seconds
        // without input, and at once when the pointer leaves the window.
        const HIDE_AFTER: f64 = 1.5;
        let (hover, any_click, scroll) = ui.input(|i| (i.pointer.hover_pos(), i.pointer.any_pressed(), i.smooth_scroll_delta.y));
        if hover.is_some() && hover != self.last_mouse {
            self.last_activity = now;
            self.last_mouse = hover;
        } else if hover.is_none() && self.last_mouse.is_some() {
            // Pointer left the window: count as idle now. A key press still brings the controls back.
            self.last_activity = f64::NEG_INFINITY;
            self.last_mouse = None;
        }
        let keys_pressed = ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. })));
        if keys_pressed || any_click {
            self.last_activity = now;
        }
        let idle = now - self.last_activity >= HIDE_AFTER;
        let show = !video_ready || self.paused || self.menu != Menu::None || self.scrub.is_some() || !idle || self.buffering || std::env::var_os("KINO_FORCE_CONTROLS").is_some();
        let vis = ctx.animate_bool_with_time(egui::Id::new("player-controls"), show, 0.15);
        if !show {
            ctx.set_cursor_icon(egui::CursorIcon::None);
        }
        engine.want_blur = vis > 0.0;
        // Lift subtitles above the controls while they're showing.
        let lift = show && video_ready;
        if lift != self.subs_lifted {
            self.subs_lifted = lift;
            if let Some(m) = engine.mpv.as_ref() {
                let px = if lift { (170.0 / screen.height().max(1.0) * 720.0).round() as i64 } else { 34 };
                m.set_int("sub-margin-y", px);
            }
        }

        // Whole-surface interactions: click = pause, double-click = fullscreen, wheel = volume.
        let bg = ui.interact(screen, egui::Id::new("player-bg"), Sense::click());
        if bg.clicked() && self.menu == Menu::None && video_ready {
            if now - self.last_click < 0.3 {
                self.toggle_fullscreen(&ctx);
                self.toggle_pause(engine); // undo the first click's pause
            } else {
                self.toggle_pause(engine);
            }
            self.last_click = now;
        }
        if bg.clicked() && self.menu != Menu::None {
            self.menu = Menu::None;
        }
        if bg.hovered() && scroll.abs() > 0.5 && self.menu == Menu::None {
            let v = (self.volume + scroll as f64 * 0.05).clamp(0.0, 150.0);
            if let Some(m) = self.mpv(engine) {
                m.set_double("volume", v);
            }
            self.volume_flash = now;
        }

        // Scrims for legibility.
        if vis > 0.0 {
            vgradient(&painter, screen, 0.0, &Stops(vec![
                (0.0, black(0.6 * vis)),
                (0.24, black(0.0)),
                (0.52, black(0.0)),
                (1.0, black(0.88 * vis)),
            ]));
        }

        let pad = (screen.width() * 0.035).clamp(16.0, 48.0);
        let mut close = false;

        if let Phase::Failed(msg) = &self.phase {
            let msg = msg.clone();
            close |= self.failed_ui(ui, screen, &msg, actions);
        } else if vis > 0.01 {
            ui.set_opacity(vis);
            close |= self.controls(ui, engine, cfg, images, screen, pad, now);
            ui.set_opacity(1.0);
        }

        // Spinner while preparing / buffering.
        if matches!(self.phase, Phase::Preparing(_)) || (self.buffering && matches!(self.phase, Phase::Playing)) || (self.seeking && self.paused) {
            if !matches!(self.phase, Phase::Failed(_)) && (self.buffering || !self.loaded) {
                icons::spinner(&painter, screen.center(), 44.0, white(0.9), now);
                ctx.request_repaint();
            }
        }

        // Intro skip.
        if video_ready {
            if let Some(seg) = self.segment_at("Intro", self.pos).cloned() {
                let end = seg.end_ticks as f64 / TICKS_PER_SEC;
                if cfg.prefs.skip_intro && !self.intro_skipped {
                    self.intro_skipped = true;
                    self.seek_abs(engine, end);
                    actions.push(Action::Toast("Skipped intro".into()));
                } else if !self.intro_skipped {
                    let r = Rect::from_min_size(pos2(screen.right() - pad - 140.0, screen.bottom() - 190.0), vec2(140.0, 52.0));
                    if Btn::primary("Skip intro").show_at(ui, r).clicked() {
                        self.intro_skipped = true;
                        self.seek_abs(engine, end);
                    }
                }
            }
        }

        // Up next.
        if video_ready && self.next.is_some() && !self.upnext_dismissed {
            // Show the card when the credits start. Ignore an "outro" in the first half,
            // which is more likely a mislabelled chapter than the credits.
            let outro = self.segments.iter().find(|s| s.kind == "Outro").map(|s| s.start_ticks as f64 / TICKS_PER_SEC).filter(|&t| t > self.dur * 0.5);
            let trigger = outro.unwrap_or((self.dur - 30.0).max(0.0));
            if self.dur > 60.0 && self.pos >= trigger && cfg.prefs.play_next {
                let started = *self.upnext_started.get_or_insert(now);
                let left = (UPNEXT_SECS - (now - started)).max(0.0);
                match self.upnext_card(ui, images, screen, pad, left) {
                    Some(true) => {
                        self.play_next(&ctx, engine, &cfg.prefs);
                    }
                    Some(false) => self.upnext_dismissed = true,
                    None => {
                        if left <= 0.0 {
                            self.play_next(&ctx, engine, &cfg.prefs);
                        }
                    }
                }
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
        if self.ended {
            self.ended = false;
            if self.next.is_some() && cfg.prefs.play_next && !self.upnext_dismissed {
                self.play_next(&ctx, engine, &cfg.prefs);
            } else {
                close = true;
            }
        }

        // Volume indicator.
        if now - self.volume_flash < 1.2 {
            let r = Rect::from_center_size(pos2(screen.center().x, screen.top() + 48.0), vec2(220.0, 44.0));
            glass_fill(&painter, r, 22.0, glass());
            icons::draw(&painter, if self.muted { Icon::Muted } else { Icon::Volume }, pos2(r.left() + 26.0, r.center().y), 20.0, TEXT);
            progress(&painter, Rect::from_min_size(pos2(r.left() + 48.0, r.center().y - 2.0), vec2(140.0, 4.0)), (self.volume / 100.0) as f32);
            draw_text_aligned(&painter, pos2(r.right() - 14.0, r.center().y), egui::Align2::RIGHT_CENTER, &format!("{}", self.volume.round()), CAPTION_SEMI, 40.0);
            ctx.request_repaint_after(Duration::from_millis(100));
        }

        if !self.suppress_keys {
            close |= self.keys(ui, &ctx, engine, cfg, actions);
        }
        if !show && video_ready {
            ctx.request_repaint_after(Duration::from_millis(500));
        } else if video_ready && !self.paused {
            ctx.request_repaint_after(Duration::from_millis(250));
        }

        if close || self.exit {
            cfg.prefs.volume = self.volume;
            cfg.save();
            self.stop(engine);
            if self.mini {
                self.set_mini(&ctx, false);
            }
            return true;
        }
        false
    }

    fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        self.fullscreen = !ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
    }

    fn set_mini(&mut self, ctx: &egui::Context, on: bool) {
        self.mini = on;
        if on {
            if self.fullscreen {
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
                self.fullscreen = false;
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(480.0, 270.0)));
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(1440.0, 900.0)));
        }
    }

    fn keys(&mut self, ui: &Ui, ctx: &egui::Context, engine: &mut Engine, cfg: &mut Config, actions: &mut Vec<Action>) -> bool {
        let events: Vec<(Key, egui::Modifiers)> = ui.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)),
                    _ => None,
                })
                .collect()
        });
        let skip = cfg.prefs.skip_secs as f64;
        let mut close = false;
        for (k, m) in events {
            match k {
                Key::Space | Key::K => self.toggle_pause(engine),
                Key::ArrowLeft if m.shift => self.chapter_step(engine, -1),
                Key::ArrowRight if m.shift => self.chapter_step(engine, 1),
                Key::ArrowLeft | Key::J => self.seek_rel(engine, -skip),
                Key::ArrowRight | Key::L => self.seek_rel(engine, skip),
                Key::ArrowUp | Key::ArrowDown => {
                    let d = if k == Key::ArrowUp { 5.0 } else { -5.0 };
                    let v = (self.volume + d).clamp(0.0, 150.0);
                    if let Some(mp) = self.mpv(engine) {
                        mp.set_double("volume", v);
                    }
                    self.volume_flash = ui.input(|i| i.time);
                }
                Key::M => {
                    if let Some(mp) = self.mpv(engine) {
                        mp.set_flag("mute", !self.muted);
                    }
                    self.volume_flash = ui.input(|i| i.time);
                }
                Key::F => self.toggle_fullscreen(ctx),
                Key::C => {
                    if let Some(mp) = self.mpv(engine) {
                        let on = self.tracks.iter().any(|t| t.kind == "sub" && t.selected);
                        if on {
                            mp.set_str("sid", "no");
                        } else if let Some(t) = self.tracks.iter().find(|t| t.kind == "sub") {
                            mp.set_int("sid", t.id);
                        }
                    }
                }
                Key::S => self.menu = if self.menu == Menu::Tracks { Menu::None } else { Menu::Tracks },
                Key::N => {
                    if self.next.is_some() {
                        self.play_next(ctx, engine, &cfg.prefs);
                    }
                }
                Key::I => actions.push(Action::MediaInfo(self.item_with_source())),
                Key::Escape => {
                    if self.menu != Menu::None {
                        self.menu = Menu::None;
                    } else if self.mini {
                        self.set_mini(ctx, false);
                    } else if self.fullscreen {
                        self.toggle_fullscreen(ctx);
                    } else {
                        close = true;
                    }
                }
                Key::Backspace => close = true,
                _ => {}
            }
        }
        close
    }

    fn item_with_source(&self) -> Item {
        let mut it = self.item.clone();
        if let Some(s) = &self.source {
            it.media_sources = vec![s.clone()];
        }
        it
    }

    fn chapter_step(&mut self, engine: &Engine, d: i32) {
        let chs = &self.item.chapters;
        if chs.is_empty() {
            self.seek_rel(engine, d as f64 * 60.0);
            return;
        }
        let cur = self.chapter_at(self.pos).map(|(i, _)| i as i32).unwrap_or(0);
        let mut target = cur + d;
        if d < 0 {
            // Going back within the first seconds of a chapter jumps to the previous one.
            if let Some((_, c)) = self.chapter_at(self.pos) {
                if self.pos - c.start_position_ticks as f64 / TICKS_PER_SEC > 3.0 {
                    target = cur;
                }
            }
        }
        let target = target.clamp(0, chs.len() as i32 - 1) as usize;
        let t = chs[target].start_position_ticks as f64 / TICKS_PER_SEC;
        self.seek_abs(engine, t);
    }

    // ---- controls ----------------------------------------------------------------

    fn glass_bg(&self, p: &egui::Painter, engine: &Engine, screen: Rect, r: Rect, rad: f32, tint: Color32) {
        // Real backdrop blur: sample the blurred copy of the video under the panel.
        if self.loaded {
            if let Some((_, blur)) = engine.textures() {
                let uv = Rect::from_min_max(
                    pos2((r.left() - screen.left()) / screen.width(), (r.top() - screen.top()) / screen.height()),
                    pos2((r.right() - screen.left()) / screen.width(), (r.bottom() - screen.top()) / screen.height()),
                );
                widgets::image_rounded(p, blur, r, uv, rad, Color32::WHITE);
            }
        }
        glass_fill(p, r, rad, tint);
    }

    #[allow(clippy::too_many_arguments)]
    fn controls(&mut self, ui: &mut Ui, engine: &mut Engine, cfg: &mut Config, images: &mut Images, screen: Rect, pad: f32, now: f64) -> bool {
        let p = ui.painter().clone();
        let mut close = false;
        let top = screen.top() + 24.0;

        // Top-left close.
        let cr_ = Rect::from_min_size(pos2(screen.left() + pad, top), vec2(48.0, 48.0));
        self.glass_bg(&p, engine, screen, cr_, 24.0, glass());
        let r = widgets::pointer(ui.interact(cr_, egui::Id::new("pl-close"), Sense::click()));
        let (h, _) = widgets::anim(ui, &r);
        if h > 0.0 {
            p.circle_filled(cr_.center(), 24.0, white(0.08 * h));
        }
        icons::draw(&p, Icon::Close, cr_.center(), 18.0, TEXT);
        if r.clicked() {
            close = true;
        }

        // Top-right: PiP, volume, fullscreen (or "Paused" label while a menu is open).
        if self.menu == Menu::Tracks || (self.paused && self.scrub.is_some()) {
            draw_text_aligned(&p, pos2(screen.right() - pad, top + 24.0), egui::Align2::RIGHT_CENTER, if self.paused { "Paused" } else { "" }, CAPTION_SEMI, 200.0);
        } else {
            let gw = 6.0 + 48.0 * 3.0 + 4.0 * 2.0 + 6.0;
            let gr = Rect::from_min_size(pos2(screen.right() - pad - gw, top), vec2(gw, 48.0));
            self.glass_bg(&p, engine, screen, gr, 24.0, glass());
            let items = [(Icon::Pip, "pip"), (if self.muted { Icon::Muted } else { Icon::Volume }, "vol"), (Icon::Fullscreen, "fs")];
            for (i, (icon, id)) in items.iter().enumerate() {
                let br = Rect::from_min_size(pos2(gr.left() + 6.0 + i as f32 * 52.0, top), vec2(48.0, 48.0));
                let r = widgets::pointer(ui.interact(br, egui::Id::new(("pl-top", id)), Sense::click()));
                let (h, _) = widgets::anim(ui, &r);
                if h > 0.0 {
                    p.circle_filled(br.center(), 22.0, white(0.1 * h));
                }
                icons::draw(&p, *icon, br.center(), 20.0, TEXT);
                if r.clicked() {
                    match *id {
                        "pip" => {
                            let m = !self.mini;
                            self.set_mini(ui.ctx(), m);
                        }
                        "vol" => {
                            if let Some(mp) = self.mpv(engine) {
                                mp.set_flag("mute", !self.muted);
                            }
                            self.volume_flash = now;
                        }
                        _ => self.toggle_fullscreen(ui.ctx()),
                    }
                }
                if r.hovered() && *id == "vol" {
                    let s = ui.input(|i| i.smooth_scroll_delta.y);
                    if s.abs() > 0.5 {
                        let v = (self.volume + s as f64 * 0.05).clamp(0.0, 150.0);
                        if let Some(mp) = self.mpv(engine) {
                            mp.set_double("volume", v);
                        }
                        self.volume_flash = now;
                    }
                }
            }
        }

        // Centre transport (hidden while the tracks menu or scrubbing is up, as in the design).
        if self.menu == Menu::None && self.scrub.is_none() && !self.mini {
            let c = screen.center();
            let gap = (screen.width() * 0.05).clamp(20.0, 64.0);
            let pr = Rect::from_center_size(c, vec2(88.0, 88.0));
            self.glass_bg(&p, engine, screen, pr, 44.0, glass());
            let r = widgets::pointer(ui.interact(pr, egui::Id::new("pl-play"), Sense::click()));
            let (h, pr_) = widgets::anim(ui, &r);
            let s = 1.0 + 0.03 * h - 0.06 * pr_;
            if h > 0.0 {
                p.circle_filled(c, 44.0 * s, white(0.08 * h));
            }
            if self.paused {
                icons::draw(&p, Icon::PlayBig, c + vec2(2.0, 0.0), 34.0 * s, Color32::WHITE);
            } else {
                icons::draw(&p, Icon::Pause, c, 34.0 * s, Color32::WHITE);
            }
            if r.clicked() {
                self.toggle_pause(engine);
            }
            let skip = cfg.prefs.skip_secs as f64;
            for (dx, icon, d, id) in [(-1.0, Icon::Rewind, -skip, "rw"), (1.0, Icon::Forward, skip, "ff")] {
                let cc = c + vec2(dx * (44.0 + gap + 32.0), 0.0);
                let br = Rect::from_center_size(cc, vec2(64.0, 64.0));
                let r = widgets::pointer(ui.interact(br, egui::Id::new(("pl-skip", id)), Sense::click()));
                let (h, _) = widgets::anim(ui, &r);
                icons::draw(&p, icon, cc, 40.0 * (1.0 + 0.05 * h), TEXT);
                draw_text_aligned(&p, cc + vec2(0.0, 1.0), egui::Align2::CENTER_CENTER, &format!("{}", skip as i64), Ts::new(11.0, W::Bold, TEXT).track(0.0), 30.0);
                if r.clicked() {
                    self.seek_rel(engine, d);
                }
            }
        }

        // Footer.
        let bottom = screen.bottom() - 28.0;
        let times_h = 18.0;
        let bar_y = bottom - times_h - 14.0 - 6.0;
        let scrubbing_now = self.scrub.is_some();
        let bar_h = if scrubbing_now { 10.0 } else { 6.0 };
        let bar = Rect::from_min_size(pos2(screen.left() + pad, bar_y + 3.0 - bar_h / 2.0), vec2(screen.width() - pad * 2.0, bar_h));
        let hit = bar.expand2(vec2(0.0, 12.0));
        let br = ui.interact(hit, egui::Id::new("pl-bar"), Sense::click_and_drag());
        let frac_at = |x: f32| ((x - bar.left()) / bar.width()).clamp(0.0, 1.0);
        let hover_frac = br.hover_pos().map(|q| frac_at(q.x));
        if br.dragged() || br.drag_started() {
            if let Some(q) = br.interact_pointer_pos() {
                self.scrub = Some(frac_at(q.x));
            }
        }
        if br.drag_stopped() || br.clicked() {
            let f = br.interact_pointer_pos().map(|q| frac_at(q.x)).or(self.scrub);
            if let Some(f) = f {
                let t = f as f64 * self.dur;
                self.seek_abs(engine, t);
            }
            self.scrub = None;
        }
        if br.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let played = if self.dur > 0.0 { (self.pos / self.dur) as f32 } else { 0.0 };
        let buffered = if self.dur > 0.0 { ((self.pos + self.cache_ahead) / self.dur) as f32 } else { 0.0 };
        p.rect_filled(bar, cr(bar_h / 2.0), white(0.3));
        let mut b2 = bar;
        b2.set_width(bar.width() * buffered.clamp(0.0, 1.0));
        p.rect_filled(b2, cr(bar_h / 2.0), white(0.22));
        if let Some(f) = self.scrub.or(if br.hovered() { None } else { None }) {
            let mut pl = bar;
            pl.set_width(bar.width() * played.clamp(0.0, 1.0));
            p.rect_filled(pl, cr(bar_h / 2.0), white(0.55));
            let mut sc = bar;
            sc.set_width(bar.width() * f);
            p.rect_filled(sc, cr(bar_h / 2.0), Color32::WHITE);
            p.circle_filled(pos2(bar.left() + bar.width() * f, bar.center().y), 10.0, Color32::WHITE);
        } else {
            let mut pl = bar;
            pl.set_width(bar.width() * played.clamp(0.0, 1.0));
            p.rect_filled(pl, cr(bar_h / 2.0), Color32::WHITE);
            if br.hovered() {
                p.circle_filled(pos2(pl.right(), bar.center().y), 7.0, Color32::WHITE);
            }
        }
        // Chapter ticks.
        if self.dur > 0.0 {
            for c in self.item.chapters.iter().skip(1) {
                let f = (c.start_position_ticks as f64 / TICKS_PER_SEC / self.dur) as f32;
                if f > 0.0 && f < 1.0 {
                    let x = bar.left() + bar.width() * f;
                    p.vline(x, bar.y_range(), egui::Stroke::new(2.0, black(0.5)));
                }
            }
        }
        // Scrub preview (trickplay) above the bar.
        if let Some(f) = self.scrub.or(hover_frac) {
            let t = f as f64 * self.dur;
            let top = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("pl-preview")));
            self.preview(ui, &top, images, bar, f, t);
        }
        // Times.
        let ty = bar_y + 6.0 + 14.0;
        let shown_pos = self.scrub.map(|f| f as f64 * self.dur).unwrap_or(self.pos);
        let ts = Ts::new(13.0, W::Medium, TEXT_HI).track(0.0);
        draw_text(&p, pos2(bar.left(), ty), &jf::fmt_clock(shown_pos), ts, 200.0, 1);
        draw_text_aligned(&p, pos2(bar.right(), ty), egui::Align2::RIGHT_TOP, &format!("−{}", jf::fmt_clock((self.dur - shown_pos).max(0.0))), ts, 200.0);

        // Title block + chips, above the bar.
        // While scrubbing, the title row moves up to make room for the preview (design: 132px).
        let lift = ui.ctx().animate_bool_with_time(egui::Id::new("pl-scrub-lift"), scrubbing_now, 0.15) * 132.0;
        let row_bottom = bar_y - 14.0 - lift;
        let chapter = self.chapter_at(self.pos).and_then(|(i, c)| {
            let n = c.name.clone().unwrap_or_default();
            if n.is_empty() || n.starts_with("Chapter") { Some(format!("Chapter {}", i + 1)) } else { Some(format!("Chapter {} · {}", i + 1, n)) }
        });
        let (kicker, title) = if self.item.is_episode() {
            (
                Some(format!("{} · {}", self.item.series_name.clone().unwrap_or_default(), self.item.episode_code().unwrap_or_default())),
                self.item.name.clone(),
            )
        } else {
            (chapter, self.item.name.clone())
        };
        // Chip labels first, so we know whether they fit beside the title.
        let sub = self.tracks.iter().find(|t| t.kind == "sub" && t.selected).map(|t| self.sub_label(t)).unwrap_or_else(|| "Off".into());
        let aud = self.tracks.iter().find(|t| t.kind == "audio" && t.selected).map(|t| self.audio_short(t)).unwrap_or_else(|| "Audio".into());
        let speed = if (self.speed - 1.0).abs() < 0.01 { "1×".to_string() } else { format!("{}×", trim_float(self.speed)) };
        let quality = format!("{} · {}", self.res_label(), if self.direct { "Direct play" } else { "Converting" });
        let chips: [(Option<Icon>, String); 4] = [(Some(Icon::Subtitles), sub), (Some(Icon::AudioWave), aud), (None, speed), (None, quality)];
        let chip_ws: Vec<f32> = chips.iter().map(|(ic, l)| text_width(ui.ctx(), l, BODY_MED) + 32.0 + if ic.is_some() { 26.0 } else { 0.0 }).collect();
        let chips_w: f32 = chip_ws.iter().sum::<f32>() + 8.0 * 3.0;
        let tg = galley1(ui.ctx(), &title, Ts::new(28.0, W::Bold, TEXT).track(-0.035).lh(1.1), bar.width());
        let crowded = tg.size().x + 24.0 + chips_w > bar.width();
        let tg = if crowded { tg } else { galley1(ui.ctx(), &title, Ts::new(28.0, W::Bold, TEXT).track(-0.035).lh(1.1), bar.width() - chips_w - 24.0) };
        let title_top = row_bottom - tg.size().y;
        p.galley(pos2(bar.left(), title_top), tg, TEXT);
        let kicker_top = title_top - 20.0;
        if let Some(k) = kicker {
            draw_text(&p, pos2(bar.left(), kicker_top), &k, CAPTION_SEMI, bar.width(), 1);
        }

        let chip_h = 44.0;
        let chip_y = if crowded { kicker_top - 14.0 - chip_h } else { row_bottom - chip_h };
        if self.menu == Menu::Tracks {
            let label = "Audio and subtitles";
            let w = text_width(ui.ctx(), label, BODY_SEMI) + 16.0 * 2.0 + 26.0;
            let r = Rect::from_min_size(pos2(bar.right() - w, chip_y), vec2(w, chip_h));
            let resp = widgets::pointer(ui.interact(r, egui::Id::new("pl-menu-btn"), Sense::click()));
            fill(&p, r, 22.0, TEXT);
            icons::draw(&p, Icon::Subtitles, pos2(r.left() + 16.0 + 9.0, r.center().y), 18.0, Color32::BLACK);
            draw_text_aligned(&p, pos2(r.left() + 16.0 + 26.0, r.center().y), egui::Align2::LEFT_CENTER, label, BODY_SEMI.color(Color32::BLACK), w);
            if resp.clicked() {
                self.menu = Menu::None;
            }
            self.tracks_menu(ui, engine, cfg, screen, pad, chip_y - 24.0);
        } else if !self.mini {
            let mut x = bar.right();
            for (i, (icon, label)) in chips.iter().enumerate().rev() {
                let w = chip_ws[i];
                x -= w;
                let r = Rect::from_min_size(pos2(x, chip_y), vec2(w, chip_h));
                self.glass_bg(&p, engine, screen, r, 22.0, glass());
                let resp = widgets::pointer(ui.interact(r, egui::Id::new(("pl-chip", i)), Sense::click()));
                let (h, _) = widgets::anim(ui, &resp);
                if h > 0.0 {
                    fill(&p, r, 22.0, white(0.08 * h));
                }
                let mut tx = r.left() + 16.0;
                if let Some(ic) = icon {
                    icons::draw(&p, *ic, pos2(tx + 9.0, r.center().y), 18.0, TEXT);
                    tx += 26.0;
                }
                draw_text_aligned(&p, pos2(tx, r.center().y), egui::Align2::LEFT_CENTER, label, BODY_MED, w);
                if resp.clicked() {
                    if i == 2 {
                        // Speed chip cycles.
                        let next = match self.speed {
                            s if s < 0.9 => 1.0,
                            s if s < 1.1 => 1.25,
                            s if s < 1.3 => 1.5,
                            s if s < 1.6 => 2.0,
                            _ => 0.75,
                        };
                        if let Some(m) = self.mpv(engine) {
                            m.set_double("speed", next);
                        }
                    } else {
                        self.menu = Menu::Tracks;
                    }
                }
                x -= 8.0;
            }
        }
        close
    }

    fn res_label(&self) -> String {
        let v = self.source.as_ref().and_then(|s| s.video());
        let (w, h) = v.map(|v| (v.width.unwrap_or(0), v.height.unwrap_or(0))).unwrap_or((0, 0));
        match (w, h) {
            (w, h) if w >= 3200 || h >= 2000 => "4K".into(),
            (w, h) if w >= 1800 || h >= 1000 => "1080p".into(),
            (w, h) if w >= 1200 || h >= 700 => "720p".into(),
            (0, 0) => "Audio".into(),
            (_, h) => format!("{h}p"),
        }
    }

    /// Jellyfin lists external subtitle files first, shifting every embedded
    /// stream's index by their count; mpv's ff-index counts only embedded streams.
    fn ext_offset(&self) -> i64 {
        self.source.as_ref().map(|s| s.media_streams.iter().filter(|m| m.is_external).count() as i64).unwrap_or(0)
    }

    fn jf_index_of(&self, t: &MTrack) -> Option<i64> {
        self.jf_stream_for(t).map(|s| s.index)
    }

    fn jf_stream_for(&self, t: &MTrack) -> Option<&jf::MediaStream> {
        let src = self.source.as_ref()?;
        if t.external {
            src.subs().find(|s| s.is_external && s.display_title.as_deref() == t.title.as_deref())
        } else {
            let off = self.ext_offset();
            src.media_streams.iter().find(|s| !s.is_external && Some(s.index) == t.ff_index.map(|i| i + off))
        }
    }

    fn sub_label(&self, t: &MTrack) -> String {
        if let Some(s) = self.jf_stream_for(t) {
            return jf::track_label(s);
        }
        let mut n = t.lang.as_deref().map(jf::lang_name).unwrap_or_else(|| t.title.clone().unwrap_or_else(|| format!("Track {}", t.id)));
        if t.hearing_impaired {
            n.push_str(", SDH");
        }
        if t.forced {
            n.push_str(", forced");
        }
        n
    }

    fn audio_short(&self, t: &MTrack) -> String {
        let lang = t.lang.as_deref().map(jf::lang_name).unwrap_or_else(|| "Audio".into());
        let ch = t.channels.or_else(|| self.jf_stream_for(t).and_then(|s| s.channels)).unwrap_or(0);
        match ch {
            6 => format!("{lang} 5.1"),
            8 => format!("{lang} 7.1"),
            _ => lang,
        }
    }

    fn audio_desc(&self, t: &MTrack) -> String {
        if let Some(s) = self.jf_stream_for(t) {
            return jf::audio_desc(s);
        }
        let ch = match t.channels.unwrap_or(0) {
            1 => " mono",
            2 => " stereo",
            6 => " 5.1",
            8 => " 7.1",
            _ => "",
        };
        format!("{}{}", t.codec.clone().unwrap_or_default().to_ascii_uppercase(), ch)
    }

    fn tracks_menu(&mut self, ui: &mut Ui, engine: &Engine, cfg: &mut Config, screen: Rect, pad: f32, bottom: f32) {
        let audio: Vec<MTrack> = self.tracks.iter().filter(|t| t.kind == "audio").cloned().collect();
        let subs: Vec<MTrack> = self.tracks.iter().filter(|t| t.kind == "sub").cloned().collect();
        let rows = audio.len().max(subs.len() + 1 + 1).max(5) as f32;
        let w = 720.0f32.min(screen.width() - pad * 2.0);
        let h = 16.0 * 2.0 + 30.0 + rows * 48.0 + 13.0;
        let r = Rect::from_min_size(pos2(screen.right() - pad - w, (bottom - h).max(screen.top() + 90.0)), vec2(w, h));
        let p = ui.painter().clone();
        shadow(&p, r, 22.0, 24.0, 60.0, 0.5);
        self.glass_bg(&p, engine, screen, r, 22.0, rgba(38, 38, 40, 0.78));
        // Swallow clicks on the panel so they don't pause the video.
        let _ = ui.interact(r, egui::Id::new("pl-menu-panel"), Sense::click());
        let col_w = (w - 32.0 - 32.0) / 3.0;
        let col_x = |i: usize| r.left() + 16.0 + i as f32 * (col_w + 16.0);
        let head = |x: f32, s: &str| draw_text(&p, pos2(x + 12.0, r.top() + 16.0 + 4.0), s, Ts::new(13.0, W::Semi, hex(0xC2C2C8)), col_w, 1);
        head(col_x(0), "Audio");
        head(col_x(1), "Subtitles");
        head(col_x(2), "Speed");
        let y0 = r.top() + 16.0 + 30.0;

        let mut row = |ui: &mut Ui, x: f32, y: f32, id: (&str, i64), label: &str, sub: Option<&str>, sel: bool| -> bool {
            let rr = Rect::from_min_size(pos2(x, y), vec2(col_w, 48.0));
            let resp = widgets::pointer(ui.interact(rr, egui::Id::new(("trk", id.0, id.1)), Sense::click()));
            let p = ui.painter();
            if sel {
                fill(p, rr, 10.0, white(0.14));
            } else if resp.hovered() {
                fill(p, rr, 10.0, white(0.07));
            }
            let w = if sel { W::Semi } else { W::Regular };
            match sub {
                Some(s) => {
                    draw_text(p, pos2(rr.left() + 12.0, rr.top() + 6.0), label, Ts::new(15.0, w, TEXT), col_w - 40.0, 1);
                    draw_text(p, pos2(rr.left() + 12.0, rr.top() + 26.0), s, Ts::new(12.0, W::Regular, hex(0xC2C2C8)), col_w - 40.0, 1);
                }
                None => {
                    draw_text_aligned(p, pos2(rr.left() + 12.0, rr.center().y), egui::Align2::LEFT_CENTER, label, Ts::new(15.0, w, TEXT), col_w - 40.0);
                }
            }
            if sel {
                icons::draw(p, Icon::Check, pos2(rr.right() - 20.0, rr.center().y), 16.0, TEXT);
            }
            resp.clicked()
        };

        let m = self.mpv(engine);
        for (i, t) in audio.iter().enumerate() {
            let label = {
                let s = self.jf_stream_for(t).map(jf::track_label);
                s.unwrap_or_else(|| t.lang.as_deref().map(jf::lang_name).unwrap_or_else(|| t.title.clone().unwrap_or_else(|| format!("Track {}", t.id))))
            };
            let desc = self.audio_desc(t);
            if row(ui, col_x(0), y0 + i as f32 * 48.0, ("a", t.id), &label, Some(&desc), t.selected) {
                if let Some(m) = m {
                    m.set_int("aid", t.id);
                }
            }
        }
        if audio.is_empty() {
            draw_text(&p, pos2(col_x(0) + 12.0, y0 + 14.0), "No audio", CAPTION, col_w, 1);
        }
        let none_sel = !subs.iter().any(|t| t.selected);
        if row(ui, col_x(1), y0, ("s", -1), "Off", None, none_sel) {
            if let Some(m) = m {
                m.set_str("sid", "no");
            }
        }
        for (i, t) in subs.iter().enumerate() {
            let label = self.sub_label(t);
            if row(ui, col_x(1), y0 + (i + 1) as f32 * 48.0, ("s", t.id), &label, None, t.selected) {
                if let Some(m) = m {
                    m.set_int("sid", t.id);
                }
            }
        }
        // Delay row.
        let dy = y0 + (subs.len() + 1) as f32 * 48.0;
        p.hline(col_x(1) + 12.0..=col_x(1) + col_w - 12.0, dy + 6.5, egui::Stroke::new(1.0, white(0.14)));
        let dr = Rect::from_min_size(pos2(col_x(1), dy + 13.0), vec2(col_w, 48.0));
        draw_text_aligned(&p, pos2(dr.left() + 12.0, dr.center().y), egui::Align2::LEFT_CENTER, "Delay", BODY, 100.0);
        let minus = Rect::from_center_size(pos2(dr.right() - 4.0 - 22.0 - 48.0 - 44.0, dr.center().y), vec2(44.0, 44.0));
        let plus = Rect::from_center_size(pos2(dr.right() - 4.0 - 22.0, dr.center().y), vec2(44.0, 44.0));
        for (rr, d, s) in [(minus, -0.1, "−"), (plus, 0.1, "+")] {
            let resp = widgets::pointer(ui.interact(rr, egui::Id::new(("delay", s)), Sense::click()));
            if resp.hovered() {
                p.circle_filled(rr.center(), 20.0, white(0.08));
            }
            draw_text_aligned(&p, rr.center(), egui::Align2::CENTER_CENTER, s, Ts::new(20.0, W::Regular, TEXT), 40.0);
            if resp.clicked() {
                if let Some(m) = m {
                    m.set_double("sub-delay", self.sub_delay + d);
                }
            }
        }
        draw_text_aligned(&p, pos2((minus.right() + plus.left()) / 2.0, dr.center().y), egui::Align2::CENTER_CENTER, &format!("{:.1} s", self.sub_delay), BODY.track(0.0), 60.0);

        let speeds = [(0.75, "0.75×"), (1.0, "1× Normal"), (1.25, "1.25×"), (1.5, "1.5×")];
        for (i, (s, label)) in speeds.iter().enumerate() {
            if row(ui, col_x(2), y0 + i as f32 * 48.0, ("sp", i as i64), label, None, (self.speed - s).abs() < 0.01) {
                if let Some(m) = m {
                    m.set_double("speed", *s);
                }
            }
        }
        let qy = y0 + 4.0 * 48.0;
        p.hline(col_x(2) + 12.0..=col_x(2) + col_w - 12.0, qy + 6.5, egui::Stroke::new(1.0, white(0.14)));
        let q = if self.direct { "Original, direct play" } else { "Converted by the server" };
        if row(ui, col_x(2), qy + 13.0, ("q", 0), "Quality", Some(q), false) {
            let _ = cfg;
        }
    }

    fn preview(&self, ui: &Ui, p: &egui::Painter, images: &mut Images, bar: Rect, f: f32, t: f64) {
        let x = (bar.left() + bar.width() * f).clamp(bar.left() + 88.0, bar.right() - 88.0);
        let w = 176.0;
        let h = w * 9.0 / 16.0;
        let label = match self.chapter_at(t) {
            Some((i, _)) if self.item.chapters.len() > 1 => format!("{} · Chapter {}", jf::fmt_clock(t), i + 1),
            _ => jf::fmt_clock(t),
        };
        let label_y = bar.top() - 14.0 - 18.0;
        let src_id = self.source.as_ref().map(|s| s.id.clone()).unwrap_or_default();
        let tp = self.item.trickplay_for(&src_id);
        if let Some((width, info)) = tp {
            let r = Rect::from_min_size(pos2(x - w / 2.0, label_y - 6.0 - h), vec2(w, h));
            let per_tile = (info.tile_width * info.tile_height).max(1);
            let idx = ((t * 1000.0) / info.interval.max(1) as f64).floor() as i64;
            let idx = idx.clamp(0, (info.thumbnail_count - 1).max(0));
            let sheet = idx / per_tile;
            let within = idx % per_tile;
            let (cx, cy) = (within % info.tile_width, within / info.tile_width);
            let url = self.client.trickplay_url(&self.item.id, width, sheet, &src_id);
            shadow(p, r, 10.0, 12.0, 30.0, 0.5);
            if let Some(tex) = images.get(&url) {
                let (tw, th) = (info.tile_width as f32, info.tile_height as f32);
                let uv = Rect::from_min_size(pos2(cx as f32 / tw, cy as f32 / th), vec2(1.0 / tw, 1.0 / th));
                widgets::image_rounded(p, tex.id(), r, uv, 10.0, Color32::WHITE);
            } else {
                fill(p, r, 10.0, SURFACE);
            }
            p.rect_stroke(r.expand(1.0), cr(11.0), egui::Stroke::new(2.0, Color32::WHITE), egui::StrokeKind::Middle);
        }
        let lr = draw_text_aligned(p, pos2(x, label_y), egui::Align2::CENTER_TOP, &label, Ts::new(13.0, W::Semi, TEXT).track(0.0), 300.0);
        let _ = (lr, ui);
    }

    fn upnext_card(&self, ui: &mut Ui, images: &mut Images, screen: Rect, pad: f32, left: f64) -> Option<bool> {
        let n = self.next.as_ref()?;
        let w = 440.0f32.min(screen.width() - pad * 2.0);
        let thumb_h = (w - 32.0) * 9.0 / 16.0;
        let h = 16.0 + thumb_h + 14.0 + 74.0 + 14.0 + 4.0 + 14.0 + 48.0 + 16.0;
        let r = Rect::from_min_size(pos2(screen.right() - pad - w, screen.bottom() - 40.0 - h), vec2(w, h));
        let mut out = None;
        egui::Area::new(egui::Id::new("upnext")).order(egui::Order::Foreground).fixed_pos(r.min).show(ui.ctx(), |ui| {
            let p = ui.painter().clone();
            shadow(&p, r, 22.0, 24.0, 60.0, 0.5);
            glass_fill(&p, r, 22.0, rgba(38, 38, 40, 0.86));
            let _ = ui.allocate_exact_size(r.size(), Sense::click());
            let tr = Rect::from_min_size(pos2(r.left() + 16.0, r.top() + 16.0), vec2(w - 32.0, thumb_h));
            let url = self.client.landscape_url(n, 720);
            widgets::artwork(&p, images, url.as_deref(), &n.id, tr, 12.0);
            let mut y = tr.bottom() + 14.0;
            draw_text(&p, pos2(r.left() + 16.0, y), &format!("Up next in {} seconds", left.ceil() as i64), Ts::new(13.0, W::Semi, hex(0xC2C2C8)), w - 32.0, 1);
            y += 20.0;
            let title = format!("{} · {}", n.episode_code().unwrap_or_default(), n.name);
            draw_text(&p, pos2(r.left() + 16.0, y), &title, Ts::new(20.0, W::Bold, TEXT).track(-0.03), w - 32.0, 1);
            y += 28.0;
            let desc = [n.runtime_secs().map(jf::fmt_runtime), n.overview.clone().filter(|o| !o.trim().is_empty())]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · ");
            draw_text(&p, pos2(r.left() + 16.0, y), &desc, BODY.color(hex(0xC2C2C8)), w - 32.0, 2);
            let py = r.bottom() - 16.0 - 48.0 - 14.0 - 4.0;
            let pr = Rect::from_min_size(pos2(r.left() + 16.0, py), vec2(w - 32.0, 4.0));
            p.rect_filled(pr, cr(2.0), white(0.25));
            let mut f = pr;
            f.set_width(pr.width() * (1.0 - (left / UPNEXT_SECS) as f32).clamp(0.0, 1.0));
            p.rect_filled(f, cr(2.0), Color32::WHITE);
            let bw = (w - 32.0 - 10.0) / 2.0;
            let b1 = Rect::from_min_size(pos2(r.left() + 16.0, r.bottom() - 16.0 - 48.0), vec2(bw, 48.0));
            let b2 = Rect::from_min_size(pos2(b1.right() + 10.0, b1.top()), vec2(bw, 48.0));
            if Btn::primary("Play now").icon(Icon::Play).h(48.0).show_at(ui, b1).clicked() {
                out = Some(true);
            }
            let resp = widgets::pointer(ui.interact(b2, egui::Id::new("upnext-cancel"), Sense::click()));
            let (hh, _) = widgets::anim(ui, &resp);
            fill(&p, b2, 14.0, white(0.16 + 0.08 * hh));
            draw_text_aligned(&p, b2.center(), egui::Align2::CENTER_CENTER, "Cancel", BODY_SEMI.color(TEXT), bw);
            if resp.clicked() {
                out = Some(false);
            }
        });
        // "Watch credits" on the left dismisses too.
        let wr = Rect::from_min_size(pos2(screen.left() + pad, screen.bottom() - 40.0 - 48.0), vec2(144.0, 48.0));
        if wr.right() + 16.0 < r.left() && Btn::new("Watch credits", Kind::Secondary).h(48.0).font(15.0).pad(22.0).show_at(ui, wr).clicked() {
            out = Some(false);
        }
        out
    }

    fn failed_ui(&mut self, ui: &mut Ui, screen: Rect, msg: &str, actions: &mut Vec<Action>) -> bool {
        let w = 340.0;
        let r = Rect::from_center_size(screen.center(), vec2(w, 300.0));
        let p = ui.painter().clone();
        glass_fill(&p, r, 22.0, rgba(14, 14, 16, 0.92));
        let mut close = false;
        ui.scope_builder(egui::UiBuilder::new().max_rect(r.shrink2(vec2(24.0, 28.0))), |ui| {
            let (a, b) = widgets::empty_state(ui, Icon::Warning, DANGER, "This file couldn't be played", &format!("{msg} Trying a converted version usually works."), Some("Play converted"), Some("Media info"));
            if a {
                let mut req = self.req.clone();
                req.transcode = true;
                actions.push(Action::Play(req));
            }
            if b {
                actions.push(Action::MediaInfo(self.item_with_source()));
            }
        });
        // Close button stays available.
        let cr_ = Rect::from_min_size(pos2(screen.left() + 48.0, screen.top() + 24.0), vec2(48.0, 48.0));
        if widgets::icon_button_at(ui, cr_, "pl-fail-close", Icon::Close, Kind::Glass, false).clicked() {
            close = true;
        }
        close
    }
}

/// True for loopback, private (RFC 1918 / ULA / link-local) and .local hosts.
fn is_local_url(url: &str) -> bool {
    let host = url.split("://").nth(1).unwrap_or(url).split('/').next().unwrap_or("");
    let host = if host.starts_with('[') { host.trim_start_matches('[').split(']').next().unwrap_or("") } else { host.rsplit_once(':').map(|(h, _)| h).unwrap_or(host) };
    if host == "localhost" || host.ends_with(".local") || host.ends_with(".lan") || host.ends_with(".home.arpa") {
        return true;
    }
    match host.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(a)) => a.is_private() || a.is_loopback() || a.is_link_local(),
        Ok(std::net::IpAddr::V6(a)) => a.is_loopback() || (a.segments()[0] & 0xfe00) == 0xfc00 || (a.segments()[0] & 0xffc0) == 0xfe80,
        // A bare hostname without a dot is almost always on the LAN.
        Err(_) => !host.contains('.'),
    }
}

fn trim_float(x: f64) -> String {
    let s = format!("{x:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

impl Btn<'_> {
    fn font(mut self, f: f32) -> Self {
        self.font = f;
        self
    }
}

/// Intro/outro segments from the server, plus any the server lacks that can be
/// read off chapter names ("Opening", "Intro", "Credits", "Ending", …). Jellyfin
/// only reports segments when a plugin such as Intro Skipper detects them, but
/// many files mark these parts with named chapters.
fn with_chapter_segments(mut segments: Vec<jf::MediaSegment>, chapters: &[jf::Chapter], runtime_ticks: Option<i64>) -> Vec<jf::MediaSegment> {
    for (i, ch) in chapters.iter().enumerate() {
        let Some(kind) = ch.name.as_deref().and_then(chapter_kind) else { continue };
        if segments.iter().any(|s| s.kind == kind) {
            continue;
        }
        let end = match chapters.get(i + 1) {
            Some(n) => n.start_position_ticks,
            None => match runtime_ticks {
                Some(rt) => rt,
                None => continue,
            },
        };
        if end > ch.start_position_ticks {
            segments.push(jf::MediaSegment { kind: kind.into(), start_ticks: ch.start_position_ticks, end_ticks: end });
        }
    }
    segments
}

fn chapter_kind(name: &str) -> Option<&'static str> {
    let n = name.trim().to_lowercase();
    let n = n.trim_matches(|c: char| !c.is_alphanumeric());
    let is = |words: &[&str]| words.iter().any(|w| n == *w || n.starts_with(&format!("{w} ")));
    if is(&["intro", "opening", "op", "opening credits", "opening theme", "title sequence", "main title", "main titles"]) {
        Some("Intro")
    } else if is(&["outro", "credits", "end credits", "ending", "ed", "closing credits", "end titles", "ending credits", "ending theme"]) {
        Some("Outro")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ch(secs: i64, name: &str) -> jf::Chapter {
        jf::Chapter { start_position_ticks: secs * 10_000_000, name: Some(name.into()), image_tag: None }
    }

    #[test]
    fn chapter_names() {
        for n in ["Intro", "OP", "Opening", "opening credits", "Opening (Theme)", "OP 2"] {
            assert_eq!(chapter_kind(n), Some("Intro"), "{n}");
        }
        for n in ["Credits", "ED", "Ending", "End Credits", "Outro"] {
            assert_eq!(chapter_kind(n), Some("Outro"), "{n}");
        }
        for n in ["Chapter 1", "Prologue", "Opportunity", "Edge", "Episode", "Introduction to Part B"] {
            assert_eq!(chapter_kind(n), None, "{n}");
        }
    }

    #[test]
    fn segments_from_chapters() {
        let chapters = [ch(0, "Prologue"), ch(90, "Opening"), ch(180, "Part A"), ch(1300, "Ending"), ch(1390, "Preview")];
        let s = with_chapter_segments(vec![], &chapters, Some(1420 * 10_000_000));
        assert_eq!(s.len(), 2);
        assert_eq!((s[0].kind.as_str(), s[0].start_ticks, s[0].end_ticks), ("Intro", 900_000_000, 1_800_000_000));
        assert_eq!((s[1].kind.as_str(), s[1].start_ticks, s[1].end_ticks), ("Outro", 13_000_000_000, 13_900_000_000));
    }

    #[test]
    fn server_segments_win() {
        let server = vec![jf::MediaSegment { kind: "Intro".into(), start_ticks: 5, end_ticks: 6 }];
        let s = with_chapter_segments(server, &[ch(90, "Opening"), ch(180, "Part A"), ch(1300, "Credits")], Some(1400 * 10_000_000));
        assert_eq!(s.iter().filter(|x| x.kind == "Intro").count(), 1);
        assert_eq!(s[0].start_ticks, 5);
        assert_eq!(s[1].kind, "Outro");
        assert_eq!(s[1].end_ticks, 14_000_000_000);
    }
}
