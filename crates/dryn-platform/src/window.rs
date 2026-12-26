// SPDX-License-Identifier: Zlib

//! One window that draws only when the system or the app asks for it.

use std::num::NonZeroU32;
use std::sync::Arc;
use std::thread::{Builder, JoinHandle};

use dryn_core::{Event, Semantics};
use dryn_render::gpu::{Found, Gpu, Link};
use dryn_render::{DrawList, RenderError, cpu};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::ModifiersState;
use winit::window::{Window, WindowAttributes, WindowId};

use crate::access::Access;
use crate::input::{Input, input};
use crate::jobs::{Answer, Done, Job, Jobs, Wake};

/// A square picture: red, green, blue and opacity of each pixel, from the top left.
#[derive(Debug, Clone)]
pub struct Icon {
    /// Pixels on each side.
    pub side: u32,
    /// Four bytes for each pixel.
    pub pixels: Vec<u8>,
}

/// How to open the window.
#[derive(Debug, Clone)]
pub struct Options {
    /// Which app it is, such as `com.example.notes`. Linux needs it to know the name and the icon of
    /// the window.
    pub id: Option<String>,
    /// Window title.
    pub title: String,
    /// Width in logical pixels.
    pub width: u32,
    /// Height in logical pixels.
    pub height: u32,
    /// Skip the GPU and draw on the CPU.
    pub force_cpu: bool,
    /// Its icon. Without it, the window has the one of the program, if there is one.
    pub icon: Option<Icon>,
}

/// Where the text cursor is, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextCursor {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

/// What fills a window and answers to the user.
pub trait App {
    /// Describes a frame for a size in physical pixels and a scale factor.
    fn draw(&mut self, width: u32, height: u32, scale: f32) -> DrawList;

    /// Handles input. Returns whether the window must be drawn again.
    fn event(&mut self, event: Event) -> bool;

    /// Where the user is writing, asked after each frame. Without it, input methods are off.
    fn text_cursor(&self) -> Option<TextCursor> {
        None
    }

    /// What screen readers have to know about the last frame. It is only asked for while one is
    /// listening.
    fn accessible(&mut self) -> Semantics {
        Semantics::default()
    }

    /// Text to put in the clipboard, asked after each event.
    fn take_copied(&mut self) -> Option<String> {
        None
    }

    /// Work for the system, each with a number, asked when the window opens and after each
    /// event. It is done while the window goes on.
    fn take_jobs(&mut self) -> Vec<(u64, Job)> {
        Vec::new()
    }

