//! "Who's watching?" (design 13): pick a user on the connected server, sign
//! in with a password or a Quick Connect code.

use crate::app::{Action, Cx, Screen};
use crate::config::{SavedServer, SavedUser};
use crate::jf::api::ApiError;
use crate::jf::{AuthResult, Client, UserDto};
use crate::task::{Load, Task};
use crate::ui::icons::{self, Icon};
use crate::ui::theme::*;
use crate::ui::widgets::{self, Field};
use eframe::egui::{self, Color32, Rect, Sense, Ui, pos2, vec2};

type SignIn = Result<(SavedUser, UserDto), String>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sel {
    User(usize),
    Other,
}

enum Qc {
    Starting(Task<Result<(String, String), String>>),
    Waiting { code: String, secret: String, poll: Option<Task<Result<bool, String>>>, last: f64 },
}

pub struct Users {
    server: Option<SavedServer>,
    client: Option<Client>,
    users: Load<Vec<UserDto>>,
    sel: Option<Sel>,
    username: String,
    password: String,
    error: Option<String>,
    task: Option<Task<SignIn>>,
    busy_user: Option<usize>,
    qc: Option<Qc>,
    focus_next: bool,
    typing: bool,
    shown: bool,
}

fn auth_to_signin(r: Result<AuthResult, ApiError>) -> SignIn {
    match r {
        Ok(a) => {
            let user = a.user.ok_or("The server didn't return a user.")?;
            let token = a.access_token.ok_or("The server didn't return a token.")?;
            Ok((SavedUser { id: user.id.clone(), name: user.name.clone(), token }, user))
        }
        Err(ApiError::Status(401)) => Err("Wrong password. Try again.".into()),
        Err(ApiError::Network(_)) => Err("Couldn't reach the server. Check your connection and try again.".into()),
        Err(e) => Err(e.to_string()),
    }
}

impl Users {
    pub fn new(cx: &mut Cx) -> Self {
        let server = cx.pending_server.clone().or_else(|| cx.cfg.server().cloned());
        // Saved sign-ins live on the config copy of the server.
        let server = server.map(|s| cx.cfg.servers.iter().find(|x| x.id == s.id).cloned().unwrap_or(s));
        let client = server.as_ref().map(|s| Client::new(&s.url, &cx.cfg.device_id, &crate::config::device_name()));
        let users = match &client {
            Some(c) => {
                let c = c.clone();
                Load::start(&cx.egui, move || c.public_users().map_err(|e| e.to_string()))
            }
            None => Load::Failed("No server selected.".into()),
        };
        Users {
            server,
            client,
            users,
            sel: None,
            username: String::new(),
            password: String::new(),
            error: None,
            task: None,
            busy_user: None,
            qc: None,
            focus_next: false,
            typing: false,
            shown: false,
        }
    }

    fn select(&mut self, cx: &mut Cx, idx: usize, u: &UserDto) {
        self.error = None;
        self.qc = None;
        self.password.clear();
        self.sel = Some(Sel::User(idx));
        let Some(client) = self.client.clone() else { return };
        let saved = self.server.as_ref().and_then(|s| s.users.iter().find(|x| x.id == u.id)).cloned();
        if let Some(su) = saved {
            // Reuse the stored token if it's still valid.
            self.busy_user = Some(idx);
            let has_pw = u.has_password;
            let name = u.name.clone();
            self.task = Some(Task::spawn(&cx.egui, move || {
                let c = client.clone().with_auth(&su.token, &su.id);
                match c.me() {
                    Ok(dto) => Ok((su, dto)),
                    Err(_) if !has_pw => auth_to_signin(client.authenticate(&name, "")),
                    Err(_) => Err("Your sign-in has expired. Enter your password.".into()),
                }
            }));
        } else if !u.has_password {
            self.busy_user = Some(idx);
            let name = u.name.clone();
            self.task = Some(Task::spawn(&cx.egui, move || auth_to_signin(client.authenticate(&name, ""))));
        } else {
            self.focus_next = true;
        }
    }

