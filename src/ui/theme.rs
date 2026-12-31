//! Standard Windows 11 WinUI 3 (Fluent Design System) Theme & Typography.
//!
//! Font strategy (Windows 11 Simplified Chinese):
//! - Proportional: Unified `Microsoft YaHei UI` (`msyh.ttc`, TTC index 1) — contains aligned
//!   CJK + Latin + digits on a single baseline (no Segoe UI / YaHei baseline mismatch!).
//! - Monospace: `Cascadia Mono` (Win11 native) -> fallback `Consolas` -> CJK fallback `Microsoft YaHei UI`.

use crate::platform::system::system_accent_rgb;
use egui::{
    pos2, vec2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame,
    Margin, Sense, Stroke, TextStyle, Ui,
};

#[derive(Debug, Clone, Copy)]
pub struct WinUiPalette {
    pub dark: bool,
    pub mica_veil: Color32,
    pub layer_bg: Color32,
    pub card_bg: Color32,
    pub card_solid: Color32,
    pub subtle_bg: Color32,
    pub subtle_hover: Color32,
    pub control_bg: Color32,
    pub stroke: Color32,
    pub stroke_strong: Color32,
    pub divider: Color32,
    pub text: Color32,
    pub text_secondary: Color32,
    pub text_tertiary: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub accent_soft: Color32,
    pub success: Color32,
    pub success_bg: Color32,
    pub danger: Color32,
    pub danger_bg: Color32,
}

impl WinUiPalette {
    pub fn new(dark: bool) -> Self {
        let (accent, accent_text) = resolve_accent(dark);
        let accent_soft = Color32::from_rgba_unmultiplied(
            accent.r(),
            accent.g(),
            accent.b(),
            if dark { 36 } else { 26 },
        );

        if dark {
            Self {
                dark: true,
                // Translucent dark Mica veil so Windows 11 native Mica shines cleanly through
                mica_veil: Color32::from_rgba_unmultiplied(32, 32, 32, 130),
                layer_bg: Color32::from_rgba_unmultiplied(44, 44, 44, 138),
                card_bg: Color32::from_rgba_unmultiplied(54, 54, 58, 175),
                card_solid: Color32::from_rgb(43, 43, 45),
                subtle_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 11),
                subtle_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 18),
                control_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 16),
                stroke: Color32::from_rgba_unmultiplied(255, 255, 255, 20),
                stroke_strong: Color32::from_rgba_unmultiplied(255, 255, 255, 36),
                divider: Color32::from_rgba_unmultiplied(255, 255, 255, 20),
                text: Color32::from_rgb(255, 255, 255),
                text_secondary: Color32::from_rgb(200, 200, 204),
                text_tertiary: Color32::from_rgb(154, 154, 160),
                accent,
                accent_text,
                accent_soft,
                success: Color32::from_rgb(108, 203, 95),
                success_bg: Color32::from_rgba_unmultiplied(108, 203, 95, 38),
                danger: Color32::from_rgb(255, 153, 164),
                danger_bg: Color32::from_rgba_unmultiplied(255, 153, 164, 34),
            }
        } else {
            Self {
                dark: false,
                // Translucent light Mica veil so Windows 11 native Mica shines cleanly through
                mica_veil: Color32::from_rgba_unmultiplied(243, 243, 243, 145),
                layer_bg: Color32::from_rgba_unmultiplied(250, 250, 252, 185),
                card_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 224),
                card_solid: Color32::from_rgb(255, 255, 255),
                subtle_bg: Color32::from_rgba_unmultiplied(0, 0, 0, 10),
                subtle_hover: Color32::from_rgba_unmultiplied(0, 0, 0, 16),
                control_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 235),
                stroke: Color32::from_rgba_unmultiplied(0, 0, 0, 20),
                stroke_strong: Color32::from_rgba_unmultiplied(0, 0, 0, 36),
                divider: Color32::from_rgba_unmultiplied(0, 0, 0, 18),
                text: Color32::from_rgb(26, 26, 26),
                text_secondary: Color32::from_rgb(92, 92, 92),
                text_tertiary: Color32::from_rgb(122, 122, 122),
                accent,
                accent_text,
                accent_soft,
                success: Color32::from_rgb(15, 123, 15),
                success_bg: Color32::from_rgb(223, 246, 221),
                danger: Color32::from_rgb(196, 43, 28),
                danger_bg: Color32::from_rgb(253, 231, 233),
            }
        }
    }

    pub fn apply_to_egui(&self, ctx: &egui::Context) {
        let mut style = (*ctx.style()).clone();

        // Standard WinUI 3 comfortable density: 14px body, 32px controls
        style.text_styles.insert(
            TextStyle::Body,
            FontId::new(14.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(13.5, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(12.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(16.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(13.0, FontFamily::Monospace),
        );

        style.spacing.item_spacing = vec2(8.0, 7.0);
        style.spacing.button_padding = vec2(12.0, 6.0);
        style.spacing.interact_size.y = 32.0;

        let mut visuals = if self.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        visuals.panel_fill = Color32::TRANSPARENT;
        visuals.window_fill = self.card_solid;
        visuals.window_stroke = Stroke::new(1.0_f32, self.stroke_strong);
        visuals.extreme_bg_color = self.control_bg;
        visuals.override_text_color = Some(self.text);
        visuals.selection.bg_fill = self.accent_soft;
        visuals.selection.stroke = Stroke::new(1.0_f32, self.accent);

        visuals.widgets.noninteractive.bg_fill = Color32::TRANSPARENT;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.divider);
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(4);

        visuals.widgets.inactive.bg_fill = self.control_bg;
        visuals.widgets.inactive.weak_bg_fill = self.control_bg;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, self.stroke_strong);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(4);

        visuals.widgets.hovered.bg_fill = self.subtle_hover;
        visuals.widgets.hovered.weak_bg_fill = self.subtle_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.stroke_strong);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(4);

        visuals.widgets.active.bg_fill = self.accent_soft;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, self.accent);
        visuals.widgets.active.corner_radius = CornerRadius::same(4);
        visuals.window_corner_radius = CornerRadius::same(8);

        style.visuals = visuals;
        ctx.set_style(style);
    }
}

