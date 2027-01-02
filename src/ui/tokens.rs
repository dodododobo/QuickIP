//! Official Microsoft WinUI 3 / Fluent 2 Design Tokens, Typography & App Icon.
//!
//! Matches Microsoft's `Common_themeresources_any.xaml` neutral surface hierarchy:
//! - Light: `#F3F3F3` shell (`SolidBackgroundFillColorBase`) -> `#F9F9F9` content frame
//!   (`LayerFillColorDefault`) -> `#FFFFFF` cards (`CardBackgroundFillColorDefault`)
//! - Dark:  `#202020` shell -> `#272727` content frame -> `#2D2D2D` cards

use crate::platform::system::system_accent_rgb;
use egui::{
    vec2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
};

#[derive(Debug, Clone, Copy)]
pub struct WinUiTokens {
    pub dark: bool,
    pub shell_bg: Color32,
    pub layer_bg: Color32,
    pub card_bg: Color32,
    pub card_secondary_bg: Color32,
    pub control_bg: Color32,
    pub control_hover: Color32,
    pub subtle_hover: Color32,
    pub subtle_active: Color32,
    pub card_stroke: Color32,
    pub control_stroke: Color32,
    pub control_bottom_stroke: Color32,
    pub divider: Color32,
    pub text: Color32,
    pub text_secondary: Color32,
    pub text_tertiary: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub accent_soft: Color32,
    pub success: Color32,
    pub success_bg: Color32,
    pub warning: Color32,
    pub warning_bg: Color32,
    pub danger: Color32,
    pub danger_bg: Color32,
    pub info: Color32,
    pub info_bg: Color32,
    pub dialog_footer_bg: Color32,
    pub smoke: Color32,
}

impl WinUiTokens {
    pub fn new(dark: bool) -> Self {
        let (accent, accent_text) = resolve_accent(dark);
        let accent_soft = Color32::from_rgba_unmultiplied(
            accent.r(),
            accent.g(),
            accent.b(),
            if dark { 38 } else { 26 },
        );

        if dark {
            Self {
                dark: true,
                shell_bg: Color32::from_rgb(0x20, 0x20, 0x20),
                layer_bg: Color32::from_rgb(0x27, 0x27, 0x27),
                card_bg: Color32::from_rgb(0x2D, 0x2D, 0x2D),
                card_secondary_bg: Color32::from_rgb(0x25, 0x25, 0x25),
                control_bg: Color32::from_rgb(0x33, 0x33, 0x33),
                control_hover: Color32::from_rgb(0x3B, 0x3B, 0x3B),
                subtle_hover: Color32::from_rgb(0x2C, 0x2C, 0x2C),
                subtle_active: Color32::from_rgb(0x34, 0x34, 0x34),
                card_stroke: Color32::from_rgb(0x38, 0x38, 0x38),
                control_stroke: Color32::from_rgb(0x46, 0x46, 0x46),
                control_bottom_stroke: Color32::from_rgb(0x52, 0x52, 0x52),
                divider: Color32::from_rgb(0x35, 0x35, 0x35),
                text: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                text_secondary: Color32::from_rgb(0xC5, 0xC5, 0xC5),
                text_tertiary: Color32::from_rgb(0x8E, 0x8E, 0x8E),
                accent,
                accent_text,
                accent_soft,
                success: Color32::from_rgb(0x6C, 0xCB, 0x5F),
                success_bg: Color32::from_rgb(0x23, 0x3A, 0x23),
                warning: Color32::from_rgb(0xFC, 0xE1, 0x00),
                warning_bg: Color32::from_rgb(0x43, 0x35, 0x19),
                danger: Color32::from_rgb(0xFF, 0x99, 0xA4),
                danger_bg: Color32::from_rgb(0x44, 0x27, 0x26),
                info: Color32::from_rgb(0x60, 0xCD, 0xFF),
                info_bg: Color32::from_rgb(0x1D, 0x35, 0x48),
                dialog_footer_bg: Color32::from_rgb(0x20, 0x20, 0x20),
                smoke: Color32::from_black_alpha(145),
            }
        } else {
            Self {
                dark: false,
                shell_bg: Color32::from_rgb(0xF3, 0xF3, 0xF3),
                layer_bg: Color32::from_rgb(0xF9, 0xF9, 0xF9),
                card_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                card_secondary_bg: Color32::from_rgb(0xF6, 0xF6, 0xF6),
                control_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                control_hover: Color32::from_rgb(0xF5, 0xF5, 0xF5),
                subtle_hover: Color32::from_rgb(0xEA, 0xEA, 0xEA),
                subtle_active: Color32::from_rgb(0xE4, 0xE4, 0xE4),
                card_stroke: Color32::from_rgb(0xE0, 0xE0, 0xE0),
                control_stroke: Color32::from_rgb(0xD1, 0xD1, 0xD1),
                control_bottom_stroke: Color32::from_rgb(0xB5, 0xB5, 0xB5),
                divider: Color32::from_rgb(0xE5, 0xE5, 0xE5),
                text: Color32::from_rgb(0x1B, 0x1B, 0x1B),
                text_secondary: Color32::from_rgb(0x5D, 0x5D, 0x5D),
                text_tertiary: Color32::from_rgb(0x8A, 0x8A, 0x8A),
                accent,
                accent_text,
                accent_soft,
                success: Color32::from_rgb(0x0F, 0x7B, 0x0F),
                success_bg: Color32::from_rgb(0xDF, 0xF6, 0xDD),
                warning: Color32::from_rgb(0x9D, 0x5D, 0x00),
                warning_bg: Color32::from_rgb(0xFF, 0xF4, 0xCE),
                danger: Color32::from_rgb(0xC4, 0x2B, 0x1C),
                danger_bg: Color32::from_rgb(0xFD, 0xE7, 0xE9),
                info: Color32::from_rgb(0x00, 0x5F, 0xB8),
                info_bg: Color32::from_rgb(0xEB, 0xF3, 0xFC),
                dialog_footer_bg: Color32::from_rgb(0xF3, 0xF3, 0xF3),
                smoke: Color32::from_black_alpha(90),
            }
        }
    }

