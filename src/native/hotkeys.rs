//! Global registrations live on the native event-loop thread. Reserve new
//! combinations before releasing old ones. Failed changes leave the previous
//! bindings, including their on-disk representation, in place.
use crate::i18n::tr;
use crate::{
    ipc::Command,
    shortcuts::{Bindings, COMMANDS, COUNT, Chord, Installed, Report, Task, labels},
};
use anyhow::{Context, Result, ensure};
use global_hotkey::{GlobalHotKeyManager, hotkey::HotKey};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

fn config() -> Result<PathBuf> {
    Ok(dirs::config_dir()
        .context(tr::no_config_dir())?
        .join("snappin/hotkeys.json"))
}

fn read(path: &Path) -> Result<Option<Bindings>> {
    if !path.try_exists()? {
        return Ok(None);
    }
    let meta = fs::symlink_metadata(path)?;
    ensure!(meta.is_file() && meta.len() < 16384, tr::bad_key_file());
    let slots: [Option<String>; COUNT] =
        serde_json::from_slice(&fs::read(path)?).context(tr::corrupt_key_file())?;
    let mut bindings = Bindings::default();
    for (slot, name) in bindings.0.iter_mut().zip(slots) {
        *slot = name.as_deref().map(Chord::parse).transpose()?;
    }
    bindings.check(&BTreeMap::new())?;
    Ok(Some(bindings))
}

fn write(path: &Path, bindings: Option<&Bindings>) -> Result<()> {
    if let Some(bindings) = bindings {
        let parent = path.parent().context(tr::no_config_dir())?;
        fs::create_dir_all(parent)?;
        let mut file = NamedTempFile::new_in(parent)?;
        let slots = bindings.0.each_ref().map(|v| v.as_ref().map(Chord::name));
        serde_json::to_writer_pretty(&mut file, &slots)?;
        file.write_all(b"\n")?;
        file.as_file().sync_all()?;
        file.persist(path)?;
    } else if path.try_exists()? {
        fs::remove_file(path)?;
    }
    Ok(())
}

fn native(chord: &Chord) -> Result<HotKey> {
    let (prefix, key) = chord
        .name()
        .rsplit_once('+')
        .map_or(("", chord.name()), |(left, key)| {
            (&chord.name()[..=left.len()], key)
        });
    let key = match key {
        "Print" => "PrintScreen",
        "Return" => "Enter",
        "Page_Up" => "PageUp",
        "Page_Down" => "PageDown",
        "grave" => "Backquote",
        "apostrophe" => "Quote",
        other => other,
    };
    format!("{prefix}{key}")
        .parse()
        .map_err(|_| anyhow::anyhow!(tr::unsupported_chord(chord.name())))
}

pub fn check_shortcuts(keys: &[String]) -> Result<()> {
    let path = config()?;
    println!("{}", tr::shortcuts_path(path.display()));
    if let Some(saved) = read(&path)? {
        for (label, key) in labels().iter().zip(&saved.0) {
            if let Some(chord) = key {
                println!("  {label}  {}", chord.display());
            }
        }
    } else {
        println!("{}", tr::keys_off());
    }
    for name in keys {
        let key = Chord::parse(name)?;
        native(&key)?;
        println!("{}", tr::valid_key(key.display()));
    }
    println!("{}", tr::check_native_done());
    Ok(())
}

pub struct Hotkeys {
    manager: GlobalHotKeyManager,
    saved: Option<Bindings>,
    registered: BTreeMap<Chord, HotKey>,
}

impl Hotkeys {
    pub fn new() -> Result<Self> {
        Ok(Self {
            manager: GlobalHotKeyManager::new()
                .map_err(|_| anyhow::anyhow!(tr::start_hotkeys()))?,
            saved: None,
            registered: BTreeMap::new(),
        })
    }

    pub fn lookup(&self, id: u32) -> Option<(Chord, Command)> {
        let keys = self.saved.as_ref()?;
        for (index, chord) in keys.0.iter().enumerate() {
            if let Some(chord) = chord
                && self.registered.get(chord).is_some_and(|key| key.id() == id)
            {
                return Some((
                    chord.clone(),
                    crate::ipc::parse(&[COMMANDS[index].into()]).ok()?,
                ));
            }
        }
        None
    }

    pub fn run(&mut self, task: Task) -> Result<Report> {
        self.run_at(task, config()?)
    }

