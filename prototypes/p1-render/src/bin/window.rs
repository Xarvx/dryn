// SPDX-License-Identifier: Zlib

//! Window that draws the demo scene on the CPU backend and presents it with `softbuffer`.
//! It redraws only on demand (`ControlFlow::Wait`); every redraw prints `frame N`.

use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::Instant;

use p1_render::{cpu, scene};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

struct App {
    scene: scene::Scene,
    window: Option<Rc<Window>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    frames: u32,
    start: Instant,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        let attrs = Window::default_attributes()
            .with_title("Dryn P1")
            .with_inner_size(LogicalSize::new(f64::from(self.scene.width), f64::from(self.scene.height)));
        let window = Rc::new(el.create_window(attrs).expect("window"));
        let ctx = softbuffer::Context::new(window.clone()).expect("context");
        self.surface = Some(softbuffer::Surface::new(&ctx, window.clone()).expect("surface"));
        self.window = Some(window);
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                println!("exit after {} frames, {:.1}s", self.frames, self.start.elapsed().as_secs_f32());
                el.exit();
            }
            WindowEvent::RedrawRequested => {
                let (Some(window), Some(surface)) = (&self.window, &mut self.surface) else { return };
                let size = window.inner_size();
                let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else { return };
                surface.resize(w, h).expect("resize");
                let t = Instant::now();
                let px = cpu::render(&self.scene).expect("render");
                let mut buf = surface.buffer_mut().expect("buffer");
                let (sw, sh) = (self.scene.width as usize, self.scene.height as usize);
                let bw = size.width as usize;
                for y in 0..(size.height as usize).min(sh) {
                    for x in 0..bw.min(sw) {
                        let i = (y * sw + x) * 4;
                        buf[y * bw + x] = u32::from(px[i]) << 16 | u32::from(px[i + 1]) << 8 | u32::from(px[i + 2]);
                    }
                }
                buf.present().expect("present");
                self.frames += 1;
                println!("frame {} ({:.2} ms, {:.0} ms since main)", self.frames, t.elapsed().as_secs_f64() * 1000.0, self.start.elapsed().as_secs_f64() * 1000.0);
            }
            _ => {}
        }
    }
}

fn main() {
    let start = Instant::now();
    let path = scene::find_font().expect("no font; set DRYN_TEST_FONT");
    let font = scene::load_font(&path).expect("font");
    let event_loop = EventLoop::new().expect("event loop");
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App { scene: scene::demo_scene(&font), window: None, surface: None, frames: 0, start };
    event_loop.run_app(&mut app).expect("run");
}
