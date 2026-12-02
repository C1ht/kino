//! Settings (design 14): a section nav on the left, grouped cards on the right.
//! Every change is saved immediately.

use crate::app::{Action, Cx, Screen, Tab};
use crate::config::{Hwdec, SubMode, SubSize};
use crate::jf;
use crate::ui::chrome;
use crate::ui::theme::*;
use crate::ui::widgets::{self, Btn, Kind, MenuItem};
use eframe::egui::{self, Align, Color32, Layout, Rect, Sense, Ui, pos2, vec2};

const SECTIONS: [&str; 7] = ["Playback", "Audio and subtitles", "Home screen", "Appearance", "Server and account", "Keyboard shortcuts", "About"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Sel {
    Quality,
    Remote,
    Hwdec,
    Audio,
    Subs,
}

const QUALITY: [(&str, i64); 5] = [("Original, direct play", 0), ("40 Mbps", 40_000_000), ("20 Mbps", 20_000_000), ("10 Mbps", 10_000_000), ("4 Mbps", 4_000_000)];
const REMOTE: [(&str, i64); 5] =
    [("Same as at home", 0), ("1080p, 20 Mbps", 20_000_000), ("1080p, 8 Mbps", 8_000_000), ("720p, 4 Mbps", 4_000_000), ("480p, 1.5 Mbps", 1_500_000)];
const HWDEC: [(&str, Hwdec); 3] = [("Auto, works on every GPU", Hwdec::AutoCopy), ("Zero-copy, fastest", Hwdec::Auto), ("Off, decode on the CPU", Hwdec::Off)];
const LANGS: [&str; 12] = ["eng", "spa", "fre", "ger", "ita", "por", "dan", "swe", "dut", "jpn", "kor", "chi"];

pub struct Settings {
    open: Option<(Sel, Rect)>,
    scroll_to: Option<usize>,
    section_tops: [f32; 7],
}

impl Settings {
    pub fn new(_cx: &mut Cx) -> Self {
        Settings { open: None, scroll_to: None, section_tops: [f32::MAX; 7] }
    }
}

fn sub_label(mode: SubMode, lang: &str) -> String {
    match mode {
        SubMode::Off => "Off".into(),
        SubMode::WhenNeeded => format!("{}, when needed", jf::lang_name(lang)),
        SubMode::Always => format!("{}, always", jf::lang_name(lang)),
    }
}

/// One settings row: title (+ optional caption) on the left, control on the right.
fn row(ui: &mut Ui, w: f32, first: bool, title: &str, sub: Option<&str>, right: impl FnOnce(&mut Ui)) -> Rect {
    let ctx = ui.ctx().clone();
    let tw = w - 36.0 - 200.0;
    let sub_g = sub.map(|s| galley(&ctx, s, CAPTION, tw.max(160.0), 3));
    let h = (16.0 + 20.0 + sub_g.as_ref().map(|g| g.size().y).unwrap_or(0.0) + 12.0).max(64.0);
    let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let p = ui.painter().clone();
    if !first {
        hairline(&p, r.left(), r.right(), r.top());
    }
    let block = 20.0 + sub_g.as_ref().map(|g| g.size().y).unwrap_or(0.0);
    let ty = r.center().y - block / 2.0;
    draw_text(&p, pos2(r.left() + 18.0, ty), title, BODY_MED, tw.max(160.0), 1);
    if let Some(g) = sub_g {
        p.galley(pos2(r.left() + 18.0, ty + 20.0), g, TEXT2);
    }
    let cr_ = Rect::from_min_max(pos2(r.left() + 18.0, r.top()), pos2(r.right() - 18.0, r.bottom()));
    ui.scope_builder(egui::UiBuilder::new().max_rect(cr_).layout(Layout::right_to_left(Align::Center)), right);
    r
}

/// Card background behind rows painted after it.
fn card<R>(ui: &mut Ui, w: f32, body: impl FnOnce(&mut Ui) -> R) -> R {
    let idx = ui.painter().add(egui::Shape::Noop);
    let top = ui.cursor().top();
    let left = ui.cursor().left();
    let out = ui.vertical(|ui| {
        ui.set_width(w);
        body(ui)
    });
    let r = Rect::from_min_max(pos2(left, top), pos2(left + w, out.response.rect.bottom()));
    ui.painter().set(idx, egui::epaint::RectShape::filled(r, cr(16.0), SURFACE));
    out.inner
}

impl Settings {
    fn heading(&mut self, ui: &mut Ui, i: usize) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
        draw_text(ui.painter(), pos2(r.left() + 4.0, r.top()), SECTIONS[i], SHELF, r.width(), 1);
        self.section_tops[i] = r.top();
        if self.scroll_to == Some(i) {
            self.scroll_to = None;
            ui.scroll_to_rect(r.translate(vec2(0.0, -24.0)), Some(Align::TOP));
        }
        ui.add_space(10.0);
    }

    fn select(&mut self, ui: &mut Ui, which: Sel, label: &str) {
        let resp = widgets::select_button(ui, label);
        if resp.clicked() {
            self.open = if self.open.map(|o| o.0) == Some(which) { None } else { Some((which, resp.rect)) };
        }
        if let Some((s, _)) = &mut self.open {
            if *s == which {
                self.open = Some((which, resp.rect));
            }
        }
    }

    fn body(&mut self, ui: &mut Ui, cx: &mut Cx, w: f32) {
        let mut changed = false;

        // Playback
        self.heading(ui, 0);
        card(ui, w, |ui| {
            let q = QUALITY.iter().find(|q| q.1 == cx.cfg.prefs.max_bitrate).map(|q| q.0.to_string()).unwrap_or_else(|| jf::fmt_bitrate(cx.cfg.prefs.max_bitrate));
            row(ui, w, true, "Quality", Some("Plays the original file whenever this device can."), |ui| self.select(ui, Sel::Quality, &q));
            let rq = REMOTE.iter().find(|q| q.1 == cx.cfg.prefs.remote_bitrate).map(|q| q.0.to_string()).unwrap_or_else(|| jf::fmt_bitrate(cx.cfg.prefs.remote_bitrate));
            row(ui, w, false, "Away from home", Some("Limit used when you are not on the server's network."), |ui| self.select(ui, Sel::Remote, &rq));
            row(ui, w, false, "Play next episode automatically", None, |ui| changed |= widgets::toggle(ui, &mut cx.cfg.prefs.play_next).clicked());
            row(ui, w, false, "Skip intros automatically", Some("Otherwise a Skip intro button appears."), |ui| changed |= widgets::toggle(ui, &mut cx.cfg.prefs.skip_intro).clicked());
            row(ui, w, false, "Skip buttons", None, |ui| {
                let opts = [5u32, 10, 30];
                let cur = opts.iter().position(|v| *v == cx.cfg.prefs.skip_secs).unwrap_or(1);
                if let Some(i) = widgets::segmented(ui, &["5 s", "10 s", "30 s"], cur) {
                    cx.cfg.prefs.skip_secs = opts[i];
                    changed = true;
                }
            });
            let hw = HWDEC.iter().find(|h| h.1 == cx.cfg.prefs.hwdec).map(|h| h.0).unwrap_or("Auto");
            row(ui, w, false, "Hardware decoding", Some("Applies to the next video. Zero-copy needs the GPU that draws the window to also decode."), |ui| self.select(ui, Sel::Hwdec, hw));
        });
        ui.add_space(32.0);

        // Audio and subtitles
        self.heading(ui, 1);
        card(ui, w, |ui| {
            let a = if cx.cfg.prefs.audio_lang.is_empty() { "Original language".to_string() } else { jf::lang_name(&cx.cfg.prefs.audio_lang) };
            row(ui, w, true, "Preferred audio language", None, |ui| self.select(ui, Sel::Audio, &a));
            let s = sub_label(cx.cfg.prefs.sub_mode, &cx.cfg.prefs.sub_lang);
            let note = match cx.cfg.prefs.sub_mode {
                SubMode::WhenNeeded => Some("Shown when the audio is not in your language."),
                SubMode::Always => Some("Shown whenever the file has them."),
                SubMode::Off => None,
            };
            row(ui, w, false, "Subtitles", note, |ui| self.select(ui, Sel::Subs, &s));
            row(ui, w, false, "Subtitle size", None, |ui| {
                let cur = match cx.cfg.prefs.sub_size {
                    SubSize::Small => 0,
                    SubSize::Medium => 1,
                    SubSize::Large => 2,
                };
                if let Some(i) = widgets::segmented(ui, &["Small", "Medium", "Large"], cur) {
                    cx.cfg.prefs.sub_size = [SubSize::Small, SubSize::Medium, SubSize::Large][i];
                    changed = true;
                }
            });
            // Live preview.
            let ph = ((w - 36.0) * 5.0 / 16.0).min(260.0);
            let (r, _) = ui.allocate_exact_size(vec2(w, ph + 36.0), Sense::hover());
            let p = ui.painter().clone();
            hairline(&p, r.left(), r.right(), r.top());
            let pr = Rect::from_min_size(pos2(r.left() + 18.0, r.top() + 18.0), vec2(w - 36.0, ph));
            vgradient(&p, pr, 12.0, &Stops(vec![(0.0, hex(0x3A4E7A)), (0.7, hex(0xC7785A)), (1.0, hex(0x2B1A14))]));
            let scale = match cx.cfg.prefs.sub_size {
                SubSize::Small => 0.8,
                SubSize::Medium => 1.0,
                SubSize::Large => 1.3,
            };
            let ts = Ts::new(24.0 * scale, W::Semi, Color32::WHITE).track(0.0);
            let text = "You've driven this road before.";
            let anchor = pos2(pr.center().x, pr.bottom() - 18.0);
            for (dx, dy, a) in [(0.0, 1.0, 0.9), (-1.0, 0.0, 0.5), (1.0, 0.0, 0.5), (0.0, -1.0, 0.4), (0.0, 2.0, 0.4)] {
                draw_text_aligned(&p, anchor + vec2(dx, dy), egui::Align2::CENTER_BOTTOM, text, ts.color(black(a)), pr.width() - 36.0);
            }
            draw_text_aligned(&p, anchor, egui::Align2::CENTER_BOTTOM, text, ts, pr.width() - 36.0);
        });
        ui.add_space(32.0);

        // Home screen
        self.heading(ui, 2);
        card(ui, w, |ui| {
            row(ui, w, true, "Continue watching", Some("Films and episodes you've started, and what's next."), |ui| changed |= widgets::toggle(ui, &mut cx.cfg.prefs.show_continue).clicked());
            row(ui, w, false, "Recently added", Some("The newest titles in each library."), |ui| changed |= widgets::toggle(ui, &mut cx.cfg.prefs.show_latest).clicked());
        });
        ui.add_space(32.0);

        // Appearance
        self.heading(ui, 3);
        card(ui, w, |ui| {
            row(ui, w, true, "Libraries open in", Some("Press V in a library to switch."), |ui| {
                let cur = if cx.cfg.prefs.list_view { 1 } else { 0 };
                if let Some(i) = widgets::segmented(ui, &["Grid", "List"], cur) {
                    cx.cfg.prefs.list_view = i == 1;
                    changed = true;
                }
            });
        });
        ui.add_space(32.0);

        // Server and account
        self.heading(ui, 4);
        card(ui, w, |ui| {
            let server = cx.cfg.server().map(|s| s.name.clone()).unwrap_or_else(|| "No server".into());
            let user = cx.user.map(|u| u.name.clone()).or_else(|| cx.cfg.server().and_then(|s| s.last_user.as_ref().and_then(|id| s.users.iter().find(|u| &u.id == id)).map(|u| u.name.clone()))).unwrap_or_default();
            let (r, _) = ui.allocate_exact_size(vec2(w, 64.0), Sense::hover());
            let p = ui.painter().clone();
            p.circle_filled(pos2(r.left() + 23.0, r.center().y), 5.0, POSITIVE);
            draw_text(&p, pos2(r.left() + 40.0, r.center().y - 20.0), &server, BODY_MED, w - 220.0, 1);
            draw_text(&p, pos2(r.left() + 40.0, r.center().y + 1.0), &format!("Connected · signed in as {user}"), CAPTION, w - 220.0, 1);
            let label = "Change server";
            let bw = Btn::new(label, Kind::Secondary).small().measure(ui.ctx()).x;
            let br = Rect::from_min_size(pos2(r.right() - 18.0 - bw, r.center().y - 22.0), vec2(bw, 44.0));
            if Btn::new(label, Kind::Secondary).small().show_at(ui, br).clicked() {
                cx.act(Action::ChangeServer);
            }
            let (r2, resp) = ui.allocate_exact_size(vec2(w, 64.0), Sense::hover());
            let _ = resp;
            hairline(&p, r2.left(), r2.right(), r2.top());
            let sw = text_width(ui.ctx(), "Switch user", BODY_MED);
            let sr = Rect::from_min_size(pos2(r2.left() + 8.0, r2.center().y - 22.0), vec2(sw + 20.0, 44.0));
            let s = widgets::pointer(ui.interact(sr, ui.scope_id().with("switch-user"), Sense::click()));
            widgets::row_bg(ui, &s, sr, 10.0);
            draw_text_aligned(&p, pos2(r2.left() + 18.0, r2.center().y), egui::Align2::LEFT_CENTER, "Switch user", BODY_MED, sw + 4.0);
            if s.clicked() {
                cx.act(Action::SwitchUser);
            }
            let ow = Btn::new("Sign out", Kind::Danger).small().measure(ui.ctx()).x;
            let or_ = Rect::from_min_size(pos2(r2.right() - 18.0 - ow + 14.0, r2.center().y - 22.0), vec2(ow, 44.0));
            if Btn::new("Sign out", Kind::Danger).small().show_at(ui, or_).clicked() {
                cx.act(Action::SignOut);
            }
        });
        ui.add_space(32.0);

        // Keyboard shortcuts
        self.heading(ui, 5);
        card(ui, w, |ui| {
            row(ui, w, true, "Keyboard shortcuts", Some("Press ? anywhere to see them."), |ui| {
                if Btn::new("Show all", Kind::Secondary).small().show(ui).clicked() {
                    cx.act(Action::Shortcuts);
                }
            });
        });
        ui.add_space(32.0);

        // About
        self.heading(ui, 6);
        card(ui, w, |ui| {
            let ver = format!("Version {}", env!("CARGO_PKG_VERSION"));
            row(ui, w, true, "Kino", Some(&ver), |_| {});
            row(ui, w, false, "Playback engine", Some("libmpv with FFmpeg. Plays almost every video, audio and subtitle format directly, without the server converting."), |_| {});
            let dev = format!("{} · {}", crate::config::device_name(), cx.cfg.device_id.get(..8).unwrap_or(""));
            row(ui, w, false, "This device", Some(&dev), |_| {});
            row(ui, w, false, "Typeface", Some("Inter, by The Inter Project Authors. SIL Open Font License 1.1."), |_| {});
        });

        if changed {
            cx.cfg.save();
        }
    }

    fn popup(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let Some((which, anchor)) = self.open else { return };
        let prefs = &cx.cfg.prefs;
        let (labels, checked): (Vec<String>, Vec<bool>) = match which {
            Sel::Quality => QUALITY.iter().map(|q| (q.0.to_string(), q.1 == prefs.max_bitrate)).unzip(),
            Sel::Remote => REMOTE.iter().map(|q| (q.0.to_string(), q.1 == prefs.remote_bitrate)).unzip(),
            Sel::Hwdec => HWDEC.iter().map(|h| (h.0.to_string(), h.1 == prefs.hwdec)).unzip(),
            Sel::Audio => std::iter::once(("Original language".to_string(), prefs.audio_lang.is_empty()))
                .chain(LANGS.iter().map(|l| (jf::lang_name(l), prefs.audio_lang == *l)))
                .unzip(),
            Sel::Subs => {
                let mut v = vec![("Off".to_string(), prefs.sub_mode == SubMode::Off)];
                for l in LANGS {
                    v.push((sub_label(SubMode::WhenNeeded, l), prefs.sub_mode == SubMode::WhenNeeded && prefs.sub_lang == l));
                    if l == "eng" {
                        v.push((sub_label(SubMode::Always, l), prefs.sub_mode == SubMode::Always && prefs.sub_lang == l));
                    }
                }
                if prefs.sub_mode == SubMode::Always && prefs.sub_lang != "eng" {
                    v.push((sub_label(SubMode::Always, &prefs.sub_lang), true));
                }
                v.into_iter().unzip()
            }
        };
        let items: Vec<MenuItem> = labels.iter().zip(&checked).map(|(l, c)| MenuItem::Item(l.as_str(), *c, None)).collect();
        let width = 280.0f32.max(anchor.width());
        let screen = ui.ctx().content_rect();
        let h = 12.0 + items.len() as f32 * 44.0;
        let mut y = anchor.bottom() + 6.0;
        if y + h > screen.bottom() - 8.0 {
            y = (anchor.top() - 6.0 - h).max(screen.top() + 8.0);
        }
        let x = (anchor.right() - width).max(screen.left() + 8.0);
        let (rect, clicked) = widgets::menu(ui, ("settings-menu", which as u8), pos2(x, y), width, &items);
        if let Some(i) = clicked {
            let p = &mut cx.cfg.prefs;
            match which {
                Sel::Quality => p.max_bitrate = QUALITY[i].1,
                Sel::Remote => p.remote_bitrate = REMOTE[i].1,
                Sel::Hwdec => p.hwdec = HWDEC[i].1,
                Sel::Audio => p.audio_lang = if i == 0 { String::new() } else { LANGS[i - 1].to_string() },
                Sel::Subs => {
                    let label = &labels[i];
                    if i == 0 {
                        p.sub_mode = SubMode::Off;
                    } else {
                        let (mode, lang) = LANGS
                            .iter()
                            .flat_map(|l| [(SubMode::WhenNeeded, *l), (SubMode::Always, *l)])
                            .find(|(m, l)| &sub_label(*m, l) == label)
                            .unwrap_or((p.sub_mode, "eng"));
                        p.sub_mode = mode;
                        p.sub_lang = lang.to_string();
                    }
                }
            }
            cx.cfg.save();
            self.open = None;
        } else if widgets::dismissed(ui, rect, Some(anchor)) {
            self.open = None;
        }
    }
}

