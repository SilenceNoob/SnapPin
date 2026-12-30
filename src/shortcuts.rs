//! User-facing global shortcuts. A draft never reaches the desktop until the
//! user reviews the exact changes and clicks the confirmation button.
use std::{
    collections::BTreeMap,
    path::PathBuf,
    time::{Duration, Instant},
};

use anyhow::{Result, ensure};

pub const COUNT: usize = 6;
pub const COMMANDS: [&str; COUNT] = ["snip", "paste", "toggle", "restore", "hub", "unlock"];
pub const LABELS: [&str; COUNT] = [
    "截取屏幕",
    "剪贴板钉图",
    "显示或隐藏全部",
    "找回全部钉图",
    "打开控制台",
    "解除鼠标穿透",
];

/// Normalized chord. The only constructor accepts a fixed vocabulary.
/// This is also the vocabulary used when scanning existing bindings.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Chord(String);

pub fn display_key(key: &str) -> std::borrow::Cow<'_, str> {
    #[cfg(windows)]
    return key.replace("Super+", "Win+").into();
    #[cfg(target_os = "macos")]
    return key.replace("Super+", "Cmd+").replace("Alt+", "Opt+").into();
    #[cfg(target_os = "linux")]
    key.into()
}

impl Chord {
    pub fn parse(s: &str) -> Result<Self> {
        let mut parts = s.trim().split('+');
        let key = parts.next_back().unwrap_or_default().to_ascii_uppercase();
        let mut modifiers = [false; 4];
        for word in parts {
            let index = match word.to_ascii_lowercase().as_str() {
                "super" | "win" | "mod4" => 0,
                #[cfg(target_os = "macos")]
                "cmd" | "command" => 0,
                "ctrl" | "control" => 1,
                "alt" | "mod1" => 2,
                #[cfg(target_os = "macos")]
                "opt" | "option" => 2,
                "shift" => 3,
                _ => anyhow::bail!("不支持的修饰键"),
            };
            modifiers[index] = true;
        }
        let mut label = String::new();
        for (name, held) in ["Super", "Ctrl", "Alt", "Shift"].into_iter().zip(modifiers) {
            if held {
                label.push_str(name);
                label.push('+');
            }
        }
        let function = key
            .strip_prefix('F')
            .and_then(|digits| digits.parse::<u8>().ok())
            .is_some_and(|n| (1..=24).contains(&n) && key == format!("F{n}"));
        let key = match key.as_str() {
            "PRINT" | "SYS_REQ" => "Print",
            "PAUSE" | "BREAK" => "Pause",
            "SPACE" => "Space",
            "RETURN" | "ENTER" => "Return",
            "INSERT" => "Insert",
            "HOME" => "Home",
            "END" => "End",
            "LEFT" => "Left",
            "RIGHT" => "Right",
            "UP" => "Up",
            "DOWN" => "Down",
            "PAGE_UP" | "PRIOR" => "Page_Up",
            "PAGE_DOWN" | "NEXT" => "Page_Down",
            "TAB" | "ISO_LEFT_TAB" => "Tab",
            "GRAVE" => "grave",
            "MINUS" => "minus",
            "EQUAL" => "equal",
            "BACKSLASH" => "backslash",
            "BRACKETLEFT" => "bracketleft",
            "BRACKETRIGHT" => "bracketright",
            "APOSTROPHE" => "apostrophe",
            "SEMICOLON" => "semicolon",
            "SLASH" => "slash",
            "COMMA" => "comma",
            "PERIOD" => "period",
            k if function || (k.len() == 1 && k.as_bytes()[0].is_ascii_alphanumeric()) => k,
            _ => anyhow::bail!("请使用字母、数字、功能键或 Print 等常用键"),
        };
        ensure!(
            function || matches!(key, "Print" | "Pause") || modifiers[..3].contains(&true),
            "普通键请搭配 Ctrl、Alt 或 Super，避免影响日常输入"
        );
        label.push_str(key);
        Ok(Self(label))
    }
    pub fn name(&self) -> &str {
        &self.0
    }
    pub fn display(&self) -> std::borrow::Cow<'_, str> {
        display_key(&self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Bindings(pub [Option<Chord>; COUNT]);

impl Bindings {
    fn from_keys(keys: [&str; COUNT]) -> Self {
        Self(
            keys.map(|s| {
                (!s.is_empty()).then(|| Chord::parse(s).expect("valid built-in shortcut"))
            }),
        )
    }
    pub fn recommended() -> Self {
        Self::from_keys([
            "Ctrl+Alt+A",
            "Ctrl+Alt+V",
            "Ctrl+Alt+H",
            "",
            "Ctrl+Alt+P",
            "",
        ])
    }
    pub fn classic() -> Self {
        Self::from_keys(["F1", "F3", "Shift+F3", "Ctrl+Shift+F3", "Super+F3", ""])
    }
    pub fn count(&self) -> usize {
        self.0.iter().flatten().count()
    }
    pub fn conflict(&self, i: usize, used: &BTreeMap<Chord, String>) -> Option<String> {
        let chord = self.0[i].as_ref()?;
        if let Some((other, _)) = self
            .0
            .iter()
            .enumerate()
            .find(|(n, c)| *n != i && c.as_ref() == Some(chord))
        {
            return Some(format!("与“{}”重复", LABELS[other]));
        }
        used.get(chord).map(|file| format!("已被 {file} 占用"))
    }
    pub fn check(&self, used: &BTreeMap<Chord, String>) -> Result<()> {
        ensure!(self.count() > 0, "请至少选择一个快捷键");
        for (i, label) in LABELS.into_iter().enumerate() {
            if let Some(reason) = self.conflict(i, used) {
                anyhow::bail!("{label} · {reason}");
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    pub executable: PathBuf,
    pub bindings: Bindings,
}

#[derive(Clone, Debug)]
pub struct Report {
    pub config: PathBuf,
    pub executable: PathBuf,
    pub enabled: Option<Installed>,
    pub used: BTreeMap<Chord, String>,
}

#[derive(Debug)]
pub enum Task {
    Inspect,
    Change(Box<Change>),
}
#[derive(Debug)]
pub struct Change {
    pub config: PathBuf,
    pub expected: Option<Installed>,
    pub wanted: Option<Installed>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Record(usize),
    Clear(usize),
    Recommended,
    Classic,
    Refresh,
    Review,
    Disable,
    Confirm,
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Review {
    Enable,
    Update,
    Disable,
}

#[derive(Default)]
pub struct Shortcuts {
    pub draft: Bindings,
    pub report: Option<Report>,
    pub recording: Option<usize>,
    pub review: Option<Review>,
    pub busy: bool,
    pub message: Option<(String, bool)>,
    deadline: Option<Instant>,
    keep_draft: bool,
}

impl Shortcuts {
    pub fn begin(&mut self) -> Option<Task> {
        if self.busy {
            return None;
        }
        self.stop_recording();
        self.review = None;
        self.keep_draft = false;
        self.inspect()
    }
    fn inspect(&mut self) -> Option<Task> {
        self.message = None;
        self.busy = true;
        Some(Task::Inspect)
    }
    pub fn stop_recording(&mut self) {
        self.recording = None;
        self.deadline = None;
    }
    pub fn deadline(&self) -> Option<Instant> {
        self.deadline
    }
    pub fn expire(&mut self) -> bool {
        if self.deadline.is_some_and(|d| Instant::now() >= d) {
            self.stop_recording();
            self.message = Some(("录入超时，原键位未变".into(), false));
            return true;
        }
        false
    }
    pub fn capture(&mut self, key: Result<Chord>) {
        if let Some(i) = self.recording {
            match key {
                Ok(key) => {
                    self.draft.0[i] = Some(key);
                    self.message = None;
                    self.stop_recording();
                }
                Err(e) => self.message = Some((e.to_string(), true)),
            }
        }
    }
    pub fn active(&self) -> Option<&Installed> {
        self.report.as_ref()?.enabled.as_ref()
    }
    /// Only advertise bindings installed for this executable, never a draft.
    pub fn active_key(&self, i: usize) -> Option<&str> {
        let report = self.report.as_ref()?;
        let saved = report.enabled.as_ref()?;
        if saved.executable != report.executable
            || saved.bindings.conflict(i, &report.used).is_some()
        {
            return None;
        }
        Some(saved.bindings.0[i].as_ref()?.name())
    }
    pub fn current(&self) -> Option<Installed> {
        Some(Installed {
            executable: self.report.as_ref()?.executable.clone(),
            bindings: self.draft.clone(),
        })
    }
    pub fn can_apply(&self) -> bool {
        self.report.as_ref().is_some_and(|r| {
            !self.busy
                && self.recording.is_none()
                && self.draft.check(&r.used).is_ok()
                && self.current() != r.enabled
        })
    }
    pub fn press(&mut self, button: Button) -> Option<Task> {
        if self.busy {
            return None;
        }
        self.message = None;
        self.stop_recording();
        if self.review.is_some() && !matches!(button, Button::Confirm | Button::Back) {
            return None;
        }
        match button {
            Button::Record(i) => {
                self.recording = Some(i);
                self.deadline = Some(Instant::now() + Duration::from_secs(15));
            }
            Button::Clear(i) => self.draft.0[i] = None,
            Button::Recommended => self.draft = Bindings::recommended(),
            Button::Classic => self.draft = Bindings::classic(),
            Button::Refresh => {
                self.keep_draft = self.report.is_some();
                return self.inspect();
            }
            Button::Review if self.can_apply() => {
                self.review = Some(if self.active().is_some() {
                    Review::Update
                } else {
                    Review::Enable
                })
            }
            Button::Disable if self.active().is_some() => self.review = Some(Review::Disable),
            Button::Confirm => {
                let op = self.review?;
                let report = self.report.as_ref()?;
                let wanted = if op == Review::Disable {
                    None
                } else if self.can_apply() {
                    self.current()
                } else {
                    return None;
                };
                self.busy = true;
                return Some(Task::Change(Box::new(Change {
                    config: report.config.clone(),
                    expected: report.enabled.clone(),
                    wanted,
                })));
            }
            Button::Back => self.review = None,
            _ => {}
        }
        None
    }
    pub fn completed(&mut self, result: Result<Report, String>) {
        let previous = self.review.take();
        self.busy = false;
        self.stop_recording();
        match result {
            Ok(report) => {
                if !self.keep_draft
                    || previous.is_some()
                    || self.active() != report.enabled.as_ref()
                {
                    self.draft = report
                        .enabled
                        .as_ref()
                        .map(|s| s.bindings.clone())
                        .unwrap_or_else(Bindings::recommended);
                }
                self.report = Some(report);
                self.message = previous.map(|op| {
                    (
                        match op {
                            Review::Enable if cfg!(target_os = "linux") => {
                                "已启用 · niri 将自动重载快捷键"
                            }
                            Review::Update if cfg!(target_os = "linux") => {
                                "已更新 · niri 将自动重载快捷键"
                            }
                            Review::Enable => "已启用 · SnapPin 运行时生效",
                            Review::Update => "已更新 · 新快捷键已生效",
                            Review::Disable => "已停用 · 已移除 SnapPin 的全局绑定",
                        }
                        .to_owned(),
                        false,
                    )
                })
            }
            Err(message) => {
                if previous.is_none() {
                    self.report = None;
                    self.draft = Bindings::recommended();
                }
                self.message = Some((message, true));
            }
        }
        self.keep_draft = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(enabled: Option<Installed>) -> Report {
        Report {
            config: "/tmp/niri/config.kdl".into(),
            executable: "/tmp/SnapPin".into(),
            enabled,
            used: BTreeMap::new(),
        }
    }

    #[test]
    fn normalizes_modifiers_and_rejects_unsafe_triggers() {
        for (raw, normalized) in [
            ("shift+Control+win+a", "Super+Ctrl+Shift+A"),
            ("Alt+Ctrl+1", "Ctrl+Alt+1"),
            ("f24", "F24"),
            ("Sys_Req", "Print"),
            ("Ctrl+Prior", "Ctrl+Page_Up"),
            ("Alt+bracketleft", "Alt+bracketleft"),
        ] {
            assert_eq!(Chord::parse(raw).unwrap().name(), normalized);
        }
        for invalid in [
            "",
            "F0",
            "F25",
            "A",
            "Shift+B",
            "Alt",
            "Super+",
            "3",
            "ctrl+Enter\nF3",
            r#"F1 { spawn "x"; }"#,
            "Shift+Return",
            "Ctrl+Escape",
        ] {
            assert!(Chord::parse(invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn home_keys_follow_the_saved_bindings_for_this_binary() {
        let mut keys = Shortcuts::default();
        keys.completed(Ok(report(None)));
        assert_eq!(keys.active_key(0), None);
        keys.draft.0[0] = Some(Chord::parse("Super+Shift+S").unwrap());
        let mut info = report(keys.current());
        keys.completed(Ok(info.clone()));
        keys.press(Button::Classic);
        assert_eq!(keys.active_key(0), Some("Super+Shift+S"));
        assert_eq!(keys.active_key(1), Some("Ctrl+Alt+V"));
        info.used
            .insert(Chord::parse("Super+Shift+S").unwrap(), "extra.kdl".into());
        keys.completed(Ok(info.clone()));
        assert_eq!(keys.active_key(0), None);
        assert_eq!(keys.active_key(1), Some("Ctrl+Alt+V"));
        info.executable = "/another/SnapPin".into();
        keys.completed(Ok(info));
        assert_eq!(keys.active_key(1), None);
    }

    #[test]
    fn duplicate_and_external_conflicts_block_the_review() {
        let mut keys = Shortcuts::default();
        assert!(matches!(keys.begin(), Some(Task::Inspect)));
        assert!(keys.press(Button::Confirm).is_none());
        let mut info = report(None);
        info.used
            .insert(Chord::parse("f1").unwrap(), "binds.kdl".into());
        keys.completed(Ok(info));
        keys.press(Button::Classic);
        assert!(!keys.can_apply());
        keys.press(Button::Review);
        assert!(keys.review.is_none());
        keys.press(Button::Record(0));
        keys.capture(Chord::parse("F3"));
        assert!(!keys.can_apply());
        keys.press(Button::Clear(0));
        assert!(keys.can_apply());
        keys.draft = Bindings::default();
        assert!(!keys.can_apply());
    }

    #[test]
    fn changes_require_a_distinct_confirmation_and_allow_cancel() {
        let mut keys = Shortcuts::default();
        keys.begin();
        keys.completed(Ok(report(None)));
        assert!(keys.press(Button::Review).is_none());
        assert_eq!(keys.review, Some(Review::Enable));
        assert!(keys.press(Button::Back).is_none());
        assert!(keys.press(Button::Confirm).is_none());
        keys.press(Button::Review);
        let Some(Task::Change(enable)) = keys.press(Button::Confirm) else {
            panic!("no enable request")
        };
        assert!(enable.expected.is_none());
        assert_eq!(enable.wanted, keys.current());
        assert!(keys.press(Button::Confirm).is_none());
        keys.completed(Ok(report(enable.wanted.clone())));
        assert!(!keys.can_apply());
        keys.press(Button::Classic);
        keys.press(Button::Review);
        assert_eq!(keys.review, Some(Review::Update));
        keys.press(Button::Back);
        keys.press(Button::Disable);
        assert_eq!(keys.review, Some(Review::Disable));
        let Some(Task::Change(disable)) = keys.press(Button::Confirm) else {
            panic!("no disable request")
        };
        assert_eq!(disable.expected, enable.wanted);
        assert!(disable.wanted.is_none());
    }

    #[test]
    fn timeout_and_invalid_recording_leave_original_chord_unchanged() {
        let mut keys = Shortcuts::default();
        keys.begin();
        keys.completed(Ok(report(None)));
        keys.press(Button::Record(0));
        keys.capture(Chord::parse("A"));
        assert_eq!(keys.recording, Some(0));
        assert!(!keys.can_apply());
        keys.deadline = Some(Instant::now());
        assert!(keys.expire());
        assert!(keys.recording.is_none());
        keys.capture(Chord::parse("F3"));
        assert_eq!(keys.draft, Bindings::recommended());
        assert!(keys.can_apply());
    }

    #[test]
    fn refresh_preserves_an_unsaved_draft_but_discards_stale_state() {
        let mut keys = Shortcuts::default();
        keys.begin();
        keys.completed(Ok(report(None)));
        keys.press(Button::Classic);
        keys.press(Button::Refresh);
        keys.completed(Ok(report(None)));
        assert_eq!(keys.draft, Bindings::classic());
        keys.press(Button::Refresh);
        keys.completed(Err("配置无效".into()));
        assert!(!keys.can_apply());
        assert!(keys.report.is_none());
    }
}
