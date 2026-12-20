// SPDX-License-Identifier: Zlib

//! Prototype P2: single-line text field with cursor, selection and IME composition.
//!
//! Layout and shaping: `cosmic-text`. Window and IME events: `winit`. Presenting: `softbuffer`.
//! Every IME and key event is appended to `ime-events.log` (current folder) and shown on screen.

use std::io::Write;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::Instant;

use cosmic_text::{Attrs, Buffer, Color, Cursor, Family, FontSystem, Metrics, Shaping, SwashCache};
use unicode_segmentation::UnicodeSegmentation;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, Ime, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{Window, WindowId};

const FIELD_X: f32 = 20.0;
const FIELD_Y: f32 = 70.0;
const PAD: f32 = 10.0;
const FONT: f32 = 28.0;
const LINE: f32 = 40.0;
const SAMPLE: &str = "Hello שלום مرحبا 日本語 😀 ñ";

struct App {
    start: Instant,
    log: std::fs::File,
    events: Vec<String>,
    window: Option<Rc<Window>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    fonts: FontSystem,
    swash: SwashCache,
    text: String,
    caret: usize,
    anchor: Option<usize>,
    preedit: Option<(String, Option<(usize, usize)>)>,
    mods: ModifiersState,
    mouse: PhysicalPosition<f64>,
    dragging: bool,
    last_area: Option<(i32, i32)>,
}

impl App {
    fn note(&mut self, msg: String) {
        let line = format!("{:>8.3}s {msg}", self.start.elapsed().as_secs_f64());
        let _ = writeln!(self.log, "{line}");
        println!("{line}");
        self.events.push(line);
        if self.events.len() > 14 {
            self.events.remove(0);
        }
    }

    fn selection(&self) -> Option<(usize, usize)> {
        self.anchor.filter(|a| *a != self.caret).map(|a| (a.min(self.caret), a.max(self.caret)))
    }

    fn delete_selection(&mut self) -> bool {
        if let Some((a, b)) = self.selection() {
            self.text.replace_range(a..b, "");
            self.caret = a;
            self.anchor = None;
            true
        } else {
            false
        }
    }

    fn insert(&mut self, s: &str) {
        self.delete_selection();
        self.text.insert_str(self.caret, s);
        self.caret += s.len();
        self.anchor = None;
    }

    fn prev_boundary(&self, i: usize) -> usize {
        self.text[..i].grapheme_indices(true).next_back().map_or(0, |(k, _)| k)
    }

    fn next_boundary(&self, i: usize) -> usize {
        self.text[i..].grapheme_indices(true).nth(1).map_or(self.text.len(), |(k, _)| i + k)
    }

    fn shaped(&mut self, text: &str) -> Buffer {
        let mut b = Buffer::new(&mut self.fonts, Metrics::new(FONT, LINE));
        b.set_size(None, Some(LINE * 2.0));
        b.set_text(text, &Attrs::new().family(Family::SansSerif), Shaping::Advanced, None);
        b.shape_until_scroll(&mut self.fonts, false);
        b
    }

    /// X position (relative to the text origin) of the caret at byte index `i` of the shaped line.
    fn caret_x(buf: &Buffer, i: usize) -> f32 {
        let Some(run) = buf.layout_runs().next() else { return 0.0 };
        for g in run.glyphs {
            if i >= g.start && i < g.end {
                return if g.level.is_rtl() { g.x + g.w } else { g.x };
            }
        }
        match run.glyphs.last() {
            Some(g) if g.level.is_rtl() => g.x,
            Some(g) => g.x + g.w,
            None => 0.0,
        }
    }

    fn fill(canvas: &mut [u32], w: usize, h: usize, x: i32, y: i32, rw: u32, rh: u32, c: Color) {
        let [r, g, b, a] = [c.r(), c.g(), c.b(), c.a()].map(u32::from);
        for yy in y.max(0)..(y + rh as i32).min(h as i32) {
            for xx in x.max(0)..(x + rw as i32).min(w as i32) {
                let p = &mut canvas[yy as usize * w + xx as usize];
                let (dr, dg, db) = ((*p >> 16) & 255, (*p >> 8) & 255, *p & 255);
                let mix = |s: u32, d: u32| (s * a + d * (255 - a) + 127) / 255;
                *p = mix(r, dr) << 16 | mix(g, dg) << 8 | mix(b, db);
            }
        }
    }

    fn draw_buffer(&mut self, canvas: &mut [u32], w: usize, h: usize, buf: &mut Buffer, ox: i32, oy: i32, color: Color) {
        buf.draw(&mut self.fonts, &mut self.swash, color, |x, y, rw, rh, c| {
            Self::fill(canvas, w, h, x + ox, y + oy, rw, rh, c);
        });
    }