fn resolve_accent(dark: bool) -> (Color32, Color32) {
    if let Some((r, g, b)) = system_accent_rgb() {
        let accent = if dark {
            // Lighten system accent slightly for dark-mode WinUI 3 legibility (like AccentLight2)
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
            Color32::from_rgb(16, 20, 26)
        } else {
            Color32::WHITE
        };
        (accent, text)
    } else if dark {
        // Official WinUI 3 Dark Blue
        (Color32::from_rgb(0x60, 0xCD, 0xFF), Color32::from_rgb(0x00, 0x1C, 0x2E))
    } else {
        // Official WinUI 3 Light Blue
        (Color32::from_rgb(0x00, 0x67, 0xC0), Color32::WHITE)
    }
}

/// Loads unified `Microsoft YaHei UI` (`msyh.ttc` TTC index 1) for Proportional text
/// and `Cascadia Mono` / `Consolas` for Monospace IP/MAC text.
pub fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    // 1. Primary UI font: Microsoft YaHei UI (TTC index 1 in msyh.ttc)
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\msyh.ttc") {
        let mut data = FontData::from_owned(bytes);
        data.index = 1; // index 1 = Microsoft YaHei UI (same as Win11 Settings & QuickIP v1.1!)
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

    // 2. Monospace font for IPv4 / MAC / DNS: Cascadia Mono (Win11) -> Consolas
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

/// Paints the compact QuickIP two-way swap arrow badge in the current WinUI 3 system accent color.
pub fn paint_brand_icon(ui: &mut Ui, palette: &WinUiPalette, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    ui.painter()
        .rect_filled(rect, (size * 0.24).round(), palette.accent);

    let s = size / 24.0;
    let pt = |x: f32, y: f32| pos2(rect.left() + x * s, rect.top() + y * s);
    let stroke = Stroke::new((2.0 * s).max(1.3), palette.accent_text);

    ui.painter()
        .line_segment([pt(5.0, 9.0), pt(19.0, 9.0)], stroke);
    ui.painter()
        .line_segment([pt(19.0, 9.0), pt(15.0, 5.0)], stroke);
    ui.painter()
        .line_segment([pt(19.0, 15.0), pt(5.0, 15.0)], stroke);
    ui.painter()
        .line_segment([pt(5.0, 15.0), pt(9.0, 19.0)], stroke);
}

/// Standard WinUI 3 `SettingsCard` container (8px radius, subtle 1px stroke, generous 16px padding).
pub fn settings_card<R>(
    ui: &mut Ui,
    palette: &WinUiPalette,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    Frame::new()
        .fill(palette.card_bg)
        .stroke(Stroke::new(1.0_f32, palette.stroke))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(16))
        .show(ui, add_contents)
}

/// WinUI 3 segmented switch button.
pub fn winui_seg_btn(ui: &mut Ui, palette: &WinUiPalette, selected: bool, label: &str) -> bool {
    let fill = if selected {
        palette.card_solid
    } else {
        Color32::TRANSPARENT
    };
    let fg = if selected {
        palette.text
    } else {
        palette.text_secondary
    };
    let stroke = if selected {
        Stroke::new(1.0_f32, palette.stroke)
    } else {
        Stroke::NONE
    };
    ui.add(
        egui::Button::new(egui::RichText::new(label).size(12.5).color(fg))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(4))
            .min_size(vec2(0.0, 26.0)),
    )
    .clicked()
}
