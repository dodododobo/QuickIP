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
    #[serde(alias = "MicaAlt")]
    Mica,
    #[serde(alias = "LiquidGlass")]
    Acrylic,
}

impl WindowMaterial {
    pub const ALL: [WindowMaterial; 3] = [Self::Solid, Self::Mica, Self::Acrylic];

    pub fn label(self) -> &'static str {
        match self {
            Self::Solid => "实色",
            Self::Mica => "云母",
            Self::Acrylic => "亚克力",
        }
    }

    /// Maps to Windows 11 `DWMWA_SYSTEMBACKDROP_TYPE` (attribute 38) values:
    /// 1 = `DWMSBT_NONE`, 2 = `DWMSBT_MAINWINDOW` (Mica),
    /// 3 = `DWMSBT_TRANSIENTWINDOW` (Acrylic).
    pub fn dwm_backdrop_code(self) -> i32 {
        match self {
            Self::Solid => 1,
            Self::Mica => 2,
            Self::Acrylic => 3,
        }
    }

    pub fn dwm_backdrop_name(self) -> &'static str {
        match self {
            Self::Solid => "DWMSBT_NONE (1)",
            Self::Mica => "DWMSBT_MAINWINDOW (2)",
            Self::Acrylic => "DWMSBT_TRANSIENTWINDOW (3)",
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
    #[serde(rename = "Material", alias = "material", default)]
    pub material: WindowMaterial,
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
    fn test_settings_json_backwards_compatibility() {
        // v2.1 settings without Material field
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
        assert!(!prefs.ask_before);

        // v2.2.0 settings with removed LiquidGlass / slider fields migrate cleanly to Acrylic
        let v220_json = r#"{
            "Theme": "Light",
            "Material": "LiquidGlass",
            "MaterialTranslucency": 90,
            "GlassRimHighlight": true
        }"#;
        let migrated: Preferences = serde_json::from_str(v220_json).unwrap();
        assert_eq!(migrated.theme, ThemeMode::Light);
        assert_eq!(migrated.material, WindowMaterial::Acrylic);
    }

    #[test]
    fn test_material_dwm_codes() {
        assert_eq!(WindowMaterial::Solid.dwm_backdrop_code(), 1);
        assert_eq!(WindowMaterial::Mica.dwm_backdrop_code(), 2);
        assert_eq!(WindowMaterial::Acrylic.dwm_backdrop_code(), 3);
        assert!(!WindowMaterial::Mica.dwm_backdrop_name().is_empty());
    }
}
