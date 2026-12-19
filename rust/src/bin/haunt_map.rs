//! Haunt-map: HAUNT 4.6.1 in a window, with a map that draws itself as you
//! explore above the game text.  The game is exactly the console game (same
//! rules, same engine); the window shows its output, sends it your typed
//! commands, and draws the explored part of the area you are in from what
//! src/automap.rs has seen in working memory.  The game clock and score are
//! at the top right, gammax gives the next move, and at midnight the ghost
//! moose charges through the map.
#![windows_subsystem = "windows"]

use eframe::egui::{
    self, text::LayoutJob, Align, Align2, Color32, FontData, FontDefinitions, FontFamily, FontId, Key,
    Pos2, Rect, Stroke, TextFormat, TextureHandle, TextureOptions, Vec2,
};
use haunt::automap::MapView;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Instant;

/// "22:04" -> "10:04 pm"
fn clock12(t: &str) -> String {
    let mut it = t.split(':');
    match (it.next().and_then(|h| h.parse::<u32>().ok()), it.next()) {
        (Some(h), Some(m)) => {
            let (h12, ap) = match h % 24 { 0 => (12, "am"), 12 => (12, "pm"), x if x < 12 => (x, "am"), x => (x - 12, "pm") };
            format!("{}:{} {}", h12, m, ap)
        }
        _ => t.to_string(),
    }
}

/// Additive soft glow: concentric discs in premultiplied colour with zero alpha.
fn glow(p: &egui::Painter, c: Pos2, r: f32, col: [u8; 3], k: f32) {
    const N: usize = 14;
    for i in 0..N {
        let f = 1.0 - i as f32 / N as f32; // radius fraction, 1 -> small
        let a = k * 0.055 * (1.0 - f).powf(0.6) + if i == N - 1 { k * 0.15 } else { 0.0 };
        let s = |v: u8| ((v as f32) * a).min(255.0) as u8;
        p.circle_filled(c, r * f, Color32::from_rgba_premultiplied(s(col[0]), s(col[1]), s(col[2]), 0));
    }
}

/// Midnight: the ghost moose charges out of the distance, grows until it
/// fills the picture, runs through you, and leaves a cold flash behind.
fn draw_moose(p: &egui::Painter, r: Rect, tex: &[TextureHandle; 2], t: f32, from: f32) {
    const RUN: f32 = 2.5;
    let at = |t: f32| -> Option<(Rect, usize, f32)> {
        if !(0.0..=RUN).contains(&t) { return None; }
        let q = t / RUN;
        let h = r.height() * 0.2 * (30.0f32).powf(q * q * 0.6 + q * 0.4);   // accelerating towards you
        let cx = r.center().x + r.width() * from * (1.0 - q).powi(2);
        let bob = (t * 16.0).sin().abs() * h * 0.035;
        let cy = r.top() + r.height() * (0.56 - 0.1 * q) - bob;
        let fade = (t / 0.35).min(1.0) * if q > 0.85 { ((1.0 - q) / 0.15).max(0.0) } else { 1.0 };
        let frame = ((t * 8.0) as usize) % 2;
        Some((Rect::from_center_size(Pos2::new(cx, cy), Vec2::splat(h)), frame, fade))
    };
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    // afterimages first, then the moose
    for i in (0..4).rev() {
        if let Some((rect, frame, fade)) = at(t - i as f32 * 0.07) {
            let k = fade * if i == 0 { 0.62 } else { 0.14 / i as f32 };
            let v = (255.0 * k) as u8;
            p.image(tex[frame].id(), rect, uv, Color32::from_rgba_premultiplied(v, v, v, 0));
        }
    }
    // passing through: a cold flash, then the chill fades
    let f = if t < RUN - 0.25 { 0.0 } else if t < RUN { (t - (RUN - 0.25)) / 0.25 } else { (1.0 - (t - RUN) / 0.9).max(0.0) };
    if f > 0.0 {
        let a = f * f;
        p.rect_filled(r, 0.0, Color32::from_rgba_premultiplied((90.0 * a) as u8, (125.0 * a) as u8, (145.0 * a) as u8, 0));
    }
}

// ---------------------------------------------------------------------------
// The map pane.

const PARCH: Color32 = Color32::from_rgb(233, 223, 198);
const DIM: Color32 = Color32::from_rgb(167, 159, 139);
const ROOM: Color32 = Color32::from_rgb(30, 32, 44);
const EDGE: Color32 = Color32::from_rgb(112, 104, 86);
const HERE: Color32 = Color32::from_rgb(92, 62, 28);
const AMBER: Color32 = Color32::from_rgb(242, 184, 92);
const PATH: Color32 = Color32::from_rgb(150, 132, 92);
const THING: Color32 = Color32::from_rgb(150, 205, 180);

