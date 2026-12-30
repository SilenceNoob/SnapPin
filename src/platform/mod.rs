//! Native Linux host. All Wayland dispatch and EGL calls happen here.
mod capture;
mod gl;
mod hotkeys;
mod ime;
mod input;
mod niri;
mod recorder;
mod transfer;
mod tray;

use crate::{
    app::{App, Scene},
    desktop::{Screen, bounds, nearest},
    i18n::{Locale, tr},
    ipc::{Command, Session},
};
use anyhow::{Context, Result, ensure};
use capture::Capture;
use egui::{Rect, pos2, vec2};
use gl::Graphics;
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, Region},
    delegate_registry,
    output::{OutputHandler, OutputState},
    reexports::{
        calloop::{EventLoop, LoopHandle, channel},
        calloop_wayland_source::WaylandSource,
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{SeatState, pointer::ThemedPointer},
    shell::{
        WaylandSurface,
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
    },
    shm::{Shm, ShmHandler},
};
use std::time::{Duration, Instant};
use wayland_client::{
    Connection, QueueHandle,
    globals::{GlobalList, registry_queue_init},
    protocol::{
        wl_keyboard::WlKeyboard,
        wl_output::{Transform, WlOutput},
        wl_surface::WlSurface,
    },
};
use wayland_protocols::wp::viewporter::client::{
    wp_viewport::WpViewport, wp_viewporter::WpViewporter,
};

struct Output {
    name: String,
    screen: Screen,
    output: WlOutput,
    transform: Transform,
}

struct Pane {
    // Drop EGL objects before the Wayland surface.
    target: Option<gl::Target>,
    viewport: WpViewport,
    layer: LayerSurface,
    screen: Screen,
    configured: bool,
    keyboard: KeyboardInteractivity,
}

impl Drop for Pane {
    fn drop(&mut self) {
        self.target.take();
        self.viewport.destroy();
    }
}

struct Host {
    panes: Vec<Pane>,
    gl: Graphics,
    ctx: egui::Context,
    app: App,
    conn: Connection,
    globals: GlobalList,
    qh: QueueHandle<Self>,
    handle: LoopHandle<'static, Self>,
    registry: RegistryState,
    output_state: OutputState,
    seats: SeatState,
    compositor: CompositorState,
    viewporter: WpViewporter,
    layers: LayerShell,
    shm: Shm,
    pointer: Option<ThemedPointer>,
    keyboard: Option<WlKeyboard>,
    ime: Option<ime::Ime>,
    recorder: recorder::Recorder,
    cursor: Option<egui::CursorIcon>,
    outputs: Vec<Output>,
    layout_changed: bool,
    focused: bool,
    modifiers: egui::Modifiers,
    events: Vec<egui::Event>,
    picker_tx: channel::Sender<Option<std::path::PathBuf>>,
    picker_open: bool,
    capture: Option<Capture>,
    start: Instant,
    motion_after: Instant,
    dirty: bool,
}

pub fn check_shortcuts(keys: &[String]) -> Result<()> {
    let report = hotkeys::inspect()?;
    println!("{}", tr::niri_config(report.config.display()));
    println!(
        "{}",
        tr::keys_status(if report.enabled.is_some() {
            tr::enabled()
        } else {
            tr::disabled()
        })
    );
    if let Some(current) = &report.enabled {
        println!("{}", tr::launch_path(current.executable.display()));
        for (i, key) in current.bindings.0.iter().enumerate() {
            if let Some(key) = key {
                let conflict = current
                    .bindings
                    .conflict(i, &report.used)
                    .unwrap_or_default();
                println!(
                    "  {}  {}  {conflict}",
                    crate::shortcuts::labels()[i],
                    key.name()
                );
            }
        }
    }
    for (name, preset) in [
        (tr::suggested(), crate::shortcuts::Bindings::recommended()),
        ("F1 / F3", crate::shortcuts::Bindings::classic()),
    ] {
        println!(
            "{name}  {}",
            preset
                .check(&report.used)
                .map_or_else(|e| e.to_string(), |_| tr::no_conflict().to_owned())
        );
    }
    for key in keys {
        let chord = crate::shortcuts::Chord::parse(key)?;
        println!(
            "{}  {}",
            chord.name(),
            report
                .used
                .get(&chord)
                .map_or_else(|| tr::no_external_conflict().to_owned(), tr::key_taken)
        );
    }
    println!("{}", tr::check_done());
    Ok(())
}

