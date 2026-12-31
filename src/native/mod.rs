//! Windows and macOS share the application, egui drawing and local actions
//! with Wayland. Only the desktop event loop and platform services differ.
mod hotkeys;
mod input;
#[cfg(windows)]
#[path = "windows.rs"]
mod os;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod os;
mod services;

use crate::{
    app::{App, Scene},
    desktop::{Desktop, Screen, bounds, nearest},
    i18n::tr,
    ipc::{Command, Session},
    raster::{Layer, Renderer},
    shortcuts::{Report, Task},
    storage::Done,
};
use anyhow::{Result, ensure};
use egui::{Event, MouseWheelSource, MouseWheelUnit, PointerButton, Rect, TouchPhase, vec2};
use global_hotkey::{GlobalHotKeyEvent, HotKeyState};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::mpsc::SyncSender,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::{PhysicalPosition, PhysicalSize},
    event::{MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    keyboard::ModifiersState,
    window::{Window, WindowId, WindowLevel},
};

pub use hotkeys::check_shortcuts;
#[cfg(windows)]
pub use os::attach_console;
type Proxy = EventLoopProxy<Signal>;
struct Snapshot {
    desktop: Desktop,
    candidates: Vec<Rect>,
}
enum Signal {
    Command(Command),
    Hotkey(u32),
    Hotkeys(Task, SyncSender<Result<Report, String>>),
    Finished(Result<Done>),
    Captured(u64, Result<Snapshot>),
    Chosen(Option<PathBuf>),
}

pub fn doctor() -> Result<()> {
    println!(
        "SnapPin {} · {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::ARCH
    );
    os::doctor()?;
    println!(
        "{}",
        tr::app_config(
            dirs::config_dir()
                .unwrap_or_default()
                .join("snappin")
                .display()
        )
    );
    Ok(())
}

pub fn run(first: Command, config: Result<crate::storage::Settings>) -> Result<()> {
    let mut builder = EventLoop::<Signal>::with_user_event();
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        builder
            .with_activation_policy(ActivationPolicy::Accessory)
            .with_default_menu(false)
            .with_activate_ignoring_other_apps(false);
    }
    let event_loop = builder.build()?;
    let proxy = event_loop.create_proxy();
    let sender = proxy.clone();
    let Some(_session) = Session::acquire(&first, move |cmd| {
        sender.send_event(Signal::Command(cmd)).is_ok()
    })?
    else {
        return Ok(());
    };
    let sender = proxy.clone();
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        if event.state == HotKeyState::Pressed {
            let _ = sender.send_event(Signal::Hotkey(event.id));
        }
    }));
    let ctx = egui::Context::default();
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    let jobs = services::worker(proxy.clone())?;
    let app = App::new(&ctx, jobs, config);
    let now = Instant::now();
    let mut host = Host {
        app,
        ctx,
        proxy,
        first: Some(first),
        hotkeys: None,
        tray: None,
        surfaces: HashMap::new(),
        renderer: Renderer::default(),
        modifiers: ModifiersState::empty(),
        start: now,
        layout_after: now,
        motion_after: now,
        capture: None,
        serial: 0,
        dirty: true,
        motion: false,
        picking: false,
        focus: false,
        exclusive: false,
        focus_id: None,
        error: None,
    };
    event_loop.run_app(&mut host)?;
    if let Some(e) = host.error.take() {
        return Err(e);
    }
    Ok(())
}

struct Pane {
    // The native presenter is dropped before the underlying window.
    surface: os::Surface,
    window: Window,
    region: Screen,
    ime: bool,
}

