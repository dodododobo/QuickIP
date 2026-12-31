//! Argus-inspired Windows 11 Fluent & Liquid Glass design system.

use crate::model::{GlassConfig, WindowMaterial};
use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Frame, Margin, Stroke, Ui};

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub window_bg: Color32,
    pub titlebar_bg: Color32,
    pub panel_bg: Color32,
    pub card_bg: Color32,
    pub card_hover: Color32,
    pub row_alt: Color32,
    pub hairline: Color32,
    pub card_border: Color32,
    pub specular_top: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub cyan: Color32,
    pub purple: Color32,
    pub amber: Color32,
    pub emerald: Color32,
    pub rose: Color32,
    pub success: Color32,
    pub success_bg: Color32,
    pub warning: Color32,
    pub warning_bg: Color32,
    pub danger: Color32,
    pub danger_bg: Color32,
    pub input_bg: Color32,
}

impl Palette {
    pub fn build(dark: bool, material: WindowMaterial, glass: GlassConfig) -> Self {
        let is_translucent = material != WindowMaterial::Solid;

        // Low outer veil alpha so Windows 11 DWM Mica / Acrylic / Liquid Glass shines cleanly through!
        let win_alpha: u8 = match material {
            WindowMaterial::Solid => 255,
            WindowMaterial::Mica | WindowMaterial::MicaAlt => {
                if dark { 115 } else { 135 }
            }
            WindowMaterial::Acrylic => {
                if dark { 105 } else { 120 }
            }
            WindowMaterial::LiquidGlass => {
                (glass.window_opacity.clamp(0.06, 0.90) * 165.0) as u8
            }
        };

        let card_alpha: u8 = match material {
            WindowMaterial::Solid => 255,
            WindowMaterial::Mica | WindowMaterial::MicaAlt => {
                if dark { 195 } else { 220 }
            }
            WindowMaterial::Acrylic => {
                if dark { 175 } else { 205 }
            }
            WindowMaterial::LiquidGlass => {
                (glass.card_frost.clamp(0.14, 0.92) * 215.0) as u8
            }
        };

        let title_alpha: u8 = if !is_translucent {
            255
        } else if material == WindowMaterial::LiquidGlass {
            (win_alpha as f32 * 0.78) as u8
        } else {
            (win_alpha as f32 * 0.85) as u8
        };

        let spec_alpha: u8 = if material == WindowMaterial::LiquidGlass {
            (glass.specular_border.clamp(0.0, 1.0) * if dark { 135.0 } else { 235.0 }) as u8
        } else if is_translucent {
            if dark { 35 } else { 120 }
        } else {
            0
        };

        let tint_boost: i16 = if material == WindowMaterial::LiquidGlass {
            ((glass.tint_strength - 0.35) * 28.0) as i16
        } else {
            0
        };

        if dark {
            let b_tint = (32 + tint_boost).clamp(20, 62) as u8;
            Self {
                dark,
                window_bg: Color32::from_rgba_unmultiplied(18, 20, b_tint.min(34), win_alpha),
                titlebar_bg: Color32::from_rgba_unmultiplied(15, 17, 23, title_alpha),
                panel_bg: Color32::from_rgba_unmultiplied(24, 27, 34, card_alpha),
                card_bg: Color32::from_rgba_unmultiplied(28, 32, (40 + (tint_boost / 2)).clamp(32, 62) as u8, card_alpha),
                card_hover: Color32::from_rgba_unmultiplied(40, 46, 58, card_alpha.saturating_add(25)),
                row_alt: Color32::from_rgba_unmultiplied(255, 255, 255, 7),
                hairline: Color32::from_rgba_unmultiplied(255, 255, 255, 18),
                card_border: Color32::from_rgba_unmultiplied(255, 255, 255, if is_translucent { 28 } else { 20 }),
                specular_top: Color32::from_rgba_unmultiplied(215, 235, 255, spec_alpha),
                text_primary: Color32::from_rgb(235, 240, 248),
                text_secondary: Color32::from_rgb(184, 194, 212),
                text_muted: Color32::from_rgb(126, 137, 156),
                accent: Color32::from_rgb(56, 152, 255),
                accent_soft: Color32::from_rgba_unmultiplied(56, 152, 255, 36),
                cyan: Color32::from_rgb(56, 189, 248),
                purple: Color32::from_rgb(167, 139, 250),
                amber: Color32::from_rgb(245, 158, 11),
                emerald: Color32::from_rgb(52, 211, 153),
                rose: Color32::from_rgb(244, 114, 182),
                success: Color32::from_rgb(52, 211, 153),
                success_bg: Color32::from_rgba_unmultiplied(16, 185, 129, 38),
                warning: Color32::from_rgb(251, 191, 36),
                warning_bg: Color32::from_rgba_unmultiplied(245, 158, 11, 38),
                danger: Color32::from_rgb(248, 113, 113),
                danger_bg: Color32::from_rgba_unmultiplied(239, 68, 68, 42),
                input_bg: Color32::from_rgba_unmultiplied(16, 19, 26, if is_translucent { 165 } else { 255 }),
            }
        } else {
            let b_tint = (248 + (tint_boost / 2)).clamp(236, 255) as u8;
            Self {
                dark,
                window_bg: Color32::from_rgba_unmultiplied(240, 243, b_tint, win_alpha),
                titlebar_bg: Color32::from_rgba_unmultiplied(235, 239, 246, title_alpha),
                panel_bg: Color32::from_rgba_unmultiplied(249, 250, 253, card_alpha),
                card_bg: Color32::from_rgba_unmultiplied(255, 255, 255, card_alpha),
                card_hover: Color32::from_rgba_unmultiplied(236, 241, 249, card_alpha.saturating_add(15)),
                row_alt: Color32::from_rgba_unmultiplied(15, 23, 42, 8),
                hairline: Color32::from_rgba_unmultiplied(15, 23, 42, 18),
                card_border: Color32::from_rgba_unmultiplied(15, 23, 42, if is_translucent { 24 } else { 22 }),
                specular_top: Color32::from_rgba_unmultiplied(255, 255, 255, spec_alpha),
                text_primary: Color32::from_rgb(20, 28, 40),
                text_secondary: Color32::from_rgb(64, 78, 98),
                text_muted: Color32::from_rgb(112, 125, 146),
                accent: Color32::from_rgb(24, 100, 230),
                accent_soft: Color32::from_rgba_unmultiplied(24, 100, 230, 24),
                cyan: Color32::from_rgb(2, 132, 199),
                purple: Color32::from_rgb(124, 58, 237),
                amber: Color32::from_rgb(217, 119, 6),
                emerald: Color32::from_rgb(5, 150, 105),
                rose: Color32::from_rgb(219, 39, 119),
                success: Color32::from_rgb(5, 150, 105),
                success_bg: Color32::from_rgba_unmultiplied(16, 185, 129, 32),
                warning: Color32::from_rgb(180, 83, 9),
                warning_bg: Color32::from_rgba_unmultiplied(245, 158, 11, 32),
                danger: Color32::from_rgb(220, 38, 38),
                danger_bg: Color32::from_rgba_unmultiplied(239, 68, 68, 28),
                input_bg: Color32::from_rgba_unmultiplied(255, 255, 255, if is_translucent { 195 } else { 255 }),
            }
        }
    }

