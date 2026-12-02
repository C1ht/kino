//! Modal overlays: media info dialog, keyboard shortcuts, the poster context
//! menu, delete confirmation and the "add to collection" picker.

use super::icons::{self, Icon};
use super::theme::*;
use super::widgets::{self, Btn, Kind, MenuItem};
use crate::app::Action;
use crate::images::Images;
use crate::jf::{self, Client, Item};
use crate::task::Load;
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Ui, pos2, vec2};

pub enum Overlay {
    MediaInfo { item: Load<Item> },
    Shortcuts,
    Context { item: Item, pos: Pos2 },
    ConfirmDelete(Item),
    Collections { item: Item, list: Load<Vec<Item>>, new_name: String },
}

impl Overlay {
    pub fn media_info(ctx: &egui::Context, client: Option<&Client>, it: Item) -> Self {
        // Fetch full streams if the card didn't carry them.
        if it.media_sources.iter().any(|s| !s.media_streams.is_empty()) {
            return Overlay::MediaInfo { item: Load::Ready(it) };
        }
        match client {
            Some(c) => {
                let c = c.clone();
                let id = it.id.clone();
                Overlay::MediaInfo { item: Load::start(ctx, move || c.item(&id).map_err(|e| e.to_string())) }
            }
            None => Overlay::MediaInfo { item: Load::Ready(it) },
        }
    }

    pub fn context(item: Item, pos: Pos2) -> Self {
        Overlay::Context { item, pos }
    }

    pub fn collections(ctx: &egui::Context, client: Option<&Client>, item: Item) -> Self {
        let list = match client {
            Some(c) => {
                let c = c.clone();
                Load::start(ctx, move || c.collections().map(|r| r.items).map_err(|e| e.to_string()))
            }
            None => Load::Failed("Not signed in".into()),
        };
        Overlay::Collections { item, list, new_name: String::new() }
    }

    /// Returns true to close.
    pub fn ui(&mut self, ui: &mut Ui, client: Option<&Client>, images: &mut Images, actions: &mut Vec<Action>) -> bool {
        let _ = images;
        match self {
            Overlay::Context { item, pos } => context_menu(ui, item, *pos, actions),
            Overlay::Shortcuts => shortcuts(ui, actions),
            Overlay::MediaInfo { item } => {
                item.update();
                media_info(ui, item)
            }
            Overlay::ConfirmDelete(it) => confirm_delete(ui, it, client, actions),
            Overlay::Collections { item, list, new_name } => {
                list.update();
                collections(ui, item, list, new_name, client, actions)
            }
        }
    }
}

/// Dimmed backdrop; returns true if clicked outside `panel`.
fn scrim(ui: &Ui, panel: Rect) -> bool {
    let screen = ui.ctx().content_rect();
    let layer = egui::LayerId::new(egui::Order::Middle, egui::Id::new("scrim"));
    let p = ui.ctx().layer_painter(layer);
    p.rect_filled(screen, 0.0, black(0.6));
    let resp = egui::Area::new(egui::Id::new("scrim-area")).order(egui::Order::Middle).fixed_pos(screen.min).show(ui.ctx(), |ui| {
        ui.allocate_exact_size(screen.size(), Sense::click()).1
    });
    resp.inner.clicked() && !resp.inner.interact_pointer_pos().is_some_and(|q| panel.contains(q))
}

