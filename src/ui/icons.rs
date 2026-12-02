//! The design's SVG icons, drawn with a tiny path renderer (M/L/H/V/C/S/Q/A/Z,
//! plus rect and circle) so they match the mockups exactly at any scale.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, pos2, vec2};
use egui::epaint::{PathShape, PathStroke};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Search,
    Play,
    Plus,
    ChevronRight,
    ChevronLeft,
    ChevronDown,
    ChevronUp,
    Check,
    Close,
    Pip,
    Volume,
    Muted,
    Fullscreen,
    Rewind,
    Forward,
    Pause,
    PlayBig,
    Subtitles,
    AudioWave,
    Grid,
    List,
    Shuffle,
    ClearCircle,
    Spinner,
    ArrowRight,
    Lock,
    ServerOff,
    Library,
    SearchBig,
    Warning,
}

enum El {
    Path(&'static str),
    RectEl { x: f32, y: f32, w: f32, h: f32, rx: f32, filled: bool },
    Circle { cx: f32, cy: f32, r: f32 },
}

struct Def {
    vb: f32,
    stroke: f32, // 0 = filled shape
    els: &'static [El],
}

use El::*;

fn def(i: Icon) -> Def {
    match i {
        Icon::Search => Def { vb: 18.0, stroke: 1.8, els: &[Circle { cx: 8.0, cy: 8.0, r: 5.0 }, Path("M12 12l3.5 3.5")] },
        Icon::SearchBig => Def { vb: 36.0, stroke: 2.0, els: &[Circle { cx: 16.0, cy: 16.0, r: 10.0 }, Path("M24 24l7 7")] },
        Icon::Play => Def { vb: 16.0, stroke: 0.0, els: &[Path("M4 2.2v11.6a.6.6 0 0 0 .9.5l9.3-5.8a.6.6 0 0 0 0-1L4.9 1.7a.6.6 0 0 0-.9.5z")] },
        Icon::PlayBig => Def {
            vb: 34.0,
            stroke: 0.0,
            els: &[Path("M10 5.5v23a1.2 1.2 0 0 0 1.8 1L30 18a1.2 1.2 0 0 0 0-2L11.8 4.5a1.2 1.2 0 0 0-1.8 1z")],
        },
        Icon::Pause => Def {
            vb: 34.0,
            stroke: 0.0,
            els: &[
                RectEl { x: 7.0, y: 5.0, w: 7.0, h: 24.0, rx: 2.0, filled: true },
                RectEl { x: 20.0, y: 5.0, w: 7.0, h: 24.0, rx: 2.0, filled: true },
            ],
        },
        Icon::Plus => Def { vb: 18.0, stroke: 1.8, els: &[Path("M9 3.5v11"), Path("M3.5 9h11")] },
        Icon::ChevronRight => Def { vb: 16.0, stroke: 2.0, els: &[Path("M6 3.5 10.5 8 6 12.5")] },
        Icon::ChevronLeft => Def { vb: 18.0, stroke: 2.0, els: &[Path("M11 3.5 5.5 9l5.5 5.5")] },
        Icon::ChevronDown => Def { vb: 16.0, stroke: 2.0, els: &[Path("M4.5 6l3.5 3.5L11.5 6")] },
        Icon::ChevronUp => Def { vb: 16.0, stroke: 2.0, els: &[Path("M4.5 10l3.5-3.5L11.5 10")] },
        Icon::Check => Def { vb: 18.0, stroke: 1.8, els: &[Path("M3.5 9.5 7.5 13.5 14.5 5")] },
        Icon::Close => Def { vb: 18.0, stroke: 2.0, els: &[Path("M4.5 4.5l9 9"), Path("M13.5 4.5l-9 9")] },
        Icon::Pip => Def {
            vb: 20.0,
            stroke: 1.8,
            els: &[
                RectEl { x: 2.5, y: 4.0, w: 15.0, h: 12.0, rx: 2.5, filled: false },
                RectEl { x: 10.0, y: 10.0, w: 5.5, h: 4.0, rx: 1.0, filled: true },
            ],
        },
        Icon::Volume => Def {
            vb: 20.0,
            stroke: 1.8,
            els: &[Path("M3 7.5h3l4-3.5v12l-4-3.5H3z"), Path("M13 7.5a3.5 3.5 0 0 1 0 5"), Path("M15.2 5a7 7 0 0 1 0 10")],
        },
        Icon::Muted => Def {
            vb: 20.0,
            stroke: 1.8,
            els: &[Path("M3 7.5h3l4-3.5v12l-4-3.5H3z"), Path("M13 7.5l5 5"), Path("M18 7.5l-5 5")],
        },
        Icon::Fullscreen => Def {
            vb: 20.0,
            stroke: 1.8,
            els: &[Path("M3.5 7.5v-4h4"), Path("M16.5 7.5v-4h-4"), Path("M3.5 12.5v4h4"), Path("M16.5 12.5v4h-4")],
        },
        Icon::Rewind => Def { vb: 40.0, stroke: 2.4, els: &[Path("M8 20a12 12 0 1 0 4-9"), Path("M7 5v7h7")] },
        Icon::Forward => Def { vb: 40.0, stroke: 2.4, els: &[Path("M32 20a12 12 0 1 1-4-9"), Path("M33 5v7h-7")] },
        Icon::Subtitles => Def {
            vb: 18.0,
            stroke: 1.6,
            els: &[
                RectEl { x: 2.0, y: 3.5, w: 14.0, h: 11.0, rx: 2.5, filled: false },
                Path("M5 8.5h3"),
                Path("M10.5 8.5H13"),
                Path("M5 11.5h5"),
            ],
        },
        Icon::AudioWave => Def {
            vb: 18.0,
            stroke: 1.6,
            els: &[Path("M3 7v4"), Path("M6 4.5v9"), Path("M9 6.5v5"), Path("M12 3.5v11"), Path("M15 7v4")],
        },
        Icon::Grid => Def {
            vb: 16.0,
            stroke: 0.0,
            els: &[
                RectEl { x: 1.5, y: 1.5, w: 5.5, h: 5.5, rx: 1.5, filled: true },
                RectEl { x: 9.0, y: 1.5, w: 5.5, h: 5.5, rx: 1.5, filled: true },
                RectEl { x: 1.5, y: 9.0, w: 5.5, h: 5.5, rx: 1.5, filled: true },
                RectEl { x: 9.0, y: 9.0, w: 5.5, h: 5.5, rx: 1.5, filled: true },
            ],
        },
        Icon::List => Def { vb: 16.0, stroke: 1.8, els: &[Path("M2.5 4h11"), Path("M2.5 8h11"), Path("M2.5 12h11")] },
        Icon::Shuffle => Def {
            vb: 18.0,
            stroke: 1.8,
            els: &[
                Path("M2.5 5h2.6c1.3 0 2.4.6 3.1 1.7l1.6 2.6c.7 1.1 1.8 1.7 3.1 1.7h2.6"),
                Path("M2.5 13h2.6c1 0 1.9-.4 2.6-1.1"),
                Path("M15.5 5h-2.6c-1 0-1.9.4-2.6 1.1"),
                Path("M13.5 3l2 2-2 2"),
                Path("M13.5 9l2 2-2 2"),
            ],
        },
        Icon::ClearCircle => Def { vb: 20.0, stroke: 0.0, els: &[Circle { cx: 10.0, cy: 10.0, r: 8.0 }] },
        Icon::Spinner => Def { vb: 16.0, stroke: 2.0, els: &[Path("M8 1.5a6.5 6.5 0 1 0 6.5 6.5")] },
        Icon::ArrowRight => Def { vb: 18.0, stroke: 2.2, els: &[Path("M3.5 9h11"), Path("M10 4.5 14.5 9 10 13.5")] },
        Icon::Lock => Def {
            vb: 16.0,
            stroke: 1.8,
            els: &[RectEl { x: 3.0, y: 7.0, w: 10.0, h: 7.0, rx: 2.0, filled: false }, Path("M5.5 7V5a2.5 2.5 0 0 1 5 0v2")],
        },
        Icon::ServerOff => Def {
            vb: 36.0,
            stroke: 2.0,
            els: &[
                RectEl { x: 5.0, y: 7.0, w: 26.0, h: 9.0, rx: 3.0, filled: false },
                RectEl { x: 5.0, y: 20.0, w: 26.0, h: 9.0, rx: 3.0, filled: false },
                Path("M10 11.5h.1"),
                Path("M10 24.5h.1"),
                Path("M4 32 32 4"),
            ],
        },
        Icon::Library => Def {
            vb: 36.0,
            stroke: 2.0,
            els: &[RectEl { x: 6.0, y: 5.0, w: 16.0, h: 24.0, rx: 3.0, filled: false }, Path("M26 9v20"), Path("M30 12v17")],
        },
        Icon::Warning => Def { vb: 36.0, stroke: 2.0, els: &[Path("M18 5 33 30H3z"), Path("M18 14v8"), Path("M18 26h.1")] },
    }
}

/// Draw `icon` centred in a square of `size` px at `center`, using `color`.
/// `stroke_scale` lets callers match a different stroke-width (e.g. the 3px check badge).
pub fn draw(p: &egui::Painter, icon: Icon, center: Pos2, size: f32, color: Color32) {
    draw_w(p, icon, center, size, color, 1.0)
}

pub fn draw_w(p: &egui::Painter, icon: Icon, center: Pos2, size: f32, color: Color32, stroke_scale: f32) {
    let d = def(icon);
    let k = size / d.vb;
    let origin = center - vec2(size, size) / 2.0;
    let tf = |x: f32, y: f32| pos2(origin.x + x * k, origin.y + y * k);
    let sw = (d.stroke * k * stroke_scale).max(1.0);
    for el in d.els {
        match el {
            Path(src) => {
                for (pts, closed) in parse_path(src) {
                    let pts: Vec<Pos2> = pts.iter().map(|q| tf(q.x, q.y)).collect();
                    if d.stroke == 0.0 {
                        p.add(PathShape { points: pts, closed: true, fill: color, stroke: PathStroke::NONE });
                    } else {
                        stroke_poly(p, &pts, closed, sw, color);
                    }
                }
            }
            RectEl { x, y, w, h, rx, filled } => {
                let r = egui::Rect::from_min_max(tf(*x, *y), tf(x + w, y + h));
                let rad = super::theme::cr(rx * k);
                if *filled || d.stroke == 0.0 {
                    p.rect_filled(r, rad, color);
                } else {
                    p.rect_stroke(r, rad, Stroke::new(sw, color), egui::StrokeKind::Middle);
                }
            }
            Circle { cx, cy, r } => {
                if d.stroke == 0.0 {
                    p.circle_filled(tf(*cx, *cy), r * k, color);
                } else {
                    p.circle_stroke(tf(*cx, *cy), r * k, Stroke::new(sw, color));
                }
            }
        }
    }
    if icon == Icon::ClearCircle {
        // The cut-out X of the clear button.
        let s = size * 0.16;
        let st = Stroke::new((size * 0.08).max(1.2), super::theme::SURFACE);
        p.line_segment([center + vec2(-s, -s), center + vec2(s, s)], st);
        p.line_segment([center + vec2(s, -s), center + vec2(-s, s)], st);
    }
}

/// Stroke a polyline with round caps and joins (the design uses round everywhere).
fn stroke_poly(p: &egui::Painter, pts: &[Pos2], closed: bool, w: f32, c: Color32) {
    if pts.len() == 1 || (pts.len() == 2 && pts[0].distance(pts[1]) < 0.3) {
        p.circle_filled(pts[0], w / 2.0, c);
        return;
    }
    p.add(PathShape { points: pts.to_vec(), closed, fill: Color32::TRANSPARENT, stroke: PathStroke::new(w, c) });
    // Round caps/joins: dots at every vertex hide the miter gaps at small sizes.
    for q in pts {
        p.circle_filled(*q, w / 2.0, c);
    }
}

/// Rotating spinner (the "Still looking for servers" indicator).
pub fn spinner(p: &egui::Painter, center: Pos2, size: f32, color: Color32, t: f64) {
    let r = size * 6.5 / 16.0;
    let a0 = (t * 5.0) as f32;
    let n = 24;
    let pts: Vec<Pos2> = (0..=n)
        .map(|i| {
            let a = a0 + i as f32 / n as f32 * std::f32::consts::TAU * 0.75;
            center + vec2(a.cos(), a.sin()) * r
        })
        .collect();
    stroke_poly(p, &pts, false, size / 8.0, color);
}

// ---- SVG path parsing --------------------------------------------------------

fn parse_path(d: &str) -> Vec<(Vec<Pos2>, bool)> {
    let toks = tokenize(d);
    let mut out: Vec<(Vec<Pos2>, bool)> = Vec::new();
    let mut cur: Vec<Pos2> = Vec::new();
    let mut i = 0;
    let mut cmd = 'M';
    let mut pos = pos2(0.0, 0.0);
    let mut start = pos;
    let mut last_ctrl: Option<Pos2> = None;
    let num = |i: &mut usize| -> f32 {
        let v = match toks.get(*i) {
            Some(Tok::Num(n)) => *n,
            _ => 0.0,
        };
        *i += 1;
        v
    };
    while i < toks.len() {
        if let Tok::Cmd(c) = toks[i] {
            cmd = c;
            i += 1;
            if c == 'Z' || c == 'z' {
                if !cur.is_empty() {
                    out.push((std::mem::take(&mut cur), true));
                }
                pos = start;
                continue;
            }
        }
        let rel = cmd.is_ascii_lowercase();
        let base = if rel { pos } else { pos2(0.0, 0.0) };
        match cmd.to_ascii_uppercase() {
            'M' => {
                if cur.len() > 0 {
                    out.push((std::mem::take(&mut cur), false));
                }
                let x = num(&mut i);
                let y = num(&mut i);
                pos = pos2(base.x + x, base.y + y);
                start = pos;
                cur.push(pos);
                cmd = if rel { 'l' } else { 'L' };
                last_ctrl = None;
            }
            'L' => {
                let x = num(&mut i);
                let y = num(&mut i);
                pos = pos2(base.x + x, base.y + y);
                cur.push(pos);
                last_ctrl = None;
            }
            'H' => {
                let x = num(&mut i);
                pos.x = if rel { pos.x + x } else { x };
                cur.push(pos);
                last_ctrl = None;
            }
            'V' => {
                let y = num(&mut i);
                pos.y = if rel { pos.y + y } else { y };
                cur.push(pos);
                last_ctrl = None;
            }
            'C' | 'S' => {
                let is_s = cmd.to_ascii_uppercase() == 'S';
                let c1 = if is_s {
                    match last_ctrl {
                        Some(lc) => pos2(2.0 * pos.x - lc.x, 2.0 * pos.y - lc.y),
                        None => pos,
                    }
                } else {
                    let x = num(&mut i);
                    let y = num(&mut i);
                    pos2(base.x + x, base.y + y)
                };
                let (x2, y2) = (num(&mut i), num(&mut i));
                let (x, y) = (num(&mut i), num(&mut i));
                let c2 = pos2(base.x + x2, base.y + y2);
                let end = pos2(base.x + x, base.y + y);
                for k in 1..=10 {
                    let t = k as f32 / 10.0;
                    let mt = 1.0 - t;
                    let q = pos.to_vec2() * mt * mt * mt
                        + c1.to_vec2() * 3.0 * mt * mt * t
                        + c2.to_vec2() * 3.0 * mt * t * t
                        + end.to_vec2() * t * t * t;
                    cur.push(q.to_pos2());
                }
                last_ctrl = Some(c2);
                pos = end;
            }
            'Q' => {
                let (x1, y1) = (num(&mut i), num(&mut i));
                let (x, y) = (num(&mut i), num(&mut i));
                let c = pos2(base.x + x1, base.y + y1);
                let end = pos2(base.x + x, base.y + y);
                for k in 1..=8 {
                    let t = k as f32 / 8.0;
                    let mt = 1.0 - t;
                    let q = pos.to_vec2() * mt * mt + c.to_vec2() * 2.0 * mt * t + end.to_vec2() * t * t;
                    cur.push(q.to_pos2());
                }
                pos = end;
                last_ctrl = None;
            }
            'A' => {
                let rx = num(&mut i);
                let ry = num(&mut i);
                let rot = num(&mut i);
                let large = num(&mut i) != 0.0;
                let sweep = num(&mut i) != 0.0;
                let (x, y) = (num(&mut i), num(&mut i));
                let end = pos2(base.x + x, base.y + y);
                arc(&mut cur, pos, end, rx, ry, rot, large, sweep);
                pos = end;
                last_ctrl = None;
            }
            _ => i += 1,
        }
    }
    if !cur.is_empty() {
        out.push((cur, false));
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn arc(out: &mut Vec<Pos2>, p0: Pos2, p1: Pos2, rx: f32, ry: f32, rot_deg: f32, large: bool, sweep: bool) {
    // SVG endpoint → centre parameterisation (SVG 1.1 appendix F.6).
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx < 1e-6 || ry < 1e-6 {
        out.push(p1);
        return;
    }
    let phi = rot_deg.to_radians();
    let (cs, sn) = (phi.cos(), phi.sin());
    let dx = (p0.x - p1.x) / 2.0;
    let dy = (p0.y - p1.y) / 2.0;
    let x1 = cs * dx + sn * dy;
    let y1 = -sn * dx + cs * dy;
    let lam = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
    if lam > 1.0 {
        rx *= lam.sqrt();
        ry *= lam.sqrt();
    }
    let num = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
    let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let mut coef = (num / den).max(0.0).sqrt();
    if large == sweep {
        coef = -coef;
    }
    let cx1 = coef * rx * y1 / ry;
    let cy1 = -coef * ry * x1 / rx;
    let cx = cs * cx1 - sn * cy1 + (p0.x + p1.x) / 2.0;
    let cy = sn * cx1 + cs * cy1 + (p0.y + p1.y) / 2.0;
    let ang = |ux: f32, uy: f32, vx: f32, vy: f32| {
        let a = (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
        a
    };
    let th1 = ang(1.0, 0.0, (x1 - cx1) / rx, (y1 - cy1) / ry);
    let mut dth = ang((x1 - cx1) / rx, (y1 - cy1) / ry, (-x1 - cx1) / rx, (-y1 - cy1) / ry);
    if !sweep && dth > 0.0 {
        dth -= std::f32::consts::TAU;
    } else if sweep && dth < 0.0 {
        dth += std::f32::consts::TAU;
    }
    let n = ((dth.abs() / std::f32::consts::TAU) * 32.0).ceil().max(2.0) as usize;
    for k in 1..=n {
        let t = th1 + dth * k as f32 / n as f32;
        let (x, y) = (rx * t.cos(), ry * t.sin());
        out.push(pos2(cs * x - sn * y + cx, sn * x + cs * y + cy));
    }
}

enum Tok {
    Cmd(char),
    Num(f32),
}

fn tokenize(d: &str) -> Vec<Tok> {
    let mut out = Vec::new();
    let b = d.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i] as char;
        if c.is_ascii_alphabetic() && c != 'e' && c != 'E' {
            out.push(Tok::Cmd(c));
            i += 1;
        } else if c == '-' || c == '.' || c.is_ascii_digit() {
            let st = i;
            let mut seen_dot = c == '.';
            i += 1;
            while i < b.len() {
                let ch = b[i] as char;
                if ch.is_ascii_digit() {
                    i += 1;
                } else if ch == '.' && !seen_dot {
                    seen_dot = true;
                    i += 1;
                } else if (ch == 'e' || ch == 'E') && i + 1 < b.len() {
                    i += 1;
                    if b[i] == b'-' || b[i] == b'+' {
                        i += 1;
                    }
                } else {
                    break;
                }
            }
            out.push(Tok::Num(d[st..i].parse().unwrap_or(0.0)));
        } else {
            i += 1;
        }
    }
    out
}

pub fn icon_rect(center: Pos2, size: f32) -> Rect {
    Rect::from_center_size(center, vec2(size, size))
}
