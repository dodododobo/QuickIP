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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindowMaterial {
    Solid,
    Mica,
    MicaAlt,
    Acrylic,
    LiquidGlass,
}

impl Default for WindowMaterial {
    fn default() -> Self {
        Self::LiquidGlass
    }
}

impl WindowMaterial {
    pub const ALL: [WindowMaterial; 5] = [
        WindowMaterial::Solid,
        WindowMaterial::Mica,
        WindowMaterial::MicaAlt,
        WindowMaterial::Acrylic,
        WindowMaterial::LiquidGlass,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Solid => "纯色 (Solid)",
            Self::Mica => "云母 (Mica)",
            Self::MicaAlt => "云母增强 (Mica Alt)",
            Self::Acrylic => "亚克力 (Acrylic)",
            Self::LiquidGlass => "液态玻璃 (Liquid Glass)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Solid => "纯色",
            Self::Mica => "云母",
            Self::MicaAlt => "云母增强",
            Self::Acrylic => "亚克力",
            Self::LiquidGlass => "液态玻璃",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Solid => "纯色不透明背景，最高对比度与最低开销。",
            Self::Mica => "Windows 11 原生云母材质，柔和融入桌面壁纸色调。",
            Self::MicaAlt => "更深邃层次的 Windows 11 增强云母材质。",
            Self::Acrylic => "Windows 原生亚克力模糊透视效果。",
            Self::LiquidGlass => "高通透实时毛玻璃模糊 + 液态玻璃高光边框与可调磨砂卡片。",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GlassConfig {
    /// Overall window surface opacity (0.15 .. 1.0)
    #[serde(default = "default_window_opacity")]
    pub window_opacity: f32,
    /// Backdrop tint strength (0.0 .. 1.0)
    #[serde(default = "default_tint_strength")]
    pub tint_strength: f32,
    /// Specular liquid-glass highlight border intensity (0.0 .. 1.0)
    #[serde(default = "default_specular_border")]
    pub specular_border: f32,
    /// Frosted card surface opacity/frostiness (0.15 .. 0.95)
    #[serde(default = "default_card_frost")]
    pub card_frost: f32,
}

fn default_window_opacity() -> f32 {
    0.72
}
fn default_tint_strength() -> f32 {
    0.42
}
fn default_specular_border() -> f32 {
    0.75
}
fn default_card_frost() -> f32 {
    0.58
}

impl Default for GlassConfig {
    fn default() -> Self {
        Self {
            window_opacity: default_window_opacity(),
            tint_strength: default_tint_strength(),
            specular_border: default_specular_border(),
            card_frost: default_card_frost(),
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Preferences {
    #[serde(rename = "Theme", alias = "theme", default)]
    pub theme: ThemeMode,
    #[serde(rename = "Material", alias = "material", default)]
    pub material: WindowMaterial,
    #[serde(rename = "Glass", alias = "glass", default)]
    pub glass: GlassConfig,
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
            material: WindowMaterial::LiquidGlass,
            glass: GlassConfig::default(),
            ask_before: true,
            notify: true,
            remember: true,
            adapter_id: String::new(),
        }
    }
}