    fn redraw(&mut self) {
        let Some(window) = self.window.clone() else { return };
        let size = window.inner_size();
        let (Some(nw), Some(nh)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else { return };
        let (w, h) = (size.width as usize, size.height as usize);
        let mut canvas = vec![0x00F5_F5F7u32; w * h];
        let field_w = (w as f32 - FIELD_X * 2.0).max(50.0);
        Self::fill(&mut canvas, w, h, FIELD_X as i32, FIELD_Y as i32, field_w as u32, (LINE + PAD * 2.0) as u32, Color::rgb(255, 255, 255));
        let (ox, oy) = ((FIELD_X + PAD) as i32, (FIELD_Y + PAD) as i32);

        // Displayed text = before caret + preedit + after caret.
        let (before, after) = (self.text[..self.caret].to_owned(), self.text[self.caret..].to_owned());
        let pre = self.preedit.as_ref().map(|p| p.0.clone()).unwrap_or_default();
        let display = format!("{before}{pre}{after}");
        let mut buf = self.shaped(&display);

        // Selection highlight (committed text only).
        if let (Some((a, b)), true) = (self.selection(), pre.is_empty()) {
            let spans: Vec<(f32, f32)> = buf
                .layout_runs()
                .flat_map(|run| run.highlight(Cursor::new(0, a), Cursor::new(0, b)).collect::<Vec<_>>())
                .collect();
            for (x, sw) in spans {
                Self::fill(&mut canvas, w, h, ox + x as i32, oy, sw.ceil() as u32, LINE as u32, Color::rgba(80, 140, 255, 110));
            }
        }
        self.draw_buffer(&mut canvas, w, h, &mut buf, ox, oy, Color::rgb(17, 24, 39));

        // Preedit underline and IME caret.
        let pre_start = before.len();
        let caret_index = if let Some((_, cur)) = &self.preedit {
            pre_start + cur.map_or(pre.len(), |c| c.0.min(pre.len()))
        } else {
            self.caret
        };
        if !pre.is_empty() {
            let (x0, x1) = (Self::caret_x(&buf, pre_start), Self::caret_x(&buf, pre_start + pre.len()));
            Self::fill(&mut canvas, w, h, ox + x0.min(x1) as i32, oy + LINE as i32 - 3, (x1 - x0).abs().ceil() as u32, 2, Color::rgb(37, 99, 235));
        }
        let cx = Self::caret_x(&buf, caret_index);
        Self::fill(&mut canvas, w, h, ox + cx as i32, oy + 2, 2, LINE as u32 - 4, Color::rgb(17, 24, 39));

        // Tell the system where the candidate window should appear.
        let area = (ox + cx as i32, oy);
        if self.last_area != Some(area) {
            window.set_ime_cursor_area(PhysicalPosition::new(area.0, area.1), PhysicalSize::new(2, LINE as u32));
            self.last_area = Some(area);
        }

        // Help and event log.
        let help = "Type here. Win+Space switches to Japanese. F1: sample with RTL and emoji. F2: clear. Esc: quit.";
        let mut hb = self.shaped_small(help);
        self.draw_buffer(&mut canvas, w, h, &mut hb, 20, 20, Color::rgb(75, 85, 99));
        let log_text = self.events.join("\n");
        let mut lb = Buffer::new(&mut self.fonts, Metrics::new(13.0, 17.0));
        lb.set_size(Some(w as f32 - 40.0), None);
        lb.set_text(&log_text, &Attrs::new().family(Family::Monospace), Shaping::Advanced, None);
        lb.shape_until_scroll(&mut self.fonts, false);
        self.draw_buffer(&mut canvas, w, h, &mut lb, 20, 160, Color::rgb(55, 65, 81));

        if let Some(surface) = &mut self.surface {
            let _ = surface.resize(nw, nh);
            if let Ok(mut buffer) = surface.buffer_mut() {
                buffer.copy_from_slice(&canvas);
                let _ = buffer.present();
            }
        }
    }

    fn shaped_small(&mut self, text: &str) -> Buffer {
        let mut b = Buffer::new(&mut self.fonts, Metrics::new(15.0, 20.0));
        b.set_size(None, None);
        b.set_text(text, &Attrs::new().family(Family::SansSerif), Shaping::Advanced, None);
        b.shape_until_scroll(&mut self.fonts, false);
        b
    }

    fn move_caret(&mut self, to: usize) {
        if self.mods.shift_key() {
            self.anchor.get_or_insert(self.caret);
        } else {
            self.anchor = None;
        }
        self.caret = to;
    }

    fn key(&mut self, event: &winit::event::KeyEvent) {
        if event.state != ElementState::Pressed {
            return;
        }
        let text = event.text.as_ref().map(|t| t.to_string());
        self.note(format!("KEY {:?} text={:?} mods={:?}", event.logical_key, text, self.mods));
        match &event.logical_key {
            Key::Named(NamedKey::Backspace) => {
                if !self.delete_selection() && self.caret > 0 {
                    let p = self.prev_boundary(self.caret);
                    self.text.replace_range(p..self.caret, "");
                    self.caret = p;
                }
            }
            Key::Named(NamedKey::Delete) => {
                if !self.delete_selection() && self.caret < self.text.len() {
                    let n = self.next_boundary(self.caret);
                    self.text.replace_range(self.caret..n, "");
                }
            }
            Key::Named(NamedKey::ArrowLeft) => {
                let to = match self.selection() {
                    Some((a, _)) if !self.mods.shift_key() => a,
                    _ => self.prev_boundary(self.caret),
                };
                self.move_caret(to);
            }
            Key::Named(NamedKey::ArrowRight) => {
                let to = match self.selection() {
                    Some((_, b)) if !self.mods.shift_key() => b,
                    _ => self.next_boundary(self.caret),
                };
                self.move_caret(to);
            }
            Key::Named(NamedKey::Home) => self.move_caret(0),
            Key::Named(NamedKey::End) => self.move_caret(self.text.len()),
            Key::Named(NamedKey::F1) => {
                self.text = SAMPLE.to_owned();
                self.caret = self.text.len();
                self.anchor = None;
            }
            Key::Named(NamedKey::F2) => {
                self.text.clear();
                self.caret = 0;
                self.anchor = None;
            }
            Key::Character(c) if self.mods.control_key() && c.eq_ignore_ascii_case("a") => {
                self.anchor = Some(0);
                self.caret = self.text.len();
            }
            _ => {
                if !self.mods.control_key() && self.preedit.is_none() {
                    if let Some(t) = text.filter(|t| !t.chars().any(char::is_control)) {
                        self.insert(&t);
                    }
                }
            }
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        let attrs = Window::default_attributes().with_title("Dryn P2: text field with IME").with_inner_size(LogicalSize::new(760.0, 480.0));
        let window = Rc::new(el.create_window(attrs).expect("window"));
        window.set_ime_allowed(true);
        let ctx = softbuffer::Context::new(window.clone()).expect("context");
        self.surface = Some(softbuffer::Surface::new(&ctx, window.clone()).expect("surface"));
        self.window = Some(window);
        self.note("window created, IME allowed".to_owned());
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::ModifiersChanged(m) => self.mods = m.state(),
            WindowEvent::KeyboardInput { event, .. } => {
                if matches!(event.logical_key, Key::Named(NamedKey::Escape)) {
                    el.exit();
                    return;
                }
                self.key(&event);
            }
            WindowEvent::Ime(ime) => {
                match &ime {
                    Ime::Enabled => self.note("IME Enabled".to_owned()),
                    Ime::Disabled => {
                        self.note("IME Disabled".to_owned());
                        self.preedit = None;
                    }
                    Ime::Preedit(s, cur) => {
                        self.note(format!("IME Preedit {s:?} cursor={cur:?}"));
                        if s.is_empty() {
                            self.preedit = None;
                        } else {
                            if self.preedit.is_none() {
                                self.delete_selection();
                            }
                            self.preedit = Some((s.clone(), *cur));
                        }
                    }
                    Ime::Commit(s) => {
                        self.note(format!("IME Commit {s:?}"));
                        self.preedit = None;
                        self.insert(s);
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.mouse = position;
                if self.dragging {
                    self.click_at(position, true);
                }
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                self.dragging = state == ElementState::Pressed;
                if self.dragging {
                    let p = self.mouse;
                    self.click_at(p, self.mods.shift_key());
                }
            }
            WindowEvent::RedrawRequested => self.redraw(),
            _ => {}
        }
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}

impl App {
    fn click_at(&mut self, pos: PhysicalPosition<f64>, extend: bool) {
        let display = self.text.clone();
        let buf = self.shaped(&display);
        let x = pos.x as f32 - (FIELD_X + PAD);
        if let Some(c) = buf.hit(x, LINE / 2.0) {
            if extend {
                self.anchor.get_or_insert(self.caret);
            } else {
                self.anchor = Some(c.index);
            }
            self.caret = c.index.min(self.text.len());
            self.note(format!("MOUSE caret={} anchor={:?}", self.caret, self.anchor));
        }
    }
}

fn main() {
    let log = std::fs::File::create("ime-events.log").expect("log file");
    let event_loop = EventLoop::new().expect("event loop");
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App {
        start: Instant::now(),
        log,
        events: Vec::new(),
        window: None,
        surface: None,
        fonts: FontSystem::new(),
        swash: SwashCache::new(),
        text: String::new(),
        caret: 0,
        anchor: None,
        preedit: None,
        mods: ModifiersState::empty(),
        mouse: PhysicalPosition::new(0.0, 0.0),
        dragging: false,
        last_area: None,
    };
    event_loop.run_app(&mut app).expect("run");
}