fn exit_sign(c: char) -> &'static str {
    match c { '^' => "↑", 'v' => "↓", '=' => "↕", _ => "+" }
}

/// Draw the explored part of the area inside `r`.  Returns the lines of the
/// key (signs used, objects by letter) for the caller to place.
fn draw_map(p: &egui::Painter, r: Rect, v: &MapView, t: f32) -> Vec<String> {
    let cols = (v.x1 - v.x0 + 1) as f32;
    let rows = (v.y1 - v.y0 + 1) as f32;
    let (cw, ch) = if v.grid {
        let s = (r.width() / cols).min(r.height() / rows).min(58.0);
        (s, s)
    } else {
        let w = (r.width() / cols).min(210.0);
        let h = (r.height() / rows).min(w * 0.62).min(120.0);
        (w, h)
    };
    let origin = Pos2::new(r.center().x - cw * cols / 2.0, r.center().y - ch * rows / 2.0);
    let centre = |x: i32, y: i32| Pos2::new(origin.x + (x - v.x0) as f32 * cw + cw / 2.0, origin.y + (v.y1 - y) as f32 * ch + ch / 2.0);
    let (bw, bh) = if v.grid { (cw * 0.72, ch * 0.72) } else { (cw * 0.82, ch * 0.64) };
    let boxr = |x: i32, y: i32| Rect::from_center_size(centre(x, y), Vec2::new(bw, bh));

    // landmarks: the house, the garage
    for &(x, y, m) in &v.marks {
        if v.cell(x, y).is_some() {
            continue;
        }
        let b = Rect::from_center_size(centre(x, y), Vec2::new(cw * 0.96, ch * 0.96));
        if m == '#' {
            p.rect_filled(b, 3.0, Color32::from_rgb(52, 44, 40));
            p.rect_stroke(b, 3.0, Stroke::new(1.5_f32, EDGE));
            p.text(b.center(), Align2::CENTER_CENTER, "house", FontId::monospace((cw * 0.24).clamp(8.0, 13.0)), DIM);
        } else {
            p.rect_stroke(boxr(x, y), 3.0, Stroke::new(1.0_f32, Color32::from_rgb(70, 66, 58)));
            p.text(centre(x, y), Align2::CENTER_CENTER, m.to_string(), FontId::monospace((cw * 0.4).clamp(9.0, 18.0)), DIM);
        }
    }
    // paths walked
    for &(a, b) in &v.links {
        p.line_segment([centre(a.0, a.1), centre(b.0, b.1)], Stroke::new(if v.grid { 2.5_f32 } else { 3.5 }, PATH));
    }
    // places visited
    let lab = FontId::monospace(if v.grid { (cw * 0.42).clamp(9.0, 18.0) } else { (cw / 11.0).clamp(10.0, 15.0) });
    let small = FontId::monospace((cw / 15.0).clamp(9.0, 12.0));
    for c in &v.cells {
        let b = boxr(c.x, c.y);
        if c.here {
            let k = 0.75 + 0.25 * (t * 2.2).sin();
            glow(p, b.center(), bw.max(bh) * 0.9, [255, 200, 120], k);
        }
        p.rect_filled(b, 5.0, if c.here { HERE } else { ROOM });
        p.rect_stroke(b, 5.0, Stroke::new(if c.here { 2.0_f32 } else { 1.2 }, if c.here { AMBER } else { EDGE }));
        if v.grid {
            let s = if c.here {
                "@".to_string()
            } else if let Some(l) = c.letter {
                l.to_string()
            } else if !c.label.is_empty() {
                c.label.clone()
            } else {
                c.exit.map(|e| exit_sign(e).to_string()).unwrap_or_default()
            };
            let col = if c.here { AMBER } else if c.letter.is_some() { THING } else { DIM };
            p.text(b.center(), Align2::CENTER_CENTER, s, lab.clone(), col);
        } else {
            p.text(b.center_top() + Vec2::new(0.0, bh * 0.16), Align2::CENTER_TOP, &c.label, lab.clone(), if c.here { AMBER } else { PARCH });
            if let Some(e) = c.exit {
                p.text(b.right_top() + Vec2::new(-6.0, 3.0), Align2::RIGHT_TOP, exit_sign(e), small.clone(), AMBER);
            }
            if !c.objects.is_empty() {
                // as many objects as fit on two short lines
                let per = ((bw / (small.size * 0.62)) as usize).max(6);
                let mut lines: Vec<String> = vec![String::new()];
                for o in &c.objects {
                    let l = lines.last_mut().unwrap();
                    if !l.is_empty() && l.len() + o.len() + 2 > per {
                        if lines.len() == 2 { lines[1].push('…'); break; }
                        lines.push(String::new());
                    }
                    let l = lines.last_mut().unwrap();
                    if !l.is_empty() { l.push_str(", "); }
                    l.push_str(o);
                }
                for (i, l) in lines.iter().enumerate() {
                    p.text(b.center_bottom() - Vec2::new(0.0, bh * 0.12 + (lines.len() - 1 - i) as f32 * small.size * 1.2),
                           Align2::CENTER_BOTTOM, l, small.clone(), THING);
                }
            }
        }
    }
    // the ways you can go from here now: arrows out of your room
    if let Some(c) = v.cells.iter().find(|c| c.here) {
        let b = boxr(c.x, c.y);
        let len = if v.grid { (cw * 0.42).max(10.0) } else { (cw - bw).max(ch - bh).max(26.0) * 0.8 };
        let pulse = 0.7 + 0.3 * (t * 3.0).sin();
        let col = Color32::from_rgba_unmultiplied(255, 214, 140, (255.0 * pulse) as u8);
        let head = if v.grid { 5.0 } else { 7.0 };
        let arrow = |from: Pos2, dir: Vec2, len: f32| {
            let to = from + dir * len;
            p.line_segment([from, to], Stroke::new(2.5_f32, col));
            let n = Vec2::new(-dir.y, dir.x);
            p.add(egui::Shape::convex_polygon(vec![to + dir * head, to - dir * head * 0.4 + n * head, to - dir * head * 0.4 - n * head], col, Stroke::NONE));
        };
        for &d in &v.open {
            match d {
                'N' => arrow(b.center_top(), Vec2::new(0.0, -1.0), len.min((ch - bh) * 0.9).max(8.0)),
                'S' => arrow(b.center_bottom(), Vec2::new(0.0, 1.0), len.min((ch - bh) * 0.9).max(8.0)),
                'E' => arrow(b.right_center(), Vec2::new(1.0, 0.0), len.min((cw - bw) * 0.9).max(8.0)),
                'W' => arrow(b.left_center(), Vec2::new(-1.0, 0.0), len.min((cw - bw) * 0.9).max(8.0)),
                _ => {}
            }
        }
        // up and down: a stair badge on the room's right, a triangle pointing
        // up at the top corner and down at the bottom corner
        let tri = if v.grid { 5.0 } else { 8.0 };
        let f = FontId::monospace(if v.grid { 9.0 } else { 11.0 });
        if v.open.contains(&'U') {
            let c0 = b.right_top() + Vec2::new(tri + 4.0, tri + 2.0);
            p.add(egui::Shape::convex_polygon(vec![c0 + Vec2::new(0.0, -tri), c0 + Vec2::new(tri, tri * 0.7), c0 + Vec2::new(-tri, tri * 0.7)], col, Stroke::NONE));
            if !v.grid {
                p.text(c0 + Vec2::new(tri + 3.0, 0.0), Align2::LEFT_CENTER, "up", f.clone(), col);
            }
        }
        if v.open.contains(&'D') {
            let c0 = b.right_bottom() + Vec2::new(tri + 4.0, -tri - 2.0);
            p.add(egui::Shape::convex_polygon(vec![c0 + Vec2::new(0.0, tri), c0 + Vec2::new(tri, -tri * 0.7), c0 + Vec2::new(-tri, -tri * 0.7)], col, Stroke::NONE));
            if !v.grid {
                p.text(c0 + Vec2::new(tri + 3.0, 0.0), Align2::LEFT_CENTER, "down", f.clone(), col);
            }
        }
    }
    let mut key = Vec::new();
    let mut signs = vec![if v.grid { "@ you" } else { "glowing room: you are here" }.to_string()];
    if !v.open.is_empty() {
        signs.push("arrows: ways you can go now".into());
    }
    if v.has_exits() {
        signs.push("↑ ↓ ↕ + where you left the area".into());
    }
    if !v.legend.is_empty() {
        signs.push(v.legend.replace("# the house, ", ""));
    }
    key.push(signs.join("   "));
    for c in &v.cells {
        if let Some(l) = c.letter {
            key.push(format!("{}  {}", l, c.objects.join(", ")));
        }
    }
    key
}