fn dialog_frame(ui: &Ui, id: &str, r: Rect, body: impl FnOnce(&mut Ui)) {
    egui::Area::new(egui::Id::new(id)).order(egui::Order::Foreground).fixed_pos(r.min).show(ui.ctx(), |ui| {
        let p = ui.painter();
        shadow(p, r, 22.0, 30.0, 80.0, 0.6);
        glass_fill(p, r, 22.0, rgba(36, 36, 38, 0.97));
        ui.set_clip_rect(r);
        let inner = r.shrink2(vec2(24.0, 24.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(inner), body);
    });
}

fn close_button(ui: &mut Ui, r: Rect, id: &str) -> bool {
    widgets::icon_button_at(ui, r, id, Icon::Close, Kind::Secondary, false).clicked()
}

// ---- context menu ---------------------------------------------------------------

fn context_menu(ui: &mut Ui, item: &Item, pos: Pos2, actions: &mut Vec<Action>) -> bool {
    let screen = ui.ctx().content_rect();
    let resumable = item.position_ticks() > 0;
    let mut entries: Vec<(MenuItem, u8)> = vec![(MenuItem::Item(if resumable { "Resume" } else { "Play" }, false, None), 0)];
    if resumable {
        entries.push((MenuItem::Item("Play from the beginning", false, None), 1));
    }
    entries.push((MenuItem::Item(if item.favorite() { "Remove from watchlist" } else { "Add to watchlist" }, false, None), 2));
    entries.push((MenuItem::Item(if item.played() { "Mark as unwatched" } else { "Mark as watched" }, false, None), 3));
    if item.is_movie() || item.is_series() {
        entries.push((MenuItem::Item("Add to collection", false, None), 4));
    }
    entries.push((MenuItem::Sep, 99));
    if !item.is_series() {
        entries.push((MenuItem::Item("Media info", false, None), 5));
    }
    if item.can_delete == Some(true) {
        entries.push((MenuItem::Danger("Delete from server"), 6));
    }
    let width = 240.0;
    let h: f32 = 12.0 + entries.iter().map(|(e, _)| if matches!(e, MenuItem::Sep) { 13.0 } else { 44.0 }).sum::<f32>();
    let x = pos.x.min(screen.right() - width - 8.0);
    let y = pos.y.min(screen.bottom() - h - 8.0);
    let items: Vec<MenuItem> = entries.iter().map(|(e, _)| clone_item(e)).collect();
    let (rect, clicked) = widgets::menu(ui, "ctx-menu", pos2(x, y), width, &items);
    if let Some(i) = clicked {
        let it = item.clone();
        match entries[i].1 {
            0 | 1 => {
                let mut r = crate::player::PlayReq::new(it);
                r.from_start = entries[i].1 == 1;
                actions.push(Action::Play(r));
            }
            2 => actions.push(Action::SetFavorite(it.id.clone(), !it.favorite())),
            3 => actions.push(Action::SetPlayed(it.id.clone(), !it.played(), it.name.clone())),
            4 => actions.push(Action::AddToCollection(it)),
            5 => actions.push(Action::MediaInfo(it)),
            6 => actions.push(Action::ConfirmDelete(it)),
            _ => {}
        }
        return true;
    }
    // Ignore the very click that opened the menu.
    let opened_now = ui.input(|i| i.pointer.secondary_pressed());
    !opened_now && widgets::dismissed(ui, rect, None)
}

fn clone_item<'a>(m: &MenuItem<'a>) -> MenuItem<'a> {
    match m {
        MenuItem::Item(a, b, c) => MenuItem::Item(a, *b, *c),
        MenuItem::Item2(a, b, c) => MenuItem::Item2(a, b, *c),
        MenuItem::Danger(a) => MenuItem::Danger(a),
        MenuItem::Sep => MenuItem::Sep,
    }
}

// ---- media info -------------------------------------------------------------------

