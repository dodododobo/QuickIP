//! Standard Windows 11 WinUI 3 (Fluent Design System) Theme & Typography.
//!
//! Uses crisp, high-contrast solid WinUI 3 surface hierarchy (`#F3F5F9` shell canvas vs
//! `#FFFFFF` elevated SettingsCards with `#D6DBE4` borders in Light mode; `#202020` shell
//! vs `#2B2B2D` elevated SettingsCards with `#3D3D42` borders in Dark mode) so every card,
//! divider, input, and button matches the approved Proposal B HTML design 1:1.

use crate::platform::system::system_accent_rgb;
use egui::{
    pos2, vec2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame,
    Margin, Sense, Stroke, TextStyle, Ui,
};

#[derive(Debug, Clone, Copy)]
pub struct WinUiPalette {
    pub dark: bool,
    pub shell_bg: Color32,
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
    pub warning: Color32,
    pub warning_bg: Color32,
}

impl WinUiPalette {
    pub fn new(dark: bool) -> Self {
        let (accent, accent_text) = resolve_accent(dark);
        let accent_soft = Color32::from_rgba_unmultiplied(
            accent.r(),
            accent.g(),
            accent.b(),
            if dark { 42 } else { 28 },
        );

        if dark {
            Self {
                dark: true,
                shell_bg: Color32::from_rgb(0x1E, 0x20, 0x24),
                layer_bg: Color32::from_rgb(0x23, 0x25, 0x2A),
                card_bg: Color32::from_rgb(0x2C, 0x2E, 0x34),
                card_solid: Color32::from_rgb(0x2C, 0x2E, 0x34),
                subtle_bg: Color32::from_rgb(0x26, 0x28, 0x2E),
                subtle_hover: Color32::from_rgb(0x34, 0x37, 0x40),
                control_bg: Color32::from_rgb(0x24, 0x26, 0x2C),
                stroke: Color32::from_rgb(0x3C, 0x40, 0x4A),
                stroke_strong: Color32::from_rgb(0x52, 0x57, 0x64),
                divider: Color32::from_rgb(0x35, 0x38, 0x42),
                text: Color32::from_rgb(0xF5, 0xF7, 0xFA),
                text_secondary: Color32::from_rgb(0xB8, 0xC0, 0xCE),
                text_tertiary: Color32::from_rgb(0x8A, 0x92, 0xA2),
                accent,
                accent_text,
                accent_soft,
                success: Color32::from_rgb(0x6C, 0xCB, 0x5F),
                success_bg: Color32::from_rgb(0x1E, 0x38, 0x24),
                danger: Color32::from_rgb(0xFF, 0x99, 0xA4),
                danger_bg: Color32::from_rgb(0x44, 0x24, 0x28),
                warning: Color32::from_rgb(0xFC, 0xE1, 0x00),
                warning_bg: Color32::from_rgb(0x43, 0x35, 0x19),
            }
        } else {
            Self {
                dark: false,
                shell_bg: Color32::from_rgb(0xEE, 0xF2, 0xF7),
                layer_bg: Color32::from_rgb(0xF5, 0xF7, 0xFA),
                card_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                card_solid: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                subtle_bg: Color32::from_rgb(0xEC, 0xF0, 0xF5),
                subtle_hover: Color32::from_rgb(0xE3, 0xE8, 0xF0),
                control_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                stroke: Color32::from_rgb(0xDA, 0xDF, 0xE8),
                stroke_strong: Color32::from_rgb(0xBC, 0xC5, 0xD3),
                divider: Color32::from_rgb(0xDC, 0xE1, 0xEA),
                text: Color32::from_rgb(0x1A, 0x1D, 0x24),
                text_secondary: Color32::from_rgb(0x5A, 0x62, 0x70),
                text_tertiary: Color32::from_rgb(0x88, 0x91, 0xA0),
                accent,
                accent_text,
                accent_soft,
                success: Color32::from_rgb(0x0F, 0x7B, 0x0F),
                success_bg: Color32::from_rgb(0xDF, 0xF6, 0xDD),
                danger: Color32::from_rgb(0xC4, 0x2B, 0x1C),
                danger_bg: Color32::from_rgb(0xFD, 0xE7, 0xE9),
                warning: Color32::from_rgb(0x9D, 0x5D, 0x00),
                warning_bg: Color32::from_rgb(0xFF, 0xF4, 0xCE),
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
            FontId::new(13.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(12.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(15.5, FontFamily::Proportional),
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
        visuals.window_fill = self.card_solid;
        visuals.window_stroke = Stroke::new(1.0_f32, self.stroke_strong);
        visuals.extreme_bg_color = self.control_bg;
        // IMPORTANT: Do NOT set override_text_color, otherwise egui forces placeholder/hint text to full black!
        visuals.override_text_color = None;
        visuals.selection.bg_fill = self.accent_soft;
        visuals.selection.stroke = Stroke::new(1.0_f32, self.accent);

        visuals.widgets.noninteractive.bg_fill = self.shell_bg;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.divider);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, self.text);
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(4);

        visuals.widgets.inactive.bg_fill = self.control_bg;
        visuals.widgets.inactive.weak_bg_fill = self.control_bg;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, self.stroke_strong);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, self.text);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(4);

        visuals.widgets.hovered.bg_fill = self.subtle_hover;
        visuals.widgets.hovered.weak_bg_fill = self.subtle_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.stroke_strong);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, self.text);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(4);

        visuals.widgets.active.bg_fill = self.accent_soft;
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
            Color32::from_rgb(16, 20, 26)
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
        (Color32::from_rgb(0x00, 0x67, 0xC0), Color32::WHITE)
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