pub fn doctor() -> Result<()> {
    let conn = Connection::connect_to_env().context(tr::wayland_failed())?;
    let (globals, _) = registry_queue_init::<Host>(&conn)?;
    println!("SnapPin {} · Wayland", env!("CARGO_PKG_VERSION"));
    let mut missing = false;
    globals.contents().with_list(|all| {
        let outputs = all.iter().filter(|g| g.interface == "wl_output").count();
        println!("{}", tr::outputs(outputs));
        missing |= outputs == 0;
        for (name, required) in [
            ("zwlr_layer_shell_v1", true),
            ("zwlr_screencopy_manager_v1", true),
            ("wp_viewporter", true),
            ("wl_shm", true),
            ("zxdg_output_manager_v1", false),
            ("zwlr_data_control_manager_v1", false),
            ("ext_data_control_manager_v1", false),
            ("zwp_text_input_manager_v3", false),
            ("zwp_keyboard_shortcuts_inhibit_manager_v1", false),
            ("xx_hotkey_manager_v1", false),
        ] {
            if let Some(g) = all.iter().find(|g| g.interface == name) {
                println!("  {name:<34} v{}", g.version)
            } else if required {
                missing = true;
                println!("{}", tr::missing(name))
            } else {
                println!("{}", tr::optional(name))
            }
        }
        if !all.iter().any(|global| {
            matches!(
                global.interface.as_str(),
                "zwlr_data_control_manager_v1" | "ext_data_control_manager_v1"
            )
        }) {
            println!("{}", tr::clipboard_unavailable());
        }
    });
    ensure!(!missing, tr::compositor_missing());
    if crate::fonts::cjk_face().is_some() {
        println!("{}", tr::font_ready());
    } else {
        println!("{}", tr::font_missing());
    }
    let graphics = Graphics::new(&conn)?;
    println!("{}", tr::egl_ready(graphics.max_texture()));
    println!("{}", tr::doctor_done());
    Ok(())
}