fn media_info(ui: &mut Ui, item: &mut Load<Item>) -> bool {
    let screen = ui.ctx().content_rect();
    let w = 820.0f32.min(screen.width() - 40.0);
    let h = (screen.height() - 80.0).min(806.0);
    let r = Rect::from_center_size(screen.center(), vec2(w, h));
    let mut close = scrim(ui, r);
    let mut copy: Option<String> = None;
    dialog_frame(ui, "media-info", r, |ui| {
        let inner = ui.max_rect();
        let p = ui.painter().clone();
        draw_text(&p, inner.min, "Media info", Ts::new(30.0, W::Bold, TEXT).track(-0.04).lh(1.1), inner.width() - 60.0, 1);
        if close_button(ui, Rect::from_min_size(pos2(inner.right() - 44.0, inner.top()), vec2(44.0, 44.0)), "mi-close") {
            close = true;
        }
        let Some(it) = item.ready().cloned() else {
            if let Some(e) = item.error() {
                draw_text(&p, inner.min + vec2(0.0, 60.0), e, BODY.color(DANGER), inner.width(), 3);
            } else {
                icons::spinner(&p, inner.center(), 28.0, TEXT2, ui.input(|i| i.time));
                ui.ctx().request_repaint();
            }
            return;
        };
        let nsrc = it.media_sources.len();
        let sub = format!("{}{} · version 1 of {}", it.name, it.production_year.map(|y| format!(" · {y}")).unwrap_or_default(), nsrc.max(1));
        draw_text(&p, inner.min + vec2(0.0, 38.0), &sub, BODY.color(hex(0xC2C2C8)), inner.width() - 60.0, 1);
        let Some(src) = it.media_sources.first().cloned() else {
            draw_text(&p, inner.min + vec2(0.0, 90.0), "No media information for this item.", BODY.color(TEXT2), inner.width(), 2);
            return;
        };
        // Direct play banner.
        let banner = Rect::from_min_size(inner.min + vec2(0.0, 74.0), vec2(inner.width(), 44.0));
        fill(&p, banner, 12.0, black(0.35));
        p.circle_filled(pos2(banner.left() + 20.0, banner.center().y), 5.0, POSITIVE);
        let job = {
            let mut j = egui::text::LayoutJob::default();
            let f = |w| egui::TextFormat { font_id: font(15.0, w), color: TEXT, extra_letter_spacing: -0.15, ..Default::default() };
            j.append("Direct play. ", 0.0, f(W::Bold));
            j.append("Kino can play every stream in the file, so the server does no converting.", 0.0, egui::TextFormat { color: hex(0xC2C2C8), ..f(W::Regular) });
            j.wrap.max_width = banner.width() - 50.0;
            j.wrap.max_rows = 1;
            j.wrap.overflow_character = Some('…');
            j
        };
        let g = ui.ctx().fonts_mut(|f| f.layout_job(job));
        p.galley(pos2(banner.left() + 38.0, banner.center().y - g.size().y / 2.0), g, TEXT);

        let mut lines: Vec<String> = vec![];
        let general = vec![
            ("Container".to_string(), jf::container_desc(src.container.as_deref().unwrap_or("?"))),
            ("Size".into(), src.size.map(jf::fmt_size).unwrap_or_else(|| "—".into())),
            ("Duration".into(), it.runtime_secs().map(jf::fmt_runtime).unwrap_or_else(|| "—".into())),
            ("Overall bitrate".into(), src.bitrate.map(jf::fmt_bitrate).unwrap_or_else(|| "—".into())),
            ("Added".into(), it.date_created.as_deref().map(|d| d.get(..10).unwrap_or(d).to_string()).unwrap_or_else(|| "—".into())),
        ];
        let v = src.video();
        let video: Vec<(String, String)> = match v {
            Some(v) => vec![
                ("Codec".into(), jf::video_codec_desc(v)),
                ("Resolution".into(), format!("{} × {}", v.width.unwrap_or(0), v.height.unwrap_or(0))),
                ("Frame rate".into(), v.real_frame_rate.or(v.average_frame_rate).map(|f| format!("{:.3} fps", f).replace(".000", "")).unwrap_or_else(|| "—".into())),
                ("Dynamic range".into(), v.video_do_vi_title.clone().or(v.video_range_type.clone()).unwrap_or_else(|| "SDR".into())),
                ("Bit depth".into(), v.bit_depth.map(|b| format!("{b}-bit")).unwrap_or_else(|| "—".into())),
            ],
            None => vec![("Video".into(), "None".into())],
        };
        let audio: Vec<(String, String)> = src
            .audio()
            .enumerate()
            .map(|(i, a)| {
                let mut l = format!("{} · {}", i + 1, jf::track_label(a));
                if a.is_default {
                    l.push_str(", default");
                }
                let mut d = jf::audio_desc(a);
                if let Some(br) = a.bit_rate.filter(|_| a.codec.as_deref() == Some("ac3")) {
                    d.push_str(&format!(", {} kbps", br / 1000));
                }
                (l, d)
            })
            .collect();
        let subs: Vec<(String, String)> = src
            .subs()
            .map(|s| (jf::track_label(s), format!("{}{}", jf::sub_format(s), if s.is_external { ", external" } else { "" })))
            .collect();
        let path = src.path.clone().unwrap_or_default();
        let sections: Vec<(String, Vec<(String, String)>)> = vec![
            ("General".into(), general),
            ("Video".into(), video),
            (format!("Audio, {} track{}", audio.len(), if audio.len() == 1 { "" } else { "s" }), audio),
            (format!("Subtitles, {} track{}", subs.len(), if subs.len() == 1 { "" } else { "s" }), subs),
        ];
        for (t, rows) in &sections {
            lines.push(format!("{t}:"));
            for (k, v) in rows {
                lines.push(format!("  {k}: {v}"));
            }
        }
        lines.push(format!("File: {path}"));
        // Two columns when there's room, one otherwise; the body scrolls above pinned buttons.
        let two = inner.width() >= 620.0;
        let col_w = if two { (inner.width() - 32.0) / 2.0 } else { inner.width() };
        let sec_h = |rows: usize| 24.0 + rows as f32 * 40.0;
        let body_h = if two {
            sec_h(sections[0].1.len()).max(sec_h(sections[1].1.len())) + 24.0 + sec_h(sections[2].1.len()).max(sec_h(sections[3].1.len())) + 24.0 + 66.0
        } else {
            sections.iter().map(|(_, r)| sec_h(r.len()) + 24.0).sum::<f32>() + 66.0
        };
        let body = Rect::from_min_max(pos2(inner.left(), banner.bottom() + 24.0), pos2(inner.right(), inner.bottom() - 48.0 - 16.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
            egui::ScrollArea::vertical().id_salt("mi-scroll").auto_shrink([false, false]).show(ui, |ui| {
                let (r, _) = ui.allocate_exact_size(vec2(body.width(), body_h), Sense::hover());
                let p = ui.painter();
                let section = |x: f32, y: f32, title: &str, rows: &[(String, String)]| -> f32 {
                    draw_text(p, pos2(x, y), title, Ts::new(13.0, W::Semi, hex(0xC2C2C8)), col_w, 1);
                    let mut yy = y + 24.0;
                    for (k, v) in rows {
                        hairline(p, x, x + col_w, yy);
                        let vw = text_width(p.ctx(), v, BODY_SEMI).min(col_w * 0.62);
                        draw_text_aligned(p, pos2(x, yy + 20.0), egui::Align2::LEFT_CENTER, k, BODY.color(hex(0xC2C2C8)), col_w - vw - 12.0);
                        draw_text_aligned(p, pos2(x + col_w, yy + 20.0), egui::Align2::RIGHT_CENTER, v, BODY_SEMI, col_w * 0.62);
                        yy += 40.0;
                    }
                    yy
                };
                let (lx, rx) = (r.left(), r.left() + col_w + 32.0);
                let mut y = r.top();
                if two {
                    let y1 = section(lx, y, &sections[0].0, &sections[0].1);
                    let y2 = section(rx, y, &sections[1].0, &sections[1].1);
                    y = y1.max(y2) + 24.0;
                    let y3 = section(lx, y, &sections[2].0, &sections[2].1);
                    let y4 = section(rx, y, &sections[3].0, &sections[3].1);
                    y = y3.max(y4) + 24.0;
                } else {
                    for (t, rows) in &sections {
                        y = section(lx, y, t, rows) + 24.0;
                    }
                }
                draw_text(p, pos2(lx, y), "File", Ts::new(13.0, W::Semi, hex(0xC2C2C8)), col_w, 1);
                let fr = Rect::from_min_size(pos2(lx, y + 24.0), vec2(r.width(), 42.0));
                fill(p, fr, 12.0, black(0.35));
                draw_text_aligned(p, pos2(fr.left() + 16.0, fr.center().y), egui::Align2::LEFT_CENTER, &path, Ts::new(13.0, W::Regular, hex(0xC2C2C8)).track(0.0), fr.width() - 32.0);
            });
        });
        let by = inner.bottom() - 48.0;
        let done = Rect::from_min_size(pos2(inner.right() - 93.0, by), vec2(93.0, 48.0));
        let copyb = Rect::from_min_size(pos2(done.left() - 10.0 - 135.0, by), vec2(135.0, 48.0));
        if Btn::new("Copy details", Kind::Secondary).h(48.0).show_at(ui, copyb).clicked() {
            copy = Some(format!("{}\n{}", sub, lines.join("\n")));
        }
        if Btn::primary("Done").h(48.0).show_at(ui, done).clicked() {
            close = true;
        }
    });
    if let Some(c) = copy {
        ui.ctx().copy_text(c);
    }
    close
}