impl Screen for Settings {
    fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        chrome::page(ui, cx, "settings", Tab::Settings, false, |ui, cx, pad| {
            let full = ui.available_width();
            let cw = (full - pad * 2.0).min(1120.0);
            let x0 = ui.max_rect().left() + (full - cw) / 2.0;
            let show_nav = cw >= 760.0;
            let nav_w = if show_nav { 200.0 } else { 0.0 };
            let gap = if show_nav { 56.0 } else { 0.0 };
            let main_w = cw - nav_w - gap;
            ui.add_space(24.0);
            let top = ui.cursor().top();
            let main_x = x0 + nav_w + gap;

            // Main column.
            ui.horizontal_top(|ui| {
                ui.add_space(main_x - ui.max_rect().left());
                ui.vertical(|ui| {
                    ui.set_width(main_w);
                    if !show_nav {
                        let (r, _) = ui.allocate_exact_size(vec2(main_w, 50.0), Sense::hover());
                        draw_text(ui.painter(), pos2(r.left() + 4.0, r.top()), "Settings", Ts::new(34.0, W::Bold, TEXT).track(-0.04).lh(1.1), main_w, 1);
                        ui.add_space(8.0);
                    }
                    self.body(ui, cx, main_w);
                });
            });

            // Sticky section nav.
            if show_nav {
                let clip = ui.clip_rect();
                let nav_top = top.max(clip.top() + 16.0);
                let p = ui.painter().clone();
                draw_text(&p, pos2(x0 + 14.0, nav_top), "Settings", Ts::new(34.0, W::Bold, TEXT).track(-0.04).lh(1.1), nav_w, 1);
                let view_top = clip.top() + 80.0;
                let active = (0..SECTIONS.len()).rev().find(|&i| self.section_tops[i] <= view_top).unwrap_or(0);
                let mut y = nav_top + 52.0 + 8.0;
                for (i, s) in SECTIONS.iter().enumerate() {
                    let r = Rect::from_min_size(pos2(x0, y), vec2(nav_w, 44.0));
                    let resp = widgets::pointer(ui.interact(r, ui.scope_id().with(("set-nav", i)), Sense::click()));
                    let (hv, _) = widgets::anim(ui, &resp);
                    if i == active {
                        fill(&p, r, 10.0, RAISED);
                    } else if hv > 0.0 {
                        fill(&p, r, 10.0, white(0.05 * hv));
                    }
                    if resp.has_focus() {
                        focus_ring(&p, r, 10.0);
                    }
                    let ts = if i == active { BODY_SEMI } else { BODY.color(lerp_color(hex(0xC2C2C8), TEXT, hv)) };
                    draw_text_aligned(&p, pos2(r.left() + 14.0, r.center().y), egui::Align2::LEFT_CENTER, s, ts, nav_w - 20.0);
                    if resp.clicked() {
                        self.scroll_to = Some(i);
                    }
                    y += 46.0;
                }
            }
            // Leave room so the last section can scroll to the top.
            ui.add_space((ui.clip_rect().height() - 420.0).max(0.0));
            self.popup(ui, cx);
        });
    }

    fn key(&mut self, k: egui::Key, _m: egui::Modifiers, _cx: &mut Cx) -> bool {
        if k == egui::Key::Escape && self.open.is_some() {
            self.open = None;
            return true;
        }
        false
    }
}