impl Pane {
    fn new(el: &ActiveEventLoop, layer: &Layer) -> Result<Self> {
        let attrs = Window::default_attributes()
            .with_title("SnapPin")
            .with_decorations(false)
            .with_resizable(false)
            .with_visible(false)
            .with_active(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_inner_size(PhysicalSize::new(
                layer.screen.pixels[0],
                layer.screen.pixels[1],
            ));
        let window = el.create_window(os::attributes(attrs))?;
        let surface = os::Surface::new(&window, layer.interactive)?;
        Ok(Self {
            window,
            surface,
            region: layer.screen,
            ime: false,
        })
    }

    fn present(
        &mut self,
        layer: &Layer,
        caret: Option<Rect>,
        cursor: egui::CursorIcon,
    ) -> Result<()> {
        self.region = layer.screen;
        self.surface.paint(layer)?;
        if !layer.interactive {
            return Ok(());
        }
        self.window.set_cursor(input::cursor(cursor));
        let caret = caret.filter(|r| self.region.contains(r.min));
        if self.ime != caret.is_some() {
            self.ime = caret.is_some();
            self.window.set_ime_allowed(self.ime);
        }
        if let Some(rect) = caret {
            let p = self.region.to_pixel(rect.min);
            let size = rect.size() * self.region.scale();
            self.window.set_ime_cursor_area(
                PhysicalPosition::new(p.x as i32, p.y as i32),
                PhysicalSize::new(size.x.max(1.) as u32, size.y.max(1.) as u32),
            );
        }
        Ok(())
    }
}
impl Drop for Pane {
    fn drop(&mut self) {
        self.surface.hide();
    }
}

struct Capture {
    serial: u64,
    at: Instant,
    started: bool,
}

struct Host {
    app: App,
    ctx: egui::Context,
    proxy: Proxy,
    first: Option<Command>,
    hotkeys: Option<hotkeys::Hotkeys>,
    tray: Option<services::Tray>,
    surfaces: HashMap<(u32, usize), Pane>,
    renderer: Renderer,
    modifiers: ModifiersState,
    start: Instant,
    layout_after: Instant,
    motion_after: Instant,
    capture: Option<Capture>,
    serial: u64,
    dirty: bool,
    motion: bool,
    picking: bool,
    focus: bool,
    exclusive: bool,
    focus_id: Option<WindowId>,
    error: Option<anyhow::Error>,
}

impl Host {
    fn setup(&mut self, el: &ActiveEventLoop, command: Command) -> Result<()> {
        self.layout(el);
        ensure!(!self.app.screens.is_empty(), tr::no_monitors());
        if std::env::var_os("SNAPPIN_NO_TRAY").is_none() {
            match services::tray(self.proxy.clone()) {
                Ok(tray) => self.tray = Some(tray),
                Err(e) => eprintln!("{}", tr::tray_failed(e)),
            }
        }
        self.hotkeys = hotkeys::Hotkeys::new().ok();
        let result = self.shortcuts(Task::Inspect);
        let issue = match &result {
            Ok(report) if !report.used.is_empty() => Some(tr::registration_failed().to_owned()),
            Err(e) => Some(e.clone()),
            _ => None,
        };
        self.app.shortcuts.completed(result);
        self.command(el, command);
        if let Some(msg) = issue {
            self.app.notify(msg, true);
        }
        Ok(())
    }

    fn shortcuts(&mut self, task: Task) -> Result<Report, String> {
        self.hotkeys
            .as_mut()
            .ok_or(tr::no_hotkey_service())?
            .run(task)
            .map_err(|e| e.to_string())
    }

    fn layout(&mut self, el: &ActiveEventLoop) {
        self.layout_after = Instant::now() + Duration::from_secs(2);
        let screens = os::screens(el);
        if screens != self.app.screens {
            self.surfaces.clear();
            self.capture = None;
            self.app.set_screens(screens);
            self.dirty = true;
        }
    }

    fn command(&mut self, el: &ActiveEventLoop, cmd: Command) {
        self.layout(el);
        if self.capture.is_some() {
            if cmd == Command::Snip {
                return;
            }
            self.capture = None;
        }
        if matches!(
            cmd,
            Command::Hub | Command::Shortcuts | Command::Snip | Command::Paste | Command::Pin(_)
        ) {
            self.app.preferred = os::cursor()
                .filter(|_| !self.app.screens.is_empty())
                .map(|p| nearest(&self.app.screens, p).id);
        }
        self.focus = matches!(cmd, Command::Hub | Command::Shortcuts | Command::Snip);
        self.app.command(cmd);
        self.dirty = true;
    }