// ---- shortcuts -------------------------------------------------------------------

const SHORTCUTS: [(&str, &[(&str, &[&str])]); 3] = [
    (
        "Player",
        &[
            ("Play or pause", &["Space", "K"]),
            ("Back 10 seconds", &["←", "J"]),
            ("Forward 10 seconds", &["→", "L"]),
            ("Previous chapter", &["Shift", "←"]),
            ("Next chapter", &["Shift", "→"]),
            ("Volume", &["↑", "↓"]),
            ("Mute", &["M"]),
            ("Full screen", &["F"]),
            ("Subtitles on or off", &["C"]),
            ("Audio and subtitles menu", &["S"]),
            ("Next episode", &["N"]),
            ("Close player", &["Esc"]),
        ],
    ),
    (
        "Browsing",
        &[
            ("Search", &["/"]),
            ("Home", &["1"]),
            ("Films", &["2"]),
            ("Series", &["3"]),
            ("Move between cards", &["←", "↑", "↓", "→"]),
            ("Open", &["Enter"]),
            ("Back", &["Backspace"]),
            ("Grid or list view", &["V"]),
            ("Settings", &[","]),
        ],
    ),
    (
        "On the selected title",
        &[
            ("Play", &["P"]),
            ("Play from the beginning", &["Shift", "P"]),
            ("Watched or unwatched", &["W"]),
            ("Add to watchlist", &["A"]),
            ("Media info", &["I"]),
            ("More actions", &["Menu"]),
            ("Show shortcuts", &["?"]),
        ],
    ),
];