    pub fn apply_to_egui(&self, ctx: &egui::Context) {
        let mut style = (*ctx.style()).clone();

        style.text_styles.insert(
            TextStyle::Body,
            FontId::new(13.5, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(12.5, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(12.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(20.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(12.5, FontFamily::Monospace),
        );

        style.spacing.item_spacing = vec2(8.0, 7.0);
        style.spacing.button_padding = vec2(12.0, 5.0);
        style.spacing.interact_size.y = 30.0;

        let mut visuals = if self.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        visuals.panel_fill = self.shell_bg;
        visuals.window_fill = self.card_bg;
        visuals.window_stroke = Stroke::new(1.0_f32, self.control_stroke);
        visuals.extreme_bg_color = self.control_bg;
        // Never set override_text_color: keeps TextEdit hint_text readable in tertiary grey.
        visuals.override_text_color = None;
        visuals.selection.bg_fill = self.accent_soft;
        visuals.selection.stroke = Stroke::new(1.0_f32, self.accent);

        visuals.widgets.noninteractive.bg_fill = self.shell_bg;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.divider);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, self.text);
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(4);

        visuals.widgets.inactive.bg_fill = self.control_bg;
        visuals.widgets.inactive.weak_bg_fill = self.control_bg;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, self.control_stroke);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, self.text);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(4);

        visuals.widgets.hovered.bg_fill = self.control_hover;
        visuals.widgets.hovered.weak_bg_fill = self.control_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.control_bottom_stroke);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, self.text);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(4);

        visuals.widgets.active.bg_fill = self.subtle_active;
        visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, self.accent);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, self.text);
        visuals.widgets.active.corner_radius = CornerRadius::same(4);

        visuals.widgets.open.bg_fill = self.control_bg;
        visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, self.accent);
        visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, self.text);
        visuals.window_corner_radius = CornerRadius::same(8);

        style.visuals = visuals;
        ctx.set_style(style);
    }
}