// ---------------------------------------------------------------------------
// The midnight bell: twelve deep strokes, synthesised once as a WAV in
// memory and played with the Windows sound API (silent elsewhere).

/// Seconds between strokes; the moose charges on the twelfth.
const BELL_GAP: f32 = 1.15;

fn bell_wav() -> &'static [u8] {
    static WAV: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    WAV.get_or_init(|| {
        let rate = 22050u32;
        let strokes = 12;
        let tail = 5.0f32;
        let n = ((BELL_GAP * (strokes - 1) as f32 + tail) * rate as f32) as usize;
        let mut buf = vec![0f32; n];
        // a church bell's partials over a deep fundamental: hum, prime,
        // minor third, fifth, nominal, with the higher ones dying faster
        let f0 = 98.0f32;
        let partials: [(f32, f32, f32); 6] = [
            (0.5, 0.55, 3.2), (1.0, 1.0, 2.6), (1.19, 0.45, 1.8), (1.5, 0.3, 1.4), (2.0, 0.5, 1.1), (2.66, 0.18, 0.6),
        ];
        for k in 0..strokes {
            let start = (k as f32 * BELL_GAP * rate as f32) as usize;
            for i in 0..((tail * rate as f32) as usize) {
                let t = i as f32 / rate as f32;
                // a soft strike: a few milliseconds to full, then the ring
                let attack = (t / 0.006).min(1.0);
                let mut v = 0.0;
                for &(m, amp, decay) in &partials {
                    // slight beating, as in a real bell
                    let f = f0 * m;
                    v += amp * (-t / decay).exp() * ((2.0 * std::f32::consts::PI * f * t).sin() + 0.25 * (2.0 * std::f32::consts::PI * (f * 1.003) * t).sin());
                }
                // the clapper's thud
                v += 0.6 * (-t / 0.03).exp() * (2.0 * std::f32::consts::PI * 70.0 * t).sin();
                if start + i < n {
                    buf[start + i] += attack * v;
                }
            }
        }
        let peak = buf.iter().fold(0f32, |a, &x| a.max(x.abs())).max(1e-6);
        let mut out = Vec::with_capacity(44 + n * 2);
        let data = (n * 2) as u32;
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + data).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&(rate * 2).to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&data.to_le_bytes());
        for x in buf {
            out.extend_from_slice(&((x / peak * 0.85 * 32767.0) as i16).to_le_bytes());
        }
        out
    })
}