fn keycap(p: &egui::Painter, right: f32, cy: f32, label: &str) -> f32 {
    let ts = Ts::new(13.0, W::Semi, TEXT).track(0.0);
    let g = galley1(p.ctx(), label, ts, 200.0);
    let w = (g.size().x + 16.0).max(28.0);
    let r = Rect::from_min_size(pos2(right - w, cy - 14.0), vec2(w, 28.0));
    fill(p, r, 7.0, hex(0x48484A));
    p.rect_stroke(r, cr(7.0), egui::Stroke::new(1.0, white(0.12)), egui::StrokeKind::Inside);
    p.hline(r.left() + 3.0..=r.right() - 3.0, r.bottom() + 0.5, egui::Stroke::new(1.0, black(0.5)));
    p.galley(pos2(r.center().x - g.size().x / 2.0, r.center().y - g.size().y / 2.0), g, TEXT);
    w
}

fn shortcuts(ui: &mut Ui, actions: &mut Vec<Action>) -> bool {
    let screen = ui.ctx().content_rect();
    let w = 980.0f32.min(screen.width() - 40.0);
    let h = 760.0f32.min(screen.height() - 40.0);
    let r = Rect::from_center_size(screen.center(), vec2(w, h));
    let mut close = scrim(ui, r);
    dialog_frame(ui, "shortcuts", r, |ui| {
        let inner = ui.max_rect();
        let p = ui.painter().clone();
        draw_text(&p, inner.min, "Keyboard shortcuts", Ts::new(30.0, W::Bold, TEXT).track(-0.04).lh(1.1), inner.width(), 1);
        draw_text(&p, inner.min + vec2(0.0, 36.0), "Press ? anywhere to open this. Every shortcut can be changed in Settings.", BODY.color(hex(0xC2C2C8)), inner.width() - 60.0, 2);
        if close_button(ui, Rect::from_min_size(pos2(inner.right() - 44.0, inner.top()), vec2(44.0, 44.0)), "sc-close") {
            close = true;
        }
        // 3 / 2 / 1 columns by width; the list scrolls above the pinned footer.
        let ncol = if inner.width() >= 860.0 { 3 } else if inner.width() >= 560.0 { 2 } else { 1 };
        let gap = 36.0;
        let col_w = (inner.width() - gap * (ncol as f32 - 1.0)) / ncol as f32;
        let block_h = |rows: usize| 24.0 + rows as f32 * 45.0 + 24.0;
        let mut col_heights = vec![0.0f32; ncol];
        let mut placed: Vec<(usize, f32)> = vec![];
        for (_, rows) in SHORTCUTS.iter() {
            let c = (0..ncol).min_by(|a, b| col_heights[*a].total_cmp(&col_heights[*b])).unwrap_or(0);
            placed.push((c, col_heights[c]));
            col_heights[c] += block_h(rows.len());
        }
        let total_h = col_heights.iter().cloned().fold(0.0, f32::max);
        let body = Rect::from_min_max(pos2(inner.left(), inner.top() + 80.0), pos2(inner.right(), inner.bottom() - 64.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
            egui::ScrollArea::vertical().id_salt("sc-scroll").auto_shrink([false, false]).show(ui, |ui| {
                let (r, _) = ui.allocate_exact_size(vec2(body.width(), total_h), Sense::hover());
                let p = ui.painter();
                for ((title, rows), (c, y_off)) in SHORTCUTS.iter().zip(&placed) {
                    let x = r.left() + *c as f32 * (col_w + gap);
                    let mut y = r.top() + y_off + 6.0;
                    draw_text(p, pos2(x, y), title, Ts::new(13.0, W::Semi, hex(0xC2C2C8)), col_w, 1);
                    y += 24.0;
                    for (label, keys) in rows.iter() {
                        hairline(p, x, x + col_w, y);
                        let mut right = x + col_w;
                        for k in keys.iter().rev() {
                            right -= keycap(p, right, y + 22.5, k) + 4.0;
                        }
                        draw_text_aligned(p, pos2(x, y + 22.5), egui::Align2::LEFT_CENTER, label, BODY, right - x - 8.0);
                        y += 45.0;
                    }
                }
            });
        });
        if inner.width() > 560.0 {
            draw_text_aligned(&p, pos2(inner.left(), inner.bottom() - 24.0), egui::Align2::LEFT_CENTER, "Two keys side by side are alternatives, except with Shift, which is held.", CAPTION.color(hex(0xC2C2C8)), inner.width() - 260.0);
        }
        let br = Rect::from_min_size(pos2(inner.right() - 199.0, inner.bottom() - 48.0), vec2(199.0, 48.0));
        if Btn::new("Customise in Settings", Kind::Secondary).h(48.0).show_at(ui, br).clicked() {
            actions.push(Action::Go(crate::app::Route::Settings));
            close = true;
        }
    });
    close
}

