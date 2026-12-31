//! Platform dialogs, clipboard, tray, and ordered disk jobs.
use super::{Proxy, Signal};
use crate::{
    app::Picker,
    i18n::{Locale, tr},
    ipc::tray_menu,
    shortcuts::Task,
    storage::{self, Done, Work},
};
use anyhow::{Context, Result, ensure};
use arboard::{Clipboard, ImageData};
use std::{
    borrow::Cow,
    path::PathBuf,
    sync::{Arc, mpsc},
};
use tray_icon::{
    TrayIcon, TrayIconBuilder,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};

pub(super) struct Tray {
    _icon: TrayIcon,
    items: Vec<MenuItem>,
    locale: Locale,
}

impl Tray {
    pub(super) fn refresh_language(&mut self) {
        let locale = Locale::current();
        if self.locale != locale {
            self.locale = locale;
            for (item, (title, _)) in self.items.iter().zip(tray_menu().into_iter().flatten()) {
                item.set_text(title);
            }
        }
    }
}

pub(super) fn tray(proxy: Proxy) -> Result<Tray> {
    let menu = Menu::new();
    let mut items = Vec::new();
    let mut commands = Vec::new();
    for entry in tray_menu() {
        if let Some((title, command)) = entry {
            let item = MenuItem::new(title, true, None);
            menu.append(&item)?;
            commands.push((item.id().clone(), command));
            items.push(item);
        } else {
            menu.append(&PredefinedMenuItem::separator())?;
        }
    }
    MenuEvent::set_event_handler(Some(Arc::new(move |event| {
        if let Some((_, command)) = commands.iter().find(|(id, _)| *id == event.id) {
            let _ = proxy.send_event(Signal::Command(command.clone()));
        }
    })));
    let icon = image::imageops::resize(
        &crate::ui::app_icon(),
        44,
        44,
        image::imageops::FilterType::Lanczos3,
    );
    let icon = TrayIconBuilder::new()
        .with_tooltip("SnapPin")
        .with_icon(tray_icon::Icon::from_rgba(icon.into_raw(), 44, 44)?)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(true)
        .with_menu_on_right_click(true)
        .build()?;
    Ok(Tray {
        _icon: icon,
        items,
        locale: Locale::current(),
    })
}

pub(super) fn worker(proxy: Proxy) -> Result<mpsc::SyncSender<Work>> {
    let (tx, rx) = mpsc::sync_channel(6);
    std::thread::Builder::new()
        .name("snappin-transfer".into())
        .spawn(move || {
            for job in rx {
                let result = execute(&proxy, job);
                if proxy.send_event(Signal::Finished(result)).is_err() {
                    break;
                }
            }
        })?;
    Ok(tx)
}

fn execute(proxy: &Proxy, work: Work) -> Result<Done> {
    match work {
        Work::Autostart(task) => Ok(Done::Autostart(task.run())),
        Work::Open(path) => Ok(Done::Opened(storage::load(&path)?)),
        Work::Save(image, dir) => Ok(Done::Saved(storage::save(&image, &dir)?)),
        Work::Settings(settings) => {
            settings.store()?;
            Ok(Done::Configured)
        }
        Work::Shortcuts(task) => shortcuts(proxy, task),
        Work::Copy(image) => {
            let mut clipboard = Clipboard::new().context(tr::open_clipboard())?;
            let data = ImageData {
                width: image.width() as usize,
                height: image.height() as usize,
                bytes: Cow::Borrowed(image.as_raw()),
            };
            clipboard.set_image(data).context(tr::copy_image_failed())?;
            Ok(Done::Copied)
        }
        Work::CopyText(text) => {
            Clipboard::new()?
                .set_text(text)
                .context(tr::copy_text_failed())?;
            Ok(Done::Copied)
        }
        Work::Paste { text_only } => {
            let mut clipboard = Clipboard::new().context(tr::open_clipboard())?;
            if !text_only && let Ok(data) = clipboard.get_image() {
                let (w, h) = (u32::try_from(data.width)?, u32::try_from(data.height)?);
                crate::desktop::check_size(w, h)?;
                let image = image::RgbaImage::from_raw(w, h, data.bytes.into_owned())
                    .context(tr::bad_clipboard_image())?;
                return Ok(Done::Opened(Arc::new(image)));
            }
            let text = clipboard.get_text().context(tr::copy_first())?;
            ensure!(text.len() <= 128 * 1024, tr::clipboard_text_limit());
            Ok(Done::Text(text, text_only))
        }
    }
}

// Registration must run on the AppKit/Win32 event thread. Wait here on
// the worker, so results still match the App's pending FIFO and rollbacks.
fn shortcuts(proxy: &Proxy, task: Task) -> Result<Done> {
    let (tx, rx) = mpsc::sync_channel(1);
    proxy
        .send_event(Signal::Hotkeys(task, tx))
        .map_err(|_| anyhow::anyhow!(tr::exiting()))?;
    Ok(Done::Shortcuts(Box::new(rx.recv()?)))
}

pub(super) fn pick(kind: Picker, dir: PathBuf, proxy: Proxy) -> Result<()> {
    std::thread::Builder::new()
        .name("snappin-dialog".into())
        .spawn(move || {
            let dialog = rfd::FileDialog::new();
            let selected = match kind {
                Picker::Image => dialog
                    .set_title(tr::choose_image())
                    .add_filter(tr::images(), &["png", "jpg", "jpeg", "webp", "gif", "bmp"])
                    .pick_file(),
                Picker::Directory => {
                    let mut dialog = dialog.set_title(tr::choose_dir());
                    if dir.is_dir() {
                        dialog = dialog.set_directory(dir)
                    }
                    dialog.pick_folder()
                }
            };
            let _ = proxy.send_event(Signal::Chosen(selected));
        })?;
    Ok(())
}
