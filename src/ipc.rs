//! One process per desktop session. Only commands travel over local IPC.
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

pub const HELP: &str = "\
SnapPin · 截图与钉图

用法    snappin [命令]

  hub            打开控制台（默认）
  shortcuts      打开全局快捷键设置
  shortcuts-check [按键]  只读检查快捷键设置
  snip           冻结屏幕并开始截图
  paste          钉住剪贴板中的图片、颜色或文字
  pin <路径>     钉住已有的本地图片
  toggle         隐藏或显示全部钉图
  restore        找回隐藏或移出屏幕的钉图
  unlock         解除全部鼠标穿透
  daemon         只在后台等待命令
  quit           退出并清空内存历史
  doctor         只读检查运行环境与显示器
  --version      版本信息

首次启动后驻留，后续命令发给当前桌面的同一进程。";

pub fn parse(args: &[String]) -> Result<Command> {
    let action = args.first().map_or("hub", String::as_str);
    ensure!(
        args.len() <= 1 || (action == "pin" && args.len() == 2),
        "参数过多，请运行 snappin --help"
    );
    Ok(match action {
        "hub" => Command::Hub,
        "shortcuts" => Command::Shortcuts,
        "snip" => Command::Snip,
        "paste" => Command::Paste,
        "pin" => {
            let path = PathBuf::from(args.get(1).context("请指定图片路径")?);
            ensure!(path.is_file(), "文件不存在或不是普通文件");
            Command::Pin(path.canonicalize()?)
        }
        "toggle" => Command::Toggle,
        "restore" => Command::Restore,
        "unlock" => Command::Unlock,
        "daemon" => Command::Daemon,
        "quit" => Command::Quit,
        _ => bail!("无法识别的命令 {action}，请运行 snappin --help"),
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
        let runtime = std::env::var_os("XDG_RUNTIME_DIR")
            .context("找不到 XDG_RUNTIME_DIR，请在 Wayland 会话中运行")?;
        let display = std::env::var_os("WAYLAND_DISPLAY")
            .context("找不到 WAYLAND_DISPLAY，请在 Wayland 会话中运行")?;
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
            "会话目录应由当前用户独占"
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
                ensure!(ack == [1], "命令发送失败");
                return Ok(None);
            }
            ensure!(retries > 0, "SnapPin 已启动但无法连接该会话");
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