/// Generates a crisp 32x32 RGBA app icon (QuickIP blue rounded square with swap arrows)
/// so Windows titlebar & taskbar show QuickIP's icon instead of eframe's default `e`.
pub fn build_app_icon() -> egui::IconData {
    const S: usize = 32;
    let mut rgba = vec![0u8; S * S * 4];
    let (ar, ag, ab) = system_accent_rgb().unwrap_or((0x00, 0x67, 0xC0));

    for y in 0..S {
        for x in 0..S {
            // Rounded square SDF (radius 7)
            let fx = x as f32 - 15.5;
            let fy = y as f32 - 15.5;
            let qx = fx.abs() - 8.5;
            let qy = fy.abs() - 8.5;
            let dist = (qx.max(0.0).hypot(qy.max(0.0))) + qx.max(qy).min(0.0) - 6.5;
            let idx = (y * S + x) * 4;
            if dist <= 0.0 {
                // Two-way swap arrows in white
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

/// Standard WinUI 3 `SettingsCard` container with crisp border and subtle bottom elevation edge.
pub fn settings_card<R>(
    ui: &mut Ui,
    palette: &WinUiPalette,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    let resp = Frame::new()
        .fill(palette.card_bg)
        .stroke(Stroke::new(1.0_f32, palette.stroke))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(16))
        .show(ui, add_contents);

    // Subtle WinUI 3 bottom elevation hairline
    let r = resp.response.rect;
    ui.painter().line_segment(
        [pos2(r.left() + 8.0, r.bottom()), pos2(r.right() - 8.0, r.bottom())],
        Stroke::new(1.0_f32, palette.stroke_strong),
    );
    resp
}

/// Compact fixed-height WinUI 3 status badge (never stretches vertically inside toolbars!).
pub fn compact_badge(ui: &mut Ui, text: &str, bg: Color32, fg: Color32) {
    let galley = ui.painter().layout_no_wrap(
        text.to_string(),
        FontId::new(12.0, FontFamily::Proportional),
        fg,
    );
    let pad = vec2(9.0, 3.0);
    let size = galley.size() + pad * 2.0;
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, size.y * 0.5, bg);
    ui.painter().galley(rect.min + pad, galley, fg);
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
        Stroke::new(1.0_f32, palette.stroke_strong)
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

/// WinUI 3 Pivot/tab button with a bottom accent underline when selected.
pub fn winui_pivot_tab(ui: &mut Ui, palette: &WinUiPalette, selected: bool, label: &str) -> bool {
    let fg = if selected {
        palette.text
    } else {
        palette.text_secondary
    };
    let mut text = egui::RichText::new(label).size(13.5).color(fg);
    if selected {
        text = text.strong();
    }
    let resp = ui.add(
        egui::Button::new(text)
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(4))
            .min_size(vec2(0.0, 32.0)),
    );
    if selected {
        let r = resp.rect;
        ui.painter().rect_filled(
            egui::Rect::from_min_max(
                pos2(r.left() + 8.0, r.bottom() - 2.5_f32),
                pos2(r.right() - 8.0, r.bottom()),
            ),
            1.5_f32,
            palette.accent,
        );
    }
    resp.clicked()
}
