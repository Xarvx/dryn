// SPDX-License-Identifier: Zlib

//! One window that draws only when the system or the app asks for it.

use std::num::NonZeroU32;
use std::sync::Arc;

use dryn_core::{Event, Key};
use dryn_render::gpu::Gpu;
use dryn_render::{DrawList, cpu};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key as WinitKey, ModifiersState, NamedKey};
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

/// What fills a window and answers to the user.
pub trait App {
    /// Describes a frame for a size in physical pixels and a scale factor.
    fn draw(&mut self, width: u32, height: u32, scale: f32) -> DrawList;

    /// Handles input. Returns whether the window must be drawn again.
    fn event(&mut self, event: Event) -> bool;

    /// Whether the window must close, asked after each event.
    fn finished(&self) -> bool {
        false
    }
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

/// The events of the widgets that a window event means.
fn input(event: &WindowEvent, modifiers: ModifiersState) -> Option<Event> {
    match event {
        #[allow(clippy::cast_possible_truncation)] // Window positions are small.
        WindowEvent::CursorMoved { position, .. } => Some(Event::PointerMoved {
            x: position.x as f32,
            y: position.y as f32,
        }),
        WindowEvent::CursorLeft { .. } => Some(Event::PointerLeft),
        WindowEvent::MouseInput {
            state,
            button: MouseButton::Left,
            ..
        } => Some(match state {
            ElementState::Pressed => Event::PointerPressed,
            ElementState::Released => Event::PointerReleased,
        }),
        WindowEvent::KeyboardInput { event, .. }
            if event.state == ElementState::Pressed && !event.repeat =>
        {
            let WinitKey::Named(named) = event.logical_key else {
                return None;
            };
            let key = match named {
                NamedKey::Tab if modifiers.shift_key() => Key::BackTab,
                NamedKey::Tab => Key::Tab,
                NamedKey::Enter => Key::Enter,
                NamedKey::Space => Key::Space,
                _ => return None,
            };
            Some(Event::Key(key))
        }
        _ => None,
    }
}

struct Runner<'a, A, R> {
    options: Options,
    app: &'a mut A,
    ready: R,
    modifiers: ModifiersState,
    /// Where the pointer was last seen.
    pointer: Option<Event>,
    window: Option<Arc<Window>>,
    screen: Option<Screen>,
    frames: u64,
    failure: Option<PlatformError>,
}

impl<A, R> Runner<'_, A, R>
where
    A: App,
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
        #[allow(clippy::cast_possible_truncation)] // Scale factors are small numbers.
        let scale = window.scale_factor() as f32;
        let list = self.app.draw(size.width, size.height, scale);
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

impl<A, R> ApplicationHandler for Runner<'_, A, R>
where
    A: App,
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
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            other => {
                let Some(event) = input(&other, self.modifiers) else {
                    return;
                };
                let mut changed = false;
                match event {
                    Event::PointerMoved { .. } => self.pointer = Some(event),
                    // The system does not repeat a position that did not change, even after
                    // the pointer left: say where it is before each press.
                    Event::PointerPressed => {
                        if let Some(moved) = self.pointer {
                            changed = self.app.event(moved);
                        }
                    }
                    _ => {}
                }
                changed |= self.app.event(event);
                if self.app.finished() {
                    events.exit();
                    return;
                }
                if changed && let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
        }
    }
}

/// Opens a window and waits until it is closed.
///
/// The app is borrowed, so it can be asked how it ended.
///
/// `ready` is told what draws the window, and again if that changes.
///
/// # Errors
///
/// Returns [`PlatformError`] if the window cannot be opened or drawn at all.
pub fn run(
    options: Options,
    app: &mut impl App,
    ready: impl FnMut(&Backend),
) -> Result<Summary, PlatformError> {
    let events = EventLoop::new().map_err(window_error)?;
    // Sleep until something happens: no continuous drawing.
    events.set_control_flow(ControlFlow::Wait);
    let mut runner = Runner {
        options,
        app,
        ready,
        modifiers: ModifiersState::empty(),
        pointer: None,
        window: None,
        screen: None,
        frames: 0,
        failure: None,
    };
    events.run_app(&mut runner).map_err(window_error)?;
    match runner.failure {
        Some(e) => Err(e),
        None => Ok(Summary {
            frames: runner.frames,
        }),
    }
}
