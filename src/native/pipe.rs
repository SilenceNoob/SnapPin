//! One pipe per Windows login session and user profile. The handle stays
//! open between requests, so no other instance can race the listener.
use super::Command;
use crate::i18n::tr;
use anyhow::{Context, Result, ensure};
use std::{
    fs::{File, OpenOptions},
    hash::{DefaultHasher, Hash, Hasher},
    io::{Read, Write},
    os::windows::{
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle},
    },
    ptr,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{
        ERROR_ACCESS_DENIED, ERROR_NO_DATA, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, GetLastError,
        INVALID_HANDLE_VALUE,
    },
    Storage::FileSystem::{
        FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX, SECURITY_ANONYMOUS,
        SECURITY_SQOS_PRESENT,
    },
    System::{Pipes::*, RemoteDesktop::ProcessIdToSessionId},
    UI::WindowsAndMessaging::AllowSetForegroundWindow,
};

const MAX: usize = 64 * 1024;
pub struct Session;

impl Session {
    pub fn acquire(
        cmd: &Command,
        deliver: impl Fn(Command) -> bool + Send + 'static,
    ) -> Result<Option<Self>> {
        let mut id = 0;
        // SAFETY: id is valid writable storage, and the PID is our own.
        ensure!(
            unsafe { ProcessIdToSessionId(std::process::id(), &mut id) } != 0,
            tr::no_session()
        );
        let mut hash = DefaultHasher::new();
        dirs::data_local_dir()
            .context(tr::no_user_folder())?
            .hash(&mut hash);
        let name = format!(r"\\.\pipe\SnapPin-{id}-{:016x}", hash.finish());
        let wide: Vec<_> = name.encode_utf16().chain([0]).collect();
        for _ in 0..50 {
            // SAFETY: name is terminated, Windows uses the current user's
            // default security descriptor. No network clients are allowed.
            let handle = unsafe {
                CreateNamedPipeW(
                    wide.as_ptr(),
                    PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
                    PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_REJECT_REMOTE_CLIENTS,
                    1,
                    1,
                    MAX as u32,
                    1000,
                    ptr::null(),
                )
            };
            if handle != INVALID_HANDLE_VALUE {
                // SAFETY: take ownership exactly once, including on early exit.
                let server = unsafe { File::from_raw_handle(handle) };
                if *cmd == Command::Quit {
                    return Ok(None);
                }
                std::thread::Builder::new()
                    .name("snappin-ipc".into())
                    .spawn(move || listen(server, deliver))?;
                return Ok(Some(Self));
            }
            // SAFETY: read the error immediately after CreateNamedPipeW.
            let error = unsafe { GetLastError() };
            if !matches!(error, ERROR_ACCESS_DENIED | ERROR_PIPE_BUSY) {
                return Err(std::io::Error::from_raw_os_error(error as i32).into());
            }
            if let Ok(mut pipe) = OpenOptions::new()
                .read(true)
                .write(true)
                .custom_flags(SECURITY_SQOS_PRESENT | SECURITY_ANONYMOUS)
                .open(&name)
            {
                let bytes = serde_json::to_vec(cmd)?;
                ensure!(bytes.len() <= MAX, tr::command_limit());
                let mut pid = 0;
                // SAFETY: query our live pipe and allow only its owning process
                // to take foreground focus when launching from Explorer.
                unsafe {
                    if GetNamedPipeServerProcessId(pipe.as_raw_handle(), &mut pid) != 0 {
                        AllowSetForegroundWindow(pid);
                    }
                }
                pipe.write_all(&bytes)?;
                let mut ack = [0];
                pipe.read_exact(&mut ack)?;
                ensure!(ack == [1], tr::command_rejected());
                return Ok(None);
            }
            std::thread::sleep(Duration::from_millis(12));
        }
        anyhow::bail!(tr::no_instance())
    }
}

fn listen(mut pipe: File, deliver: impl Fn(Command) -> bool) {
    let mut packet = vec![0; MAX];
    loop {
        let handle = pipe.as_raw_handle();
        // SAFETY: this thread owns the synchronous handle for the whole loop.
        let connected = unsafe { ConnectNamedPipe(handle, ptr::null_mut()) };
        if connected == 0 {
            match unsafe { GetLastError() } {
                ERROR_PIPE_CONNECTED => {}
                ERROR_NO_DATA => {
                    unsafe {
                        DisconnectNamedPipe(handle);
                    }
                    continue;
                }
                _ => break,
            }
        }
        let accepted = pipe
            .read(&mut packet)
            .ok()
            .and_then(|n| serde_json::from_slice(&packet[..n]).ok())
            .is_some_and(&deliver);
        let _ = pipe.write_all(&[u8::from(accepted)]);
        let _ = pipe.sync_all();
        // SAFETY: disconnect only after the client has consumed its reply.
        unsafe {
            DisconnectNamedPipe(handle);
        }
    }
}