pub fn run(command: Command, config: Result<crate::storage::Settings>) -> Result<()> {
    let (sender, receiver) = channel::channel();
    let tray_sender = sender.clone();
    // An older running instance may not recognize the new command and
    // close its IPC connection. Keep all its pins/history alive while we
    // present only the new settings dialog in a short-lived helper.
    let _session = match Session::acquire(&command, move |cmd| sender.send(cmd).is_ok()) {
        Ok(None) => return Ok(()),
        Ok(session) => session,
        Err(e)
            if command == Command::Shortcuts
                && e.downcast_ref::<std::io::Error>()
                    .is_some_and(|e| e.kind() == std::io::ErrorKind::UnexpectedEof) =>
        {
            None
        }
        Err(e) => return Err(e),
    };
    let mut tray_locale = Locale::current();
    let tray = _session.as_ref().and_then(|_| tray::start(tray_sender));
    let conn = Connection::connect_to_env().context(tr::wayland_unavailable())?;
    let (globals, mut queue) = registry_queue_init::<Host>(&conn)?;
    let qh = queue.handle();
    let mut event_loop = EventLoop::<'static, Host>::try_new()?;
    let ctx = egui::Context::default();
    // Ctrl +/- adjusts pin opacity. Changing egui zoom would also break
    // the 1:1 mapping between our hit regions and Wayland logical points.
    ctx.options_mut(|options| options.zoom_with_keyboard = false);
    let (done_tx, done_rx) = channel::channel();
    let (picker_tx, picker_rx) = channel::channel();
    let jobs = transfer::start(done_tx)?;
    let mut host = Host {
        registry: RegistryState::new(&globals),
        output_state: OutputState::new(&globals, &qh),
        seats: SeatState::new(&globals, &qh),
        compositor: CompositorState::bind(&globals, &qh)?,
        layers: LayerShell::bind(&globals, &qh).context(tr::layer_shell_missing())?,
        viewporter: globals
            .bind(&qh, 1..=1, ())
            .context(tr::viewporter_missing())?,
        shm: Shm::bind(&globals, &qh)?,
        gl: Graphics::new(&conn)?,
        app: App::new(&ctx, jobs, config),
        handle: event_loop.handle(),
        ctx,
        globals,
        qh,
        conn: conn.clone(),
        pointer: None,
        keyboard: None,
        ime: None,
        recorder: recorder::Recorder::default(),
        cursor: None,
        panes: vec![],
        outputs: vec![],
        capture: None,
        events: vec![],
        picker_tx,
        picker_open: false,
        modifiers: egui::Modifiers::default(),
        start: Instant::now(),
        motion_after: Instant::now(),
        layout_changed: true,
        focused: false,
        dirty: true,
    };
    host.app.shortcuts_only = _session.is_none();
    queue.roundtrip(&mut host)?;
    queue.roundtrip(&mut host)?;
    host.update_outputs();
    ensure!(!host.outputs.is_empty(), tr::no_screens());
    WaylandSource::new(conn, queue)
        .insert(event_loop.handle())
        .map_err(|e| anyhow::anyhow!(tr::wayland_events(e)))?;
    event_loop
        .handle()
        .insert_source(receiver, |msg, _, host| {
            if let channel::Event::Msg(cmd) = msg {
                host.command(cmd);
            }
        })
        .map_err(|e| anyhow::anyhow!(tr::control_events(e)))?;
    event_loop
        .handle()
        .insert_source(done_rx, |msg, _, host| {
            if let channel::Event::Msg(done) = msg {
                host.app.received(done);
                host.dirty = true;
            }
        })
        .map_err(|e| anyhow::anyhow!(tr::worker_events(e)))?;
    event_loop
        .handle()
        .insert_source(picker_rx, |msg, _, host| {
            if let channel::Event::Msg(path) = msg {
                host.picker_open = false;
                host.app.chosen(path);
                host.dirty = true;
            }
        })
        .map_err(|e| anyhow::anyhow!(tr::picker_events(e)))?;
    host.render()?;
    host.command(command);
    loop {
        host.step()?;
        if let Some(refresh) = &tray
            && tray_locale != Locale::current()
        {
            tray_locale = Locale::current();
            let _ = refresh.send(());
        }
        if host.app.shortcuts_only && host.app.panel != Some(crate::app::Panel::Shortcuts) {
            host.app.quit = true;
        }
        if host.app.quit {
            host.panes.clear();
            if !host.app.has_pending_work() {
                break;
            }
        }
        let wait = host.next_wait();
        event_loop.dispatch(wait, &mut host)?;
    }
    host.panes.clear();
    host.conn.flush()?;
    Ok(())
}

