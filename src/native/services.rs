//! Platform dialogs, clipboard, tray, and ordered disk jobs.
use super::{Proxy, Signal};
use crate::{
    app::Picker,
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

pub(super) fn tray(proxy: Proxy) -> Result<TrayIcon> {
    let menu = Menu::new();
    for (name, title) in [
        ("snip", "截取屏幕"),
        ("paste", "剪贴板钉图"),
        ("", ""),
        ("toggle", "显示或隐藏钉图"),
        ("restore", "找回全部钉图"),
        ("unlock", "解除鼠标穿透"),
        ("", ""),
        ("hub", "打开控制台"),
        ("shortcuts", "全局快捷键"),
        ("quit", "退出 SnapPin"),
    ] {
        if name.is_empty() {
            menu.append(&PredefinedMenuItem::separator())?;
        } else {
            menu.append(&MenuItem::with_id(name, title, true, None))?;
        }
    }
    MenuEvent::set_event_handler(Some(Arc::new(move |event| {
        if let Ok(command) = crate::ipc::parse(&[event.id.0]) {
            let _ = proxy.send_event(Signal::Command(command));
        }
    })));
    let icon = image::imageops::resize(
        &crate::ui::app_icon(),
        44,
        44,
        image::imageops::FilterType::Lanczos3,
    );
    Ok(TrayIconBuilder::new()
        .with_tooltip("SnapPin")
        .with_icon(tray_icon::Icon::from_rgba(icon.into_raw(), 44, 44)?)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(true)
        .with_menu_on_right_click(true)
        .build()?)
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
        Work::Open(path) => Ok(Done::Opened(storage::load(&path)?)),
        Work::Save(image, dir) => Ok(Done::Saved(storage::save(&image, &dir)?)),
        Work::Settings(settings) => {
            settings.store()?;
            Ok(Done::Configured)
        }
        Work::Shortcuts(task) => shortcuts(proxy, task),
        Work::Copy(image) => {
            let mut clipboard = Clipboard::new().context("无法打开剪贴板")?;
            let data = ImageData {
                width: image.width() as usize,
                height: image.height() as usize,
                bytes: Cow::Borrowed(image.as_raw()),
            };
            clipboard.set_image(data).context("无法复制图片")?;
            Ok(Done::Copied)
        }
        Work::CopyText(text) => {
            Clipboard::new()?.set_text(text).context("无法复制文字")?;
            Ok(Done::Copied)
        }
        Work::Paste { text_only } => {
            let mut clipboard = Clipboard::new().context("无法打开剪贴板")?;
            if !text_only && let Ok(data) = clipboard.get_image() {
                let (w, h) = (u32::try_from(data.width)?, u32::try_from(data.height)?);
                crate::desktop::check_size(w, h)?;
                let image = image::RgbaImage::from_raw(w, h, data.bytes.into_owned())
                    .context("剪贴板图片数据无效")?;
                return Ok(Done::Opened(Arc::new(image)));
            }
            let text = clipboard.get_text().context("请先复制图片、文字或色值")?;
            ensure!(text.len() <= 128 * 1024, "剪贴板文字过长");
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
        .map_err(|_| anyhow::anyhow!("程序正在退出"))?;
    Ok(Done::Shortcuts(Box::new(rx.recv()?)))
}

pub(super) fn pick(kind: Picker, dir: PathBuf, proxy: Proxy) -> Result<()> {
    std::thread::Builder::new()
        .name("snappin-dialog".into())
        .spawn(move || {
            let dialog = rfd::FileDialog::new();
            let selected = match kind {
                Picker::Image => dialog
                    .set_title("选择要钉住的图片")
                    .add_filter("图片", &["png", "jpg", "jpeg", "webp", "gif", "bmp"])
                    .pick_file(),
                Picker::Directory => {
                    let mut dialog = dialog.set_title("选择 SnapPin 截图保存目录");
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
