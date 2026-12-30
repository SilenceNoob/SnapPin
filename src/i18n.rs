//! One SnapPin process owns one desktop session. All views, the tray and
//! worker threads read the same resolved language, never the OS on each frame.
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};

pub mod tr;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[serde(rename = "zh-CN")]
    SimplifiedChinese,
    #[serde(rename = "en")]
    English,
    #[default]
    #[serde(rename = "system", other)]
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locale {
    En,
    Zh,
}

static CHINESE: AtomicBool = AtomicBool::new(false);

impl Locale {
    pub fn current() -> Self {
        if CHINESE.load(Ordering::Relaxed) {
            Self::Zh
        } else {
            Self::En
        }
    }

    fn preferred(tags: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        for tag in tags {
            let lang = tag
                .as_ref()
                .trim()
                .split(['-', '_', '.', '@'])
                .next()
                .unwrap_or_default();
            if lang.eq_ignore_ascii_case("zh") {
                return Self::Zh;
            }
            if lang.eq_ignore_ascii_case("en") {
                return Self::En;
            }
        }
        Self::En
    }
}

impl Language {
    pub const ALL: [Self; 3] = [Self::System, Self::SimplifiedChinese, Self::English];

    /// Endonyms keep the picker usable even when the current UI is unfamiliar.
    pub fn label(self) -> &'static str {
        match self {
            Self::System => tr::follow_system(),
            Self::SimplifiedChinese => "简体中文",
            Self::English => "English",
        }
    }

    pub fn activate(self) {
        let locale = match self {
            Self::System => Locale::preferred(sys_locale::get_locales()),
            Self::SimplifiedChinese => Locale::Zh,
            Self::English => Locale::En,
        };
        CHINESE.store(locale == Locale::Zh, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Settings;

    #[test]
    fn picks_the_first_supported_system_language() {
        for tag in ["zh", "zh-Hans-CN", "ZH_CN.UTF-8", "zh-Hant-TW", "zh_SG@foo"] {
            assert_eq!(Locale::preferred([tag, "en"]), Locale::Zh);
        }
        assert_eq!(Locale::preferred(["fr-CA", "zh-HK", "en-GB"]), Locale::Zh);
        assert_eq!(Locale::preferred(["EN_us", "zh"]), Locale::En);
        assert_eq!(Locale::preferred(["zhx", "ja-JP", "C.UTF-8"]), Locale::En);
        assert_eq!(Locale::preferred([] as [&str; 0]), Locale::En);
    }

    #[test]
    fn settings_remember_the_choice_and_keep_older_preferences() {
        let old: Settings = serde_json::from_str(r#"{"light":true,"history":false}"#).unwrap();
        assert_eq!(old.language, Language::System);
        assert!(old.light && !old.history);
        for (key, value) in [
            ("system", Language::System),
            ("zh-CN", Language::SimplifiedChinese),
            ("en", Language::English),
        ] {
            let data = serde_json::to_value(Settings {
                language: value,
                ..old.clone()
            })
            .unwrap();
            assert_eq!(data["language"], key);
            let restored: Settings = serde_json::from_value(data).unwrap();
            assert_eq!(restored.language, value);
            assert!(restored.light && !restored.history);
        }
        let unknown: Settings = serde_json::from_str(r#"{"language":"fr","light":true}"#).unwrap();
        assert_eq!(unknown.language, Language::System);
        assert!(unknown.light);
    }
}
