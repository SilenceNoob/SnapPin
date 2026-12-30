//! One process per desktop session. Only commands travel over local IPC.
use crate::i18n::tr;
#[cfg(target_os = "linux")]
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
#[cfg(unix)]
use std::{
    fs::{self, File},
    io::{Read, Write},
    os::unix::{
        fs::{DirBuilderExt, MetadataExt},
        net::{UnixListener, UnixStream},
    },
    time::Duration,
};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub enum Command {
    Hub,
    Shortcuts,
    Snip,
    Paste,
    Pin(PathBuf),
    Toggle,
    Restore,
    Unlock,
    Quit,
    Daemon,
}

/// Separators and command order stay fixed when tray labels change.
pub fn tray_menu() -> [Option<(&'static str, Command)>; 10] {
    [
        Some((tr::capture(), Command::Snip)),
        Some((tr::pin_clipboard(), Command::Paste)),
        None,
        Some((tr::toggle_pins(), Command::Toggle)),
        Some((tr::restore_pins(), Command::Restore)),
        Some((tr::unlock_pins(), Command::Unlock)),
        None,
        Some((tr::open_panel(), Command::Hub)),
        Some((tr::global_shortcuts(), Command::Shortcuts)),
        Some((tr::quit(), Command::Quit)),
    ]
}

pub fn parse(args: &[String]) -> Result<Command> {
    let action = args.first().map_or("hub", String::as_str);
    ensure!(
        args.len() <= 1 || (action == "pin" && args.len() == 2),
        tr::too_many_args()
    );
    Ok(match action {
        "hub" => Command::Hub,
        "shortcuts" => Command::Shortcuts,
        "snip" => Command::Snip,
        "paste" => Command::Paste,
        "pin" => {
            let path = PathBuf::from(args.get(1).context(tr::need_image_path())?);
            ensure!(path.is_file(), tr::not_file());
            Command::Pin(path.canonicalize()?)
        }
        "toggle" => Command::Toggle,
        "restore" => Command::Restore,
        "unlock" => Command::Unlock,
        "daemon" => Command::Daemon,
        "quit" => Command::Quit,
        _ => bail!(tr::unknown_command(action)),
    })
}

#[cfg(windows)]
#[path = "native/pipe.rs"]
mod pipe;
#[cfg(windows)]
pub use pipe::Session;

#[cfg(unix)]
pub struct Session {
    path: PathBuf,
    _lock: File,
}

#[cfg(unix)]
impl Drop for Session {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

#[cfg(unix)]
impl Session {
    #[cfg(target_os = "macos")]
    pub fn acquire(
        cmd: &Command,
        deliver: impl Fn(Command) -> bool + Send + 'static,
    ) -> Result<Option<Self>> {
        let id = rustix::process::getuid().as_raw();
        let dir = std::env::temp_dir().join(format!("snappin-{id}"));
        Self::at(dir, cmd, deliver)
    }

    #[cfg(target_os = "linux")]
    pub fn acquire(
        cmd: &Command,
        deliver: impl Fn(Command) -> bool + Send + 'static,
    ) -> Result<Option<Self>> {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").context(tr::no_runtime())?;
        let display = std::env::var_os("WAYLAND_DISPLAY").context(tr::no_display())?;
        let mut key = DefaultHasher::new();
        display.hash(&mut key);
        let dir = PathBuf::from(runtime).join(format!("snappin-{:016x}", key.finish()));
        Self::at(dir, cmd, deliver)
    }

    fn at(
        dir: PathBuf,
        cmd: &Command,
        deliver: impl Fn(Command) -> bool + Send + 'static,
    ) -> Result<Option<Self>> {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir)?;
        let meta = fs::symlink_metadata(&dir)?;
        ensure!(
            meta.is_dir()
                && meta.uid() == rustix::process::getuid().as_raw()
                && meta.mode() & 0o077 == 0,
            tr::unsafe_session()
        );
        let lock = File::open(&dir)?;
        let path = dir.join("control.sock");
        // While a previous version is quitting, the socket may be gone
        // slightly before the directory lock is released. Retry ownership
        // as well as connection, but never retry an already-sent command.
        let mut retries = 50;
        loop {
            match lock.try_lock() {
                Ok(()) => break,
                Err(fs::TryLockError::WouldBlock) => {}
                Err(fs::TryLockError::Error(e)) => return Err(e.into()),
            }
            if let Ok(mut socket) = UnixStream::connect(&path) {
                socket.set_write_timeout(Some(Duration::from_secs(1)))?;
                socket.write_all(&serde_json::to_vec(cmd)?)?;
                socket.shutdown(std::net::Shutdown::Write)?;
                socket.set_read_timeout(Some(Duration::from_secs(2)))?;
                let mut ack = [0];
                socket.read_exact(&mut ack)?;
                ensure!(ack == [1], tr::command_failed());
                return Ok(None);
            }
            ensure!(retries > 0, tr::session_failed());
            retries -= 1;
            std::thread::sleep(Duration::from_millis(10));
        }
        if *cmd == Command::Quit {
            return Ok(None);
        }
        let _ = fs::remove_file(&path);
        let listener = UnixListener::bind(&path)?;
        std::thread::Builder::new()
            .name("snappin-ipc".into())
            .spawn(move || {
                for mut socket in listener.incoming().flatten() {
                    let _ = socket.set_read_timeout(Some(Duration::from_secs(1)));
                    let reader = (&socket).take(16384);
                    if let Ok(cmd) = serde_json::from_reader::<_, Command>(reader) {
                        if !deliver(cmd) {
                            break;
                        }
                        let _ = socket.write_all(&[1]);
                    }
                }
            })?;
        Ok(Some(Self { path, _lock: lock }))
    }
}

#[cfg(all(unix, test))]
mod tests {
    use super::*;

    #[test]
    fn restart_while_the_old_instance_is_closing() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("seat");
        fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        let lock = File::open(&path).unwrap();
        lock.try_lock().unwrap();
        let closer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(35));
            drop(lock);
        });
        let restarted = Session::at(path, &Command::Hub, |_| false).unwrap();
        closer.join().unwrap();
        assert!(restarted.is_some());
    }

    #[test]
    fn single_instance_and_reclaim() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("seat");
        let (send, recv) = std::sync::mpsc::channel();
        let guard = Session::at(dir.clone(), &Command::Hub, move |x| send.send(x).is_ok())
            .unwrap()
            .unwrap();
        assert!(
            Session::at(dir.clone(), &Command::Snip, |_| false)
                .unwrap()
                .is_none()
        );
        assert_eq!(recv.recv().unwrap(), Command::Snip);
        drop(guard);
        fs::write(dir.join("control.sock"), "stale").unwrap();
        assert!(
            Session::at(dir, &Command::Hub, |_| false)
                .unwrap()
                .is_some()
        );
        assert!(parse(&["spurious".into()]).is_err());
        assert!(parse(&["pin".into()]).is_err());
    }
}
