use anyhow::{Context, Result, ensure};
use rustix::event::{PollFd, PollFlags, poll};
use smithay_client_toolkit::reexports::calloop::channel;
use std::{
    io::Read,
    sync::mpsc::{Receiver, SyncSender, sync_channel},
    time::{Duration, Instant},
};
use wl_clipboard_rs::{copy, paste};

use crate::storage::{self, Done, MAX_FILE, Work};

/// A bounded FIFO preserves the order of fast successive copy/paste commands.
pub(super) fn start(notify: channel::Sender<Result<Done>>) -> Result<SyncSender<Work>> {
    let (tx, rx): (SyncSender<Work>, Receiver<Work>) = sync_channel(6);
    std::thread::Builder::new()
        .name("snappin-transfer".into())
        .spawn(move || {
            for job in rx {
                if notify.send(execute(job)).is_err() {
                    break;
                }
            }
        })?;
    Ok(tx)
}

fn execute(job: Work) -> Result<Done> {
    match job {
        Work::Shortcuts(task) => Ok(Done::Shortcuts(Box::new(
            super::hotkeys::run(task).map_err(|e| e.to_string()),
        ))),
        Work::Open(path) => Ok(Done::Opened(storage::load(&path)?)),
        Work::Save(image, dir) => Ok(Done::Saved(storage::save(&image, &dir)?)),
        Work::Copy(img) => {
            let mut png = Vec::new();
            storage::encode(&img, &mut png)?;
            copy::Options::new()
                .copy(
                    copy::Source::Bytes(png.into_boxed_slice()),
                    copy::MimeType::Specific("image/png".into()),
                )
                .context("无法复制图片")?;
            Ok(Done::Copied)
        }
        Work::CopyText(s) => {
            copy::Options::new()
                .copy(
                    copy::Source::Bytes(s.into_bytes().into_boxed_slice()),
                    copy::MimeType::Text,
                )
                .context("无法复制文字")?;
            Ok(Done::Copied)
        }
        Work::Paste { text_only } => read_clipboard(text_only),
        Work::Settings(settings) => {
            settings.store()?;
            Ok(Done::Configured)
        }
    }
}

fn read_clipboard(text_only: bool) -> Result<Done> {
    use paste::{ClipboardType::Regular, MimeType, Seat::Unspecified};
    let images = [
        "image/png",
        "image/jpeg",
        "image/webp",
        "image/bmp",
        "image/gif",
    ];
    let types =
        paste::get_mime_types(Regular, Unspecified).context("无法读取剪贴板或剪贴板为空")?;
    let image = images.iter().find(|&&m| !text_only && types.contains(m));
    let mime = image.map_or(MimeType::Text, |m| MimeType::Specific(m));
    let (mut pipe, _) =
        paste::get_contents(Regular, Unspecified, mime).context("请先复制图片、文字或色值")?;
    let max = if image.is_some() {
        MAX_FILE as usize
    } else {
        128 * 1024
    };
    let deadline = Instant::now() + Duration::from_secs(6);
    let mut content = Vec::new();
    let mut buf = [0; 16384];
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let mut fds = [PollFd::new(&pipe, PollFlags::IN)];
        ensure!(
            !remaining.is_zero() && poll(&mut fds, Some(&remaining.try_into()?))? > 0,
            "读取剪贴板超时"
        );
        let n = pipe.read(&mut buf)?;
        if n == 0 {
            break;
        }
        ensure!(content.len() + n <= max, "剪贴板内容过大");
        content.extend_from_slice(&buf[..n]);
    }
    if image.is_some() {
        Ok(Done::Opened(storage::decode(&content)?))
    } else {
        Ok(Done::Text(
            String::from_utf8(content).context("剪贴板文字不是 UTF-8")?,
            text_only,
        ))
    }
}

/// File choosers have their own lifetime. Closing the application must not
/// have to wait for a portal or for a user to dismiss a dialog.
pub(super) fn pick(
    kind: crate::app::Picker,
    dir: std::path::PathBuf,
    tx: channel::Sender<Option<std::path::PathBuf>>,
) {
    use crate::app::Picker;
    let response = tx.clone();
    let spawn = std::thread::Builder::new()
        .name("snappin-dialog".into())
        .spawn(move || {
            let dialog = rfd::FileDialog::new();
            let path = match kind {
                Picker::Image => dialog
                    .set_title("选择要钉住的图片")
                    .add_filter("图片", &["png", "jpg", "jpeg", "webp", "gif", "bmp"])
                    .pick_file(),
                Picker::Directory => {
                    let dialog = dialog.set_title("选择 SnapPin 截图保存目录");
                    let dialog = if dir.is_dir() {
                        dialog.set_directory(dir)
                    } else {
                        dialog
                    };
                    dialog.pick_folder()
                }
            };
            let _ = response.send(path);
        });
    if spawn.is_err() {
        let _ = tx.send(None);
    }
}