    /// The answer to a job. Returns whether the window must be drawn again.
    fn job_done(&mut self, id: u64, answer: Answer) -> bool {
        let _ = (id, answer);
        false
    }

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

/// Looks for a GPU in another thread, because it takes longer than the rest of the start. The
/// answer arrives as an event of the window.
fn find_gpu(
    window: &Arc<Window>,
    wake: EventLoopProxy<Wake>,
) -> Result<JoinHandle<()>, RenderError> {
    let link = Link::new(Arc::clone(window))?;
    let find = move || {
        // It only fails if the window has closed.
        let _ = wake.send_event(Wake::Gpu(Box::new(link.find())));
    };
    let thread = Builder::new().name("gpu".to_owned()).spawn(find);
    thread.map_err(|e| RenderError::Gpu(e.to_string()))
}

/// The search for a GPU.
enum Search {
    /// It starts after the first frame, which the CPU draws, so that the window shows soon.
    Later,
    Running(JoinHandle<()>),
    Ended,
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

/// Gives the window its icon. A window without one still works, so nothing here fails.
#[cfg(windows)]
fn with_icon(
    attributes: WindowAttributes,
    options: &Options,
    events: &ActiveEventLoop,
) -> WindowAttributes {
    use winit::platform::windows::{IconExtWindows, WindowAttributesExtWindows};
    if options.icon.is_some() {
        let icon = picture(options);
        return attributes
            .with_window_icon(icon.clone())
            .with_taskbar_icon(icon);
    }
    let scale = events.primary_monitor().map_or(1.0, |m| m.scale_factor());
    // `dryn export` leaves it there with this name.
    let own = |side: u32| {
        let size = LogicalSize::new(side, side).to_physical(scale);
        winit::window::Icon::from_resource_name("MAINICON", Some(size)).ok()
    };
    attributes
        .with_window_icon(own(16))
        .with_taskbar_icon(own(32))
}

/// Linux finds the icon of a window with the id of its app.
#[cfg(target_os = "linux")]
fn with_icon(
    attributes: WindowAttributes,
    options: &Options,
    _: &ActiveEventLoop,
) -> WindowAttributes {
    // It is for X11 too.
    use winit::platform::wayland::WindowAttributesExtWayland;
    let attributes = attributes.with_window_icon(picture(options));
    match &options.id {
        Some(id) => attributes.with_name(id, id),
        None => attributes,
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
fn with_icon(
    attributes: WindowAttributes,
    options: &Options,
    _: &ActiveEventLoop,
) -> WindowAttributes {
    attributes.with_window_icon(picture(options))
}

fn picture(options: &Options) -> Option<winit::window::Icon> {
    let icon = options.icon.as_ref()?;
    winit::window::Icon::from_rgba(icon.pixels.clone(), icon.side, icon.side).ok()
}

struct Runner<'a, A, R> {
    options: Options,
    app: &'a mut A,
    ready: R,
    modifiers: ModifiersState,
    /// Where the pointer was last seen.
    pointer: Option<(f32, f32)>,
    window: Option<Arc<Window>>,
    /// What the system was last told about the text cursor.
    text_cursor: Option<TextCursor>,
    /// Opened the first time it is used.
    clipboard: Option<arboard::Clipboard>,
    screen: Option<Screen>,
    search: Search,
    jobs: Jobs,
    wake: EventLoopProxy<Wake>,
    access: Option<Access>,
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
            .with_inner_size(LogicalSize::new(self.options.width, self.options.height))
            // Screen readers must be connected before it shows.
            .with_visible(false);
        let attributes = with_icon(attributes, &self.options, events);
        let window = Arc::new(events.create_window(attributes).map_err(window_error)?);
        let wake = self.wake.clone();
        let adapter = accesskit_winit::Adapter::with_event_loop_proxy(events, &window, wake);
        self.access = Some(Access::new(adapter));
        let screen = cpu_screen(&window)?;
        if self.options.force_cpu {
            self.search = Search::Ended;
            (self.ready)(&Backend::Cpu("asked for the CPU".to_owned()));
        }
        window.set_visible(true);
        window.request_redraw();
        self.screen = Some(screen);
        self.window = Some(window);
        self.start_jobs();
        Ok(())
    }

    fn start_jobs(&mut self) {
        for (id, job) in self.app.take_jobs() {
            self.jobs.start(id, job, self.window.as_ref());
        }
    }

    /// What is left to do once the app has answered to something.
    fn after(&mut self, events: &ActiveEventLoop, changed: bool) {
        self.start_jobs();
        if self.app.finished() {
            events.exit();
        } else if changed && let Some(window) = &self.window {
            window.request_redraw();
        }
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
        let cursor = self.app.text_cursor();
        if cursor != self.text_cursor {
            if cursor.is_some() != self.text_cursor.is_some() {
                window.set_ime_allowed(cursor.is_some());
            }
            if let Some(TextCursor {
                x,
                y,
                width,
                height,
            }) = cursor
            {
                // The list of candidates of an input method shows next to it.
                let (place, size) = (
                    PhysicalPosition::new(x, y),
                    PhysicalSize::new(width, height),
                );
                window.set_ime_cursor_area(place, size);
            }
            self.text_cursor = cursor;
        }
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
        if shown && matches!(self.search, Search::Later) {
            match find_gpu(window, self.wake.clone()) {
                Ok(thread) => self.search = Search::Running(thread),
                Err(e) => self.stay_on_cpu(&e),
            }
        }
        self.tell();
        Ok(())
    }

    fn stay_on_cpu(&mut self, why: &RenderError) {
        self.search = Search::Ended;
        (self.ready)(&Backend::Cpu(why.to_string()));
    }

    /// Goes on with the GPU, if there is one.
    fn change_to(&mut self, found: Result<Found, RenderError>) -> Result<(), PlatformError> {
        self.search = Search::Ended;
        let Some(window) = &self.window else {
            return Ok(());
        };
        let found = match found {
            Ok(found) => found,
            // What is drawing already goes on.
            Err(e) => {
                self.stay_on_cpu(&e);
                return Ok(());
            }
        };
        // Both cannot have the window at the same time.
        self.screen = None;
        let size = window.inner_size();
        match found.open(size.width, size.height) {
            Ok(gpu) => {
                (self.ready)(&Backend::Gpu(gpu.name().to_owned()));
                self.screen = Some(Screen::Gpu(Box::new(gpu)));
            }
            Err(e) => {
                self.screen = Some(cpu_screen(window)?);
                self.stay_on_cpu(&e);
            }
        }
        if let Some(window) = &self.window {
            window.request_redraw();
        }
        Ok(())
    }

    /// Tells screen readers what has changed.
    fn tell(&mut self) {
        if let Some(access) = &mut self.access {
            access.update(&self.options.title, || self.app.accessible());
        }
    }

    /// Answers to a screen reader.
    fn listen(&mut self, events: &ActiveEventLoop, event: accesskit_winit::WindowEvent) {
        use accesskit_winit::WindowEvent::{
            AccessibilityDeactivated, ActionRequested, InitialTreeRequested,
        };
        let Some(access) = &mut self.access else {
            return;
        };
        match event {
            InitialTreeRequested => {
                access.forget();
                self.tell();
            }
            AccessibilityDeactivated => access.forget(),
            ActionRequested(request) => {
                if let Some(event) = access.event(request) {
                    let changed = self.send(Input::Event(event));
                    self.after(events, changed);
                }
            }
        }
    }

    /// The clipboard, or nothing if the system does not give it: then copying does nothing.
    fn clipboard(&mut self) -> Option<&mut arboard::Clipboard> {
        if self.clipboard.is_none() {
            self.clipboard = arboard::Clipboard::new().ok();
        }
        self.clipboard.as_mut()
    }

    /// Tells the app about an input. Returns whether the window must be drawn again.
    fn send(&mut self, input: Input) -> bool {
        let event = match input {
            Input::Event(event) => event,
            Input::Paste => {
                let text = self.clipboard().and_then(|c| c.get_text().ok());
                let Some(text) = text else { return false };
                Event::Paste(text)
            }
        };
        let mut changed = false;
        match event {
            Event::PointerMoved { x, y } => self.pointer = Some((x, y)),
            // The system does not repeat a position that did not change, even after the
            // pointer left: say where it is before each press and turn of the wheel.
            Event::PointerPressed | Event::Scroll(_) => {
                if let Some((x, y)) = self.pointer {
                    changed = self.app.event(Event::PointerMoved { x, y });
                }
            }
            _ => {}
        }
        changed |= self.app.event(event);
        if let Some(text) = self.app.take_copied()
            && let Some(clipboard) = self.clipboard()
        {
            // Another program can be using it. There is nothing better to do than not copying.
            let _ = clipboard.set_text(text);
        }
        changed
    }

    fn stop(&mut self, events: &ActiveEventLoop, error: PlatformError) {
        self.failure = Some(error);
        events.exit();
    }
}

impl<A, R> ApplicationHandler<Wake> for Runner<'_, A, R>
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