// ---- delete & collections ---------------------------------------------------------

fn confirm_delete(ui: &mut Ui, it: &Item, client: Option<&Client>, actions: &mut Vec<Action>) -> bool {
    let screen = ui.ctx().content_rect();
    let r = Rect::from_center_size(screen.center(), vec2(420.0, 230.0));
    let mut close = scrim(ui, r);
    dialog_frame(ui, "confirm-delete", r, |ui| {
        let inner = ui.max_rect();
        let p = ui.painter().clone();
        draw_text(&p, inner.min, &format!("Delete “{}”?", it.name), Ts::new(22.0, W::Bold, TEXT).track(-0.02), inner.width(), 2);
        draw_text(&p, inner.min + vec2(0.0, 40.0), "This removes the files from your server for everyone. It can't be undone.", BODY.color(TEXT2), inner.width(), 3);
        let by = inner.bottom() - 48.0;
        let del = Rect::from_min_size(pos2(inner.right() - 110.0, by), vec2(110.0, 48.0));
        let cancel = Rect::from_min_size(pos2(del.left() - 10.0 - 100.0, by), vec2(100.0, 48.0));
        if Btn::new("Cancel", Kind::Secondary).h(48.0).show_at(ui, cancel).clicked() {
            close = true;
        }
        let resp = widgets::pointer(ui.interact(del, egui::Id::new("del-ok"), Sense::click()));
        let (h, _) = widgets::anim(ui, &resp);
        fill(&p, del, 14.0, lerp_color(hex(0x3A1F1E), hex(0x5A2B29), h));
        draw_text_aligned(&p, del.center(), egui::Align2::CENTER_CENTER, "Delete", BODY_SEMI.color(DANGER), 100.0);
        if resp.clicked() {
            if let Some(c) = client.cloned() {
                let id = it.id.clone();
                crate::task::bg(move || {
                    let _ = c.delete_item(&id);
                });
            }
            actions.push(Action::Toast(format!("Deleted {}", it.name)));
            actions.push(Action::Back);
            actions.push(Action::Refresh);
            close = true;
        }
    });
    close
}

