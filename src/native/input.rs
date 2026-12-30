use crate::{
    app::{App, Panel},
    shortcuts::{Button, Chord},
};
use egui::{Event, ImeEvent, Key, Modifiers};
use winit::{
    event::{Ime, KeyEvent},
    keyboard::{KeyCode, ModifiersState, PhysicalKey},
};

pub fn modifiers(state: ModifiersState) -> Modifiers {
    let mac = cfg!(target_os = "macos") && state.super_key();
    Modifiers {
        alt: state.alt_key(),
        shift: state.shift_key(),
        ctrl: state.control_key() || mac,
        command: state.control_key() || mac,
        mac_cmd: mac,
    }
}

fn key_name(code: KeyCode) -> Option<String> {
    use KeyCode::*;
    let name = match code {
        ControlLeft | ControlRight | SuperLeft | SuperRight | ShiftLeft | ShiftRight | AltLeft
        | AltRight => return None,
        ArrowRight => "Right",
        ArrowLeft => "Left",
        ArrowUp => "Up",
        ArrowDown => "Down",
        PageDown => "Page_Down",
        PageUp => "Page_Up",
        PrintScreen => "Print",
        Backquote => "grave",
        Quote => "apostrophe",
        NumpadEnter => "Return",
        _ => {
            let label = format!("{code:?}");
            return Some(
                label
                    .strip_prefix("Key")
                    .or_else(|| label.strip_prefix("Digit"))
                    .unwrap_or(&label)
                    .to_owned(),
            );
        }
    };
    Some(name.to_owned())
}

pub fn recording(app: &App) -> bool {
    app.panel == Some(Panel::Shortcuts) && app.shortcuts.recording.is_some()
}

pub fn key(app: &mut App, state: ModifiersState, event: KeyEvent) {
    let pressed = event.state.is_pressed();
    let PhysicalKey::Code(code) = event.physical_key else {
        return;
    };
    if recording(app) {
        if !pressed || event.repeat {
            return;
        }
        let Some(slot) = app.shortcuts.recording else {
            return;
        };
        match code {
            KeyCode::Escape => {
                app.shortcuts.press(Button::Back);
            }
            KeyCode::Backspace | KeyCode::Delete => {
                app.shortcuts.press(Button::Clear(slot));
            }
            _ => {
                if let Some(name) = key_name(code) {
                    let mut label = String::new();
                    for (active, prefix) in [
                        (state.super_key(), "Super+"),
                        (state.control_key(), "Ctrl+"),
                        (state.alt_key(), "Alt+"),
                        (state.shift_key(), "Shift+"),
                    ] {
                        if active {
                            label.push_str(prefix)
                        }
                    }
                    label.push_str(&name);
                    app.shortcuts.capture(Chord::parse(&label));
                }
            }
        }
        return;
    }
    let mods = modifiers(state);
    let typing = app.editor.as_ref().is_some_and(|e| e.typing());
    if typing && app.editor.as_ref().is_some_and(|e| !e.preedit.is_empty()) {
        return;
    }
    let mapped = match code {
        KeyCode::ArrowLeft => Some(Key::ArrowLeft),
        KeyCode::ArrowRight => Some(Key::ArrowRight),
        KeyCode::ArrowUp => Some(Key::ArrowUp),
        KeyCode::ArrowDown => Some(Key::ArrowDown),
        KeyCode::PageUp => Some(Key::PageUp),
        KeyCode::PageDown => Some(Key::PageDown),
        KeyCode::Enter | KeyCode::NumpadEnter => Some(Key::Enter),
        KeyCode::NumpadAdd | KeyCode::Equal if state.shift_key() || code == KeyCode::NumpadAdd => {
            Some(Key::Plus)
        }
        KeyCode::Equal => Some(Key::Equals),
        KeyCode::Minus | KeyCode::NumpadSubtract => Some(Key::Minus),
        _ => key_name(code).and_then(|s| Key::from_name(&s)),
    };
    if let Some(key) = mapped {
        if cfg!(target_os = "macos") && state.super_key() && key == Key::Q && pressed {
            app.command(crate::ipc::Command::Quit);
            return;
        }
        app.event(&Event::Key {
            key,
            physical_key: Some(key),
            pressed,
            repeat: event.repeat,
            modifiers: mods,
        });
    }
    if typing
        && pressed
        && !mods.command
        && !state.super_key()
        && (!mods.alt || cfg!(target_os = "macos"))
        && let Some(text) = event.text
        && !text.is_empty()
        && !text.chars().any(char::is_control)
    {
        app.event(&Event::Text(text.to_string()))
    }
}

pub fn ime(message: Ime) -> Option<Event> {
    Some(Event::Ime(match message {
        Ime::Commit(text) => ImeEvent::Commit(text),
        Ime::Preedit(text, _) => ImeEvent::Preedit {
            text,
            active_range_chars: None,
        },
        Ime::Disabled => ImeEvent::Preedit {
            text: String::new(),
            active_range_chars: None,
        },
        Ime::Enabled => return None,
    }))
}

pub fn cursor(icon: egui::CursorIcon) -> winit::window::CursorIcon {
    use egui::CursorIcon::*;
    use winit::window::CursorIcon as W;
    match icon {
        PointingHand => W::Pointer,
        Grab => W::Grab,
        Grabbing => W::Grabbing,
        Crosshair => W::Crosshair,
        Text => W::Text,
        Move => W::Move,
        ResizeHorizontal => W::EwResize,
        ResizeVertical => W::NsResize,
        ResizeNwSe => W::NwseResize,
        ResizeNeSw => W::NeswResize,
        _ => W::Default,
    }
}