    fn begin_capture(&mut self) {
        self.app.request_snip = false;
        self.surfaces.clear();
        self.focus_id = None;
        self.focus = true;
        self.serial = self.serial.wrapping_add(1);
        // Let the compositor remove the previous panels, tray menu and pins.
        self.capture = Some(Capture {
            serial: self.serial,
            at: Instant::now() + Duration::from_millis(105),
            started: false,
        });
    }

    fn advance_capture(&mut self) {
        let Some(capture) = self.capture.as_mut() else {
            return;
        };
        if Instant::now() < capture.at {
            return;
        }
        if capture.started {
            self.capture = None;
            self.app.captured(Err(anyhow::anyhow!(tr::check_access())));
            self.dirty = true;
            return;
        }
        let serial = capture.serial;
        let proxy = self.proxy.clone();
        let screens = self.app.screens.clone();
        let pointer = self.app.settings.include_pointer;
        let smart = self.app.settings.smart_select;
        #[cfg(target_os = "macos")]
        if let Err(e) = os::request_access() {
            self.capture = None;
            self.app.captured(Err(e));
            self.dirty = true;
            return;
        }
        // Time spent reading the system's privacy prompt isn't a capture timeout.
        capture.started = true;
        capture.at = Instant::now() + Duration::from_secs(18);
        if let Err(e) = std::thread::Builder::new()
            .name("snappin-capture".into())
            .spawn(move || {
                let result = os::capture(screens, pointer, smart);
                let _ = proxy.send_event(Signal::Captured(serial, result));
            })
        {
            self.capture = None;
            self.app.captured(Err(e.into()));
            self.dirty = true;
        }
    }

    fn render(&mut self, el: &ActiveEventLoop) -> Result<()> {
        let mut raw = egui::RawInput {
            screen_rect: Some(bounds(&self.app.screens)),
            time: Some(self.start.elapsed().as_secs_f64()),
            max_texture_side: Some(crate::desktop::MAX_SIDE as usize),
            ..Default::default()
        };
        let density = self
            .app
            .screens
            .iter()
            .map(|s| s.scale().x)
            .fold(1., f32::max);
        raw.viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .native_pixels_per_point = Some(density);
        let mut scene = Scene::default();
        let mut output = self.ctx.run_ui(raw, |ui| scene = self.app.paint(ui));
        let jobs = self.ctx.tessellate(output.shapes, output.pixels_per_point);
        self.renderer.update(&mut output.textures_delta);
        let mut panes = HashMap::new();
        let mut focus = None;
        let preferred = scene
            .ime_at
            .map(|r| nearest(&self.app.screens, r.min).id)
            .or_else(|| {
                self.app
                    .menu
                    .map(|(_, pos)| nearest(&self.app.screens, pos).id)
            })
            .unwrap_or_else(|| self.app.screen().id);
        let result = (|| -> Result<()> {
            for &screen in &self.app.screens {
                let layers = self.renderer.layers(screen, &scene, &jobs);
                for (n, layer) in layers.into_iter().enumerate() {
                    let index = (screen.id, if layer.interactive { n } else { usize::MAX });
                    let mut pane = match self.surfaces.remove(&index) {
                        Some(pane) => pane,
                        None => Pane::new(el, &layer)?,
                    };
                    pane.present(&layer, scene.ime_at, output.platform_output.cursor_icon)?;
                    if scene.exclusive
                        && screen.id == preferred
                        && layer.interactive
                        && (n == 0 || pane.ime)
                    {
                        focus = Some(index);
                    }
                    panes.insert(index, pane);
                }
            }
            Ok(())
        })();
        self.renderer.free(&mut output.textures_delta);
        result?;
        self.surfaces = panes;
        if let Some(pane) = focus.and_then(|key| self.surfaces.get(&key)) {
            let id = pane.window.id();
            if self.focus || !self.exclusive || Some(id) != self.focus_id {
                pane.surface.focus();
            }
            self.focus_id = Some(id);
        } else {
            self.focus_id = None;
        }
        self.focus = false;
        self.exclusive = scene.exclusive;
        self.motion_after = Instant::now() + Duration::from_millis(7);
        self.dirty = false;
        self.motion = false;
        Ok(())
    }