    fn submit(&mut self, cx: &mut Cx) {
        let Some(client) = self.client.clone() else { return };
        if self.task.is_some() {
            return;
        }
        let name = match self.sel {
            Some(Sel::User(i)) => self.users.ready().and_then(|u| u.get(i)).map(|u| u.name.clone()),
            Some(Sel::Other) => Some(self.username.trim().to_string()),
            None => None,
        };
        let Some(name) = name.filter(|n| !n.is_empty()) else {
            self.error = Some("Enter your username.".into());
            return;
        };
        self.error = None;
        self.busy_user = None;
        let pw = self.password.clone();
        self.task = Some(Task::spawn(&cx.egui, move || auth_to_signin(client.authenticate(&name, &pw))));
    }

    fn start_qc(&mut self, cx: &mut Cx) {
        let Some(client) = self.client.clone() else { return };
        self.error = None;
        self.qc = Some(Qc::Starting(Task::spawn(&cx.egui, move || {
            if !client.quick_connect_enabled().unwrap_or(false) {
                return Err("Quick Connect is off on this server. Sign in with your password instead.".into());
            }
            let r = client.quick_connect_initiate().map_err(|e| e.to_string())?;
            Ok((r.code, r.secret))
        })));
    }

    fn update_tasks(&mut self, cx: &mut Cx) {
        self.users.update();
        if let Some(Load::Ready(list)) = Some(&self.users) {
            if list.is_empty() && self.sel.is_none() {
                self.sel = Some(Sel::Other);
                self.focus_next = true;
            }
        }
        if let Some(t) = &mut self.task {
            if let Some(r) = t.poll() {
                self.task = None;
                self.busy_user = None;
                match r {
                    Ok((su, dto)) => cx.act(Action::SignedIn(su, dto)),
                    Err(e) => {
                        self.error = Some(e);
                        self.focus_next = true;
                    }
                }
            }
        }
        let now = cx.time;
        let mut next: Option<Option<Qc>> = None;
        match &mut self.qc {
            Some(Qc::Starting(t)) => {
                if let Some(r) = t.poll() {
                    next = Some(match r {
                        Ok((code, secret)) => Some(Qc::Waiting { code, secret, poll: None, last: now }),
                        Err(e) => {
                            self.error = Some(e);
                            None
                        }
                    });
                }
            }
            Some(Qc::Waiting { secret, poll, last, .. }) => {
                if let Some(p) = poll {
                    if let Some(r) = p.poll() {
                        *poll = None;
                        *last = now;
                        match r {
                            Ok(true) => {
                                if let Some(c) = self.client.clone() {
                                    let s = secret.clone();
                                    self.task = Some(Task::spawn(&cx.egui, move || auth_to_signin(c.quick_connect_auth(&s))));
                                }
                                next = Some(None);
                            }
                            Ok(false) => {}
                            Err(e) => {
                                self.error = Some(e);
                                next = Some(None);
                            }
                        }
                    }
                } else if now - *last > 2.0 {
                    if let Some(c) = self.client.clone() {
                        let s = secret.clone();
                        *poll = Some(Task::spawn(&cx.egui, move || match c.quick_connect_state(&s) {
                            Ok(r) => Ok(r.authenticated),
                            Err(ApiError::Status(404)) => Err("The Quick Connect code expired. Try again.".into()),
                            Err(e) => Err(e.to_string()),
                        }));
                    }
                }
                cx.egui.request_repaint_after(std::time::Duration::from_millis(500));
            }
            None => {}
        }
        if let Some(n) = next {
            self.qc = n;
        }
    }
}

