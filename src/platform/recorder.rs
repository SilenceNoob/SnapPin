//! Only request shortcut inhibition while the settings panel has focus and
//! the user is recording one chord. Release it on cancel, timeout or blur.
use super::Host;
use crate::{
    app::Panel,
    shortcuts::{Button, Chord},
};
use smithay_client_toolkit::{
    seat::keyboard::{KeyEvent, Keymap, Keysym},
    shell::WaylandSurface,
};
use wayland_protocols::wp::keyboard_shortcuts_inhibit::zv1::client::{
    zwp_keyboard_shortcuts_inhibit_manager_v1::ZwpKeyboardShortcutsInhibitManagerV1 as Manager,
    zwp_keyboard_shortcuts_inhibitor_v1::ZwpKeyboardShortcutsInhibitorV1 as Inhibitor,
};
use xkbcommon::xkb;

#[derive(Default)]
pub(super) struct Recorder {
    pub logo: bool,
    inhibitor: Option<Inhibitor>,
    layout: Option<xkb::Keymap>,
}
impl Recorder {
    pub fn keymap(&mut self, keys: Keymap<'_>) {
        // niri 26.04 matches the unshifted symbol. Preserve e.g. Shift+2
        // rather than treating the shifted "@" as the physical trigger.
        self.layout = xkb::Keymap::new_from_string(
            &xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
            keys.as_string(),
            xkb::KEYMAP_FORMAT_TEXT_V1,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        );
    }
    fn release(&mut self) {
        if let Some(inhibitor) = self.inhibitor.take() {
            inhibitor.destroy()
        }
    }
}
impl Drop for Recorder {
    fn drop(&mut self) {
        self.release()
    }
}
wayland_client::delegate_noop!(Host: Manager);
wayland_client::delegate_noop!(Host: ignore Inhibitor);

impl Host {
    pub(super) fn update_recorder(&mut self) {
        if self.app.panel != Some(Panel::Shortcuts)
            || self.app.shortcuts.recording.is_none()
            || !self.focused
        {
            self.recorder.release();
            return;
        }
        if self.recorder.inhibitor.is_some() {
            return;
        }
        let Some(seat) = self.seats.seats().next() else {
            return;
        };
        let Some(pane) = self
            .panes
            .iter()
            .find(|p| p.screen.id == self.app.screen().id)
        else {
            return;
        };
        if let Ok(manager) = self.globals.bind::<Manager, _, _>(&self.qh, 1..=1, ()) {
            self.recorder.inhibitor =
                Some(manager.inhibit_shortcuts(pane.layer.wl_surface(), &seat, &self.qh, ()));
            manager.destroy();
        }
    }
    pub(super) fn record_key(&mut self, event: KeyEvent) {
        let Some(index) = self.app.shortcuts.recording else {
            return;
        };
        self.dirty = true;
        match event.keysym {
            Keysym::Escape => {
                self.app.shortcuts.press(Button::Back);
            }
            Keysym::BackSpace | Keysym::Delete => {
                self.app.shortcuts.press(Button::Clear(index));
            }
            key if key.is_modifier_key() => {}
            key => {
                let sym = self
                    .recorder
                    .layout
                    .as_ref()
                    .and_then(|map| {
                        map.key_get_syms_by_level(xkb::Keycode::new(event.raw_code + 8), 0, 0)
                            .first()
                            .copied()
                    })
                    .unwrap_or(key);
                let m = self.modifiers;
                let mut label = String::new();
                for (modifier, held) in [
                    ("Super+", self.recorder.logo),
                    ("Ctrl+", m.ctrl),
                    ("Alt+", m.alt),
                    ("Shift+", m.shift),
                ] {
                    if held {
                        label.push_str(modifier);
                    }
                }
                label.push_str(&xkb::keysym_get_name(sym));
                self.app.shortcuts.capture(Chord::parse(&label));
            }
        }
    }
}
