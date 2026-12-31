//! The per-user login item is the source of truth. Never silently recreate
//! one removed outside SnapPin, including when saving unrelated preferences.
#[cfg(target_os = "linux")]
#[path = "autostart/linux.rs"]
mod os;
#[cfg(windows)]
#[path = "autostart/windows.rs"]
mod os;
#[cfg(target_os = "macos")]
#[path = "autostart/macos.rs"]
mod os;
#[cfg(target_os = "macos")]
pub use os::launched_at_login;

use crate::i18n::tr;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Status {
    Off,
    On,
    #[cfg(not(target_os = "macos"))]
    OtherCopy(std::path::PathBuf),
    #[cfg(any(windows, target_os = "macos"))]
    NeedsApproval,
}

pub enum Task {
    Inspect,
    Toggle(Status),
}

pub struct Report {
    pub status: Result<Status, String>,
    pub error: Option<String>,
}

impl Task {
    /// Always read back the actual registration, including after a failed
    /// write or an external edit between opening the panel and clicking.
    pub fn run(self) -> Report {
        let error = match self {
            Self::Inspect => None,
            Self::Toggle(expected) => os::toggle(&expected).err().map(tr::login_change_failed),
        };
        let status = os::inspect().map_err(tr::login_check_failed);
        Report { status, error }
    }
}