/// linear-gradient(160deg, a, b) avatar palettes from the design.
fn avatar_art(i: usize) -> Art {
    const P: [(u32, u32); 6] =
        [(0x3A4E7A, 0xC7785A), (0x0F3D2E, 0x2A9A72), (0x5C1F33, 0xD98A9A), (0x1A1B3A, 0x7C8CF0), (0x6B3A1E, 0xF0C987), (0x0E2A3A, 0x7FA3A1)];
    let (a, b) = P[i % P.len()];
    Art { angle: 160.0, base: Stops(vec![(0.0, hex(a)), (1.0, hex(b))]), glows: vec![] }
}

/// Linear gradients interpolate exactly on a triangle fan, so this gives a smooth circle edge.
fn circle_art(p: &egui::Painter, r: Rect, art: &Art) {
    let c = r.center();
    let rad = r.width() / 2.0;
    let col = |q: egui::Pos2| art.color((q.x - r.left()) / r.width(), (q.y - r.top()) / r.height(), 1.0);
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(c, col(c));
    let n = 72;
    for k in 0..n {
        let a = k as f32 / n as f32 * std::f32::consts::TAU;
        let q = c + vec2(a.cos(), a.sin()) * rad;
        mesh.colored_vertex(q, col(q));
    }
    for k in 0..n as u32 {
        mesh.add_triangle(0, 1 + k, 1 + (k + 1) % n as u32);
    }
    p.add(mesh);
}

fn link(ui: &mut Ui, p: &egui::Painter, center: egui::Pos2, text: &str, size: f32, id: &str) -> bool {
    let ts = Ts::new(size, W::Regular, hex(0xC2C2C8));
    let w = text_width(ui.ctx(), text, ts);
    let r = Rect::from_center_size(center, vec2(w + 16.0, 44.0));
    let resp = widgets::pointer(ui.interact(r, ui.scope_id().with(id), Sense::click()));
    let col = if resp.hovered() { TEXT } else { hex(0xC2C2C8) };
    let tr = draw_text_aligned(p, center, egui::Align2::CENTER_CENTER, text, ts.color(col), w + 4.0);
    p.hline(tr.left()..=tr.right(), tr.bottom() + 2.0, egui::Stroke::new(1.0, col));
    if resp.has_focus() {
        focus_ring(p, r, 8.0);
    }
    resp.clicked()
}

impl Screen for Users {
    fn wants_keyboard(&self) -> bool {
        self.typing
    }

    fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        self.update_tasks(cx);
        let now = cx.time;
        let users: Vec<UserDto> = self.users.ready().cloned().unwrap_or_default();
        let screen = ui.max_rect();
        let mut typing = false;
        let mut sa = egui::ScrollArea::vertical().id_salt("users").auto_shrink([false, false]);
        if !self.shown {
            self.shown = true;
            sa = sa.vertical_scroll_offset(0.0);
        }
        sa.show(ui, |ui| {
            let ctx = ui.ctx().clone();
            let avail = ui.available_size();
            let d = if avail.x < 600.0 { 96.0 } else { 128.0 };
            let gap_x = 36.0;
            let n = users.len() + 1;
            let per_row = (((avail.x - 40.0 + gap_x) / (d + gap_x)).floor() as usize).max(1).min(n);
            let rows = n.div_ceil(per_row);
            let tile_h = d + 12.0 + 24.0;
            let grid_h = rows as f32 * tile_h + (rows.saturating_sub(1)) as f32 * 28.0;
            let form_h = match (&self.qc, self.sel) {
                (Some(_), _) => 190.0,
                (None, Some(Sel::Other)) => 26.0 + 52.0 + 10.0 + 52.0 + 54.0,
                (None, Some(_)) => 26.0 + 52.0 + 54.0,
                _ => 54.0,
            } + if self.error.is_some() { 30.0 } else { 0.0 };
            let total = 46.0 + 40.0 + grid_h + 40.0 + form_h + 40.0 + 44.0;
            let h = total.max(avail.y - 96.0) + 96.0;
            let (area, _) = ui.allocate_exact_size(vec2(avail.x, h), Sense::hover());
            let p = ui.painter().clone();
            super::connect::glow_bg(&p, Rect::from_min_size(area.min, vec2(area.width(), area.height().max(screen.height()))));
            let c0 = area.center().x;
            let mut y = area.top() + ((area.height() - total) / 2.0).max(48.0);

            draw_text_aligned(&p, pos2(c0, y), egui::Align2::CENTER_TOP, "Who's watching?", PAGE_TITLE, avail.x - 40.0);
            y += 46.0 + 40.0;

            if self.users.is_loading() {
                icons::spinner(&p, pos2(c0, y + d / 2.0), 28.0, TEXT2, now);
                ctx.request_repaint();
            }
            // Avatar grid.
            let mut clicked: Option<usize> = None;
            for i in 0..n {
                let row = i / per_row;
                let in_row = if row + 1 == rows { n - row * per_row } else { per_row };
                let col = i % per_row;
                let row_w = in_row as f32 * d + (in_row - 1) as f32 * gap_x;
                let x = c0 - row_w / 2.0 + col as f32 * (d + gap_x);
                let ty = y + row as f32 * (tile_h + 28.0);
                let tile = Rect::from_min_size(pos2(x - 10.0, ty), vec2(d + 20.0, tile_h));
                let resp = widgets::pointer(ui.interact(tile, ui.scope_id().with(("user", i)), Sense::click()));
                let (hv, pr) = widgets::anim(ui, &resp);
                let s = 1.0 + 0.03 * hv - 0.05 * pr;
                let circle = Rect::from_center_size(pos2(x + d / 2.0, ty + d / 2.0), vec2(d, d) * s);
                let selected = match self.sel {
                    Some(Sel::User(k)) => k == i,
                    Some(Sel::Other) => i == users.len(),
                    None => false,
                };
                let is_other = i == users.len();
                if is_other {
                    p.circle_filled(circle.center(), circle.width() / 2.0, lerp_color(SURFACE, RAISED, hv));
                    icons::draw_w(&p, Icon::Plus, circle.center(), d * 0.28, hex(0xC2C2C8), 0.9);
                } else {
                    let u = &users[i];
                    let tex = match (&self.client, &u.primary_image_tag) {
                        (Some(c), Some(t)) => cx.images.get(&c.user_image_url(&u.id, t)).map(|t| t.id()),
                        _ => None,
                    };
                    match tex {
                        Some(t) => widgets::image_rounded(&p, t, circle, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), circle.width() / 2.0, Color32::WHITE),
                        None => {
                            circle_art(&p, circle, &avatar_art(i));
                            let ch: String = u.name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
                            draw_text_aligned(&p, circle.center(), egui::Align2::CENTER_CENTER, &ch, Ts::new(d * 0.34 * s, W::Semi, TEXT).track(0.0), d);
                        }
                    }
                    if self.busy_user == Some(i) {
                        p.circle_filled(circle.center(), circle.width() / 2.0, black(0.45));
                        icons::spinner(&p, circle.center(), 28.0, TEXT, now);
                        ctx.request_repaint();
                    }
                }
                if selected {
                    p.circle_stroke(circle.center(), circle.width() / 2.0 + 5.5, egui::Stroke::new(3.0, Color32::WHITE));
                } else if resp.has_focus() {
                    p.circle_stroke(circle.center(), circle.width() / 2.0 + 5.5, egui::Stroke::new(3.0, FOCUS));
                }
                let name = if is_other { "Other user".to_string() } else { users[i].name.clone() };
                let ts = if selected { Ts::new(17.0, W::Semi, TEXT) } else { Ts::new(17.0, W::Medium, lerp_color(hex(0xC2C2C8), TEXT, hv)) };
                let lock = !is_other && users[i].has_password;
                let nw = text_width(&ctx, &name, ts).min(d + 40.0);
                let total_w = nw + if lock { 20.0 } else { 0.0 };
                let ly = ty + d + 12.0;
                let lx = x + d / 2.0 - total_w / 2.0;
                draw_text(&p, pos2(lx, ly), &name, ts, d + 40.0, 1);
                if lock {
                    icons::draw(&p, Icon::Lock, pos2(lx + nw + 13.0, ly + 12.0), 14.0, TEXT2);
                }
                if resp.clicked() {
                    clicked = Some(i);
                }
            }
            if let Some(i) = clicked {
                if i == users.len() {
                    self.sel = Some(Sel::Other);
                    self.qc = None;
                    self.error = None;
                    self.focus_next = true;
                } else if self.task.is_none() {
                    let u = users[i].clone();
                    self.select(cx, i, &u);
                }
            }
            y += grid_h + 40.0;

            // Form.
            let fw = 400.0f32.min(avail.x - 40.0);
            let fx = c0 - fw / 2.0;
            let mut submit = false;
            match &self.qc {
                Some(Qc::Starting(_)) => {
                    icons::spinner(&p, pos2(c0, y + 40.0), 28.0, TEXT2, now);
                    ctx.request_repaint();
                    y += 150.0;
                }
                Some(Qc::Waiting { code, .. }) => {
                    draw_text_aligned(&p, pos2(c0, y), egui::Align2::CENTER_TOP, "Enter this code in a signed-in Jellyfin app, under Quick Connect", Ts::new(13.0, W::Semi, TEXT2), fw + 120.0);
                    y += 30.0;
                    let spaced: String = code.chars().flat_map(|c| [c, ' ']).collect::<String>().trim_end().to_string();
                    draw_text_aligned(&p, pos2(c0, y), egui::Align2::CENTER_TOP, &spaced, Ts::new(44.0, W::Bold, TEXT).track(0.04).lh(1.1), fw + 200.0);
                    y += 62.0;
                    let msg = "Waiting for approval";
                    let mw = text_width(&ctx, msg, CAPTION);
                    icons::spinner(&p, pos2(c0 - mw / 2.0 - 14.0, y + 9.0), 14.0, TEXT2, now);
                    draw_text(&p, pos2(c0 - mw / 2.0 + 4.0, y), msg, CAPTION, 300.0, 1);
                    y += 32.0;
                    if link(ui, &p, pos2(c0, y + 22.0), "Use a password instead", 15.0, "qc-cancel") {
                        self.qc = None;
                        self.focus_next = true;
                    }
                    y += 54.0;
                }
                None => {
                    if let Some(sel) = self.sel {
                        let pw_label = match sel {
                            Sel::User(i) => format!("Password for {}", users.get(i).map(|u| u.name.as_str()).unwrap_or("")),
                            Sel::Other => "Sign in".to_string(),
                        };
                        draw_text(&p, pos2(fx + 4.0, y), &pw_label, LABEL, fw, 1);
                        y += 26.0;
                        if sel == Sel::Other {
                            let ur = Rect::from_min_size(pos2(fx, y), vec2(fw, 52.0));
                            let r = Field::new("login-user", &mut self.username, fw).hint("Username").h(52.0).radius(14.0).show_at(ui, ur);
                            if self.focus_next {
                                r.request_focus();
                                self.focus_next = false;
                            }
                            typing |= r.has_focus();
                            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                ui.memory_mut(|m| m.request_focus(egui::Id::new("login-pw")));
                            }
                            y += 52.0 + 10.0;
                        }
                        let pr_ = Rect::from_min_size(pos2(fx, y), vec2(fw - 62.0, 52.0));
                        let r = Field::new("login-pw", &mut self.password, fw - 62.0).hint("Password").password().h(52.0).radius(14.0).error(self.error.is_some()).show_at(ui, pr_);
                        if self.focus_next {
                            r.request_focus();
                            self.focus_next = false;
                        }
                        typing |= r.has_focus();
                        if r.changed() {
                            self.error = None;
                        }
                        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            submit = true;
                        }
                        let br = Rect::from_min_size(pos2(pr_.right() + 10.0, y), vec2(52.0, 52.0));
                        let bresp = widgets::pointer(ui.interact(br, ui.scope_id().with("login-go"), Sense::click()));
                        let (hv, prs) = widgets::anim(ui, &bresp);
                        let bb = scale_rect(br, 1.0 + 0.03 * hv - 0.06 * prs);
                        fill(&p, bb, 14.0, lerp_color(Color32::WHITE, TEXT_HI, hv));
                        if self.task.is_some() && self.busy_user.is_none() {
                            icons::spinner(&p, bb.center(), 18.0, Color32::BLACK, now);
                            ctx.request_repaint();
                        } else {
                            icons::draw(&p, Icon::ArrowRight, bb.center(), 18.0, Color32::BLACK);
                        }
                        if bresp.has_focus() {
                            focus_ring(&p, br, 14.0);
                        }
                        if bresp.clicked() {
                            submit = true;
                        }
                        y += 52.0;
                    }
                    if let Some(e) = &self.error {
                        y += 8.0;
                        draw_text(&p, pos2(fx + 4.0, y), e, Ts::new(13.0, W::Regular, DANGER), fw, 2);
                        y += 22.0;
                    }
                    if link(ui, &p, pos2(c0, y + 4.0 + 22.0), "Use Quick Connect code instead", 15.0, "qc-start") {
                        self.start_qc(cx);
                    }
                    y += 54.0;
                }
            }
            if self.qc.is_some() {
                if let Some(e) = &self.error {
                    draw_text_aligned(&p, pos2(c0, y), egui::Align2::CENTER_TOP, e, Ts::new(13.0, W::Regular, DANGER), fw + 100.0);
                    y += 30.0;
                }
            } else if self.qc.is_none() && self.error.is_some() && self.sel.is_none() {
                // Errors from Quick Connect start (e.g. disabled) after it closed.
                if let Some(e) = &self.error {
                    draw_text_aligned(&p, pos2(c0, y), egui::Align2::CENTER_TOP, e, Ts::new(13.0, W::Regular, DANGER), fw + 100.0);
                    y += 30.0;
                }
            }
            if submit {
                self.submit(cx);
            }
            if let Some(e) = self.users.error() {
                draw_text_aligned(&p, pos2(c0, y), egui::Align2::CENTER_TOP, &format!("Couldn't load users. {e}"), Ts::new(13.0, W::Regular, DANGER), avail.x - 40.0);
                y += 30.0;
            }
            y += 40.0;

            // Footer.
            let name = self.server.as_ref().map(|s| s.name.clone()).unwrap_or_else(|| "no server".into());
            let text = format!("Connected to {name}");
            let tw = text_width(&ctx, &text, CAPTION);
            let lw = text_width(&ctx, "Change server", CAPTION);
            let total_w = 8.0 + 12.0 + tw + 12.0 + lw;
            let mut x = c0 - total_w / 2.0;
            let dot = if self.users.error().is_some() { WARNING } else { POSITIVE };
            p.circle_filled(pos2(x + 4.0, y + 22.0), 4.0, dot);
            x += 20.0;
            draw_text_aligned(&p, pos2(x, y + 22.0), egui::Align2::LEFT_CENTER, &text, CAPTION, tw + 2.0);
            x += tw + 12.0;
            let lr = Rect::from_min_size(pos2(x - 4.0, y), vec2(lw + 8.0, 44.0));
            let resp = widgets::pointer(ui.interact(lr, ui.scope_id().with("change-server"), Sense::click()));
            let col = if resp.hovered() { TEXT } else { hex(0xC2C2C8) };
            let tr = draw_text_aligned(&p, pos2(x, y + 22.0), egui::Align2::LEFT_CENTER, "Change server", CAPTION.color(col), lw + 2.0);
            p.hline(tr.left()..=tr.right(), tr.bottom() + 2.0, egui::Stroke::new(1.0, col));
            if resp.clicked() {
                cx.act(Action::ChangeServer);
            }
        });
        self.typing = typing;
    }
}
