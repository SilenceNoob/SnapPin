use super::Host;
use crate::i18n::tr;
use egui::{Event, Key, MouseWheelSource, MouseWheelUnit, PointerButton, TouchPhase, vec2};
use smithay_client_toolkit::{
    seat::{
        Capability, SeatHandler, SeatState,
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers},
        pointer::{CursorIcon, PointerEvent, PointerEventKind, PointerHandler, ThemeSpec},
    },
    shell::WaylandSurface,
};
use wayland_client::{
    Connection, QueueHandle,
    protocol::{
        wl_keyboard::WlKeyboard, wl_pointer::WlPointer, wl_seat::WlSeat, wl_surface::WlSurface,
    },
};

impl SeatHandler for Host {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: WlSeat,
        cap: Capability,
    ) {
        if cap == Capability::Keyboard && self.keyboard.is_none() {
            let kb = self.seats.get_keyboard_with_repeat(
                qh,
                &seat,
                None,
                self.handle.clone(),
                Box::new(|s, _, k| s.push_key(k, true, true)),
            );
            match kb {
                Ok(k) => self.keyboard = Some(k),
                Err(err) => eprintln!("{}", tr::keyboard_failed(err)),
            }
            self.init_ime(&seat);
        }
        if cap == Capability::Pointer && self.pointer.is_none() {
            let pointer = self.seats.get_pointer_with_theme::<Host, ()>(
                qh,
                &seat,
                self.shm.wl_shm(),
                self.compositor.create_surface(qh),
                ThemeSpec::default(),
            );
            match pointer {
                Ok(p) => self.pointer = Some(p),
                Err(err) => eprintln!("{}", tr::pointer_failed(err)),
            }
        }
    }
    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: WlSeat,
        cap: Capability,
    ) {
        if cap == Capability::Keyboard {
            if let Some(k) = self.keyboard.take() {
                k.release()
            }
            self.ime = None;
        }
        if cap == Capability::Pointer {
            self.pointer = None;
        }
    }
}

impl Host {
    pub(super) fn update_cursor(&mut self, icon: egui::CursorIcon) {
        let Some(pointer) = self.pointer.as_ref() else {
            return;
        };
        if self.cursor == Some(icon) {
            return;
        }
        self.cursor = Some(icon);
        use egui::CursorIcon as E;
        let icon = match icon {
            E::None => {
                let _ = pointer.hide_cursor();
                return;
            }
            E::PointingHand => CursorIcon::Pointer,
            E::Crosshair => CursorIcon::Crosshair,
            E::Grab => CursorIcon::Grab,
            E::Grabbing => CursorIcon::Grabbing,
            E::Text => CursorIcon::Text,
            E::Move => CursorIcon::Move,
            E::ResizeHorizontal => CursorIcon::EwResize,
            E::ResizeVertical => CursorIcon::NsResize,
            E::ResizeNeSw => CursorIcon::NeswResize,
            E::ResizeNwSe => CursorIcon::NwseResize,
            _ => CursorIcon::Default,
        };
        let _ = pointer.set_cursor(&self.conn, icon);
    }

    fn push_key(&mut self, event: KeyEvent, pressed: bool, repeat: bool) {
        if self.app.shortcuts.recording.is_some() {
            if pressed && !repeat {
                self.record_key(event);
            }
            return;
        }
        let sym = event.keysym;
        let key = match sym {
            Keysym::Escape => Some(Key::Escape),
            Keysym::Return | Keysym::KP_Enter => Some(Key::Enter),
            Keysym::Tab | Keysym::ISO_Left_Tab => Some(Key::Tab),
            Keysym::Delete => Some(Key::Delete),
            Keysym::BackSpace => Some(Key::Backspace),
            Keysym::Left => Some(Key::ArrowLeft),
            Keysym::Right => Some(Key::ArrowRight),
            Keysym::Up => Some(Key::ArrowUp),
            Keysym::Down => Some(Key::ArrowDown),
            Keysym::Home => Some(Key::Home),
            Keysym::End => Some(Key::End),
            Keysym::F1 => Some(Key::F1),
            Keysym::F2 => Some(Key::F2),
            Keysym::F3 => Some(Key::F3),
            _ => sym.key_char().and_then(|c| Key::from_name(&c.to_string())),
        };
        let modifiers = self.modifiers;
        if let Some(key) = key {
            self.events.push(Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat,
                modifiers,
            });
        }
        if pressed
            && !modifiers.ctrl
            && !modifiers.alt
            && !modifiers.command
            && let Some(s) = event.utf8
            && !s.is_empty()
            && !s.chars().any(char::is_control)
        {
            self.events.push(Event::Text(s));
        }
    }
}

impl KeyboardHandler for Host {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: &WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
        self.focused = true;
        self.events.push(Event::WindowFocused(true));
    }
    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: &WlSurface,
        _: u32,
    ) {
        self.focused = false;
        self.recorder.logo = false;
        self.modifiers = egui::Modifiers::default();
        self.events.push(Event::ModifiersChanged(self.modifiers));
        self.events.push(Event::WindowFocused(false));
    }
    fn press_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        self.push_key(event, true, false);
    }
    fn repeat_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        self.push_key(event, true, true);
    }
    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        self.push_key(event, false, false);
    }
    fn update_keymap(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        keys: smithay_client_toolkit::seat::keyboard::Keymap<'_>,
    ) {
        self.recorder.keymap(keys);
    }
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        m: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
        self.recorder.logo = m.logo;
        self.modifiers = egui::Modifiers {
            ctrl: m.ctrl,
            command: m.ctrl,
            shift: m.shift,
            alt: m.alt,
            mac_cmd: false,
        };
        self.events.push(Event::ModifiersChanged(self.modifiers));
    }
}

impl PointerHandler for Host {
    fn pointer_frame(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlPointer,
        events: &[PointerEvent],
    ) {
        use PointerEventKind::*;
        let modifiers = self.modifiers;
        for event in events {
            let Some(pane) = self
                .panes
                .iter()
                .find(|p| *p.layer.wl_surface() == event.surface)
            else {
                continue;
            };
            let pos = pane.screen.rect.min + vec2(event.position.0 as f32, event.position.1 as f32);
            match event.kind {
                Enter { .. } | Motion { .. } => {
                    if matches!(event.kind, Enter { .. }) {
                        self.cursor = None;
                    }
                    self.events.push(Event::PointerMoved(pos));
                }
                Leave { .. } => self.events.push(Event::PointerGone),
                Press { button, .. } | Release { button, .. } => {
                    let button = match button {
                        0x110 => PointerButton::Primary,
                        0x111 => PointerButton::Secondary,
                        0x112 => PointerButton::Middle,
                        _ => continue,
                    };
                    self.events.push(Event::PointerButton {
                        pos,
                        button,
                        pressed: matches!(event.kind, Press { .. }),
                        modifiers,
                    });
                }
                Axis { vertical, .. } => {
                    let steps = if vertical.value120 != 0 {
                        vertical.value120 as f32 / 120.
                    } else if vertical.discrete != 0 {
                        vertical.discrete as f32
                    } else {
                        vertical.absolute as f32 / 15.
                    };
                    if steps != 0. {
                        self.events.push(Event::MouseWheel {
                            unit: MouseWheelUnit::Line,
                            delta: vec2(0., -steps),
                            phase: TouchPhase::Move,
                            source: MouseWheelSource::Unknown,
                            modifiers,
                        });
                    }
                }
            }
        }
    }
}
