use crate::model::{GlassConfig, WindowMaterial};
use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Frame, Margin, Stroke, Ui};

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub window_bg: Color32,
    pub card_bg: Color32,
    pub card_border: Color32,
    pub specular_top: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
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
        let win_alpha = if !is_translucent {
            255
        } else if material == WindowMaterial::LiquidGlass {
            (glass.window_opacity.clamp(0.12, 0.96) * 190.0) as u8
        } else {
            // Let Windows 11 Mica / MicaAlt / Acrylic shine through
            if dark { 110 } else { 130 }
        };

        let card_alpha = if !is_translucent {
            255
        } else if material == WindowMaterial::LiquidGlass {
            (glass.card_frost.clamp(0.15, 0.95) * 235.0) as u8
        } else if dark {
            185
        } else {
            205
        };

        let spec_alpha = if material == WindowMaterial::LiquidGlass {
            (glass.specular_border.clamp(0.0, 1.0) * if dark { 145.0 } else { 220.0 }) as u8
        } else if is_translucent {
            if dark { 45 } else { 110 }
        } else {
            0
        };

        if dark {
            Self {
                dark,
                window_bg: Color32::from_rgba_unmultiplied(15, 21, 32, win_alpha),
                card_bg: Color32::from_rgba_unmultiplied(24, 34, 50, card_alpha),
                card_border: Color32::from_rgba_unmultiplied(130, 160, 210, if is_translucent { 48 } else { 42 }),
                specular_top: Color32::from_rgba_unmultiplied(210, 232, 255, spec_alpha),
                text_primary: Color32::from_rgb(241, 245, 252),
                text_secondary: Color32::from_rgb(196, 210, 232),
                text_muted: Color32::from_rgb(142, 159, 185),
                accent: Color32::from_rgb(76, 138, 255),
                accent_soft: Color32::from_rgba_unmultiplied(59, 130, 246, 46),
                success: Color32::from_rgb(74, 222, 165),
                success_bg: Color32::from_rgba_unmultiplied(22, 101, 74, 95),
                warning: Color32::from_rgb(251, 191, 36),
                warning_bg: Color32::from_rgba_unmultiplied(120, 74, 18, 95),
                danger: Color32::from_rgb(255, 132, 138),
                danger_bg: Color32::from_rgba_unmultiplied(127, 29, 36, 105),
                input_bg: Color32::from_rgba_unmultiplied(14, 20, 32, if is_translucent { 190 } else { 255 }),
            }
        } else {
            Self {
                dark,
                window_bg: Color32::from_rgba_unmultiplied(243, 246, 252, win_alpha),
                card_bg: Color32::from_rgba_unmultiplied(255, 255, 255, card_alpha),
                card_border: Color32::from_rgba_unmultiplied(180, 196, 220, if is_translucent { 125 } else { 150 }),
                specular_top: Color32::from_rgba_unmultiplied(255, 255, 255, spec_alpha),
                text_primary: Color32::from_rgb(23, 37, 59),
                text_secondary: Color32::from_rgb(68, 88, 114),
                text_muted: Color32::from_rgb(100, 116, 139),
                accent: Color32::from_rgb(32, 91, 231),
                accent_soft: Color32::from_rgba_unmultiplied(32, 91, 231, 28),
                success: Color32::from_rgb(17, 117, 83),
                success_bg: Color32::from_rgba_unmultiplied(220, 245, 234, 210),
                warning: Color32::from_rgb(180, 83, 9),
                warning_bg: Color32::from_rgba_unmultiplied(254, 243, 199, 215),
                danger: Color32::from_rgb(185, 28, 28),
                danger_bg: Color32::from_rgba_unmultiplied(254, 226, 226, 215),
                input_bg: Color32::from_rgba_unmultiplied(250, 252, 255, if is_translucent { 215 } else { 255 }),
            }
        }
    }

    pub fn apply_to_egui(&self, ctx: &egui::Context) {
        let mut visuals = if self.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        visuals.panel_fill = self.window_bg;
        visuals.window_fill = self.card_bg;
        visuals.extreme_bg_color = self.input_bg;
        visuals.override_text_color = Some(self.text_primary);
        visuals.selection.bg_fill = self.accent_soft;
        visuals.selection.stroke = Stroke::new(1.0_f32, self.accent);
        visuals.widgets.noninteractive.bg_fill = self.card_bg;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.card_border);
        visuals.widgets.inactive.bg_fill = if self.dark {
            Color32::from_rgba_unmultiplied(40, 54, 78, 170)
        } else {
            Color32::from_rgba_unmultiplied(236, 241, 249, 215)
        };
        visuals.widgets.inactive.weak_bg_fill = visuals.widgets.inactive.bg_fill;
        visuals.widgets.hovered.bg_fill = if self.dark {
            Color32::from_rgba_unmultiplied(54, 74, 108, 200)
        } else {
            Color32::from_rgba_unmultiplied(224, 234, 250, 230)
        };
        visuals.widgets.active.bg_fill = self.accent;
        visuals.window_corner_radius = CornerRadius::same(12);
        ctx.set_visuals(visuals);
    }
}

/// Loads Windows native fonts (Microsoft YaHei + Segoe UI + Consolas) for crisp CJK and Latin rendering.
pub fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let cjk_candidates = [
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\msyh.ttf",
        r"C:\Windows\Fonts\simhei.ttf",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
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

/// Renders a frosted / liquid-glass card with optional specular highlight top border.
pub fn glass_card<R>(
    ui: &mut Ui,
    palette: &Palette,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    let resp = Frame::new()
        .fill(palette.card_bg)
        .stroke(Stroke::new(1.0_f32, palette.card_border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, add_contents);

    // Paint liquid-glass specular top highlight edge
    if palette.specular_top.a() > 0 {
        let rect = resp.response.rect;
        let top_left = egui::pos2(rect.left() + 12.0, rect.top() + 0.75);
        let top_right = egui::pos2(rect.right() - 12.0, rect.top() + 0.75);
        ui.painter()
            .line_segment([top_left, top_right], Stroke::new(1.2_f32, palette.specular_top));
    }
    resp
}

pub fn status_pill(ui: &mut Ui, text: &str, bg: Color32, fg: Color32) {
    Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(99))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(11.5).strong().color(fg));
        });
}