    fn user_event(&mut self, events: &ActiveEventLoop, event: Wake) {
        match event {
            Wake::Done(Done { id, answer }) => {
                let changed = self.app.job_done(id, answer);
                self.after(events, changed);
            }
            Wake::Gpu(found) => {
                if let Err(e) = self.change_to(*found) {
                    self.stop(events, e);
                }
            }
            Wake::Access(event) => self.listen(events, event.window_event),
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if let (Some(window), Some(access)) = (&self.window, &mut self.access) {
            access.process(window, &event);
        }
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
                #[allow(clippy::cast_possible_truncation)] // Scale factors are small numbers.
                let scale = self
                    .window
                    .as_ref()
                    .map_or(1.0, |w| w.scale_factor() as f32);
                let Some(event) = input(&other, self.modifiers, scale) else {
                    return;
                };
                let changed = self.send(event);
                self.after(events, changed);
            }
        }
    }
}

/// Opens a window and waits until it is closed.
///
/// The app is borrowed, so it can be asked how it ended.
///
/// The CPU draws until the GPU is ready. Then `ready` is told what draws the window, and again
/// if that changes.
///
/// # Errors
///
/// Returns [`PlatformError`] if the window cannot be opened or drawn at all.
pub fn run(
    options: Options,
    app: &mut impl App,
    ready: impl FnMut(&Backend),
) -> Result<Summary, PlatformError> {
    let events = EventLoop::<Wake>::with_user_event()
        .build()
        .map_err(window_error)?;
    // Sleep until something happens: no continuous drawing.
    events.set_control_flow(ControlFlow::Wait);
    let mut runner = Runner {
        options,
        app,
        ready,
        modifiers: ModifiersState::empty(),
        pointer: None,
        window: None,
        text_cursor: None,
        clipboard: None,
        screen: None,
        search: Search::Later,
        jobs: Jobs::new(events.create_proxy()),
        wake: events.create_proxy(),
        access: None,
        frames: 0,
        failure: None,
    };
    let ended = events.run_app(&mut runner).map_err(window_error);
    runner.jobs.finish();
    if let Search::Running(thread) = runner.search {
        // The program must not end while the driver is starting.
        let _ = thread.join();
    }
    ended?;
    match runner.failure {
        Some(e) => Err(e),
        None => Ok(Summary {
            frames: runner.frames,
        }),
    }
}
