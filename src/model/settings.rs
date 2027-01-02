use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum WindowMaterial {
    Solid,
    #[default]
    Mica,
    MicaAlt,
    Acrylic,
    LiquidGlass,
}

impl WindowMaterial {
    pub const ALL: [WindowMaterial; 5] = [
        Self::Solid,
        Self::Mica,
        Self::MicaAlt,
        Self::Acrylic,
        Self::LiquidGlass,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Solid => "实色",
            Self::Mica => "云母 Mica",
            Self::MicaAlt => "云母增强",
            Self::Acrylic => "亚克力",
            Self::LiquidGlass => "液态玻璃",
        }
    }

    pub fn badge_label(self) -> &'static str {
        match self {
            Self::Solid => "实色",
            Self::Mica => "云母 Mica",
            Self::MicaAlt => "云母增强",
            Self::Acrylic => "亚克力",
            Self::LiquidGlass => "液态玻璃",
        }
    }

    pub fn supports_glass_controls(self) -> bool {
        matches!(self, Self::Acrylic | Self::LiquidGlass)
    }

    /// Maps to Windows 11 `DWMWA_SYSTEMBACKDROP_TYPE` (attribute 38) values:
    /// 1 = `DWMSBT_NONE`, 2 = `DWMSBT_MAINWINDOW` (Mica),
    /// 3 = `DWMSBT_TRANSIENTWINDOW` (Acrylic), 4 = `DWMSBT_TABBEDWINDOW` (Mica Alt).
    pub fn dwm_backdrop_code(self) -> i32 {
        match self {
            Self::Solid => 1,
            Self::Mica => 2,
            Self::Acrylic | Self::LiquidGlass => 3,
            Self::MicaAlt => 4,
        }
    }

    pub fn dwm_backdrop_name(self) -> &'static str {
        match self {
            Self::Solid => "DWMSBT_NONE (1)",
            Self::Mica => "DWMSBT_MAINWINDOW (2)",
            Self::MicaAlt => "DWMSBT_TABBEDWINDOW (4)",
            Self::Acrylic => "DWMSBT_TRANSIENTWINDOW (3)",
            Self::LiquidGlass => "DWMSBT_TRANSIENTWINDOW (3) + 高光折射",
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_translucency() -> u8 {
    68
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preferences {
    #[serde(rename = "Theme", alias = "theme", default)]
    pub theme: ThemeMode,
    #[serde(rename = "Material", alias = "material", default)]
    pub material: WindowMaterial,
    #[serde(
        rename = "MaterialTranslucency",
        alias = "material_translucency",
        default = "default_translucency"
    )]
    pub material_translucency: u8,
    #[serde(
        rename = "GlassRimHighlight",
        alias = "glass_rim_highlight",
        default = "default_true"
    )]
    pub glass_rim_highlight: bool,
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
            material: WindowMaterial::Mica,
            material_translucency: default_translucency(),
            glass_rim_highlight: true,
            ask_before: true,
            notify: true,
            remember: true,
            adapter_id: String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_v21_settings_json_backwards_compatibility() {
        let old_json = r#"{
            "Theme": "Dark",
            "AskBefore": false,
            "Notify": true,
            "Remember": true,
            "AdapterId": "{11111111-2222-3333-4444-555555555555}"
        }"#;
        let prefs: Preferences = serde_json::from_str(old_json).unwrap();
        assert_eq!(prefs.theme, ThemeMode::Dark);
        assert_eq!(prefs.material, WindowMaterial::Mica);
        assert_eq!(prefs.material_translucency, 68);
        assert!(prefs.glass_rim_highlight);
        assert!(!prefs.ask_before);
    }

    #[test]
    fn test_material_dwm_codes_and_controls() {
        assert_eq!(WindowMaterial::Solid.dwm_backdrop_code(), 1);
        assert_eq!(WindowMaterial::Mica.dwm_backdrop_code(), 2);
        assert_eq!(WindowMaterial::Acrylic.dwm_backdrop_code(), 3);
        assert_eq!(WindowMaterial::LiquidGlass.dwm_backdrop_code(), 3);
        assert_eq!(WindowMaterial::MicaAlt.dwm_backdrop_code(), 4);
        assert!(!WindowMaterial::Solid.supports_glass_controls());
        assert!(!WindowMaterial::Mica.supports_glass_controls());
        assert!(!WindowMaterial::MicaAlt.supports_glass_controls());
        assert!(WindowMaterial::Acrylic.supports_glass_controls());
        assert!(WindowMaterial::LiquidGlass.supports_glass_controls());
    }
}