impl Host {
    fn command(&mut self, cmd: Command) {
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
            self.app.preferred = niri::focused(&self.outputs);
        }
        self.app.command(cmd);
        self.dirty = true;
    }

    fn next_wait(&self) -> Option<Duration> {
        let now = Instant::now();
        let capture = self.capture.as_ref().map(|c| c.deadline);
        capture
            .into_iter()
            .chain(self.app.deadline())
            .chain((!self.events.is_empty() && !self.app.quit).then_some(self.motion_after))
            .min()
            .map(|d| d.saturating_duration_since(now))
    }

    fn step(&mut self) -> Result<()> {
        if self.layout_changed {
            self.update_outputs()
        }
        self.dirty |= self.app.tick();
        if self.outputs.is_empty() || self.app.quit {
            self.events.clear();
            return Ok(());
        }
        if let Some(result) = self.capture.as_mut().and_then(Capture::take_result) {
            self.capture = None;
            self.app.captured(result);
            self.dirty = true;
        }
        if self.capture.is_some() {
            self.events.clear();
            return Ok(());
        }
        if !self.dirty && self.events.is_empty() {
            return Ok(());
        }
        // A high-polling-rate pointer can deliver thousands of events per
        // second. Preserve every pen sample, but batch motion-only frames.
        // Key and button events are always dispatched immediately.
        if !self.dirty
            && Instant::now() < self.motion_after
            && self.events.len() < 256
            && self
                .events
                .iter()
                .all(|e| matches!(e, egui::Event::PointerMoved(_)))
        {
            return Ok(());
        }
        self.dirty = false;
        for e in &self.events {
            self.app.event(e)
        }
        if self.app.quit {
            return Ok(());
        }
        if self.app.request_snip {
            self.app.request_snip = false;
            self.events.clear();
            self.panes.clear();
            // The server must apply the unmaps before the capture requests.
            self.conn.roundtrip()?;
            if self.app.settings.smart_select {
                self.app.candidates = niri::windows(&self.outputs).unwrap_or_default();
            }
            match Capture::start(self, self.app.settings.include_pointer) {
                Ok(c) => {
                    self.capture = Some(c);
                    return Ok(());
                }
                Err(e) => self.app.captured(Err(e)),
            }
        }
        self.render()?;
        // Release the panel's exclusive keyboard focus before opening a
        // native picker. Never let a dialog stall clipboard or save jobs.
        if let Some(kind) = self.app.picker
            && !self.picker_open
        {
            self.conn.flush()?;
            self.picker_open = true;
            transfer::pick(kind, self.app.settings.dir(), self.picker_tx.clone());
        }
        Ok(())
    }

    fn render(&mut self) -> Result<()> {
        self.motion_after = Instant::now() + Duration::from_micros(6_944);
        let mut raw = egui::RawInput {
            screen_rect: Some(bounds(&self.app.screens)),
            max_texture_side: Some(self.gl.max_texture()),
            focused: self.focused,
            time: Some(self.start.elapsed().as_secs_f64()),
            events: std::mem::take(&mut self.events),
            ..Default::default()
        };
        let density = self
            .app
            .screens
            .iter()
            .map(|s| s.scale().x)
            .fold(1.0, f32::max);
        raw.viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .native_pixels_per_point = Some(density);
        let mut scene = Scene::default();
        let output = self.ctx.run_ui(raw, |ui| {
            scene = self.app.paint(ui);
        });
        let jobs = self.ctx.tessellate(output.shapes, output.pixels_per_point);
        self.sync_layers(&scene)?;
        self.update_cursor(output.platform_output.cursor_icon);
        self.update_ime(scene.ime_at);
        self.update_recorder();
        self.gl.paint(
            self.panes
                .iter()
                .filter_map(|p| Some((p.screen, p.target.as_ref()?))),
            jobs,
            output.textures_delta,
        )
    }

    fn update_outputs(&mut self) {
        self.layout_changed = false;
        let mut outputs = Vec::new();
        for output in self.output_state.outputs() {
            let Some(info) = self.output_state.info(&output) else {
                continue;
            };
            let Some(mode) = info.modes.iter().find(|m| m.current) else {
                continue;
            };
            let (mut w, mut h) = mode.dimensions;
            if matches!(
                info.transform,
                Transform::_90 | Transform::_270 | Transform::Flipped90 | Transform::Flipped270
            ) {
                std::mem::swap(&mut w, &mut h)
            }
            let scale = info.scale_factor.max(1);
            let (x, y) = info.logical_position.unwrap_or(info.location);
            let (lw, lh) = info.logical_size.unwrap_or((w / scale, h / scale));
            if w <= 0 || h <= 0 || lw <= 0 || lh <= 0 {
                continue;
            }
            let rect = Rect::from_min_size(pos2(x as f32, y as f32), vec2(lw as f32, lh as f32));
            let screen = Screen {
                id: info.id,
                rect,
                pixels: [w as u32, h as u32],
            };
            outputs.push(Output {
                name: info.name.unwrap_or_default(),
                output,
                screen,
                transform: info.transform,
            });
        }
        outputs.sort_by_key(|o| o.screen.id);
        if outputs
            .iter()
            .map(|o| (o.screen, o.transform))
            .eq(self.outputs.iter().map(|o| (o.screen, o.transform)))
        {
            return;
        }
        self.panes.clear();
        self.capture = None;
        self.events.clear();
        self.app
            .set_screens(outputs.iter().map(|o| o.screen).collect());
        self.outputs = outputs;
        self.dirty = true;
    }

    fn sync_layers(&mut self, scene: &Scene) -> Result<()> {
        let visible = |screen: Screen| {
            scene
                .visible
                .iter()
                .any(|r| r.intersect(screen.rect).is_positive())
        };
        self.panes.retain(|p| visible(p.screen));
        // IME coordinates and shortcut inhibition both refer to a specific
        // surface. A pin on a different monitor must not take their focus.
        let focus_on = scene
            .ime_at
            .map(|r| nearest(&self.app.screens, r.min).id)
            .or_else(|| self.app.panel.map(|_| self.app.screen().id));
        for output in self.outputs.iter().filter(|o| visible(o.screen)) {
            let screen = output.screen;
            let has_input = scene
                .input
                .iter()
                .any(|r| r.intersect(screen.rect).is_positive());
            let keyboard = if focus_on.is_some_and(|id| id != screen.id) {
                KeyboardInteractivity::None
            } else if scene.exclusive && has_input {
                KeyboardInteractivity::Exclusive
            } else if has_input {
                KeyboardInteractivity::OnDemand
            } else {
                KeyboardInteractivity::None
            };
            if !self.panes.iter().any(|p| p.screen == screen) {
                let surface = self.compositor.create_surface(&self.qh);
                let viewport = self.viewporter.get_viewport(&surface, &self.qh, ());
                let layer = self.layers.create_layer_surface(
                    &self.qh,
                    surface,
                    Layer::Overlay,
                    Some("snappin"),
                    Some(&output.output),
                );
                layer.set_anchor(Anchor::all());
                layer.set_exclusive_zone(-1);
                layer.set_size(0, 0);
                layer.set_keyboard_interactivity(keyboard);
                layer.commit();
                self.panes.push(Pane {
                    screen,
                    viewport,
                    layer,
                    target: None,
                    configured: false,
                    keyboard,
                });
            }
            let pane = self.panes.iter_mut().find(|p| p.screen == screen).unwrap();
            if !pane.configured {
                continue;
            }
            if pane.target.is_none() {
                pane.viewport
                    .set_destination(screen.rect.width() as i32, screen.rect.height() as i32);
                pane.target = Some(self.gl.target(pane.layer.wl_surface(), screen.pixels)?);
            }
            if pane.keyboard != keyboard {
                pane.layer.set_keyboard_interactivity(keyboard);
                pane.keyboard = keyboard;
            }
            let region = Region::new(&self.compositor)?;
            for r in &scene.input {
                let clipped = r.intersect(screen.rect);
                if clipped.is_positive() {
                    let origin = (clipped.min - screen.rect.min).floor();
                    let end = (clipped.max - screen.rect.min).ceil();
                    let size = end - origin;
                    region.add(
                        origin.x as i32,
                        origin.y as i32,
                        size.x as i32,
                        size.y as i32,
                    );
                }
            }
            pane.layer
                .wl_surface()
                .set_input_region(Some(region.wl_region()));
        }
        Ok(())
    }
}

impl ProvidesRegistryState for Host {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}

impl OutputHandler for Host {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {
        self.layout_changed = true
    }
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {
        self.layout_changed = true
    }
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {
        self.layout_changed = true
    }
}

impl ShmHandler for Host {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl CompositorHandler for Host {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: i32,
    ) {
    }
    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: Transform,
    ) {
    }
    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: &WlOutput,
    ) {
    }
    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: &WlOutput,
    ) {
    }
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: u32) {}
}

impl LayerShellHandler for Host {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        self.panes.retain(|pane| pane.layer != *layer);
        self.layout_changed = true;
    }
    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        layer: &LayerSurface,
        _: LayerSurfaceConfigure,
        _: u32,
    ) {
        if let Some(pane) = self.panes.iter_mut().find(|p| p.layer == *layer) {
            pane.configured = true;
            self.dirty = true;
        }
    }
}

delegate_registry!(Host);
smithay_client_toolkit::delegate_dispatch2!(Host);
wayland_client::delegate_noop!(Host: WpViewporter);
wayland_client::delegate_noop!(Host: WpViewport);
