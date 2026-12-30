//! Global shortcuts on niri >= 25.11. The application owns one optional
//! include. Placing it first also gives future user bindings precedence.
//! Inspecting the settings page and recording chords are strictly read-only.
use crate::i18n::{Locale, tr};
use crate::shortcuts::{Bindings, COMMANDS, Chord, Installed, Report, Task};
use anyhow::{Context, Result, bail, ensure};
use kdl::{KdlDocument, KdlValue};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{Read, Write},
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use tempfile::NamedTempFile;

const FILE: &str = "snappin-hotkeys.kdl";
const BACKUP: &str = "config.kdl.snappin.bak";
const LINK: &str = "include optional=true \"snappin-hotkeys.kdl\" // SnapPin hotkeys v1\n";
const MARKER: &str = "// Managed by SnapPin v1. Edit global shortcuts in SnapPin.\n";
const MAX_FILE: u64 = 4 * 1024 * 1024;

pub fn inspect() -> Result<Report> {
    run(Task::Inspect)
}

pub fn run(task: Task) -> Result<Report> {
    ensure!(super::niri::present(), tr::niri_required());
    let root = std::env::var_os("NIRI_CONFIG")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| dirs::config_dir().map(|d| d.join("niri/config.kdl")))
        .context(tr::niri_no_dir())?;
    let config = std::path::absolute(root)?;
    let executable = std::env::current_exe()?;
    match task {
        Task::Inspect => Ok(snapshot(&config, &executable)?.report),
        Task::Change(request) => {
            ensure!(request.config == config, tr::config_changed());
            change(&config, &executable, request.expected, request.wanted)
        }
    }
}

fn encode(state: &Installed) -> Result<String> {
    encode_for(state, Locale::current())
}

fn encode_for(state: &Installed, locale: Locale) -> Result<String> {
    let labels = tr::shortcut_labels(locale);
    let path = state.executable.to_str().context(tr::path_encoding())?;
    ensure!(
        state.executable.is_absolute() && !path.chars().any(char::is_control),
        tr::bad_path()
    );
    let quoted = KdlValue::String(path.to_owned());
    let mut text = format!("{MARKER}binds {{\n");
    for (i, key) in state.bindings.0.iter().enumerate() {
        if let Some(key) = key {
            text.push_str(&format!("    {} repeat=false hotkey-overlay-title=\"SnapPin · {}\" {{ spawn {quoted} \"{}\"; }}\n",key.name(),labels[i],COMMANDS[i]));
        }
    }
    text.push_str("}\n");
    Ok(text)
}

fn decode(text: &str) -> Result<Installed> {
    let doc = text
        .parse::<KdlDocument>()
        .ok()
        .context(tr::bad_shortcut_file())?;
    let mut keys = Bindings::default();
    let mut exe = None;
    for item in doc
        .get("binds")
        .and_then(|n| n.children())
        .context(tr::missing_shortcut())?
        .nodes()
    {
        let action = item
            .children()
            .and_then(|d| d.get("spawn"))
            .context(tr::invalid_action())?;
        let arg = |i: usize| {
            action
                .get(i)
                .and_then(|e| e.value().as_string())
                .context(tr::invalid_command())
        };
        let file = PathBuf::from(arg(0)?);
        let cmd = arg(1)?;
        let slot = COMMANDS
            .iter()
            .position(|&s| s == cmd)
            .context(tr::invalid_action())?;
        keys.0[slot] = Some(Chord::parse(item.name().value())?);
        exe = Some(file);
    }
    let state = Installed {
        executable: exe.context(tr::missing_executable())?,
        bindings: keys,
    };
    // Accept only exact SnapPin output in either language, including files
    // written before the language preference was introduced.
    ensure!(
        text == encode_for(&state, Locale::Zh)? || text == encode_for(&state, Locale::En)?,
        tr::modified_shortcuts()
    );
    Ok(state)
}

