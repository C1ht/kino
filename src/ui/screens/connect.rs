//! "Connect to your server" (design 12): LAN discovery, saved servers, and a
//! manual address field.

use crate::app::{Action, Cx, Screen};
use crate::config::SavedServer;
use crate::jf::{Client, discovery};
use crate::task::Task;
use crate::ui::icons::{self, Icon};
use crate::ui::theme::*;
use crate::ui::widgets::{self, Btn, Field};
use eframe::egui::{self, Rect, Sense, Ui, pos2, vec2};

pub struct Connect {
    url: String,
    error: Option<String>,
    task: Option<Task<Result<SavedServer, String>>>,
    /// Which row (address) is currently connecting, for the spinner.
    connecting: Option<String>,
    focused_once: bool,
    shown: bool,
}

const ERR: &str = "Couldn't reach a Jellyfin server at this address. Check the address and port, then try again.";

impl Connect {
    pub fn new(cx: &mut Cx) -> Self {
        start_discovery(cx);
        let url = cx.cfg.servers.last().map(|s| s.url.clone()).unwrap_or_default();
        Connect { url, error: None, task: None, connecting: None, focused_once: false, shown: false }
    }

    fn connect(&mut self, cx: &mut Cx, addr: &str) {
        if addr.trim().is_empty() || self.task.is_some() {
            return;
        }
        self.error = None;
        self.connecting = Some(addr.to_string());
        let client = Client::new(addr, &cx.cfg.device_id, &crate::config::device_name());
        self.task = Some(Task::spawn(&cx.egui, move || {
            let info = client.public_info().map_err(|_| ERR.to_string())?;
            let id = info.id.clone().unwrap_or_else(|| client.base.clone());
            Ok(SavedServer {
                id,
                name: info.server_name.clone().unwrap_or_else(|| "Jellyfin".into()),
                url: client.base.clone(),
                version: info.version.clone().unwrap_or_default(),
                users: vec![],
                last_user: None,
            })
        }));
    }
}

fn start_discovery(cx: &Cx) {
    let searching = cx.discovery.lock().map(|d| d.searching).unwrap_or(false);
    if !searching {
        let ctx = cx.egui.clone();
        discovery::run(cx.discovery.clone(), 8, move || ctx.request_repaint());
    }
}

/// radial-gradient(60% 50% at 50% 0%, #1E2740 0%, transparent 100%) over black.
pub(crate) fn glow_bg(p: &egui::Painter, r: Rect) {
    p.rect_filled(r, 0.0, GROUND);
    let c = hex(0x1E2740);
    let top = Rect::from_min_size(r.min, vec2(r.width(), (r.height() * 0.5).max(1.0)));
    paint_rrect_fn(p, top, 0.0, 64, |u, v| {
        let d = (((u - 0.5) / 0.6).powi(2) + (v).powi(2)).sqrt();
        c.gamma_multiply((1.0 - d).clamp(0.0, 1.0))
    });
}

struct Row {
    name: String,
    detail: String,
    addr: String,
}

impl Screen for Connect {
    fn wants_keyboard(&self) -> bool {
        false
    }

    fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        if let Some(t) = &mut self.task {
            if let Some(r) = t.poll() {
                self.task = None;
                self.connecting = None;
                match r {
                    Ok(s) => cx.act(Action::ServerConnected(s)),
                    Err(e) => self.error = Some(e),
                }
            }
        }
        let (found, searching) = {
            let d = cx.discovery.lock().unwrap();
            (d.found.clone(), d.searching)
        };
        let saved: Vec<Row> = cx
            .cfg
            .servers
            .iter()
            .map(|s| Row {
                name: s.name.clone(),
                detail: format!("{} · Jellyfin {}", s.url.trim_start_matches("http://").trim_start_matches("https://"), s.version).trim_end().to_string(),
                addr: s.url.clone(),
            })
            .collect();
        let discovered: Vec<Row> = found
            .iter()
            .filter(|f| !cx.cfg.servers.iter().any(|s| s.id == f.id))
            .map(|f| Row { name: f.name.clone(), detail: f.address.trim_start_matches("http://").trim_start_matches("https://").to_string(), addr: f.address.clone() })
            .collect();