fn resolve_accent(dark: bool) -> (Color32, Color32) {
    if let Some((r, g, b)) = system_accent_rgb() {
        let accent = if dark {
            let lr = (r as f32 + (255.0 - r as f32) * 0.35).min(255.0) as u8;
            let lg = (g as f32 + (255.0 - g as f32) * 0.35).min(255.0) as u8;
            let lb = (b as f32 + (255.0 - b as f32) * 0.35).min(255.0) as u8;
            Color32::from_rgb(lr, lg, lb)
        } else {
            Color32::from_rgb(r, g, b)
        };
        let luma = 0.299 * (accent.r() as f32)
            + 0.587 * (accent.g() as f32)
            + 0.114 * (accent.b() as f32);
        let text = if luma > 155.0 {
            Color32::from_rgb(0x00, 0x1C, 0x2E)
        } else {
            Color32::WHITE
        };
        (accent, text)
    } else if dark {
        (
            Color32::from_rgb(0x60, 0xCD, 0xFF),
            Color32::from_rgb(0x00, 0x1C, 0x2E),
        )
    } else {
        (Color32::from_rgb(0x00, 0x5F, 0xB8), Color32::WHITE)
    }
}

/// Loads unified `Microsoft YaHei UI` (`msyh.ttc` TTC index 1) for Proportional text
/// and `Cascadia Mono` / `Consolas` for Monospace IP/MAC text.
pub fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\msyh.ttc") {
        let mut data = FontData::from_owned(bytes);
        data.index = 1; // Microsoft YaHei UI
        fonts.font_data.insert("yahei_ui".to_owned(), data.into());
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "yahei_ui".to_owned());
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .push("yahei_ui".to_owned());
    } else {
        for fallback in [
            r"C:\Windows\Fonts\msyh.ttf",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        ] {
            if let Ok(bytes) = std::fs::read(fallback) {
                fonts
                    .font_data
                    .insert("yahei_ui".to_owned(), FontData::from_owned(bytes).into());
                fonts
                    .families
                    .entry(FontFamily::Proportional)
                    .or_default()
                    .insert(0, "yahei_ui".to_owned());
                fonts
                    .families
                    .entry(FontFamily::Monospace)
                    .or_default()
                    .push("yahei_ui".to_owned());
                break;
            }
        }
    }

    for mono_path in [
        r"C:\Windows\Fonts\CascadiaMono.ttf",
        r"C:\Windows\Fonts\consola.ttf",
    ] {
        if let Ok(bytes) = std::fs::read(mono_path) {
            fonts
                .font_data
                .insert("win11_mono".to_owned(), FontData::from_owned(bytes).into());
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .insert(0, "win11_mono".to_owned());
            break;
        }
    }

    ctx.set_fonts(fonts);
}

/// Generates a crisp 32x32 RGBA app icon (WinUI 3 rounded square with swap arrows).
pub fn build_app_icon() -> egui::IconData {
    const S: usize = 32;
    let mut rgba = vec![0u8; S * S * 4];
    let (ar, ag, ab) = system_accent_rgb().unwrap_or((0x00, 0x5F, 0xB8));

    for y in 0..S {
        for x in 0..S {
            let fx = x as f32 - 15.5;
            let fy = y as f32 - 15.5;
            let qx = fx.abs() - 8.5;
            let qy = fy.abs() - 8.5;
            let dist = (qx.max(0.0).hypot(qy.max(0.0))) + qx.max(qy).min(0.0) - 6.5;
            let idx = (y * S + x) * 4;
            if dist <= 0.0 {
                let top_bar = (y == 11 || y == 12) && (7..=24).contains(&x);
                let top_tip = ((x as i32 - 24).abs() + (y as i32 - 11).abs() <= 4)
                    && x >= 19
                    && y <= 12
                    && ((x as i32 - y as i32) >= 11 && (x as i32 - y as i32) <= 13);
                let bot_bar = (y == 19 || y == 20) && (7..=24).contains(&x);
                let bot_tip = ((x as i32 - 7).abs() + (y as i32 - 20).abs() <= 4)
                    && x <= 12
                    && y >= 19
                    && ((y as i32 - x as i32) >= 11 && (y as i32 - x as i32) <= 13);
                if top_bar || top_tip || bot_bar || bot_tip {
                    rgba[idx] = 255;
                    rgba[idx + 1] = 255;
                    rgba[idx + 2] = 255;
                    rgba[idx + 3] = 255;
                } else {
                    rgba[idx] = ar;
                    rgba[idx + 1] = ag;
                    rgba[idx + 2] = ab;
                    rgba[idx + 3] = 255;
                }
            }
        }
    }
    egui::IconData {
        rgba,
        width: S as u32,
        height: S as u32,
    }
}