fn collections(ui: &mut Ui, it: &Item, list: &mut Load<Vec<Item>>, new_name: &mut String, client: Option<&Client>, actions: &mut Vec<Action>) -> bool {
    let screen = ui.ctx().content_rect();
    let n = list.ready().map(|l| l.len()).unwrap_or(2).min(7) as f32;
    let r = Rect::from_center_size(screen.center(), vec2(440.0, 190.0 + n * 52.0));
    let mut close = scrim(ui, r);
    dialog_frame(ui, "collections", r, |ui| {
        let inner = ui.max_rect();
        let p = ui.painter().clone();
        draw_text(&p, inner.min, "Add to collection", Ts::new(22.0, W::Bold, TEXT).track(-0.02), inner.width() - 50.0, 1);
        if close_button(ui, Rect::from_min_size(pos2(inner.right() - 44.0, inner.top() - 8.0), vec2(44.0, 44.0)), "col-close") {
            close = true;
        }
        let mut y = inner.top() + 44.0;
        match list {
            Load::Ready(cols) => {
                for c in cols.iter().take(7) {
                    let rr = Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), 48.0));
                    let resp = widgets::pointer(ui.interact(rr, egui::Id::new(("col", &c.id)), Sense::click()));
                    widgets::row_bg(ui, &resp, rr, 10.0);
                    draw_text_aligned(&p, pos2(rr.left() + 12.0, rr.center().y), egui::Align2::LEFT_CENTER, &c.name, BODY_MED, rr.width() - 80.0);
                    let cnt = c.child_count.or(c.recursive_item_count).unwrap_or(0);
                    draw_text_aligned(&p, pos2(rr.right() - 12.0, rr.center().y), egui::Align2::RIGHT_CENTER, &format!("{cnt}"), CAPTION, 60.0);
                    if resp.clicked() {
                        if let Some(cl) = client.cloned() {
                            let (cid, iid) = (c.id.clone(), it.id.clone());
                            crate::task::bg(move || {
                                let _ = cl.add_to_collection(&cid, &[iid]);
                            });
                        }
                        actions.push(Action::Toast(format!("Added to {}", c.name)));
                        close = true;
                    }
                    y += 52.0;
                }
                if cols.is_empty() {
                    draw_text(&p, pos2(inner.left(), y + 8.0), "You have no collections yet.", BODY.color(TEXT2), inner.width(), 1);
                    y += 40.0;
                }
            }
            Load::Failed(e) => {
                draw_text(&p, pos2(inner.left(), y), e, BODY.color(DANGER), inner.width(), 2);
                y += 40.0;
            }
            _ => {
                icons::spinner(&p, pos2(inner.center().x, y + 30.0), 24.0, TEXT2, ui.input(|i| i.time));
                ui.ctx().request_repaint();
                y += 60.0;
            }
        }
        let fy = inner.bottom() - 52.0;
        let fr = Rect::from_min_size(pos2(inner.left(), fy), vec2(inner.width() - 120.0, 52.0));
        let _ = y;
        let resp = widgets::Field::new("new-col", new_name, fr.width()).hint("New collection name").h(52.0).font(15.0).radius(14.0).show_at(ui, fr);
        let br = Rect::from_min_size(pos2(fr.right() + 10.0, fy), vec2(110.0, 52.0));
        let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (Btn::primary("Create").h(52.0).enabled(!new_name.trim().is_empty()).show_at(ui, br).clicked() || enter) && !new_name.trim().is_empty() {
            if let Some(cl) = client.cloned() {
                let (name, iid) = (new_name.trim().to_string(), it.id.clone());
                crate::task::bg(move || {
                    let _ = cl.create_collection(&name, &[iid]);
                });
            }
            actions.push(Action::Toast(format!("Created {}", new_name.trim())));
            close = true;
        }
    });
    let _ = Color32::WHITE;
    close
}
