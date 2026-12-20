// SPDX-License-Identifier: Zlib

//! Prototype P4: a small window whose semantic tree is exposed through AccessKit (Windows UI Automation).
//! Widgets: heading, labels in three languages, button, checkbox, text field and a live status line.

use std::num::NonZeroU32;
use std::rc::Rc;

use accesskit::{Action, Live, Node, NodeId, Rect, Role, Toggled, TreeId, TreeInfo, TreeUpdate};
use cosmic_text::{Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

const ROOT: NodeId = NodeId(0);
const HEADING: NodeId = NodeId(1);
const LABEL_ES: NodeId = NodeId(2);
const LABEL_JA: NodeId = NodeId(3);
const BUTTON: NodeId = NodeId(4);
const CHECK: NodeId = NodeId(5);
const FIELD: NodeId = NodeId(6);
const STATUS: NodeId = NodeId(7);
const FOCUSABLE: [NodeId; 3] = [BUTTON, CHECK, FIELD];

struct UserEvent(accesskit_winit::Event);
impl From<accesskit_winit::Event> for UserEvent {
    fn from(e: accesskit_winit::Event) -> Self {
        Self(e)
    }
}

struct App {
    window: Option<Rc<Window>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    adapter: Option<accesskit_winit::Adapter>,
    fonts: FontSystem,
    swash: SwashCache,
    focus: NodeId,
    saved: u32,
    notify: bool,
    name: String,
}

/// Layout of each widget: `(x, y, w, h)` in physical pixels.
fn rect_of(id: NodeId) -> (f64, f64, f64, f64) {
    match id {
        HEADING => (20.0, 20.0, 660.0, 40.0),
        LABEL_ES => (20.0, 70.0, 660.0, 30.0),
        LABEL_JA => (20.0, 105.0, 660.0, 30.0),
        BUTTON => (20.0, 150.0, 140.0, 44.0),
        CHECK => (180.0, 150.0, 300.0, 44.0),
        FIELD => (20.0, 210.0, 460.0, 44.0),
        STATUS => (20.0, 270.0, 660.0, 30.0),
        _ => (0.0, 0.0, 700.0, 420.0),
    }
}

impl App {
    fn node(&self, id: NodeId) -> Node {
        let (x, y, w, h) = rect_of(id);
        let mut n = match id {
            ROOT => {
                let mut n = Node::new(Role::Window);
                n.set_label("Dryn accessibility test");
                n.set_children(vec![HEADING, LABEL_ES, LABEL_JA, BUTTON, CHECK, FIELD, STATUS]);
                n
            }
            HEADING => {
                let mut n = Node::new(Role::Heading);
                n.set_label("Accessibility test");
                n.set_language("en");
                n
            }
            LABEL_ES => {
                let mut n = Node::new(Role::Label);
                n.set_value("Hola, esto es una etiqueta en español");
                n.set_language("es");
                n
            }
            LABEL_JA => {
                let mut n = Node::new(Role::Label);
                n.set_value("これは日本語のラベルです");
                n.set_language("ja");
                n
            }
            BUTTON => {
                let mut n = Node::new(Role::Button);
                n.set_label("Save");
                n.set_description("Saves the form and updates the counter");
                n.add_action(Action::Click);
                n.add_action(Action::Focus);
                n
            }
            CHECK => {
                let mut n = Node::new(Role::CheckBox);
                n.set_label("Enable notifications");
                n.set_toggled(if self.notify { Toggled::True } else { Toggled::False });
                n.add_action(Action::Click);
                n.add_action(Action::Focus);
                n
            }
            FIELD => {
                let mut n = Node::new(Role::TextInput);
                n.set_label("Name");
                n.set_value(self.name.as_str());
                n.set_required();
                n.add_action(Action::Focus);
                n
            }
            _ => {
                let mut n = Node::new(Role::Label);
                n.set_value(format!("Saved {} times", self.saved));
                n.set_live(Live::Polite);
                n
            }
        };
        n.set_bounds(Rect { x0: x, y0: y, x1: x + w, y1: y + h });
        n
    }

    fn tree(&self) -> TreeUpdate {
        let ids = [ROOT, HEADING, LABEL_ES, LABEL_JA, BUTTON, CHECK, FIELD, STATUS];
        TreeUpdate {
            nodes: ids.iter().map(|id| (*id, self.node(*id))).collect(),
            tree: Some(TreeInfo { root: ROOT, toolkit_name: Some("dryn-p4".into()), toolkit_version: Some("0".into()) }),
            tree_id: TreeId::ROOT,
            focus: self.focus,
        }
    }

    fn sync(&mut self) {
        let update = self.tree();
        if let Some(a) = &mut self.adapter {
            a.update_if_active(|| update);
        }
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }

    fn activate(&mut self, id: NodeId) {
        match id {
            BUTTON => self.saved += 1,
            CHECK => self.notify = !self.notify,
            _ => {}
        }
        self.sync();
    }

    fn text(&mut self, canvas: &mut [u32], w: usize, h: usize, s: &str, x: i32, y: i32, size: f32, c: Color) {
        let mut b = Buffer::new(&mut self.fonts, Metrics::new(size, size * 1.3));
        b.set_size(None, None);
        b.set_text(s, &Attrs::new().family(Family::SansSerif), Shaping::Advanced, None);
        b.shape_until_scroll(&mut self.fonts, false);
        b.draw(&mut self.fonts, &mut self.swash, c, |gx, gy, rw, rh, col| fill(canvas, w, h, gx + x, gy + y, rw, rh, col));
    }

    fn redraw(&mut self) {
        let Some(window) = self.window.clone() else { return };
        let size = window.inner_size();
        let (Some(nw), Some(nh)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else { return };
        let (w, h) = (size.width as usize, size.height as usize);
        let mut canvas = vec![0x00F5_F5F7u32; w * h];
        let dark = Color::rgb(17, 24, 39);
        let box_of = |id: NodeId| {
            let (x, y, rw, rh) = rect_of(id);
            (x as i32, y as i32, rw as u32, rh as u32)
        };
        for id in FOCUSABLE {
            let (x, y, rw, rh) = box_of(id);
            if self.focus == id {
                fill(&mut canvas, w, h, x - 3, y - 3, rw + 6, rh + 6, Color::rgb(37, 99, 235));
            }
            fill(&mut canvas, w, h, x, y, rw, rh, if id == BUTTON { Color::rgb(37, 99, 235) } else { Color::rgb(255, 255, 255) });
        }
        let (hx, hy, ..) = box_of(HEADING);
        self.text(&mut canvas, w, h, "Accessibility test", hx, hy, 28.0, dark);
        let (x, y, ..) = box_of(LABEL_ES);
        self.text(&mut canvas, w, h, "Hola, esto es una etiqueta en español", x, y, 20.0, dark);
        let (x, y, ..) = box_of(LABEL_JA);
        self.text(&mut canvas, w, h, "これは日本語のラベルです", x, y, 20.0, dark);
        let (x, y, ..) = box_of(BUTTON);
        self.text(&mut canvas, w, h, "Save", x + 50, y + 10, 20.0, Color::rgb(255, 255, 255));
        let (x, y, ..) = box_of(CHECK);
        self.text(&mut canvas, w, h, if self.notify { "[x] Enable notifications" } else { "[ ] Enable notifications" }, x + 12, y + 10, 20.0, dark);
        let (x, y, ..) = box_of(FIELD);
        let shown = if self.name.is_empty() { "Name (type here)".to_owned() } else { self.name.clone() };
        self.text(&mut canvas, w, h, &shown, x + 12, y + 10, 20.0, if self.name.is_empty() { Color::rgb(156, 163, 175) } else { dark });
        let (x, y, ..) = box_of(STATUS);
        let status = format!("Saved {} times", self.saved);
        self.text(&mut canvas, w, h, &status, x, y, 20.0, Color::rgb(55, 65, 81));
        self.text(&mut canvas, w, h, "Tab: next control. Space/Enter: activate. Esc: quit.", 20, 330, 15.0, Color::rgb(107, 114, 128));
        if let Some(surface) = &mut self.surface {
            let _ = surface.resize(nw, nh);
            if let Ok(mut buf) = surface.buffer_mut() {
                buf.copy_from_slice(&canvas);
                let _ = buf.present();
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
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

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, _el: &ActiveEventLoop) {}

    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let (Some(window), Some(adapter)) = (&self.window, &mut self.adapter) else { return };
        adapter.process_event(window, &event);
        let _ = id;
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                match &event.logical_key {
                    Key::Named(NamedKey::Escape) => el.exit(),
                    Key::Named(NamedKey::Tab) => {
                        let i = FOCUSABLE.iter().position(|f| *f == self.focus).unwrap_or(FOCUSABLE.len() - 1);
                        self.focus = FOCUSABLE[(i + 1) % FOCUSABLE.len()];
                        self.sync();
                    }
                    Key::Named(NamedKey::Space | NamedKey::Enter) if self.focus != FIELD => {
                        let f = self.focus;
                        self.activate(f);
                    }
                    Key::Named(NamedKey::Backspace) if self.focus == FIELD => {
                        self.name.pop();
                        self.sync();
                    }
                    _ if self.focus == FIELD => {
                        if let Some(t) = event.text.as_ref().filter(|t| !t.chars().any(char::is_control)) {
                            self.name.push_str(t);
                            self.sync();
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn user_event(&mut self, _el: &ActiveEventLoop, ev: UserEvent) {
        match ev.0.window_event {
            accesskit_winit::WindowEvent::InitialTreeRequested => self.sync(),
            accesskit_winit::WindowEvent::ActionRequested(req) => {
                match req.action {
                    Action::Focus if FOCUSABLE.contains(&req.target_node) => {
                        self.focus = req.target_node;
                        self.sync();
                    }
                    Action::Click if FOCUSABLE.contains(&req.target_node) => {
                        self.focus = req.target_node;
                        self.activate(req.target_node);
                    }
                    _ => {}
                }
            }
            accesskit_winit::WindowEvent::AccessibilityDeactivated => {}
        }
    }
}

fn main() {
    let event_loop = EventLoop::<UserEvent>::with_user_event().build().expect("event loop");
    event_loop.set_control_flow(ControlFlow::Wait);
    let proxy = event_loop.create_proxy();
    let mut app = App {
        window: None,
        surface: None,
        adapter: None,
        fonts: FontSystem::new(),
        swash: SwashCache::new(),
        focus: BUTTON,
        saved: 0,
        notify: false,
        name: String::new(),
    };
    // The adapter must be created while the window is still hidden.
    #[allow(deprecated)]
    event_loop
        .run(move |event, el| {
            use winit::event::Event;
            if let Event::Resumed = event {
                if app.window.is_none() {
                    let attrs = Window::default_attributes()
                        .with_title("Dryn P4: accessibility")
                        .with_inner_size(winit::dpi::LogicalSize::new(700.0, 420.0))
                        .with_visible(false);
                    let window = Rc::new(el.create_window(attrs).expect("window"));
                    app.adapter = Some(accesskit_winit::Adapter::with_event_loop_proxy(el, &window, proxy.clone()));
                    window.set_visible(true);
                    let ctx = softbuffer::Context::new(window.clone()).expect("context");
                    app.surface = Some(softbuffer::Surface::new(&ctx, window.clone()).expect("surface"));
                    app.window = Some(window);
                }
                return;
            }
            match event {
                Event::WindowEvent { window_id, event } => app.window_event(el, window_id, event),
                Event::UserEvent(u) => app.user_event(el, u),
                _ => {}
            }
        })
        .expect("run");
}
