//! Optional desktop tray. A missing watcher or session bus must not prevent
//! a shortcut from starting a screenshot.
use crate::ipc::Command;
use ksni::{Icon, MenuItem, Tray, blocking::TrayMethods, menu::StandardItem};
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use std::sync::mpsc;

struct Status(Sender<Command>);

fn item(label: &str, command: Command) -> MenuItem<Status> {
    StandardItem {
        label: label.to_owned(),
        activate: Box::new(move |status: &mut Status| {
            let _ = status.0.send(command.clone());
        }),
        ..Default::default()
    }
    .into()
}

impl Tray for Status {
    fn id(&self) -> String {
        "snappin".into()
    }
    fn title(&self) -> String {
        "SnapPin".into()
    }
    fn icon_pixmap(&self) -> Vec<Icon> {
        let icon = crate::ui::app_icon();
        [22, 32, 48, 64]
            .into_iter()
            .map(|size| {
                let mut data = image::imageops::resize(
                    &icon,
                    size,
                    size,
                    image::imageops::FilterType::Lanczos3,
                );
                for rgba in data.pixels_mut() {
                    rgba.0.rotate_right(1);
                }
                Icon {
                    width: size as i32,
                    height: size as i32,
                    data: data.into_raw(),
                }
            })
            .collect()
    }
    fn activate(&mut self, _: i32, _: i32) {
        let _ = self.0.send(Command::Hub);
    }
    fn secondary_activate(&mut self, _: i32, _: i32) {
        let _ = self.0.send(Command::Paste);
    }
    fn menu(&self) -> Vec<MenuItem<Self>> {
        crate::ipc::tray_menu()
            .into_iter()
            .map(|entry| match entry {
                Some((label, command)) => item(label, command),
                None => MenuItem::Separator,
            })
            .collect()
    }
}

pub fn start(commands: Sender<Command>) -> Option<mpsc::Sender<()>> {
    if std::env::var_os("SNAPPIN_NO_TRAY").is_some() {
        return None;
    }
    let (refresh, updates) = mpsc::channel();
    std::thread::Builder::new()
        .name("snappin-tray".into())
        .spawn(move || {
            if let Ok(tray) = Status(commands).assume_sni_available(true).spawn() {
                // ksni caches the menu. Rebuild it on language changes and
                // keep D-Bus round trips off the UI thread.
                while updates.recv().is_ok() {
                    if tray.update(|_| ()).is_none() {
                        break;
                    }
                }
                tray.shutdown().wait();
            }
        })
        .ok()?;
    Some(refresh)
}