#[cfg(windows)]
fn ring_midnight() {
    #[link(name = "winmm")]
    unsafe extern "system" {
        fn PlaySoundA(sound: *const u8, module: *mut core::ffi::c_void, flags: u32) -> i32;
    }
    const SND_ASYNC: u32 = 0x0001;
    const SND_NODEFAULT: u32 = 0x0002;
    const SND_MEMORY: u32 = 0x0004;
    let wav = bell_wav();
    // the WAV is static, so it outlives the asynchronous playback
    unsafe {
        PlaySoundA(wav.as_ptr(), std::ptr::null_mut(), SND_ASYNC | SND_NODEFAULT | SND_MEMORY);
    }
}

/// Mac and Linux: write the bell to a temporary file once and hand it to the
/// system's sound player (afplay on a Mac; PipeWire, PulseAudio or ALSA on
/// Linux). If no player is found the moose comes silently.
#[cfg(not(windows))]
fn ring_midnight() {
    let path = std::env::temp_dir().join("haunt-midnight-bell.wav");
    if std::fs::write(&path, bell_wav()).is_err() {
        return;
    }
    let players: &[&str] = if cfg!(target_os = "macos") { &["afplay"] } else { &["pw-play", "paplay", "aplay"] };
    std::thread::spawn(move || {
        for p in players {
            let mut c = std::process::Command::new(p);
            if *p == "aplay" { c.arg("-q"); }
            let ok = c.arg(&path)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if ok { break; }
        }
    });
}

// ---------------------------------------------------------------------------
// The game runs on its own thread; these are the messages it sends.

enum Msg { Out(String), Place(String), Status(String, i64), Map(Option<MapView>), Ended }

struct Game { tx: Sender<String>, rx: Receiver<Msg> }

