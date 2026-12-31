//! XDG Autostart is also used by systemd's niri-session. Keep this separate
//! from the application menu entry (which opens the hub) and from niri KDL.
use super::Status;
use crate::i18n::tr;
use anyhow::{Context, Result, ensure};
use std::{
    fs::{self, File},
    io::{ErrorKind, Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

const PREFIX: &str = "[Desktop Entry]\n\
Type=Application\n\
Name=SnapPin\n\
Icon=snappin\n\
Terminal=false\n\
StartupNotify=false\n\
X-SnapPin-Managed=true\n\
Exec=\"";
const SUFFIX: &str = "\" daemon\n";

fn path() -> Result<PathBuf> {
    Ok(dirs::config_dir()
        .context(tr::no_config_dir())?
        .join("autostart/snappin.desktop"))
}

// Match the install script's Exec rules. Always quote a single absolute
// executable path. No shell, PATH lookup, field codes or nested escapes.
fn command(exe: &Path) -> Result<String> {
    let value = exe.to_str().context(tr::login_path())?;
    ensure!(
        exe.is_absolute()
            && !value.chars().any(char::is_control)
            && !value.contains(['"', '%', '$', '\\', '`', '=']),
        tr::login_path()
    );
    Ok(format!("{PREFIX}{value}{SUFFIX}"))
}

fn read(path: &Path, exe: &Path) -> Result<Status> {
    let file = match File::options()
        .read(true)
        .custom_flags((rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK).bits() as i32)
        .open(path)
    {
        Ok(file) => file,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Status::Off),
        Err(e) => return Err(e.into()),
    };
    let meta = file.metadata()?;
    ensure!(
        meta.is_file()
            && meta.uid() == rustix::process::getuid().as_raw()
            && meta.nlink() == 1
            && meta.len() <= 8192,
        tr::login_conflict()
    );
    let mut text = String::new();
    file.take(8193).read_to_string(&mut text)?;
    let target = text
        .strip_prefix(PREFIX)
        .and_then(|s| s.strip_suffix(SUFFIX))
        .map(Path::new)
        .context(tr::login_conflict())?;
    ensure!(
        command(target).is_ok_and(|s| s == text),
        tr::login_conflict()
    );
    Ok(if target == exe {
        Status::On
    } else {
        Status::OtherCopy(target.to_owned())
    })
}

fn change(path: &Path, exe: &Path, expected: &Status) -> Result<()> {
    let dir = path.parent().context(tr::no_config_dir())?;
    let content = if *expected == Status::Off {
        let content = command(exe)?;
        ensure!(
            exe.is_file() && exe.metadata()?.permissions().mode() & 0o111 != 0,
            tr::login_path()
        );
        fs::create_dir_all(dir)?;
        Some(content)
    } else {
        None
    };
    let lock = File::open(dir)?;
    lock.try_lock()?;
    ensure!(read(path, exe)? == *expected, tr::login_changed());
    if let Some(content) = content {
        let mut temp = NamedTempFile::new_in(dir)?;
        temp.write_all(content.as_bytes())?;
        temp.as_file().sync_all()?;
        temp.persist_noclobber(path)?;
    } else {
        fs::remove_file(path)?;
    }
    Ok(())
}

pub(super) fn inspect() -> Result<Status> {
    read(&path()?, &std::env::current_exe()?)
}

pub(super) fn toggle(expected: &Status) -> Result<()> {
    change(&path()?, &std::env::current_exe()?, expected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn opening_preferences_never_writes_and_the_switch_is_reversible() {
        let root = tempfile::tempdir().unwrap();
        let entry = root.path().join("autostart/snappin.desktop");
        let exe = root.path().join("应用 程序 (1)'s SnapPin");
        fs::copy("/bin/true", &exe).unwrap();
        assert_eq!(read(&entry, &exe).unwrap(), Status::Off);
        assert!(!entry.parent().unwrap().exists());
        change(&entry, &exe, &Status::Off).unwrap();
        let file = fs::read_to_string(&entry).unwrap();
        assert!(file.ends_with(&format!("Exec=\"{}\" daemon\n", exe.display())));
        assert_eq!(read(&entry, &exe).unwrap(), Status::On);
        assert!(change(&entry, &exe, &Status::Off).is_err());
        assert_eq!(fs::read_to_string(&entry).unwrap(), file);

        let moved = root.path().join("new");
        fs::rename(&exe, &moved).unwrap();
        let other = read(&entry, &moved).unwrap();
        assert_eq!(other, Status::OtherCopy(exe));
        assert!(change(&entry, &moved, &Status::On).is_err());
        change(&entry, &moved, &other).unwrap();
        assert!(!entry.exists());
        change(&entry, &moved, &Status::Off).unwrap();
        assert_eq!(read(&entry, &moved).unwrap(), Status::On);
        change(&entry, &moved, &Status::On).unwrap();
        assert_eq!(read(&entry, &moved).unwrap(), Status::Off);
    }

    #[test]
    fn preserves_custom_files_external_edits_and_links() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("snappin.desktop");
        let exe = std::env::current_exe().unwrap();
        let owned = command(&exe).unwrap();
        for content in [
            "[Desktop Entry]\nExec=another-tool\n".to_owned(),
            format!("{owned}Hidden=true\n"),
            owned.replace(" daemon", " hub"),
            owned.replace("Exec=", "Exec=/something\nExec="),
        ] {
            fs::write(&path, &content).unwrap();
            assert!(read(&path, &exe).is_err());
            for expected in [Status::Off, Status::On] {
                assert!(change(&path, &exe, &expected).is_err());
                assert_eq!(fs::read_to_string(&path).unwrap(), content);
            }
        }
        fs::remove_file(&path).unwrap();
        let target = root.path().join("target");
        fs::write(&target, &owned).unwrap();
        symlink(&target, &path).unwrap();
        assert!(change(&path, &exe, &Status::On).is_err());
        assert!(path.is_symlink());
        fs::remove_file(&path).unwrap();
        fs::hard_link(&target, &path).unwrap();
        assert!(change(&path, &exe, &Status::On).is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), owned);
    }

    #[test]
    fn rejects_ambiguous_exec_values_and_missing_programs() {
        for path in [
            "relative", "/a%f", "/a\"b", "/a$HOME", "/a\nb", "/a\\b", "/a=b",
        ] {
            assert!(command(Path::new(path)).is_err());
        }
        let root = tempfile::tempdir().unwrap();
        let entry = root.path().join("autostart/snappin.desktop");
        let exe = root.path().join("missing");
        assert!(change(&entry, &exe, &Status::Off).is_err());
        fs::write(&exe, "not executable").unwrap();
        assert!(change(&entry, &exe, &Status::Off).is_err());
        assert!(!entry.parent().unwrap().exists());
    }
}
