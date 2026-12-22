// SPDX-License-Identifier: Zlib

//! One window that draws only when the system or the app asks for it.

use std::num::NonZeroU32;
use std::sync::Arc;

use dryn_render::gpu::Gpu;
use dryn_render::{DrawList, cpu};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

/// How to open the window.
#[derive(Debug, Clone)]
pub struct Options {
    /// Window title.
    pub title: String,
    /// Width in logical pixels.
    pub width: u32,
    /// Height in logical pixels.
    pub height: u32,
    /// Skip the GPU and draw on the CPU.
    pub force_cpu: bool,
}

/// What is drawing the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Backend {
    /// The GPU, with its name.
    Gpu(String),
    /// The CPU; the text says why the GPU is not used.
    Cpu(String),
}

/// What happened while the window was open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    /// Frames shown.
    pub frames: u64,
}

/// Why a window could not be opened or drawn.
#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    /// The windowing system failed.
    #[error("window system: {0}")]
    Window(String),
    /// Neither the GPU nor the CPU could draw.
    #[error("cannot draw: {0}")]
    Draw(String),
}

fn window_error(e: impl std::fmt::Display) -> PlatformError {
    PlatformError::Window(e.to_string())
}

fn draw_error(e: impl std::fmt::Display) -> PlatformError {
    PlatformError::Draw(e.to_string())
}

type CpuSurface = softbuffer::Surface<Arc<Window>, Arc<Window>>;

enum Screen {
    Gpu(Box<Gpu>),
    Cpu(CpuSurface),
}

fn cpu_screen(window: &Arc<Window>) -> Result<Screen, PlatformError> {
    let context = softbuffer::Context::new(Arc::clone(window)).map_err(draw_error)?;
    let surface = softbuffer::Surface::new(&context, Arc::clone(window)).map_err(draw_error)?;
    Ok(Screen::Cpu(surface))
}

/// The GPU if possible, otherwise the CPU.
fn open_screen(window: &Arc<Window>, force_cpu: bool) -> Result<(Screen, Backend), PlatformError> {
    let why = if force_cpu {
        "asked for the CPU".to_owned()
    } else {
        let size = window.inner_size();
        match Gpu::new(Arc::clone(window), size.width, size.height) {
            Ok(gpu) => {
                let backend = Backend::Gpu(gpu.name().to_owned());
                return Ok((Screen::Gpu(Box::new(gpu)), backend));
            }
            Err(e) => e.to_string(),
        }
    };
    Ok((cpu_screen(window)?, Backend::Cpu(why)))
}

/// Draws on the CPU and copies the image to the window.
fn present_cpu(
    surface: &mut CpuSurface,
    list: &DrawList,
    width: u32,
    height: u32,
) -> Result<bool, PlatformError> {
    let (Some(columns), Some(rows)) = (NonZeroU32::new(width), NonZeroU32::new(height)) else {
        return Ok(false);
    };
    surface.resize(columns, rows).map_err(draw_error)?;
    let image = cpu::render(list, width, height).map_err(draw_error)?;
    let mut buffer = surface.buffer_mut().map_err(draw_error)?;
    for (out, pixel) in buffer.iter_mut().zip(image.as_chunks::<4>().0) {
        let [red, green, blue, _] = pixel;
        *out = u32::from_be_bytes([0, *red, *green, *blue]);
    }
    buffer.present().map_err(draw_error)?;
    Ok(true)
}

struct App<D, R> {
    options: Options,
    draw: D,
    ready: R,
    window: Option<Arc<Window>>,
    screen: Option<Screen>,
    frames: u64,
    failure: Option<PlatformError>,
}

impl<D, R> App<D, R>
where
    D: FnMut(u32, u32, f64) -> DrawList,
    R: FnMut(&Backend),
{
    fn open(&mut self, events: &ActiveEventLoop) -> Result<(), PlatformError> {
        let attributes = Window::default_attributes()
            .with_title(&self.options.title)
            .with_inner_size(LogicalSize::new(self.options.width, self.options.height));
        let window = Arc::new(events.create_window(attributes).map_err(window_error)?);
        let (screen, backend) = open_screen(&window, self.options.force_cpu)?;
        (self.ready)(&backend);
        window.request_redraw();
        self.screen = Some(screen);
        self.window = Some(window);
        Ok(())
    }

    fn redraw(&mut self) -> Result<(), PlatformError> {
        let (Some(window), Some(screen)) = (&self.window, &mut self.screen) else {
            return Ok(());
        };
        let size = window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        let list = (self.draw)(size.width, size.height, window.scale_factor());
        let shown = match screen {
            Screen::Gpu(gpu) => {
                gpu.resize(size.width, size.height);
                match gpu.draw(&list) {
                    Ok(shown) => shown,
                    // The GPU stopped working: carry on with the CPU.
                    Err(why) => {
                        // The GPU surface must be gone before another one uses the window.
                        self.screen = None;
                        self.screen = Some(cpu_screen(window)?);
                        (self.ready)(&Backend::Cpu(why.to_string()));
                        window.request_redraw();
                        false
                    }
                }
            }
            Screen::Cpu(surface) => present_cpu(surface, &list, size.width, size.height)?,
        };
        self.frames += u64::from(shown);
        Ok(())
    }

    fn stop(&mut self, events: &ActiveEventLoop, error: PlatformError) {
        self.failure = Some(error);
        events.exit();
    }
}

impl<D, R> ApplicationHandler for App<D, R>
where
    D: FnMut(u32, u32, f64) -> DrawList,
    R: FnMut(&Backend),
{
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.window.is_none()
            && let Err(e) = self.open(events)
        {
            self.stop(events, e);
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Resized(_)
            | WindowEvent::ScaleFactorChanged { .. }
            | WindowEvent::Occluded(false) => {
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.redraw() {
                    self.stop(events, e);
                }
            }
            _ => {}
        }
    }
}

/// Opens a window and waits until it is closed.
///
/// `draw` gets the size in physical pixels and the scale factor. `ready` is told what draws the
/// window, and again if that changes.
///
/// # Errors
///
/// Returns [`PlatformError`] if the window cannot be opened or drawn at all.
pub fn run(
    options: Options,
    draw: impl FnMut(u32, u32, f64) -> DrawList,
    ready: impl FnMut(&Backend),
) -> Result<Summary, PlatformError> {
    let events = EventLoop::new().map_err(window_error)?;
    // Sleep until something happens: no continuous drawing.
    events.set_control_flow(ControlFlow::Wait);
    let mut app = App {
        options,
        draw,
        ready,
        window: None,
        screen: None,
        frames: 0,
        failure: None,
    };
    events.run_app(&mut app).map_err(window_error)?;
    match app.failure {
        Some(e) => Err(e),
        None => Ok(Summary { frames: app.frames }),
    }
}
