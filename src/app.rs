//! Application-level actions are shared by egui controls, keys and CLI.
mod interaction;

use std::{
    collections::VecDeque,
    sync::{Arc, mpsc::SyncSender},
    time::{Duration, Instant},
};

use crate::{
    autostart,
    desktop::{Desktop, Screen, nearest},
    editor::{Editor, Origin},
    fonts::{Fonts, color_code},
    i18n::{Language, tr},
    ipc::Command,
    markup::{Style, Tool},
    pins::{History, Id, Pin, Transform},
    shortcuts::{self, Shortcuts},
    storage::{Done, Pixels, Settings, Work},
    ui,
};
use anyhow::Result;
use egui::{Context, Pos2, Rect, Ui, Vec2, vec2};

#[derive(Default)]
pub struct Scene {
    pub input: Vec<Rect>,
    pub visible: Vec<Rect>,
    pub ime_at: Option<Rect>,
    pub exclusive: bool,
    pub controls: Vec<(Rect, Action)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Home,
    Recent,
    Pins,
    Settings,
    Shortcuts,
    Help,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picker {
    Image,
    Directory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    Pointer,
    Magnify,
    Light,
    History,
    Smart,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finish {
    Copy,
    Pin,
    Save,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinAction {
    Copy,
    Save,
    Edit,
    Remove,
    Hide,
    Locate,
    Reset,
    Pass,
    Thumb,
    Menu,
    Transform(Transform),
    Zoom(i8),
    Opacity(i8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecentAction {
    Pin,
    Edit,
    Copy,
    Save,
    Remove,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Block,
    Panel(Panel),
    Dismiss,
    Quit,
    Snip,
    Paste,
    Toggle,
    Restore,
    Unlock,
    Setting(Setting),
    Autostart,
    Language(Language),
    Shortcut(shortcuts::Button),
    Page(i8),
    Clear,
    OpenFolder,
    Pick(Picker),
    DefaultDirectory,
    Done(Finish),
    Color(usize),
    Width(u8),
    Palette,
    Tool(Tool),
    Undo,
    Redo,
    Pin(Id, PinAction),
    Recent(Id, RecentAction),
}

pub struct Toast {
    pub message: String,
    pub error: bool,
    until: Instant,
}

pub struct App {
    pub screens: Vec<Screen>,
    pub quit: bool,
    pub request_snip: bool,
    pub settings: Settings,
    /// None while a login item query or change is in flight.
    pub autostart: Option<Result<autostart::Status, String>>,
    pub shortcuts: Shortcuts,
    pub shortcuts_only: bool,
    pub editor: Option<Editor>,
    pub pins: Vec<Pin>,
    pub history: History,
    pub panel: Option<Panel>,
    pub picker: Option<Picker>,
    pub page: usize,
    pub pointer: Option<Pos2>,
    pub active: Option<Id>,
    pub hover: Option<Id>,
    pub menu: Option<(Id, Pos2)>,
    pub toast: Option<Toast>,
    pub preferred: Option<u32>,
    pub candidates: Vec<Rect>,
    pub moving: Option<(Id, Vec2)>,
    pub pressed: Option<Action>,
    pub controls: Vec<(Rect, Action)>,
    pub confirm_clear: bool,
    pub fonts: Fonts,
    pub artwork: ui::Artwork,
    ctx: Context,
    jobs: SyncSender<Work>,
    // One entry for each accepted FIFO request. Only a pending editor
    // export owns the rollback state. Never persist source screen pixels.
    pending: VecDeque<Option<Box<Editor>>>,
    deferred_pins: Vec<Pixels>,
    style: Style,
    next_id: Id,
    last_click: Option<(Instant, Pos2)>,
    last_cursor: Pos2,
    shift: bool,
}

impl App {
    pub fn new(ctx: &Context, jobs: SyncSender<Work>, config: Result<Settings>) -> Self {
        let config_failed = config.is_err();
        let mut app = Self {
            screens: vec![],
            quit: false,
            request_snip: false,
            ctx: ctx.clone(),
            fonts: Fonts::load(ctx),
            artwork: ui::Artwork::load(ctx),
            panel: None,
            picker: None,
            page: 0,
            pointer: None,
            settings: config.unwrap_or_default(),
            autostart: Some(Ok(autostart::Status::Off)),
            shortcuts: Shortcuts::default(),
            shortcuts_only: false,
            pins: vec![],
            history: History::default(),
            editor: None,
            active: None,
            hover: None,
            menu: None,
            toast: None,
            preferred: None,
            candidates: vec![],
            moving: None,
            pressed: None,
            controls: vec![],
            confirm_clear: false,
            jobs,
            pending: VecDeque::new(),
            deferred_pins: vec![],
            style: Style::default(),
            next_id: 1,
            last_click: None,
            last_cursor: Pos2::ZERO,
            shift: false,
        };
        if config_failed {
            app.notify(tr::settings_fallback(), true)
        }
        app
    }
    pub fn set_screens(&mut self, screens: Vec<Screen>) {
        self.shortcuts.stop_recording();
        self.screens = screens;
        for saved in &mut self.pending {
            *saved = None;
        }
        self.cancel_editor();
        self.menu = None;
        self.moving = None;
        self.pressed = None;
        self.pointer = None;
        if !self.screens.is_empty() {
            self.last_cursor = self.screen().rect.center();
            for pin in &mut self.pins {
                pin.rescue(&self.screens, false)
            }
            for pixels in std::mem::take(&mut self.deferred_pins) {
                self.new_pin(pixels, None)
            }
        }
    }

    pub fn screen(&self) -> Screen {
        self.screens
            .iter()
            .copied()
            .find(|s| Some(s.id) == self.preferred)
            .unwrap_or_else(|| nearest(&self.screens, self.last_cursor))
    }

    pub fn command(&mut self, cmd: Command) {
        if self.quit {
            return;
        }
        self.toast = None;
        self.menu = None;
        self.shortcuts.stop_recording();
        match cmd {
            Command::Shortcuts => {
                if self.editor.is_some() {
                    self.notify(tr::finish_markup(), false);
                } else {
                    self.open_panel(Panel::Shortcuts)
                }
            }
            Command::Hub => {
                self.cancel_editor();
                self.open_panel(Panel::Home)
            }
            Command::Snip => {
                if self.editor.is_none() {
                    self.panel = None;
                    self.toast = None;
                    self.pressed = None;
                    self.moving = None;
                    self.request_snip = true;
                    self.last_click = None;
                }
            }
            Command::Paste => {
                if let Some(editor) = &mut self.editor {
                    if editor.typing() {
                        self.submit(Work::Paste { text_only: true })
                    } else {
                        self.notify(tr::finish_capture(), false)
                    }
                } else {
                    self.submit(Work::Paste { text_only: false })
                }
            }
            Command::Pin(path) => self.submit(Work::Open(path)),
            Command::Toggle => {
                if self.pins.is_empty() {
                    self.notify(tr::no_pins(), false)
                } else {
                    let hide = self.pins.iter().any(|p| !p.hidden);
                    for pin in &mut self.pins {
                        pin.hidden = hide;
                    }
                    self.hover = None;
                    self.moving = None;
                }
            }
            Command::Restore => {
                for pin in &mut self.pins {
                    pin.rescue(&self.screens, true)
                }
                self.notify(tr::restored(self.pins.len()), false);
            }
            Command::Unlock => {
                for pin in &mut self.pins {
                    pin.passthrough = false
                }
                self.notify(tr::pass_disabled(), false)
            }
            Command::Quit => self.quit = true,
            Command::Daemon => {}
        }
    }

    pub fn captured(&mut self, desktop: Result<Desktop>) {
        match desktop {
            Ok(desktop) => {
                let at = self.screen().rect.center();
                self.editor = Some(Editor::snip(
                    &self.ctx,
                    desktop,
                    std::mem::take(&mut self.candidates),
                    at,
                    self.style,
                ));
                self.hover = None;
            }
            Err(e) => self.notify(e.to_string(), true),
        }
    }

    pub fn tick(&mut self) -> bool {
        let expired = self.shortcuts.expire();
        if self
            .toast
            .as_ref()
            .is_some_and(|t| t.until <= Instant::now())
        {
            self.toast = None;
            return true;
        }
        expired
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.toast
            .as_ref()
            .map(|t| t.until)
            .into_iter()
            .chain(self.shortcuts.deadline())
            .min()
    }
    pub(crate) fn notify(&mut self, msg: impl Into<String>, error: bool) {
        self.toast = Some(Toast {
            message: msg.into(),
            error,
            until: Instant::now() + Duration::from_millis(if error { 4200 } else { 1850 }),
        });
    }

    fn submit(&mut self, job: Work) {
        if let Err(error) = self.jobs.try_send(job) {
            use std::sync::mpsc::TrySendError::{Disconnected, Full};
            let (Full(job) | Disconnected(job)) = error;
            if matches!(job, Work::Shortcuts(_)) {
                self.shortcuts.completed(Err(tr::busy().into()));
                return;
            }
            if matches!(job, Work::Autostart(_)) {
                self.autostart = Some(Err(tr::busy().into()));
            }
            self.notify(tr::busy(), true)
        } else {
            self.pending.push_back(None);
        }
    }

    fn submit_editor(&mut self, job: Work) -> bool {
        if self.jobs.try_send(job).is_err() {
            self.notify(tr::busy(), true);
            return false;
        }
        if let Some(e) = &self.editor {
            self.style = e.style;
        }
        self.pending.push_back(self.editor.take().map(Box::new));
        self.pressed = None;
        self.last_click = None;
        true
    }

    pub fn has_pending_work(&self) -> bool {
        !self.pending.is_empty()
    }

    pub fn received(&mut self, result: Result<Done>) {
        let rollback = self.pending.pop_front().flatten();
        if self.quit {
            return;
        }
        match result {
            Ok(Done::Autostart(report)) => {
                self.autostart = Some(report.status);
                if let Some(error) = report.error {
                    self.notify(error, true);
                }
            }
            Ok(Done::Shortcuts(report)) => self.shortcuts.completed(*report),
            Ok(Done::Opened(image)) => self.new_pin(image, None),
            Ok(Done::Text(s, true)) => {
                if let Some(editor) = &mut self.editor {
                    editor.append_text(&s)
                }
            }
            Ok(Done::Text(s, false)) => match self.fonts.note(&s) {
                Ok(image) => self.new_pin(Arc::new(image), None),
                Err(e) => self.notify(e.to_string(), true),
            },
            Ok(Done::Copied | Done::Saved(_)) if self.editor.is_some() || self.request_snip => {}
            Ok(Done::Copied) => self.notify(tr::copied(), false),
            Ok(Done::Saved(path)) => self.notify(tr::saved(path.display()), false),
            Ok(Done::Configured) => {}
            Err(err) => {
                if let Some(mut editor) = rollback
                    && self.panel.is_none()
                    && self.editor.is_none()
                    && !self.request_snip
                    && !self.screens.is_empty()
                {
                    editor.unobstructed = false;
                    self.editor = Some(*editor);
                }
                self.notify(err.to_string(), true);
            }
        }
    }

    pub fn chosen(&mut self, path: Option<std::path::PathBuf>) {
        let Some(picker) = self.picker.take() else {
            return;
        };
        if self.quit {
            return;
        }
        let can_show = self.editor.is_none() && self.panel.is_none() && !self.request_snip;
        match (picker, path) {
            (Picker::Image, Some(path)) => self.submit(Work::Open(path)),
            (Picker::Image, None) if can_show => self.open_panel(Panel::Home),
            (Picker::Directory, selected) => {
                if can_show {
                    self.open_panel(Panel::Settings);
                }
                if let Some(path) = selected {
                    if path.is_absolute() && path.is_dir() {
                        self.settings.save_dir = Some(path);
                        self.submit(Work::Settings(self.settings.clone()));
                    } else {
                        self.notify(tr::local_dir(), true);
                    }
                }
            }
            _ => {}
        }
    }

    fn unique_id(&mut self) -> Id {
        self.next_id += 1;
        self.next_id
    }

    fn remember(&mut self, image: Pixels) {
        if self.settings.history {
            let id = self.unique_id();
            self.history.add(&self.ctx, id, image)
        }
    }

    pub fn is_visible(&self, pin: &Pin) -> bool {
        !pin.hidden
    }
    pub fn pin(&self, id: Id) -> Option<&Pin> {
        self.pins.iter().find(|p| p.id == id)
    }
    pub fn pin_at(&self, p: Pos2) -> Option<Id> {
        self.pins
            .iter()
            .rev()
            .find(|pin| self.is_visible(pin) && !pin.passthrough && pin.rect.contains(p))
            .map(|pin| pin.id)
    }

    fn can_pin(&mut self, image: &Pixels, replacing: Option<Id>) -> bool {
        let mut bytes = image.as_raw().len();
        let mut count = 1;
        for pin in &self.pins {
            if Some(pin.id) != replacing {
                count += 1;
                bytes += pin.image.as_raw().len();
            }
        }
        if count > 48 || bytes > 512 * 1024 * 1024 {
            self.notify(tr::pin_limit(), true);
            return false;
        }
        true
    }

    fn new_pin(&mut self, image: Pixels, at: Option<Rect>) {
        if self.screens.is_empty() {
            if self.deferred_pins.len() < 6 {
                self.deferred_pins.push(image);
            }
            return;
        }
        if !self.can_pin(&image, None) {
            return;
        }
        let offset = Vec2::splat((self.pins.len() % 7) as f32 * 22.);
        let rect = at.unwrap_or_else(|| Pin::at_center(&image, self.screen(), offset));
        let id = self.unique_id();
        let mut pin = Pin::new(id, &self.ctx, image, rect);
        if pin.rect.size().max_elem() < 28. {
            pin.zoom(rect.center(), 1.)
        }
        self.pins.push(pin);
        self.active = Some(id);
        self.panel = None;
        self.menu = None;
        self.last_click = None;
    }

    pub(crate) fn cancel_editor(&mut self) {
        if let Some(e) = self.editor.take() {
            self.style = e.style
        }
        self.pressed = None;
        self.last_click = None;
        self.candidates.clear();
    }

    fn finish(&mut self, how: Finish) {
        let Some(e) = &mut self.editor else { return };
        e.finish_draft();
        if e.rect.is_none() {
            if let Some(r) = e.candidate() {
                e.rect = Some(r)
            } else {
                e.select_all(false)
            }
        }
        let pixels = match e.export(&self.fonts) {
            Ok(pixels) => pixels,
            Err(err) => {
                self.notify(err.to_string(), true);
                return;
            }
        };
        let origin = e.origin;
        let at = e.rect;
        let replacing = match origin {
            Origin::Pin(id) => Some(id),
            _ => None,
        };
        if how == Finish::Pin && !self.can_pin(&pixels, replacing) {
            return;
        }
        match how {
            Finish::Copy | Finish::Save => {
                let job = if how == Finish::Copy {
                    Work::Copy(pixels.clone())
                } else {
                    Work::Save(pixels.clone(), self.settings.dir())
                };
                if self.submit_editor(job) {
                    self.remember(pixels)
                }
            }
            Finish::Pin => {
                self.cancel_editor();
                self.remember(pixels.clone());
                match origin {
                    Origin::Pin(id) => {
                        if let Some(p) = self.pins.iter_mut().find(|p| p.id == id) {
                            let old = p.rect;
                            let size = pixels.width() as f32 / p.image.width() as f32;
                            let height = pixels.height() as f32 / p.image.height() as f32;
                            p.resize(old.size() * vec2(size, height));
                            p.replace(&self.ctx, pixels);
                        }
                    }
                    Origin::Screen => self.new_pin(pixels, at),
                    Origin::History => self.new_pin(pixels, None),
                }
            }
        }
    }

    fn open_panel(&mut self, panel: Panel) {
        if self.settings.language == Language::System {
            // A resident app can outlive a change in the user's preferred languages.
            Language::System.activate();
        }
        self.shortcuts.stop_recording();
        if panel == Panel::Settings && self.autostart.take().is_some() {
            self.submit(Work::Autostart(autostart::Task::Inspect));
        }
        // Load the saved labels once, off the UI thread. Opening the
        // shortcut editor always checks the configuration again.
        let first_home = panel == Panel::Home
            && self.shortcuts.report.is_none()
            && self.shortcuts.message.is_none();
        if (panel == Panel::Shortcuts || first_home)
            && let Some(task) = self.shortcuts.begin()
        {
            self.submit(Work::Shortcuts(task));
        }
        self.menu = None;
        self.panel = Some(panel);
        self.page = 0;
        self.confirm_clear = false;
    }

    fn copy_color(&mut self) {
        let color = if let Some(e) = &self.editor {
            e.desktop.frame_at(e.cursor).map(|f| f.sample(e.cursor))
        } else if let Some(pos) = self.pointer
            && let Some(pin) = self.pin_at(pos).and_then(|id| self.pin(id))
        {
            let point = (pos - pin.rect.min) / pin.rect.size();
            let x = (point.x * pin.image.width() as f32) as u32;
            let y = (point.y * pin.image.height() as f32) as u32;
            pin.image.get_pixel_checked(x, y).map(|p| p.0)
        } else {
            None
        };
        if let Some([r, g, b, _]) = color {
            self.submit_editor(Work::CopyText(color_code([r, g, b])));
        }
    }

    pub fn paint(&mut self, ui: &mut Ui) -> Scene {
        if let Some(e) = &mut self.editor {
            e.prepare_preview(&self.ctx, &self.fonts)
        }
        let mut scene = ui::paint(self, ui);
        self.controls = std::mem::take(&mut scene.controls);
        scene
    }
}