    fn step(&mut self, el: &ActiveEventLoop) -> Result<()> {
        if self.first.is_some() {
            return Ok(());
        }
        if self.app.quit {
            self.surfaces.clear();
            if !self.app.has_pending_work() {
                el.exit();
            }
            el.set_control_flow(ControlFlow::Wait);
            return Ok(());
        }
        if self.layout_after <= Instant::now() {
            self.layout(el);
        }
        if let Some(tray) = &mut self.tray {
            tray.refresh_language();
        }
        self.dirty |= self.app.tick();
        if !self.app.screens.is_empty() {
            if self.app.request_snip {
                self.begin_capture();
            }
            self.advance_capture();
            if self.capture.is_none()
                && (self.dirty || (self.motion && Instant::now() >= self.motion_after))
            {
                self.render(el)?;
                if !self.picking
                    && let Some(kind) = self.app.picker
                {
                    self.picking = true;
                    if services::pick(kind, self.app.settings.dir(), self.proxy.clone()).is_err() {
                        self.picking = false;
                        self.app.chosen(None);
                        self.app.notify(tr::picker_failed(), true);
                        self.dirty = true;
                    }
                }
            }
        }
        let next = self
            .app
            .deadline()
            .into_iter()
            .chain(self.capture.as_ref().map(|v| v.at))
            .chain(
                (self.motion && self.capture.is_none() && !self.app.screens.is_empty())
                    .then_some(self.motion_after),
            )
            .chain(
                (!self.surfaces.is_empty() || self.app.screens.is_empty())
                    .then_some(self.layout_after),
            )
            .min();
        el.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
        Ok(())
    }
}

impl ApplicationHandler<Signal> for Host {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if let Some(first) = self.first.take() {
            // winit dispatches the first Resumed during applicationDidFinishLaunching,
            // while AppKit still has the login Apple event. Respect explicit commands.
            #[cfg(target_os = "macos")]
            let first = if first == Command::Hub
                && std::env::args_os().len() == 1
                && crate::autostart::launched_at_login()
            {
                Command::Daemon
            } else {
                first
            };
            if let Err(e) = self.setup(el, first) {
                self.error = Some(e);
                el.exit();
            }
        } else {
            self.layout(el);
        }
    }

    fn user_event(&mut self, el: &ActiveEventLoop, event: Signal) {
        match event {
            Signal::Command(cmd) => self.command(el, cmd),
            Signal::Hotkey(id) => {
                if let Some((chord, cmd)) = self.hotkeys.as_ref().and_then(|keys| keys.lookup(id)) {
                    if input::recording(&self.app) {
                        self.app.shortcuts.capture(Ok(chord));
                    } else {
                        self.command(el, cmd);
                    }
                }
            }
            Signal::Hotkeys(task, reply) => {
                let _ = reply.send(self.shortcuts(task));
            }
            Signal::Finished(result) => self.app.received(result),
            Signal::Chosen(path) => {
                self.picking = false;
                self.app.chosen(path);
                self.focus = true;
            }
            Signal::Captured(serial, result) => {
                if self.capture.as_ref().map(|v| v.serial) != Some(serial) {
                    return;
                }
                self.capture = None;
                if self.app.quit {
                    return;
                }
                self.layout(el);
                if self.app.screens.is_empty() {
                    return;
                }
                self.app.candidates.clear();
                let result = result.and_then(|snapshot| {
                    ensure!(
                        snapshot.desktop.frames.iter().map(|f| f.screen).eq(self
                            .app
                            .screens
                            .iter()
                            .copied()),
                        tr::layout_changed()
                    );
                    self.app.candidates = snapshot.candidates;
                    Ok(snapshot.desktop)
                });
                self.app.captured(result);
                if let Some(p) = os::cursor() {
                    self.app.event(&Event::PointerMoved(p));
                }
            }
        }
        self.dirty = true;
    }