    fn run_at(&mut self, task: Task, config: PathBuf) -> Result<Report> {
        let executable = std::env::current_exe()?;
        let mut saved = read(&config)?;
        let changing = matches!(task, Task::Change(_));
        if let Task::Change(change) = task {
            let previous = change.expected.as_ref().map(|s| &s.bindings);
            ensure!(
                change.config == config && previous == saved.as_ref(),
                tr::refresh_keys()
            );
            saved = change.wanted.map(|v| v.bindings);
            if let Some(value) = &saved {
                value.check(&BTreeMap::new())?;
            }
        }
        let mut reserved = BTreeMap::new();
        let mut used = BTreeMap::new();
        let result = (|| -> Result<()> {
            for chord in saved.iter().flat_map(|v| v.0.iter().flatten()) {
                if self.registered.contains_key(chord) {
                    continue;
                }
                let key = native(chord)?;
                if self.manager.register(key).is_ok() {
                    reserved.insert(chord.clone(), key);
                } else if changing {
                    anyhow::bail!(tr::register_failed(chord.display()));
                } else {
                    used.insert(chord.clone(), tr::system_or_app().to_owned());
                }
            }
            if changing {
                write(&config, saved.as_ref()).context(tr::save_keys_failed())?;
            }
            Ok(())
        })();
        if let Err(err) = result {
            for key in reserved.values() {
                let _ = self.manager.unregister(*key);
            }
            return Err(err);
        }
        self.registered.retain(|chord, key| {
            let keep = saved
                .as_ref()
                .is_some_and(|b| b.0.iter().flatten().any(|c| c == chord));
            if !keep {
                let _ = self.manager.unregister(*key);
            }
            keep
        });
        self.registered.append(&mut reserved);
        self.saved = saved.clone();
        Ok(Report {
            config,
            enabled: saved.map(|bindings| Installed {
                executable: executable.clone(),
                bindings,
            }),
            executable,
            used,
        })
    }
}

impl Drop for Hotkeys {
    fn drop(&mut self) {
        for key in self.registered.values() {
            let _ = self.manager.unregister(*key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_without_executable_paths() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("图 钉/hotkeys.json");
        assert!(read(&path).unwrap().is_none());
        let keys = Bindings::recommended();
        write(&path, Some(&keys)).unwrap();
        assert_eq!(read(&path).unwrap(), Some(keys));
        fs::write(&path, r#"["F3","F3",null,null,null,null]"#).unwrap();
        assert!(read(&path).is_err());
        write(&path, None).unwrap();
        assert!(!path.exists());
    }

    #[test]
    fn convert_the_recorders_key_names() {
        for s in [
            "Ctrl+Alt+A",
            "Super+Shift+S",
            "F1",
            "Shift+F3",
            "Ctrl+Return",
            "Print",
            "Ctrl+grave",
            "Alt+Page_Down",
            "Ctrl+apostrophe",
            "Ctrl+bracketleft",
        ] {
            native(&Chord::parse(s).unwrap()).unwrap();
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn command_and_control_are_different_global_modifiers() {
        let mac = Chord::parse("Command+Option+P").unwrap();
        let ctrl = Chord::parse("Ctrl+Alt+P").unwrap();
        assert_eq!(mac.display(), "Cmd+Opt+P");
        assert_eq!(ctrl.display(), "Ctrl+Opt+P");
        assert_ne!(native(&mac).unwrap().id(), native(&ctrl).unwrap().id());
    }

    // An opt-in test because it actually reserves keys. Run in the private
    // Wine desktop or in an isolated Windows account, never in normal tests.
    #[cfg(windows)]
    #[test]
    #[ignore = "reserves global keys in the current Windows session"]
    fn conflicting_update_keeps_old_binding_and_releases_reservations() {
        use crate::shortcuts::Change;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("keys.json");
        let old = Chord::parse("Ctrl+Shift+F8").unwrap();
        let free = Chord::parse("Ctrl+Shift+F9").unwrap();
        let taken = Chord::parse("Ctrl+Shift+F10").unwrap();
        let mut original = Bindings::default();
        original.0[0] = Some(old.clone());
        write(&path, Some(&original)).unwrap();
        let mut owner = Hotkeys::new().unwrap();
        let report = owner.run_at(Task::Inspect, path.clone()).unwrap();
        let other = GlobalHotKeyManager::new().unwrap();
        let already_registered = native(&taken).unwrap();
        other.register(already_registered).unwrap();
        let mut next = Bindings::default();
        next.0[0] = Some(free.clone());
        next.0[1] = Some(taken);
        let update = Task::Change(Box::new(Change {
            config: path.clone(),
            expected: report.enabled,
            wanted: Some(Installed {
                executable: report.executable,
                bindings: next,
            }),
        }));
        assert!(owner.run_at(update, path.clone()).is_err());
        assert_eq!(read(&path).unwrap(), Some(original));
        assert_eq!(
            owner.lookup(native(&old).unwrap().id()),
            Some((old, Command::Snip))
        );
        let available = native(&free).unwrap();
        other.register(available).unwrap();
        other.unregister(available).unwrap();
        other.unregister(already_registered).unwrap();
    }
}
