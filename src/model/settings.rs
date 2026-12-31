use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

impl Default for ThemeMode {
    fn default() -> Self {
        Self::System
    }
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "跟随系统",
            Self::Light => "浅色",
            Self::Dark => "深色",
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preferences {
    #[serde(rename = "Theme", alias = "theme", default)]
    pub theme: ThemeMode,
    #[serde(rename = "AskBefore", alias = "ask_before", default = "default_true")]
    pub ask_before: bool,
    #[serde(rename = "Notify", alias = "notify", default = "default_true")]
    pub notify: bool,
    #[serde(rename = "Remember", alias = "remember", default = "default_true")]
    pub remember: bool,
    #[serde(rename = "AdapterId", alias = "adapter_id", default)]
    pub adapter_id: String,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            ask_before: true,
            notify: true,
            remember: true,
            adapter_id: String::new(),
        }
    }
}
