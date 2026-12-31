use super::*;
use egui::{Event, ImeEvent, Key, Modifiers, PointerButton};

impl App {
    fn control(&self, p: Pos2) -> Option<Action> {
        if self.editor.as_ref().is_some_and(|e| e.unobstructed) {
            return None;
        }
        self.controls
            .iter()
            .rev()
            .find(|(r, _)| r.contains(p))
            .map(|(_, a)| *a)
    }

    pub fn event(&mut self, event: &Event) {
        match event {
            Event::PointerMoved(p) => self.motion(*p),
            Event::PointerGone => {
                self.pointer = None;
                if self.moving.is_none() {
                    self.hover = None
                }
            }
            Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers,
            } => {
                self.pointer = Some(*pos);
                self.last_cursor = *pos;
                self.shift = modifiers.shift;
                if *pressed {
                    self.press(*pos, *button)
                } else if *button == PointerButton::Primary {
                    self.release(*pos)
                }
            }
            Event::MouseWheel {
                delta, modifiers, ..
            } => self.scroll(delta.y, *modifiers),
            Event::Key {
                key,
                pressed: true,
                modifiers,
                repeat,
                ..
            } => self.key(*key, *modifiers, *repeat),
            Event::Key {
                key: Key::Space,
                pressed: false,
                ..
            }
            | Event::WindowFocused(false) => {
                if matches!(event, Event::WindowFocused(false)) {
                    self.shortcuts.stop_recording();
                }
                if let Some(e) = &mut self.editor {
                    e.unobstructed = false;
                }
            }
            Event::ModifiersChanged(m) => self.shift = m.shift,
            Event::Text(s) => {
                if let Some(e) = &mut self.editor {
                    e.append_text(s)
                }
            }
            Event::Ime(ImeEvent::Commit(s)) => {
                if let Some(e) = &mut self.editor {
                    e.preedit.clear();
                    e.append_text(s);
                }
            }
            Event::Ime(ImeEvent::Preedit { text, .. }) => {
                if let Some(e) = &mut self.editor {
                    e.preedit = text.clone()
                }
            }
            _ => {}
        }
    }

    fn motion(&mut self, p: Pos2) {
        self.pointer = Some(p);
        self.last_cursor = p;
        if let Some(e) = &mut self.editor {
            e.motion(p, self.shift);
            return;
        }
        if let Some((id, offset)) = self.moving {
            if let Some(pin) = self.pins.iter_mut().find(|pin| pin.id == id) {
                pin.rect = Rect::from_min_size(p - offset, pin.rect.size());
            }
        } else {
            self.hover = match self.control(p) {
                Some(Action::Pin(id, _)) => Some(id),
                Some(Action::Block) if self.menu.is_none() && self.panel.is_none() => self.hover,
                _ => self.pin_at(p),
            };
        }
    }

    fn press(&mut self, p: Pos2, button: PointerButton) {
        let control = self.control(p);
        if button == PointerButton::Primary
            && let Some(a) = control
        {
            self.pressed = Some(a);
            self.last_click = None;
            return;
        }
        self.pressed = None;
        if self.menu.take().is_some() {
            return;
        }
        if self.panel.is_some() {
            if self.panel == Some(Panel::Shortcuts) {
                if self.shortcuts.busy {
                    return;
                }
                if self.shortcuts.review.is_some() || self.shortcuts.recording.is_some() {
                    self.shortcuts.press(shortcuts::Button::Back);
                    return;
                }
            }
            self.panel = None;
            return;
        }
        if button == PointerButton::Secondary {
            if let Some(editor) = &mut self.editor {
                if editor.typing() {
                    editor.finish_draft()
                } else if !editor.back() {
                    self.cancel_editor()
                }
            } else if let Some(id) = self.pin_at(p) {
                self.raise(id);
                self.menu = Some((id, p));
            }
            return;
        }
        if button == PointerButton::Middle {
            if self.editor.is_some() {
                self.finish(Finish::Pin)
            } else if let Some(id) = self.pin_at(p) {
                self.pin_action(id, PinAction::Thumb)
            }
            return;
        }
        let now = Instant::now();
        let double = self.last_click.is_some_and(|(time, pos)| {
            now.duration_since(time) < Duration::from_millis(360) && pos.distance(p) <= 5.
        });
        self.last_click = (!double).then_some((now, p));
        if let Some(e) = &mut self.editor {
            if double && e.tool == Tool::Select && e.rect.is_some_and(|r| r.contains(p)) {
                self.finish(Finish::Copy);
            } else {
                e.begin(p, &self.fonts);
            }
        } else if let Some(id) = self.pin_at(p) {
            self.raise(id);
            if double {
                self.pin_action(
                    id,
                    if self.shift {
                        PinAction::Thumb
                    } else {
                        PinAction::Hide
                    },
                )
            } else if let Some(pin) = self.pin(id) {
                self.moving = Some((id, p - pin.rect.min))
            }
        }
    }

    fn release(&mut self, p: Pos2) {
        if let Some(action) = self.pressed.take() {
            if self.control(p) == Some(action) {
                self.action(action)
            }
        } else if let Some(editor) = &mut self.editor {
            editor.release(p, self.shift)
        } else if let Some((id, offset)) = self.moving.take()
            && let Some(pin) = self.pins.iter_mut().find(|pin| pin.id == id)
        {
            pin.rect = Rect::from_min_size(p - offset, pin.rect.size());
            pin.rescue(&self.screens, false);
            self.hover = Some(id);
        }
    }

    fn scroll(&mut self, amount: f32, m: Modifiers) {
        if matches!(self.panel, Some(Panel::Recent | Panel::Pins)) {
            self.change_page(if amount < 0. { 1 } else { -1 });
            return;
        }
        if let Some(editor) = &mut self.editor {
            if editor.tool != Tool::Select {
                editor.style.width = (editor.style.width + amount).clamp(1., 12.);
                if let Some(draft) = &mut editor.draft {
                    draft.style = editor.style;
                }
            }
            return;
        }
        if self.panel.is_some() || self.menu.is_some() {
            return;
        }
        if let Some(at) = self.pointer
            && let Some(id) = self.pin_at(at)
            && let Some(pin) = self.pins.iter_mut().find(|p| p.id == id)
        {
            self.active = Some(id);
            if m.ctrl {
                pin.opacity = (pin.opacity + amount * 0.06).clamp(0.12, 1.);
            } else {
                pin.zoom(at, 1.12f32.powf(amount.clamp(-8., 8.)));
            }
            pin.rescue(&self.screens, false);
        }
    }

    fn raise(&mut self, id: Id) {
        if let Some(at) = self.pins.iter().position(|p| p.id == id) {
            let pin = self.pins.remove(at);
            self.pins.push(pin);
            self.active = Some(id);
        }
    }

    fn action(&mut self, a: Action) {
        match a {
            Action::Block => {}
            Action::Panel(panel) => self.open_panel(panel),
            Action::Dismiss => {
                self.shortcuts.stop_recording();
                self.panel = None;
                self.menu = None;
                self.cancel_editor();
            }
            Action::Quit => self.command(Command::Quit),
            Action::Snip => self.command(Command::Snip),
            Action::Paste => self.command(Command::Paste),
            Action::Toggle => self.command(Command::Toggle),
            Action::Restore => self.command(Command::Restore),
            Action::Unlock => self.command(Command::Unlock),
            Action::Autostart => {
                if let Some(status) = self.autostart.take() {
                    let task = match status {
                        Ok(status) => autostart::Task::Toggle(status),
                        Err(_) => autostart::Task::Inspect,
                    };
                    self.submit(Work::Autostart(task));
                }
            }
            Action::Language(language) => {
                language.activate();
                if self.settings.language != language {
                    self.settings.language = language;
                    self.toast = None;
                    self.shortcuts.message = None;
                    self.submit(Work::Settings(self.settings.clone()));
                }
            }
            Action::Setting(pref) => {
                let value = match pref {
                    Setting::Pointer => &mut self.settings.include_pointer,
                    Setting::Magnify => &mut self.settings.magnifier,
                    Setting::History => &mut self.settings.history,
                    Setting::Light => &mut self.settings.light,
                    Setting::Smart => &mut self.settings.smart_select,
                };
                *value = !*value;
                if !self.settings.history {
                    self.history = History::default()
                }
                self.submit(Work::Settings(self.settings.clone()));
            }
            Action::Shortcut(button) => {
                if let Some(task) = self.shortcuts.press(button) {
                    self.submit(Work::Shortcuts(task));
                }
            }
            Action::Page(d) => self.change_page(d),
            Action::Clear => {
                if self.confirm_clear {
                    self.history = History::default();
                    self.confirm_clear = false;
                    self.page = 0;
                } else {
                    self.confirm_clear = true
                }
            }
            Action::Pick(kind) => {
                if self.picker.is_some() {
                    self.notify(tr::picker_busy(), false);
                    return;
                }
                self.picker = Some(kind);
                self.panel = None;
                self.menu = None;
            }
            Action::DefaultDirectory => {
                self.settings.save_dir = None;
                self.submit(Work::Settings(self.settings.clone()));
            }
            Action::OpenFolder => {
                let dir = self.settings.dir();
                #[cfg(windows)]
                let opener = "explorer.exe";
                #[cfg(target_os = "macos")]
                let opener = "/usr/bin/open";
                #[cfg(target_os = "linux")]
                let opener = "xdg-open";
                if std::fs::create_dir_all(&dir).is_err()
                    || std::process::Command::new(opener)
                        .arg(dir)
                        .spawn()
                        .map(|mut child| {
                            std::thread::spawn(move || {
                                let _ = child.wait();
                            });
                        })
                        .is_err()
                {
                    self.notify(tr::open_folder_failed(), true);
                } else {
                    self.panel = None
                }
            }
            Action::Done(how) => self.finish(how),
            Action::Pin(id, op) => self.pin_action(id, op),
            Action::Recent(id, op) => self.recent_action(id, op),
            _ => {
                if let Some(e) = &mut self.editor {
                    match a {
                        Action::Tool(t) => e.activate(t),
                        Action::Undo => e.undo(),
                        Action::Redo => e.redo(),
                        Action::Palette => e.palette = !e.palette,
                        Action::Color(i) => {
                            e.style.rgb = crate::markup::COLORS[i];
                            if !e.tool.can_color() {
                                e.tool = Tool::Box
                            }
                            if let Some(d) = &mut e.draft {
                                d.style = e.style
                            }
                        }
                        Action::Width(w) => {
                            e.style.width = w as f32;
                            if let Some(d) = &mut e.draft {
                                d.style = e.style
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    pub fn page_count(&self) -> usize {
        let count = if self.panel == Some(Panel::Recent) {
            self.history.entries.len()
        } else {
            self.pins.len()
        };
        count.div_ceil(4).max(1)
    }

    fn change_page(&mut self, delta: i8) {
        self.page = self
            .page
            .saturating_add_signed(delta as isize)
            .min(self.page_count() - 1);
        self.confirm_clear = false;
    }

    fn recent_action(&mut self, id: Id, op: RecentAction) {
        let Some(image) = self.history.get(id) else {
            return;
        };
        match op {
            RecentAction::Pin => self.new_pin(image, None),
            RecentAction::Edit => {
                self.panel = None;
                self.toast = None;
                self.editor = Some(Editor::from_picture(
                    &self.ctx,
                    image,
                    Origin::History,
                    self.screen(),
                    self.style,
                ));
            }
            RecentAction::Save => self.submit(Work::Save(image, self.settings.dir())),
            RecentAction::Copy => self.submit(Work::Copy(image)),
            RecentAction::Remove => {
                self.history.remove(id);
                self.change_page(0)
            }
        }
    }

    fn pin_action(&mut self, id: Id, op: PinAction) {
        use PinAction::*;
        self.menu = None;
        let Some(i) = self.pins.iter().position(|p| p.id == id) else {
            return;
        };
        self.active = Some(id);
        let p = &mut self.pins[i];
        let image = p.image.clone();
        let screen = nearest(&self.screens, p.rect.center());
        match op {
            Copy => {
                self.remember(image.clone());
                self.submit(Work::Copy(image));
            }
            Save => self.submit(Work::Save(image, self.settings.dir())),
            Edit => {
                self.panel = None;
                self.toast = None;
                self.editor = Some(Editor::from_picture(
                    &self.ctx,
                    image,
                    Origin::Pin(id),
                    screen,
                    self.style,
                ));
            }
            Remove => {
                self.pins.remove(i);
                self.active = None;
                self.hover = None;
                self.change_page(0);
            }
            Hide => {
                p.hidden = !p.hidden;
                self.hover = None;
            }
            Locate => {
                p.rescue(&self.screens, true);
                self.panel = None;
                self.raise(id);
            }
            Reset => {
                p.opacity = 1.;
                p.passthrough = false;
                p.resize(crate::picture::display_size(&image) / screen.scale().x);
                p.rescue(&self.screens, false);
            }
            Pass => {
                p.passthrough = !p.passthrough;
                if p.passthrough {
                    self.hover = None;
                    self.notify(tr::pass_enabled(), false);
                }
            }
            Thumb => {
                p.toggle_thumbnail();
                p.rescue(&self.screens, false)
            }
            Menu => self.menu = Some((id, self.pointer.unwrap_or(p.rect.center()))),
            Transform(op) => {
                p.transform(&self.ctx, op);
                p.rescue(&self.screens, false)
            }
            Zoom(d) => {
                p.zoom(p.rect.center(), 1.12f32.powi(d as i32));
                p.rescue(&self.screens, false)
            }
            Opacity(d) => p.opacity = (p.opacity + 0.06 * d as f32).clamp(0.12, 1.),
        }
    }

    fn key(&mut self, k: Key, m: Modifiers, repeat: bool) {
        use Key::*;
        if self.panel == Some(Panel::Shortcuts) {
            if self.shortcuts.busy || repeat {
                return;
            }
            if k == Escape {
                if self.shortcuts.recording.is_some() || self.shortcuts.review.is_some() {
                    self.shortcuts.press(shortcuts::Button::Back);
                } else {
                    self.action(Action::Dismiss);
                }
            }
            return;
        }
        if k == Escape {
            if self.menu.take().is_some() {
                return;
            }
            if let Some(e) = &mut self.editor
                && (e.typing() || e.palette)
            {
                e.back();
                return;
            }
            if self.panel.is_none() && self.editor.is_none() {
                if let Some(id) = self.active {
                    self.pin_action(id, PinAction::Hide)
                }
            } else {
                self.action(Action::Dismiss)
            }
            return;
        }
        if let Some(e) = &mut self.editor
            && e.typing()
        {
            match k {
                Enter if m.shift => e.append_text("\n"),
                Enter => e.finish_draft(),
                Backspace => {
                    if let Some(d) = &mut e.draft {
                        d.text.pop();
                    }
                }
                V if m.ctrl => self.command(Command::Paste),
                T if m.ctrl => self.finish(Finish::Pin),
                S if m.ctrl => self.finish(Finish::Save),
                _ => {}
            }
            return;
        }
        let dir = match k {
            ArrowLeft => Some(vec2(-1., 0.)),
            ArrowRight => Some(vec2(1., 0.)),
            ArrowUp => Some(vec2(0., -1.)),
            ArrowDown => Some(vec2(0., 1.)),
            _ => None,
        };
        if repeat && dir.is_none() && !matches!(k, Plus | Minus | Equals) {
            return;
        }
        match k {
            F1 => return self.command(Command::Snip),
            F3 if m.shift => return self.command(Command::Toggle),
            F3 => return self.command(Command::Paste),
            _ => {}
        }
        if let Some(e) = &mut self.editor {
            if k == Space {
                e.unobstructed = e.rect.is_some();
                return;
            }
            if let Some(d) = dir {
                e.nudge(d * if m.ctrl { 10. } else { 1. }, m.shift);
                return;
            }
            if m.ctrl {
                match k {
                    A => e.select_all(m.shift),
                    Z if m.shift => e.redo(),
                    Z => e.undo(),
                    Y => e.redo(),
                    S => self.finish(Finish::Save),
                    C => self.finish(Finish::Copy),
                    T => self.finish(Finish::Pin),
                    _ => {}
                }
                return;
            }
            let tool = match k {
                V => Tool::Select,
                R => Tool::Box,
                O => Tool::Oval,
                L => Tool::Line,
                A => Tool::Arrow,
                P => Tool::Pen,
                H => Tool::Marker,
                T => Tool::Text,
                N => Tool::Number,
                M => Tool::Mosaic,
                D => Tool::Cover,
                B => Tool::Blur,
                E => Tool::Erase,
                _ => {
                    match k {
                        Enter => {
                            let how = if matches!(e.origin, Origin::Pin(_)) {
                                Finish::Pin
                            } else {
                                Finish::Copy
                            };
                            self.finish(how);
                        }
                        C => self.copy_color(),
                        Tab => e.palette = !e.palette,
                        Delete | Backspace => e.undo(),
                        _ => {}
                    }
                    return;
                }
            };
            if e.rect.is_some() {
                e.activate(tool)
            }
            return;
        }
        if m.ctrl && k == V {
            self.command(Command::Paste);
            return;
        }
        if m.ctrl && k == O {
            self.action(Action::Pick(Picker::Image));
            return;
        }
        if self.panel.is_some() {
            match k {
                Enter => self.command(Command::Snip),
                ArrowLeft | PageUp => self.change_page(-1),
                ArrowRight | PageDown => self.change_page(1),
                _ => {}
            }
            return;
        }
        let Some(id) = self.hover.or(self.active) else {
            return;
        };
        let Some(pin) = self.pin(id) else { return };
        if !self.is_visible(pin) || pin.passthrough {
            return;
        }
        if let Some(delta) = dir {
            let p = self.pins.iter_mut().find(|pin| pin.id == id).unwrap();
            p.rect = p.rect.translate(delta * if m.shift { 10. } else { 1. });
            p.rescue(&self.screens, false);
            return;
        }
        let op = match k {
            C if m.ctrl => PinAction::Copy,
            C => return self.copy_color(),
            S if m.ctrl => PinAction::Save,
            W if m.ctrl => PinAction::Hide,
            Space => PinAction::Edit,
            Num0 => PinAction::Reset,
            Num1 => PinAction::Transform(Transform::CounterClockwise),
            Num2 => PinAction::Transform(Transform::Clockwise),
            Num3 => PinAction::Transform(Transform::FlipX),
            Num4 => PinAction::Transform(Transform::FlipY),
            Plus | Equals | Minus => {
                let d = if k == Minus { -1 } else { 1 };
                if m.ctrl {
                    PinAction::Opacity(d)
                } else {
                    PinAction::Zoom(d)
                }
            }
            X => PinAction::Pass,
            Delete => PinAction::Remove,
            Backspace if cfg!(target_os = "macos") => PinAction::Remove,
            _ => return,
        };
        self.pin_action(id, op)
    }
}
