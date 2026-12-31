//! Register only the current user's SnapPin command. Run is read without
//! creating keys, and the program is launched directly without cmd.exe.
use super::Status;
use crate::i18n::tr;
use anyhow::{Context, Result, ensure};
use std::path::Path;
use windows_registry::{CURRENT_USER, Type, Value};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVAL: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const NAME: &str = "SnapPin";

fn command(exe: &Path) -> Result<String> {
    let path = exe.to_str().context(tr::login_path())?;
    let cmd = format!("\"{path}\" daemon");
    ensure!(
        exe.is_absolute()
            && !path.contains('"')
            && !path.chars().any(char::is_control)
            && cmd.encode_utf16().count() <= 260,
        tr::login_path()
    );
    Ok(cmd)
}

fn status(value: Value, exe: &Path) -> Result<Status> {
    let text =
        String::try_from(value.clone()).map_err(|_| anyhow::anyhow!(tr::login_conflict()))?;
    let path = text
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix("\" daemon"))
        .map(Path::new)
        .context(tr::login_conflict())?;
    ensure!(
        command(path).is_ok_and(|s| Value::from(s.as_str()) == value),
        tr::login_conflict()
    );
    if path == exe {
        return Ok(Status::On);
    }
    // A different command under the same name is never ours to delete.
    ensure!(
        path.file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("SnapPin.exe")),
        tr::login_conflict()
    );
    Ok(Status::OtherCopy(path.to_owned()))
}

fn lookup(key: &str) -> Result<Option<Value>> {
    // HRESULT_FROM_WIN32(ERROR_FILE_NOT_FOUND) covers a missing key or value.
    match CURRENT_USER.open(key).and_then(|key| key.get_value(NAME)) {
        Err(e) if e.code().0 as u32 == 0x8007_0002 => Ok(None),
        Err(e) => Err(e.into()),
        Ok(value) => Ok(Some(value)),
    }
}

pub(super) fn inspect() -> Result<Status> {
    let Some(value) = lookup(RUN)? else {
        return Ok(Status::Off);
    };
    let registration = status(value, &std::env::current_exe()?)?;
    // Task Manager can disable a Run entry without deleting it. These markers
    // are an Explorer implementation detail. Only recognize known disabled
    // states and never change the user's approval from SnapPin.
    if registration == Status::On
        && let Some(approval) = lookup(APPROVAL)?
        && approval.ty() == Type::Bytes
        && matches!(approval.as_ref(), [3 | 7, 0, 0, 0, ..])
    {
        return Ok(Status::NeedsApproval);
    }
    Ok(registration)
}

pub(super) fn toggle(expected: &Status) -> Result<()> {
    ensure!(inspect()? == *expected, tr::login_changed());
    if *expected == Status::Off {
        let exe = std::env::current_exe()?;
        ensure!(exe.is_file(), tr::login_path());
        let value = command(&exe)?;
        CURRENT_USER.create(RUN)?.set_string(NAME, value)?;
    } else {
        CURRENT_USER
            .options()
            .write()
            .open(RUN)?
            .remove_value(NAME)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recognizes_only_snappin_background_commands() {
        let exe = Path::new(r"C:\Apps\我的 工具\SnapPin.exe");
        let cmd = command(exe).unwrap();
        assert_eq!(cmd, r#""C:\Apps\我的 工具\SnapPin.exe" daemon"#);
        assert_eq!(status(Value::from(cmd.as_str()), exe).unwrap(), Status::On);
        assert_eq!(
            status(Value::from(cmd.as_str()), Path::new(r"C:\New\snappin.exe")).unwrap(),
            Status::OtherCopy(exe.to_owned())
        );
        for foreign in [
            r#""C:\Other.exe" daemon"#,
            "snap hub",
            r#""C:\SnapPin.exe" daemon /arg"#,
        ] {
            assert!(status(Value::from(foreign), exe).is_err());
        }
        assert!(status(Value::from(123u32), exe).is_err());
        assert!(command(Path::new("relative.exe")).is_err());
        assert!(command(Path::new(&format!("C:\\{}\\SnapPin.exe", "x".repeat(260)))).is_err());
    }
}