fn read(path: &Path) -> Result<String> {
    ensure!(path.is_file(), tr::read_config(file_label(path)));
    let f = File::open(path).with_context(|| tr::open_file(file_label(path)))?;
    let mut text = String::new();
    f.take(MAX_FILE + 1)
        .read_to_string(&mut text)
        .context(tr::config_encoding())?;
    ensure!(text.len() as u64 <= MAX_FILE, tr::config_too_large());
    Ok(text)
}

fn file_label(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn check_file(path: &Path) -> Result<()> {
    let meta = fs::symlink_metadata(path).with_context(|| tr::config_missing(file_label(path)))?;
    ensure!(
        meta.is_file() && meta.nlink() == 1 && meta.uid() == rustix::process::getuid().as_raw(),
        tr::unsafe_file(file_label(path))
    );
    Ok(())
}

#[derive(Default)]
struct Scanner {
    seen: BTreeSet<PathBuf>,
    used: BTreeMap<Chord, String>,
    bytes: usize,
}

impl Scanner {
    fn scan(&mut self, path: &Path, content: &str, managed: &Path, depth: usize) -> Result<()> {
        self.bytes += content.len();
        ensure!(
            depth < 24 && self.seen.len() < 256 && self.bytes < 16 * 1024 * 1024,
            tr::includes_limit()
        );
        let doc = content
            .parse::<KdlDocument>()
            .map_err(|_| anyhow::anyhow!(tr::parse_config(file_label(path))))?;
        for node in doc.nodes() {
            match node.name().value() {
                "binds" => {
                    for bind in node.children().into_iter().flat_map(|d| d.nodes()) {
                        let raw = bind.name().value();
                        // Mod is normally Super on a TTY and Alt in a nested
                        // niri. Check both so a binding is never silently lost.
                        for name in ["Super", "Alt"] {
                            let normalized = raw
                                .split('+')
                                .map(|s| {
                                    if s.eq_ignore_ascii_case("mod") {
                                        name
                                    } else {
                                        s
                                    }
                                })
                                .collect::<Vec<_>>()
                                .join("+");
                            if let Ok(key) = Chord::parse(&normalized) {
                                self.used.insert(key, file_label(path));
                            }
                        }
                    }
                }
                "include" => {
                    let value = node
                        .get(0)
                        .and_then(|e| e.value().as_string())
                        .context(tr::bad_include())?;
                    let child = if let Some(suffix) = value.strip_prefix("~/") {
                        dirs::home_dir().context(tr::no_home())?.join(suffix)
                    } else {
                        path.parent().context(tr::bad_config_dir())?.join(value)
                    };
                    let same = child == managed
                        || (child.file_name() == managed.file_name()
                            && child.parent().and_then(|p| p.canonicalize().ok())
                                == managed.parent().and_then(|p| p.canonicalize().ok()))
                        || (managed.exists()
                            && child.exists()
                            && child.canonicalize()? == managed.canonicalize()?);
                    ensure!(!same, tr::unmanaged_include());
                    let optional = node
                        .get("optional")
                        .and_then(|n| n.value().as_bool())
                        .unwrap_or(false);
                    if optional && !child.try_exists()? {
                        continue;
                    }
                    if self.seen.insert(child.clone()) {
                        self.scan(&child, &read(&child)?, managed, depth + 1)?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}

struct Snapshot {
    report: Report,
    root: String,
    child: Option<String>,
}

/// Keep the user's configuration byte-for-byte. Only an exact, unique line
/// generated by us may be removed. Other edits, including comments, survive.
fn unlinked(root: &str) -> Result<(String, bool)> {
    // Text that looks like our include inside a multiline string, comment
    // or disabled KDL node is never ours. Check the parsed node position.
    let mut plain = root.to_owned();
    if !root.contains(LINK) {
        return Ok((plain, false));
    }
    let doc = root
        .parse::<KdlDocument>()
        .map_err(|_| anyhow::anyhow!(tr::bad_niri_config()))?;
    let mut found = None;
    for node in doc.nodes() {
        let off = node.name().span().offset();
        if node.name().value() == "include"
            && (off == 0 || root[..off].ends_with('\n'))
            && root[off..].starts_with(LINK)
        {
            ensure!(found.is_none(), tr::duplicate_include());
            found = Some(off);
        }
    }
    if let Some(off) = found {
        plain.replace_range(off..off + LINK.len(), "");
    }
    Ok((plain, found.is_some()))
}

fn snapshot(config: &Path, exe: &Path) -> Result<Snapshot> {
    check_file(config)?;
    ensure!(
        !matches!(
            config.file_name().and_then(|s| s.to_str()),
            Some(FILE | BACKUP)
        ),
        tr::same_path()
    );
    let root = read(config)?;
    let child_path = config.with_file_name(FILE);
    let (user, linked) = unlinked(&root)?;
    let mut scanner = Scanner::default();
    scanner.scan(config, &user, &child_path, 0)?;
    let child = if child_path.try_exists()? || child_path.is_symlink() {
        check_file(&child_path)?;
        Some(read(&child_path)?)
    } else {
        None
    };
    ensure!(linked == child.is_some(), tr::mismatch());
    let enabled = child
        .as_deref()
        .map(decode)
        .transpose()
        .map_err(|_| anyhow::anyhow!(tr::external_changes()))?;
    let report = Report {
        config: config.to_owned(),
        executable: exe.to_owned(),
        enabled,
        used: scanner.used,
    };
    Ok(Snapshot {
        report,
        root,
        child,
    })
}

fn temp(dir: &Path, content: &str) -> Result<NamedTempFile> {
    let mut f = tempfile::Builder::new()
        .prefix(".snappin-")
        .tempfile_in(dir)
        .context(tr::temp_failed())?;
    f.write_all(content.as_bytes())
        .context(tr::write_config())?;
    f.as_file().sync_all()?;
    Ok(f)
}

fn validate(dir: &Path, user: &str, next: Option<&str>) -> Result<()> {
    // Use a sibling file so relative includes point at their real targets.
    // The live configuration is not touched during the validation.
    let staged = next.map(|text| temp(dir, text)).transpose()?;
    let header = staged
        .as_ref()
        .map(|f| LINK.replace(FILE, &file_label(f.path())))
        .unwrap_or_default();
    let candidate = temp(dir, &format!("{header}{user}"))?;
    let mut check = Command::new("niri")
        .arg("validate")
        .arg("-c")
        .arg(candidate.path())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .context(tr::no_niri())?;
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(status) = check.try_wait()? {
            ensure!(status.success(), tr::validation_failed());
            return Ok(());
        }
        if Instant::now() >= until {
            let _ = check.kill();
            let _ = check.wait();
            bail!(tr::validation_timeout())
        }
        std::thread::sleep(Duration::from_millis(15));
    }
}

fn replace(path: &Path, expected: &str, new: &str) -> Result<()> {
    let tmp = temp(path.parent().context(tr::bad_config_dir())?, new)?;
    check_file(path)?;
    tmp.as_file()
        .set_permissions(fs::metadata(path)?.permissions())?;
    ensure!(read(path)? == expected, tr::stale_config());
    tmp.persist(path).context(tr::atomic_failed())?;
    Ok(())
}

fn change(
    config: &Path,
    exe: &Path,
    expected: Option<Installed>,
    wanted: Option<Installed>,
) -> Result<Report> {
    let dir = config.parent().context(tr::bad_config_dir())?;
    let lock = File::open(dir)?;
    lock.try_lock().context(tr::locked())?;
    let before = snapshot(config, exe)?;
    ensure!(before.report.enabled == expected, tr::changed_elsewhere());
    if let Some(next) = &wanted {
        ensure!(
            next.executable == exe && exe.is_file(),
            tr::executable_moved()
        );
        next.bindings.check(&before.report.used)?;
    }
    let next = wanted.as_ref().map(encode).transpose()?;
    let (user, _) = unlinked(&before.root)?;
    validate(dir, &user, next.as_deref())?;
    let latest = snapshot(config, exe)?;
    ensure!(
        latest.root == before.root
            && latest.child == before.child
            && latest.report.used == before.report.used,
        tr::changed_during_check()
    );
    let path = config.with_file_name(FILE);
    match (before.child.as_deref(), next.as_deref()) {
        (None, Some(content)) => {
            let backup = config.with_file_name(BACKUP);
            if backup.try_exists()? || backup.is_symlink() {
                check_file(&backup)?;
            } else {
                temp(dir, &user)?
                    .persist_noclobber(backup)
                    .context(tr::backup_failed())?;
            }
            temp(dir, content)?
                .persist_noclobber(&path)
                .context(tr::create_shortcuts())?;
            if let Err(err) = replace(config, &user, &format!("{LINK}{user}")) {
                if read(&path).is_ok_and(|now| now == content) {
                    let _ = fs::remove_file(&path);
                }
                return Err(err);
            }
        }
        (Some(content), Some(new)) => replace(&path, content, new)?,
        (Some(content), None) => {
            replace(config, &before.root, &user)?;
            if read(&path).is_ok_and(|now| now == content) {
                fs::remove_file(&path).context(tr::delete_failed())?;
            } else {
                bail!(tr::keep_edited())
            }
        }
        (None, None) => bail!(tr::already_disabled()),
    }
    Ok(snapshot(config, exe)?.report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn installed() -> Installed {
        Installed {
            executable: PathBuf::from("/tmp/截图 with \"quotes\" and \\slash/snappin"),
            bindings: Bindings::classic(),
        }
    }

    #[test]
    fn managed_files_survive_language_changes_without_loosening_validation() {
        let state = installed();
        let chinese = encode_for(&state, Locale::Zh).unwrap();
        let english = encode_for(&state, Locale::En).unwrap();
        assert!(chinese.contains("SnapPin · 截取屏幕"));
        assert!(english.contains("SnapPin · Capture"));
        assert_eq!(decode(&chinese).unwrap(), state);
        assert_eq!(decode(&english).unwrap(), state);
        assert!(decode(&chinese.replace("截取屏幕", "Capture")).is_err());
        assert!(decode(&english.replace("Capture", "Edited")).is_err());
    }

    #[test]
    fn managed_content_is_strict_and_escapes_the_executable() {
        let state = installed();
        let text = encode(&state).unwrap();
        assert_eq!(decode(&text).unwrap(), state);
        assert!(decode(&text.replace("repeat=false", "repeat=true")).is_err());
        assert!(decode(&format!("{text}// my change\n")).is_err());
        assert!(decode(&text.replace(MARKER, "")).is_err());
        assert!(decode(&text.replace("\"snip\"", "\"quit\"")).is_err());
        let mut invalid = state;
        invalid.executable = PathBuf::from("relative");
        assert!(encode(&invalid).is_err());
        invalid.executable = PathBuf::from("/tmp/a\nb");
        assert!(encode(&invalid).is_err());
    }

    #[test]
    fn only_an_active_top_level_include_can_be_removed() {
        let user = format!("// 你好\n/*\n{LINK}*/\n/-\n{LINK}binds {{ }}\n");
        assert_eq!(unlinked(&user).unwrap(), (user.clone(), false));
        let with_header = format!("// 外部改动\n{LINK}{user}");
        assert_eq!(
            unlinked(&with_header).unwrap(),
            (format!("// 外部改动\n{user}"), true)
        );
        assert!(unlinked(&format!("{LINK}{user}{LINK}")).is_err());
    }

    #[test]
    fn scan_nested_includes_disabled_nodes_aliases_and_optional_files() {
        let dirs = tempfile::tempdir().unwrap();
        let root = dirs.path().join("config.kdl");
        fs::create_dir(dirs.path().join("sub")).unwrap();
        fs::write(
            &root,
            "include \"sub/ui.kdl\"\ninclude optional=true \"missing.kdl\"\n",
        )
        .unwrap();
        fs::write(dirs.path().join("sub/ui.kdl"), "include \"short.kdl\"\n").unwrap();
        fs::write(
            dirs.path().join("sub/short.kdl"),
            r#"binds {
    // F3 { screenshot; }
    /- F1 { screenshot; }
    Mod+Shift+S { screenshot; }
    Print { screenshot-screen; }
    Shift+Control+F7 { spawn "true"; }
}
"#,
        )
        .unwrap();
        let exe = std::env::current_exe().unwrap();
        let used = snapshot(&root, &exe).unwrap().report.used;
        for chord in ["Super+Shift+S", "Alt+Shift+S", "Print", "Ctrl+Shift+F7"] {
            assert_eq!(used[&Chord::parse(chord).unwrap()], "short.kdl");
        }
        assert_eq!(used.len(), 4);
        assert_eq!(fs::read_dir(dirs.path()).unwrap().count(), 2);
    }

    #[test]
    fn unowned_mismatched_and_edited_files_survive() {
        let dirs = tempfile::tempdir().unwrap();
        let root = dirs.path().join("config.kdl");
        let keys = dirs.path().join(FILE);
        let state = installed();
        let exe = &state.executable;
        fs::write(&root, "// unrelated\n").unwrap();
        fs::write(&keys, "personal content").unwrap();
        assert!(snapshot(&root, exe).is_err());
        fs::write(&root, LINK).unwrap();
        assert!(snapshot(&root, exe).is_err());
        assert_eq!(fs::read_to_string(&keys).unwrap(), "personal content");
        fs::write(&keys, encode(&state).unwrap()).unwrap();
        assert_eq!(
            snapshot(&root, exe).unwrap().report.enabled,
            Some(state.clone())
        );
        // Stale UI state must fail before changing any file.
        assert!(change(&root, exe, None, None).is_err());
        assert_eq!(fs::read_to_string(&root).unwrap(), LINK);
        fs::remove_file(&keys).unwrap();
        assert!(snapshot(&root, exe).is_err());
        fs::write(&root, "include optional=true \"./snappin-hotkeys.kdl\"\n").unwrap();
        assert!(snapshot(&root, exe).is_err());
        symlink("missing.kdl", &keys).unwrap();
        fs::write(&root, "// original\n").unwrap();
        assert!(snapshot(&root, exe).is_err());
        assert!(keys.is_symlink());
    }

    #[test]
    fn never_follows_links_or_replaces_concurrently_changed_files() {
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join("original.kdl");
        let root = dir.path().join("config.kdl");
        let executable = std::env::current_exe().unwrap();
        fs::write(&original, "// original\n").unwrap();
        symlink(&original, &root).unwrap();
        assert!(snapshot(&root, &executable).is_err());
        fs::remove_file(&root).unwrap();
        fs::hard_link(&original, &root).unwrap();
        assert!(snapshot(&root, &executable).is_err());
        fs::remove_file(&root).unwrap();
        assert!(replace(&original, "// outdated\n", "// update\n").is_err());
        assert_eq!(fs::read_to_string(original).unwrap(), "// original\n");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn new_collision_after_review_cancels_before_creating_files() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("config.kdl");
        let exe = std::env::current_exe().unwrap();
        let desired = Installed {
            executable: exe.clone(),
            bindings: Bindings::recommended(),
        };
        fs::write(&root, "// no conflicts\n").unwrap();
        let seen = snapshot(&root, &exe).unwrap().report;
        let updated = "binds { Alt+Ctrl+A { spawn \"true\"; }; }\n";
        fs::write(&root, updated).unwrap();
        assert!(change(&root, &exe, seen.enabled, Some(desired)).is_err());
        assert_eq!(fs::read_to_string(root).unwrap(), updated);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