        let screen = ui.max_rect();
        let now = cx.time;
        let mut sa = egui::ScrollArea::vertical().id_salt("connect").auto_shrink([false, false]);
        if !self.shown {
            self.shown = true;
            sa = sa.vertical_scroll_offset(0.0);
        }
        sa.show(ui, |ui| {
            let ctx = ui.ctx().clone();
            let avail = ui.available_size();
            let w = 480.0f32.min(avail.x - 40.0);
            let sub_g = galley(&ctx, "Pick a Jellyfin server found on your network, or enter its address.", LEAD.color(TEXT2), 460.0f32.min(w), 3);
            let title_g = galley(&ctx, "Connect to your server", PAGE_TITLE, avail.x - 40.0, 2);
            let err_g = self.error.as_ref().map(|e| galley(&ctx, e, Ts::new(13.0, W::Regular, DANGER), w - 8.0, 3));
            let found_rows = discovered.len();
            let found_h = 26.0 + found_rows as f32 * 68.0 + if found_rows > 0 { 52.0 } else { 52.0 };
            let saved_h = if saved.is_empty() { 0.0 } else { 26.0 + saved.len() as f32 * 68.0 + 20.0 };
            let form_h = 26.0 + 56.0 + err_g.as_ref().map(|g| 8.0 + g.size().y).unwrap_or(0.0) + 16.0 + 52.0;
            let head_h = 24.0 + 10.0 + title_g.size().y + 10.0 + sub_g.size().y;
            let total = head_h + 32.0 + saved_h + found_h + 20.0 + form_h;
            let h = total.max(avail.y - 96.0) + 96.0;
            let (area, _) = ui.allocate_exact_size(vec2(avail.x, h), Sense::hover());
            let p = ui.painter().clone();
            glow_bg(&p, Rect::from_min_size(area.min, vec2(area.width(), area.height().max(screen.height()))));
            let cx0 = area.center().x;
            let x0 = cx0 - w / 2.0;
            let mut y = area.top() + ((area.height() - total) / 2.0).max(48.0);

            draw_text_aligned(&p, pos2(cx0, y), egui::Align2::CENTER_TOP, "Kino", Ts::new(19.0, W::Bold, TEXT).track(-0.03), 200.0);
            y += 24.0 + 10.0;
            let tw = title_g.size();
            p.galley(pos2(cx0 - tw.x / 2.0, y), title_g, TEXT);
            y += tw.y + 10.0;
            let sw = sub_g.size();
            // centre each line of the wrapped subtitle
            for row in &sub_g.rows {
                let rw = row.rect().width();
                let line = galley1(&ctx, &row.text(), LEAD.color(TEXT2), 1000.0);
                p.galley(pos2(cx0 - rw / 2.0, y + row.rect().top()), line, TEXT2);
            }
            y += sw.y + 32.0;

            let mut clicked: Option<String> = None;
            let mut card = |ui: &mut Ui, y: &mut f32, label: &str, rows: &[Row], status: Option<bool>| {
                draw_text(&p, pos2(x0 + 4.0, *y), label, LABEL, w, 1);
                *y += 26.0;
                let ch = rows.len() as f32 * 68.0 + if status.is_some() { 52.0 } else { 0.0 };
                let cr_ = Rect::from_min_size(pos2(x0, *y), vec2(w, ch));
                fill(&p, cr_, 16.0, SURFACE);
                let mut ry = *y;
                for (i, r) in rows.iter().enumerate() {
                    let rr = Rect::from_min_size(pos2(x0, ry), vec2(w, 68.0));
                    let resp = widgets::pointer(ui.interact(rr, ui.scope_id().with(("srv", label, i)), Sense::click()));
                    let (hv, _) = widgets::anim(ui, &resp);
                    if i > 0 {
                        hairline(&p, x0, x0 + w, ry);
                    }
                    if hv > 0.0 {
                        let rad = egui::CornerRadius {
                            nw: if i == 0 { 16 } else { 0 },
                            ne: if i == 0 { 16 } else { 0 },
                            sw: if i + 1 == rows.len() && status.is_none() { 16 } else { 0 },
                            se: if i + 1 == rows.len() && status.is_none() { 16 } else { 0 },
                        };
                        p.rect_filled(rr, rad, white(0.05 * hv));
                    }
                    if resp.has_focus() {
                        focus_ring(&p, rr, 16.0);
                    }
                    p.circle_filled(pos2(rr.left() + 23.0, rr.center().y), 5.0, POSITIVE);
                    draw_text(&p, pos2(rr.left() + 42.0, rr.center().y - 20.0), &r.name, BODY_SEMI, w - 100.0, 1);
                    draw_text(&p, pos2(rr.left() + 42.0, rr.center().y + 1.0), &r.detail, CAPTION, w - 100.0, 1);
                    if self.connecting.as_deref() == Some(r.addr.as_str()) {
                        icons::spinner(&p, pos2(rr.right() - 26.0, rr.center().y), 16.0, TEXT2, now);
                    } else {
                        icons::draw(&p, Icon::ChevronRight, pos2(rr.right() - 26.0, rr.center().y), 16.0, TEXT2);
                    }
                    if resp.clicked() {
                        clicked = Some(r.addr.clone());
                    }
                    ry += 68.0;
                }
                if let Some(still) = status {
                    let sr = Rect::from_min_size(pos2(x0, ry), vec2(w, 52.0));
                    if !rows.is_empty() {
                        hairline(&p, x0, x0 + w, ry);
                    }
                    if still {
                        icons::spinner(&p, pos2(sr.left() + 26.0, sr.center().y), 16.0, TEXT2, now);
                        draw_text_aligned(&p, pos2(sr.left() + 48.0, sr.center().y), egui::Align2::LEFT_CENTER, "Still looking for servers", CAPTION, w);
                    } else {
                        let msg = if rows.is_empty() { "No servers found on this network" } else { "That's every server we found" };
                        draw_text_aligned(&p, pos2(sr.left() + 18.0, sr.center().y), egui::Align2::LEFT_CENTER, msg, CAPTION, w);
                        let lr = Rect::from_min_size(pos2(sr.right() - 18.0 - 70.0, sr.top() + 4.0), vec2(70.0, 44.0));
                        let resp = widgets::pointer(ui.interact(lr, ui.scope_id().with("retry"), Sense::click()));
                        let col = if resp.hovered() { TEXT } else { hex(0xC2C2C8) };
                        let tr = draw_text_aligned(&p, pos2(lr.right(), lr.center().y), egui::Align2::RIGHT_CENTER, "Look again", Ts::new(13.0, W::Regular, col), 120.0);
                        p.hline(tr.left()..=tr.right(), tr.bottom() + 1.0, egui::Stroke::new(1.0, col));
                        if resp.clicked() {
                            start_discovery(cx);
                        }
                    }
                    if still {
                        ui.ctx().request_repaint();
                    }
                }
                *y += ch;
            };

            if !saved.is_empty() {
                card(ui, &mut y, "Your servers", &saved, None);
                y += 20.0;
            }
            card(ui, &mut y, "Found on this network", &discovered, Some(searching));
            y += 20.0;

            draw_text(&p, pos2(x0 + 4.0, y), "Server address", LABEL, w, 1);
            y += 26.0;
            let fr = Rect::from_min_size(pos2(x0, y), vec2(w, 56.0));
            let resp = Field::new("server-addr", &mut self.url, w).hint("https://jellyfin.example or 192.168.1.10:8096").error(self.error.is_some()).show_at(ui, fr);
            if !self.focused_once {
                self.focused_once = true;
                if self.url.is_empty() {
                    resp.request_focus();
                }
            }
            if resp.changed() {
                self.error = None;
            }
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            y += 56.0;
            if let Some(g) = err_g {
                y += 8.0;
                p.galley(pos2(x0 + 4.0, y), g.clone(), DANGER);
                y += g.size().y;
            }
            y += 16.0;
            let br = Rect::from_min_size(pos2(x0, y), vec2(w, 52.0));
            let busy = self.task.is_some() && self.connecting.as_deref() == Some(self.url.as_str());
            let label = if busy { "Connecting…" } else { "Connect" };
            let b = Btn::primary(label).enabled(!self.url.trim().is_empty() && self.task.is_none()).show_at(ui, br);
            if b.clicked() || enter {
                let u = self.url.clone();
                self.connect(cx, &u);
            }
            if let Some(a) = clicked {
                self.url = a.clone();
                self.connect(cx, &a);
            }
        });
        if self.task.is_some() {
            ui.ctx().request_repaint();
        }
    }
}