fn start_game(ctx: egui::Context) -> Game {
    let (cmd_tx, cmd_rx) = channel::<String>();
    let (msg_tx, msg_rx) = channel::<Msg>();
    std::thread::spawn(move || {
        let mut eng = haunt::new_game(true, None);
        eng.automap = Some(haunt::automap::AutoMap::new());
        let (t0, c0) = (msg_tx.clone(), ctx.clone());
        eng.map_hook = Some(Box::new(move |v: Option<MapView>| {
            let _ = t0.send(Msg::Map(v));
            c0.request_repaint();
        }));
        let (t1, c1) = (msg_tx.clone(), ctx.clone());
        eng.out.sink = Some(Box::new(move |b: &[u8]| {
            let s: String = b.iter().filter(|&&c| c == b'\n' || (32..127).contains(&c)).map(|&c| c as char).collect();
            let _ = t1.send(Msg::Out(s));
            c1.request_repaint();
        }));
        let (t2, c2) = (msg_tx.clone(), ctx.clone());
        eng.place_hook = Some(Box::new(move |p: String| {
            let _ = t2.send(Msg::Place(p));
            c2.request_repaint();
        }));
        let (t3, c3) = (msg_tx.clone(), ctx.clone());
        eng.status_hook = Some(Box::new(move |time: String, score: i64| {
            let _ = t3.send(Msg::Status(time, score));
            c3.request_repaint();
        }));
        eng.input = Box::new(move || cmd_rx.recv().ok());
        let _ = haunt::play(&mut eng);
        eng.out.flush();
        let _ = msg_tx.send(Msg::Ended);
        ctx.request_repaint();
    });
    Game { tx: cmd_tx, rx: msg_rx }
}

// ---------------------------------------------------------------------------

struct App {
    game: Game,
    /// transcript: (text, kind) -- kind 0 game, 1 typed by the player, 2 gammax
    text: Vec<(String, u8)>,
    place: String,
    map: Option<MapView>,
    clock: String,
    score: i64,
    guide: haunt::hint::Guide,
    /// the gammax hint on show (until the next command)
    hint: Option<String>,
    input: String,
    hints_on: bool,
    ended: bool,
    t0: Instant,
    history: Vec<String>,
    hpos: usize,
    /// recent output, watched for the midnight moose
    recent: String,
    moose: Option<(Instant, f32)>,
    moose_tex: Option<[TextureHandle; 2]>,
    back_tex: Option<TextureHandle>,
}

/// The background painting's size, and its ghost window (x, y, width,
/// height), from paint/mapback/compose.py.
const BACK_W: f32 = 1800.0;
const BACK_H: f32 = 810.0;
const GHOST: (f32, f32, f32, f32) = (1602.5, 411.2, 33.2, 51.0);

impl App {
    fn new(cc: &eframe::CreationContext) -> App {
        let mut fonts = FontDefinitions::default();
        fonts.font_data.insert("plex".into(), FontData::from_static(include_bytes!("../../assets/fonts/IBMPlexMono-Regular.ttf")));
        fonts.font_data.insert("cormorant".into(), FontData::from_static(include_bytes!("../../assets/fonts/CormorantGaramond-MediumItalic.ttf")));
        fonts.families.get_mut(&FontFamily::Monospace).unwrap().insert(0, "plex".into());
        fonts.families.insert(FontFamily::Name("serif".into()), vec!["cormorant".into(), "plex".into()]);
        cc.egui_ctx.set_fonts(fonts);
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        App {
            game: start_game(cc.egui_ctx.clone()),
            text: Vec::new(),
            place: String::new(),
            map: None,
            clock: String::new(),
            score: 0,
            guide: haunt::hint::Guide::new(),
            hint: None,
            input: String::new(),
            hints_on: false,
            ended: false,
            t0: Instant::now(),
            history: Vec::new(),
            hpos: 0,
            recent: String::new(),
            moose: None,
            moose_tex: None,
            back_tex: None,
        }
    }

    fn back_texture(&mut self, ctx: &egui::Context) -> TextureHandle {
        if let Some(t) = &self.back_tex {
            return t.clone();
        }
        let img = image::load_from_memory_with_format(include_bytes!("../../assets/img/MapBack.webp"), image::ImageFormat::WebP).expect("background").to_rgba8();
        let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
        let t = ctx.load_texture("mapback", ci, TextureOptions::LINEAR);
        self.back_tex = Some(t.clone());
        t
    }

