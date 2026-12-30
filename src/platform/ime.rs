//! Text input v3 batches preedit and commit updates at a done event.
use super::Host;
use egui::{Event, ImeEvent, Rect};
use smithay_client_toolkit::shell::WaylandSurface;
use wayland_client::{
    Connection, Dispatch, QueueHandle,
    protocol::{wl_seat::WlSeat, wl_surface::WlSurface},
};
use wayland_protocols::wp::text_input::zv3::client::{
    zwp_text_input_manager_v3::ZwpTextInputManagerV3 as Manager,
    zwp_text_input_v3::{self as protocol, ZwpTextInputV3 as TextInput},
};

pub(super) struct Ime {
    input: TextInput,
    entered: Option<WlSurface>,
    last: Option<(i32, i32, i32)>,
    commit: Option<String>,
    preedit: Option<String>,
}

impl Drop for Ime {
    fn drop(&mut self) {
        self.input.destroy()
    }
}

impl Host {
    pub(super) fn init_ime(&mut self, seat: &WlSeat) {
        if let Ok(manager) = self.globals.bind::<Manager, _, _>(&self.qh, 1..=1, ()) {
            self.ime = Some(Ime {
                input: manager.get_text_input(seat, &self.qh, ()),
                entered: None,
                last: None,
                commit: None,
                preedit: None,
            });
            manager.destroy();
        }
    }

    pub(super) fn update_ime(&mut self, at: Option<Rect>) {
        let Some(ime) = &mut self.ime else { return };
        let Some(surface) = ime.entered.as_ref() else {
            return;
        };
        let next = at
            .and_then(|p| {
                self.panes
                    .iter()
                    .find(|w| w.layer.wl_surface() == surface)
                    .map(|w| (p.min - w.screen.rect.min, p.height()))
            })
            .map(|(v, h)| (v.x.round() as i32, v.y.round() as i32, h.ceil() as i32));
        if next == ime.last {
            return;
        }
        match next {
            None => ime.input.disable(),
            Some((x, y, height)) => {
                if ime.last.is_none() {
                    ime.input.enable();
                    ime.input.set_content_type(
                        protocol::ContentHint::None,
                        protocol::ContentPurpose::Normal,
                    );
                }
                ime.input.set_cursor_rectangle(x, y, 1, height);
            }
        }
        ime.input.commit();
        ime.last = next;
    }
}

wayland_client::delegate_noop!(Host: Manager);
impl Dispatch<TextInput, ()> for Host {
    fn event(
        host: &mut Self,
        input: &TextInput,
        event: protocol::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(ime) = host.ime.as_mut().filter(|i| i.input == *input) else {
            return;
        };
        match event {
            protocol::Event::Enter { surface } => {
                ime.entered = Some(surface);
                host.dirty = true;
            }
            protocol::Event::Leave { .. } => {
                ime.entered = None;
                ime.commit = None;
                ime.preedit = None;
                ime.last = None;
            }
            protocol::Event::PreeditString { text, .. } => {
                ime.preedit = Some(text.unwrap_or_default())
            }
            protocol::Event::CommitString { text } => ime.commit = text,
            protocol::Event::Done { .. } => {
                if let Some(s) = ime.commit.take() {
                    host.events.push(Event::Ime(ImeEvent::Commit(s)));
                }
                if let Some(text) = ime.preedit.take() {
                    host.events.push(Event::Ime(ImeEvent::Preedit {
                        text,
                        active_range_chars: None,
                    }));
                }
            }
            _ => {}
        }
    }
}