    pub fn apply_to_egui(&self, ctx: &egui::Context) {
        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
        style.spacing.interact_size.y = 26.0;

        let mut visuals = if self.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        visuals.panel_fill = Color32::TRANSPARENT;
        visuals.window_fill = self.card_bg;
        visuals.window_stroke = Stroke::new(1.0_f32, self.card_border);
        visuals.extreme_bg_color = self.input_bg;
        visuals.override_text_color = Some(self.text_primary);
        visuals.selection.bg_fill = self.accent_soft;
        visuals.selection.stroke = Stroke::new(1.0_f32, self.accent);

        visuals.widgets.noninteractive.bg_fill = Color32::TRANSPARENT;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.hairline);
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

        visuals.widgets.inactive.bg_fill = if self.dark {
            Color32::from_rgba_unmultiplied(255, 255, 255, 13)
        } else {
            Color32::from_rgba_unmultiplied(15, 23, 42, 11)
        };
        visuals.widgets.inactive.weak_bg_fill = visuals.widgets.inactive.bg_fill;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, self.hairline);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

        visuals.widgets.hovered.bg_fill = if self.dark {
            Color32::from_rgba_unmultiplied(255, 255, 255, 24)
        } else {
            Color32::from_rgba_unmultiplied(15, 23, 42, 20)
        };
        visuals.widgets.hovered.weak_bg_fill = visuals.widgets.hovered.bg_fill;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.card_border);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

        visuals.widgets.active.bg_fill = self.accent;
        visuals.widgets.active.corner_radius = CornerRadius::same(6);
        visuals.window_corner_radius = CornerRadius::same(10);

        style.visuals = visuals;
        ctx.set_style(style);
    }
}

/// Loads Windows native fonts (Microsoft YaHei UI / Segoe UI / Consolas) for crisp CJK + Latin typography.
pub fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let cjk_candidates = [
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\msyh.ttf",
        r"C:\Windows\Fonts\simhei.ttf",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    ];
    for path in cjk_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("system_cjk".to_owned(), FontData::from_owned(bytes).into());
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "system_cjk".to_owned());
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .push("system_cjk".to_owned());
            break;
        }
    }

    let latin_candidates = [r"C:\Windows\Fonts\segoeui.ttf"];
    for path in latin_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("segoe_ui".to_owned(), FontData::from_owned(bytes).into());
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "segoe_ui".to_owned());
            break;
        }
    }

    let mono_candidates = [r"C:\Windows\Fonts\consola.ttf"];
    for path in mono_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("consolas".to_owned(), FontData::from_owned(bytes).into());
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .insert(0, "consolas".to_owned());
            break;
        }
    }

    ctx.set_fonts(fonts);
}

/// Argus-style precision surface card with subtle border and liquid-glass top specular edge.
pub fn glass_card<R>(
    ui: &mut Ui,
    palette: &Palette,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    let resp = Frame::new()
        .fill(palette.card_bg)
        .stroke(Stroke::new(1.0_f32, palette.card_border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, add_contents);

    if palette.specular_top.a() > 0 {
        let rect = resp.response.rect;
        ui.painter().line_segment(
            [
                egui::pos2(rect.left() + 8.0, rect.top() + 0.6),
                egui::pos2(rect.right() - 8.0, rect.top() + 0.6),
            ],
            Stroke::new(1.0_f32, palette.specular_top),
        );
    }
    resp
}

/// Compact pill badge (like Argus's "46 个进程", "32 位", "未响应" tags).
pub fn status_pill(ui: &mut Ui, text: &str, bg: Color32, fg: Color32) {
    Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(11.0).color(fg));
        });
}