    /// The painted house behind the map, dimmed so the map reads, with a
    /// ghost now and then at an upper window of the right wing.
    fn draw_background(&mut self, ctx: &egui::Context, p: &egui::Painter, r: Rect, t: f32) {
        let back = self.back_texture(ctx);
        // cover the pane: full width, cropped top and bottom (keep the ground)
        let (iw, ih) = (BACK_W, BACK_H);
        let scale = (r.width() / iw).max(r.height() / ih);
        let (vw, vh) = (r.width() / scale / iw, r.height() / scale / ih);
        let u0 = (1.0 - vw) * 0.5;
        let v0 = (1.0 - vh) * 0.62;
        let uv = Rect::from_min_size(Pos2::new(u0, v0), Vec2::new(vw, vh));
        p.image(back.id(), r, uv, Color32::WHITE);
        // the ghost: every two minutes it drifts into the window from the
        // side, lingers a while, and drifts out the other way
        let q = (t + 104.0).rem_euclid(120.0);
        let (a, slide) = if q < 3.0 {
            (q / 3.0, 1.0 - q / 3.0)
        } else if q < 15.0 {
            (1.0, 0.0)
        } else if q < 18.0 {
            (1.0 - (q - 15.0) / 3.0, -(q - 15.0) / 3.0)
        } else {
            (0.0, 0.0)
        };
        if a > 0.0 {
            let to_screen = |x: f32, y: f32| Pos2::new(r.left() + (x / iw - u0) / vw * r.width(), r.top() + (y / ih - v0) / vh * r.height());
            let w = Rect::from_min_max(to_screen(GHOST.0, GHOST.1), to_screen(GHOST.0 + GHOST.2, GHOST.1 + GHOST.3));
            let wp = p.with_clip_rect(w.shrink(1.0));
            let sway = (t * 0.9).sin() * w.width() * 0.06 + slide * w.width() * 1.1;
            let cx = w.center().x + sway;
            let hr = w.width() * 0.22;
            let head = Pos2::new(cx, w.top() + w.height() * 0.3 + (t * 1.3).sin() * 1.0);
            let k = a * 0.8;
            let pale = |al: f32| Color32::from_rgba_unmultiplied(222, 240, 250, (255.0 * al) as u8);
            glow(&wp, head + Vec2::new(0.0, hr), w.width() * 0.9, [190, 225, 240], k * 0.9);
            // robe: from the shoulders to a ragged hem below the sill
            let mut robe = vec![head + Vec2::new(-hr * 0.8, hr * 0.5), head + Vec2::new(hr * 0.8, hr * 0.5)];
            let hem = w.bottom() + 2.0;
            for i in 0..=6 {
                let f = i as f32 / 6.0;
                let x = cx + hr * 1.5 - f * hr * 3.0;
                robe.push(Pos2::new(x, hem - if i % 2 == 0 { 0.0 } else { hr * 0.5 } + (t * 2.0 + f * 5.0).sin()));
            }
            wp.add(egui::Shape::convex_polygon(robe.clone(), pale(k * 0.7), Stroke::NONE));
            wp.circle_filled(head, hr, pale(k));
            // dark eyes that blink, rarely: a short blink every nine seconds or so
            let eye = Color32::from_rgba_unmultiplied(4, 10, 16, (255.0 * a) as u8);
            let blink = (t + 2.0).rem_euclid(9.3) < 0.16;
            for side in [-1.0, 1.0] {
                let e = head + Vec2::new(side * hr * 0.38, -hr * 0.05);
                if blink {
                    wp.line_segment([e - Vec2::new(hr * 0.2, 0.0), e + Vec2::new(hr * 0.2, 0.0)], Stroke::new(1.0_f32, eye));
                } else {
                    wp.add(egui::Shape::ellipse_filled(e, Vec2::new(hr * 0.2, hr * 0.3), eye));
                }
            }
            // the window bars stay in front of it
            let bar = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(8, 9, 12, 200));
            wp.line_segment([Pos2::new(w.center().x, w.top()), Pos2::new(w.center().x, w.bottom())], bar);
            wp.line_segment([Pos2::new(w.left(), w.top() + w.height() * 0.55), Pos2::new(w.right(), w.top() + w.height() * 0.55)], bar);
        }
        // dim it so the map stands out
        p.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(8, 9, 14, 120));
    }

    fn moose_textures(&mut self, ctx: &egui::Context) -> [TextureHandle; 2] {
        if let Some(t) = &self.moose_tex {
            return t.clone();
        }
        let load = |name: &str, bytes: &[u8]| {
            let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).expect("moose").to_rgba8();
            let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
            ctx.load_texture(name, ci, TextureOptions::LINEAR)
        };
        let t = [load("moose0", include_bytes!("../../assets/img/GhostMoose0.png")),
                 load("moose1", include_bytes!("../../assets/img/GhostMoose1.png"))];
        self.moose_tex = Some(t.clone());
        t
    }

    fn push_out(&mut self, s: String) {
        self.guide.output(&s);
        self.recent.push_str(&s);
        if self.recent.contains("runs right through you and disappears") {
            let from = if self.recent.contains("out of a wall") { -0.32 } else { 0.0 };
            // the bell tolls twelve; the moose comes with the last stroke
            ring_midnight();
            self.moose = Some((Instant::now() + std::time::Duration::from_secs_f32(BELL_GAP * 11.0), from));
            self.recent.clear();
        } else if self.recent.len() > 600 {
            let cut = self.recent.len() - 300;
            let cut = (cut..self.recent.len()).find(|&i| self.recent.is_char_boundary(i)).unwrap_or(0);
            self.recent.drain(..cut);
        }
        match self.text.last_mut() {
            Some((last, 0)) => last.push_str(&s),
            _ => self.text.push((s, 0)),
        }
    }

    fn send(&mut self) {
        let line = std::mem::take(&mut self.input);
        if line.trim().eq_ignore_ascii_case("gammax") {
            self.hints_on = !self.hints_on;
            self.text.push((format!("{}\n", line.trim()), 2));
            if self.hints_on {
                let h = self.guide.hint(&self.place);
                self.text.push(("  Hints on: the next move will be shown after every turn (gammax again to stop).\n".into(), 2));
                self.text.push((format!("  Next move:  {}\n", h), 2));
                self.hint = Some(h);
            } else {
                self.text.push(("  Hints off.\n".into(), 2));
                self.hint = None;
            }
            self.text.push(("*".into(), 0));
            return;
        }
        self.guide.typed(&line, &self.place);
        self.text.push((format!("{}\n", line), 1));
        if !line.trim().is_empty() {
            self.history.push(line.clone());
        }
        self.hpos = self.history.len();
        self.hint = None;
        let _ = self.game.tx.send(line);
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(m) = self.game.rx.try_recv() {
            match m {
                Msg::Out(s) => self.push_out(s),
                Msg::Map(v) => self.map = v,
                Msg::Place(p) => {
                    self.place = p;
                    if self.hints_on && !self.ended {
                        let h = self.guide.hint(&self.place);
                        if let Some((last, 0)) = self.text.last_mut() {
                            if last.ends_with('*') {
                                last.pop();
                            }
                        }
                        self.text.push((format!("  Next move:  {}\n", h), 2));
                        self.text.push(("*".into(), 0));
                        self.hint = Some(h);
                    }
                }
                Msg::Status(t, sc) => {
                    self.clock = t;
                    self.score = sc;
                }
                Msg::Ended => {
                    self.ended = true;
                    self.push_out("\n\n  The adventure is over.  Press Enter to play again.\n".into());
                }
            }
        }

        let bg = Color32::from_rgb(11, 12, 17);
        let ink = Color32::from_rgb(216, 208, 191);
        let typed = Color32::from_rgb(226, 74, 64);
        let cheat = Color32::from_rgb(96, 214, 120);
        let mono = FontId::monospace(15.0);

        egui::CentralPanel::default().frame(egui::Frame::none().fill(bg)).show(ctx, |ui| {
            let full = ui.available_rect_before_wrap();
            // the map pane: about half the window, leaving the text at least 240 px
            let ph = (full.height() * 0.52).min(full.height() - 240.0).max(160.0);
            let prect = Rect::from_min_size(full.min, Vec2::new(full.width(), ph));
            let painter = ui.painter_at(prect);
            let t = self.t0.elapsed().as_secs_f32();
            self.draw_background(ctx, &painter, prect, t);
            let inner = Rect::from_min_max(prect.min + Vec2::new(40.0, 62.0), prect.max - Vec2::new(40.0, 64.0));
            let caption = match &self.map {
                Some(v) => {
                    let key = draw_map(&painter, inner, v, t);
                    let f = FontId::monospace(12.0);
                    let kw = key.iter().map(|l| l.chars().count()).max().unwrap_or(0) as f32 * 7.3;
                    painter.rect_filled(Rect::from_min_size(prect.left_top() + Vec2::new(14.0, 10.0), Vec2::new(kw.max(150.0) + 18.0, 26.0 + key.len() as f32 * 16.0 + 4.0)), 6.0, Color32::from_black_alpha(140));
                    for (i, l) in key.iter().enumerate() {
                        painter.text(prect.left_top() + Vec2::new(22.0, 36.0 + i as f32 * 16.0), Align2::LEFT_TOP, l, f.clone(), DIM);
                    }
                    v.title.clone()
                }
                None => {
                    let msg = if self.place == "A BUS" { "On the bus" } else if self.place.is_empty() { "" } else { "No map here" };
                    if !msg.is_empty() {
                        painter.text(prect.center(), Align2::CENTER_CENTER, "(the map starts when you set foot somewhere)", FontId::monospace(13.0), DIM);
                    }
                    msg.to_string()
                }
            };
            if let Some((t0, from)) = self.moose.filter(|(t0, _)| Instant::now() >= *t0) {
                let mt = t0.elapsed().as_secs_f32();
                if mt > 3.4 {
                    self.moose = None;
                } else {
                    let tex = self.moose_textures(ctx);
                    draw_moose(&painter, prect, &tex, mt, from);
                }
            }
            painter.text(prect.left_top() + Vec2::new(22.0, 16.0), Align2::LEFT_TOP, "HAUNT 4.6.1  -  map", FontId::monospace(12.0), DIM);
            let cap = FontId::new(30.0, FontFamily::Name("serif".into()));
            let cpos = prect.left_bottom() + Vec2::new(24.0, -14.0);
            painter.text(cpos + Vec2::new(1.5, 1.5), Align2::LEFT_BOTTOM, &caption, cap.clone(), Color32::from_black_alpha(200));
            painter.text(cpos, Align2::LEFT_BOTTOM, &caption, cap, PARCH);
            // game clock and score, top right
            if !self.clock.is_empty() {
                let status = format!("{}    Score {}", clock12(&self.clock), self.score);
                let f = FontId::monospace(15.0);
                let pos = prect.right_top() + Vec2::new(-22.0, 16.0);
                let g = painter.layout_no_wrap(status.clone(), f.clone(), Color32::WHITE);
                let bg_r = Rect::from_min_size(pos - Vec2::new(g.size().x + 12.0, 6.0), g.size() + Vec2::new(24.0, 12.0));
                painter.rect_filled(bg_r, 6.0, Color32::from_black_alpha(120));
                painter.text(pos, Align2::RIGHT_TOP, status, f, PARCH);
            }
            // gammax: the next move, in green, until the next command
            if let Some(h) = &self.hint {
                let f = FontId::monospace(18.0);
                let msg = format!("Next move:  {}", h);
                let pos = prect.right_bottom() + Vec2::new(-24.0, -18.0);
                let g = painter.layout_no_wrap(msg.clone(), f.clone(), Color32::WHITE);
                let bg_r = Rect::from_min_size(pos - Vec2::new(g.size().x + 14.0, g.size().y + 8.0), g.size() + Vec2::new(28.0, 16.0));
                painter.rect_filled(bg_r, 8.0, Color32::from_black_alpha(170));
                painter.rect_stroke(bg_r, 8.0, Stroke::new(1.5_f32, Color32::from_rgb(96, 214, 120)));
                painter.text(pos, Align2::RIGHT_BOTTOM, msg, f, Color32::from_rgb(110, 230, 135));
            }
            ui.painter().line_segment([Pos2::new(full.left(), full.top() + ph), Pos2::new(full.right(), full.top() + ph)], Stroke::new(1.0_f32, Color32::from_rgb(42, 42, 51)));

            // transcript + input line
            let trect = Rect::from_min_max(Pos2::new(full.left() + 28.0, full.top() + ph + 10.0), Pos2::new(full.right() - 20.0, full.bottom() - 8.0));
            let mut tui = ui.new_child(egui::UiBuilder::new().max_rect(trect).layout(egui::Layout::top_down(Align::LEFT)));
            let input_h = 30.0;
            egui::ScrollArea::vertical()
                .max_height(trect.height() - input_h)
                .auto_shrink([false, false])
                .stick_to_bottom(true)
                .show(&mut tui, |ui| {
                    let mut job = LayoutJob::default();
                    job.wrap.max_width = ui.available_width();
                    for (s, is_in) in &self.text {
                        let color = match is_in { 1 => typed, 2 => cheat, _ => ink };
                        job.append(s, 0.0, TextFormat { font_id: mono.clone(), color, ..Default::default() });
                    }
                    ui.label(job);
                });
            let resp = tui.add(
                egui::TextEdit::singleline(&mut self.input)
                    .font(mono.clone())
                    .text_color(typed)
                    .desired_width(f32::INFINITY)
                    .frame(false)
                    .hint_text(if self.ended { "press Enter to play again" } else { "type a command and press Enter  (n, s, e, w, look, inven, score, help …)" }),
            );
            if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                if self.ended {
                    self.input.clear();
                    self.game = start_game(ctx.clone());
                    self.text.clear();
                    self.guide = haunt::hint::Guide::new();
                    self.hint = None;
                    self.clock.clear();
                    self.score = 0;
                    self.map = None;
                    self.place.clear();
                    self.hints_on = false;
                    self.ended = false;
                } else {
                    self.send();
                }
            }
            if !self.history.is_empty() && resp.has_focus() {
                if ui.input(|i| i.key_pressed(Key::ArrowUp)) && self.hpos > 0 {
                    self.hpos -= 1;
                    self.input = self.history[self.hpos].clone();
                }
                if ui.input(|i| i.key_pressed(Key::ArrowDown)) && self.hpos < self.history.len() {
                    self.hpos += 1;
                    self.input = self.history.get(self.hpos).cloned().unwrap_or_default();
                }
            }
            resp.request_focus();
        });
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }
}

fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Haunt-map")
            .with_inner_size([1200.0, 900.0])
            .with_min_inner_size([720.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native("Haunt-map", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