    fn window_event(&mut self, _el: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if self.capture.is_some() || self.app.quit {
            return;
        }
        let Some(pane) = self.surfaces.values().find(|pane| pane.window.id() == id) else {
            return;
        };
        let region = pane.region;
        let mods = input::modifiers(self.modifiers);
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                let point =
                    region.rect.min + vec2(position.x as f32, position.y as f32) / region.scale();
                // A moving pin can change origin between a queued cursor
                // event and its delivery. Use desktop position during drags.
                let point = if self.app.moving.is_some() {
                    os::cursor().unwrap_or(point)
                } else {
                    point
                };
                if self.app.pointer != Some(point) {
                    self.app.event(&Event::PointerMoved(point));
                    self.motion = true;
                }
                return;
            }
            WindowEvent::CursorLeft { .. } => {
                if self.app.moving.is_some() {
                    return;
                }
                if let Some(at) = os::cursor()
                    && self
                        .surfaces
                        .iter()
                        .any(|((_, i), v)| *i != usize::MAX && v.region.contains(at))
                {
                    self.app.event(&Event::PointerMoved(at));
                } else {
                    self.app.event(&Event::PointerGone);
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let button = match button {
                    MouseButton::Left => PointerButton::Primary,
                    MouseButton::Right => PointerButton::Secondary,
                    MouseButton::Middle => PointerButton::Middle,
                    _ => return,
                };
                let Some(pos) = os::cursor().or(self.app.pointer) else {
                    return;
                };
                if state.is_pressed() {
                    pane.surface.focus();
                }
                self.app.event(&Event::PointerButton {
                    pos,
                    button,
                    pressed: state.is_pressed(),
                    modifiers: mods,
                });
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, dy) => dy,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 40.,
                };
                if dy == 0. {
                    return;
                }
                if let Some(point) = os::cursor() {
                    self.app.event(&Event::PointerMoved(point));
                }
                self.app.event(&Event::MouseWheel {
                    unit: MouseWheelUnit::Line,
                    delta: vec2(0., dy),
                    phase: TouchPhase::Move,
                    source: MouseWheelSource::Unknown,
                    modifiers: mods,
                });
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } => input::key(&mut self.app, self.modifiers, event),
            WindowEvent::ModifiersChanged(state) => {
                self.modifiers = state.state();
                self.app
                    .event(&Event::ModifiersChanged(input::modifiers(self.modifiers)));
            }
            WindowEvent::Ime(message) => {
                if let Some(event) = input::ime(message) {
                    self.app.event(&event);
                }
            }
            WindowEvent::Focused(focused) => {
                if !focused {
                    self.modifiers = ModifiersState::empty();
                }
                self.app.event(&Event::WindowFocused(focused));
            }
            WindowEvent::CloseRequested => {
                if self.app.panel.is_some() || self.app.editor.is_some() {
                    self.app.panel = None;
                    self.app.shortcuts.stop_recording();
                    self.app.cancel_editor();
                } else {
                    self.app.command(Command::Hub);
                }
            }
            WindowEvent::ScaleFactorChanged { .. } => self.layout_after = Instant::now(),
            WindowEvent::DroppedFile(path) => self.app.command(Command::Pin(path)),
            _ => return,
        }
        self.dirty = true;
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if self.error.is_none()
            && let Err(e) = self.step(el)
        {
            self.error = Some(e);
            el.exit();
        }
    }
}
