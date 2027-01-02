//! Official Microsoft WinUI 3 / Fluent 2 Design Tokens with Native Windows 11 DWM Backdrops.
//!
//! - Unified concentric corner radii: `RADIUS_SURFACE = 12`, `RADIUS_CONTROL = 8`, `RADIUS_INNER = 6`.
//! - Supports 3 clean appearance modes: Solid (`DWMSBT_NONE`), Mica (`DWMSBT_MAINWINDOW`),
//!   and Acrylic (`DWMSBT_TRANSIENTWINDOW`), with high-contrast control borders on both Light & Dark backdrops.

use crate::model::WindowMaterial;
use crate::platform::system::system_accent_rgb;
use egui::{
    vec2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
};

/// Outer cards, expanders, content grid, dialogs, and tray flyout.
pub const RADIUS_SURFACE: u8 = 12;
/// Interactive controls: buttons, text inputs, combo boxes, nav items, profile rows, segmented tracks.
pub const RADIUS_CONTROL: u8 = 8;
/// Inner pills inside segmented controls and compact icon buttons.
pub const RADIUS_INNER: u8 = 6;

#[derive(Debug, Clone, Copy)]
pub struct WinUiTokens {
    pub dark: bool,
    pub translucent: bool,
    pub shell_bg: Color32,
    pub layer_bg: Color32,
    pub card_bg: Color32,
    pub card_secondary_bg: Color32,
    pub footer_bg: Color32,
    pub dialog_bg: Color32,
    pub dialog_footer_bg: Color32,
    pub track_bg: Color32,
    pub input_bg: Color32,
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
    pub smoke: Color32,
}

impl WinUiTokens {
    pub fn from_appearance(
        dark: bool,
        material: WindowMaterial,
        backdrop_applied: bool,
    ) -> Self {
        let (accent, accent_text) = resolve_accent(dark);
        let accent_soft = Color32::from_rgba_unmultiplied(
            accent.r(),
            accent.g(),
            accent.b(),
            if dark { 44 } else { 30 },
        );

        let translucent = backdrop_applied && material != WindowMaterial::Solid;

        if !translucent {
            if dark {
                Self {
                    dark: true,
                    translucent: false,
                    shell_bg: Color32::from_rgb(0x20, 0x20, 0x20),
                    layer_bg: Color32::from_rgb(0x27, 0x27, 0x27),
                    card_bg: Color32::from_rgb(0x2D, 0x2D, 0x2D),
                    card_secondary_bg: Color32::from_rgb(0x25, 0x25, 0x25),
                    footer_bg: Color32::from_rgb(0x20, 0x20, 0x20),
                    dialog_bg: Color32::from_rgb(0x2D, 0x2D, 0x2D),
                    dialog_footer_bg: Color32::from_rgb(0x20, 0x20, 0x20),
                    track_bg: Color32::from_rgb(0x1C, 0x1C, 0x1C),
                    input_bg: Color32::from_rgb(0x24, 0x24, 0x24),
                    control_bg: Color32::from_rgb(0x34, 0x34, 0x34),
                    control_hover: Color32::from_rgb(0x3D, 0x3D, 0x3D),
                    subtle_hover: Color32::from_rgb(0x2C, 0x2C, 0x2C),
                    subtle_active: Color32::from_rgb(0x35, 0x35, 0x35),
                    card_stroke: Color32::from_rgb(0x3A, 0x3A, 0x3A),
                    control_stroke: Color32::from_rgb(0x4A, 0x4A, 0x4A),
                    control_bottom_stroke: Color32::from_rgb(0x5A, 0x5A, 0x5A),
                    divider: Color32::from_rgb(0x36, 0x36, 0x36),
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
                    smoke: Color32::from_black_alpha(145),
                }
            } else {
                Self {
                    dark: false,
                    translucent: false,
                    shell_bg: Color32::from_rgb(0xF3, 0xF3, 0xF3),
                    layer_bg: Color32::from_rgb(0xF9, 0xF9, 0xF9),
                    card_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                    card_secondary_bg: Color32::from_rgb(0xF5, 0xF7, 0xFA),
                    footer_bg: Color32::from_rgb(0xF3, 0xF4, 0xF6),
                    dialog_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                    dialog_footer_bg: Color32::from_rgb(0xF3, 0xF3, 0xF3),
                    track_bg: Color32::from_rgb(0xEB, 0xEE, 0xF3),
                    input_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                    control_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                    control_hover: Color32::from_rgb(0xF4, 0xF6, 0xFA),
                    subtle_hover: Color32::from_rgb(0xE9, 0xEC, 0xF2),
                    subtle_active: Color32::from_rgb(0xE3, 0xE8, 0xF0),
                    card_stroke: Color32::from_rgb(0xDC, 0xE0, 0xE8),
                    control_stroke: Color32::from_rgb(0xC6, 0xCC, 0xD6),
                    control_bottom_stroke: Color32::from_rgb(0xA6, 0xAE, 0xBC),
                    divider: Color32::from_rgb(0xE2, 0xE5, 0xEC),
                    text: Color32::from_rgb(0x18, 0x1B, 0x22),
                    text_secondary: Color32::from_rgb(0x52, 0x58, 0x66),
                    text_tertiary: Color32::from_rgb(0x84, 0x8A, 0x96),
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
                    smoke: Color32::from_black_alpha(90),
                }
            }
        } else if dark {
            let (shell_bg, layer_bg, card_bg, card_secondary_bg, footer_bg) = match material {
                WindowMaterial::Mica => (
                    Color32::TRANSPARENT,
                    Color32::from_rgba_unmultiplied(255, 255, 255, 10),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 18),
                    Color32::from_rgba_unmultiplied(0, 0, 0, 48),
                    Color32::from_rgba_unmultiplied(16, 18, 24, 96),
                ),
                WindowMaterial::Acrylic | WindowMaterial::Solid => (
                    Color32::from_rgba_unmultiplied(20, 24, 32, 46),
                    Color32::from_rgba_unmultiplied(28, 32, 42, 92),
                    Color32::from_rgba_unmultiplied(38, 44, 56, 128),
                    Color32::from_rgba_unmultiplied(14, 18, 26, 86),
                    Color32::from_rgba_unmultiplied(18, 22, 30, 140),
                ),
            };

            Self {
                dark: true,
                translucent: true,
                shell_bg,
                layer_bg,
                card_bg,
                card_secondary_bg,
                footer_bg,
                dialog_bg: Color32::from_rgb(0x2B, 0x2D, 0x33),
                dialog_footer_bg: Color32::from_rgb(0x20, 0x22, 0x27),
                track_bg: Color32::from_rgba_unmultiplied(0, 0, 0, 74),
                input_bg: Color32::from_rgba_unmultiplied(14, 18, 26, 152),
                control_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 24),
                control_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 36),
                subtle_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 18),
                subtle_active: Color32::from_rgba_unmultiplied(255, 255, 255, 30),
                card_stroke: Color32::from_rgba_unmultiplied(255, 255, 255, 30),
                control_stroke: Color32::from_rgba_unmultiplied(255, 255, 255, 52),
                control_bottom_stroke: Color32::from_rgba_unmultiplied(255, 255, 255, 78),
                divider: Color32::from_rgba_unmultiplied(255, 255, 255, 28),
                text: Color32::from_rgb(0xF4, 0xF6, 0xFA),
                text_secondary: Color32::from_rgb(0xC2, 0xC8, 0xD6),
                text_tertiary: Color32::from_rgb(0x8C, 0x92, 0xA0),
                accent,
                accent_text,
                accent_soft,
                success: Color32::from_rgb(0x6C, 0xCB, 0x5F),
                success_bg: Color32::from_rgba_unmultiplied(35, 58, 35, 228),
                warning: Color32::from_rgb(0xFC, 0xE1, 0x00),
                warning_bg: Color32::from_rgba_unmultiplied(67, 53, 25, 234),
                danger: Color32::from_rgb(0xFF, 0x99, 0xA4),
                danger_bg: Color32::from_rgba_unmultiplied(68, 39, 38, 234),
                info: Color32::from_rgb(0x60, 0xCD, 0xFF),
                info_bg: Color32::from_rgba_unmultiplied(29, 53, 72, 230),
                smoke: Color32::from_black_alpha(150),
            }
        } else {
            let (shell_bg, layer_bg, card_bg, card_secondary_bg, footer_bg) = match material {
                WindowMaterial::Mica => (
                    Color32::TRANSPARENT,
                    Color32::from_rgba_unmultiplied(255, 255, 255, 148),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 226),
                    Color32::from_rgba_unmultiplied(240, 244, 250, 200),
                    Color32::from_rgba_unmultiplied(246, 249, 254, 224),
                ),
                WindowMaterial::Acrylic | WindowMaterial::Solid => (
                    Color32::from_rgba_unmultiplied(246, 249, 254, 52),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 132),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 214),
                    Color32::from_rgba_unmultiplied(238, 243, 250, 192),
                    Color32::from_rgba_unmultiplied(245, 248, 253, 216),
                ),
            };

            Self {
                dark: false,
                translucent: true,
                shell_bg,
                layer_bg,
                card_bg,
                card_secondary_bg,
                footer_bg,
                dialog_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                dialog_footer_bg: Color32::from_rgb(0xF3, 0xF4, 0xF7),
                track_bg: Color32::from_rgba_unmultiplied(15, 23, 42, 24),
                input_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 248),
                control_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 236),
                control_hover: Color32::from_rgba_unmultiplied(242, 246, 252, 248),
                subtle_hover: Color32::from_rgba_unmultiplied(15, 23, 42, 18),
                subtle_active: Color32::from_rgba_unmultiplied(255, 255, 255, 196),
                card_stroke: Color32::from_rgba_unmultiplied(15, 23, 42, 38),
                control_stroke: Color32::from_rgba_unmultiplied(15, 23, 42, 62),
                control_bottom_stroke: Color32::from_rgba_unmultiplied(15, 23, 42, 92),
                divider: Color32::from_rgba_unmultiplied(15, 23, 42, 28),
                text: Color32::from_rgb(0x14, 0x18, 0x20),
                text_secondary: Color32::from_rgb(0x47, 0x51, 0x63),
                text_tertiary: Color32::from_rgb(0x74, 0x7D, 0x8C),
                accent,
                accent_text,
                accent_soft,
                success: Color32::from_rgb(0x0F, 0x7B, 0x0F),
                success_bg: Color32::from_rgba_unmultiplied(223, 246, 221, 240),
                warning: Color32::from_rgb(0x9D, 0x5D, 0x00),
                warning_bg: Color32::from_rgba_unmultiplied(255, 244, 206, 242),
                danger: Color32::from_rgb(0xC4, 0x2B, 0x1C),
                danger_bg: Color32::from_rgba_unmultiplied(253, 231, 233, 242),
                info: Color32::from_rgb(0x00, 0x5F, 0xB8),
                info_bg: Color32::from_rgba_unmultiplied(235, 243, 252, 240),
                smoke: Color32::from_black_alpha(95),
            }
        }
    }

    /// Returns the OpenGL framebuffer clear color:
    /// - `[0, 0, 0, 0]` when a real translucent Windows 11 DWM backdrop is active
    /// - Opaque `shell_bg` RGBA when in Solid or fallback mode.
    pub fn clear_color_rgba(&self) -> [f32; 4] {
        if self.translucent {
            [0.0, 0.0, 0.0, 0.0]
        } else {
            [
                self.shell_bg.r() as f32 / 255.0,
                self.shell_bg.g() as f32 / 255.0,
                self.shell_bg.b() as f32 / 255.0,
                1.0,
            ]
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
        // ComboBox popups & tooltips use solid dialog_bg for crisp legibility over any desktop wallpaper.
        visuals.window_fill = self.dialog_bg;
        visuals.window_stroke = Stroke::new(1.0_f32, self.control_stroke);
        visuals.extreme_bg_color = self.input_bg;
        // Never set override_text_color: keeps TextEdit hint_text readable in tertiary grey.
        visuals.override_text_color = None;
        visuals.selection.bg_fill = self.accent_soft;
        visuals.selection.stroke = Stroke::new(1.0_f32, self.accent);

        let ctrl_r = CornerRadius::same(RADIUS_CONTROL);

        visuals.widgets.noninteractive.bg_fill = self.shell_bg;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.divider);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, self.text);
        visuals.widgets.noninteractive.corner_radius = ctrl_r;

        visuals.widgets.inactive.bg_fill = self.control_bg;
        visuals.widgets.inactive.weak_bg_fill = self.control_bg;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, self.control_stroke);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, self.text);
        visuals.widgets.inactive.corner_radius = ctrl_r;

        visuals.widgets.hovered.bg_fill = self.control_hover;
        visuals.widgets.hovered.weak_bg_fill = self.control_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.control_bottom_stroke);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, self.text);
        visuals.widgets.hovered.corner_radius = ctrl_r;

        visuals.widgets.active.bg_fill = self.subtle_active;
        visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, self.accent);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, self.text);
        visuals.widgets.active.corner_radius = ctrl_r;

        visuals.widgets.open.bg_fill = self.control_bg;
        visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, self.accent);
        visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, self.text);
        visuals.widgets.open.corner_radius = ctrl_r;
        visuals.window_corner_radius = CornerRadius::same(RADIUS_SURFACE);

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

fn sample_cubic_bezier(p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), p3: (f32, f32), steps: usize) -> Vec<(f32, f32)> {
    let mut pts = Vec::with_capacity(steps.saturating_sub(1));
    for i in 1..steps {
        let t = i as f32 / steps as f32;
        let u = 1.0 - t;
        let x = u * u * u * p0.0
            + 3.0 * u * u * t * p1.0
            + 3.0 * u * t * t * p2.0
            + t * t * t * p3.0;
        let y = u * u * u * p0.1
            + 3.0 * u * u * t * p1.1
            + 3.0 * u * t * t * p2.1
            + t * t * t * p3.1;
        pts.push((x, y));
    }
    pts
}

fn minimal_c_wing_polygons(size: usize, scale: f32) -> (Vec<(f32, f32)>, Vec<(f32, f32)>) {
    let k = size as f32 / 256.0;
    let map_pt = |(x, y): (f32, f32)| -> (f32, f32) {
        (
            (128.0 + (x - 128.0) * scale) * k,
            (128.0 + (y - 128.0) * scale) * k,
        )
    };

    let mut upper = vec![
        (44.0, 102.0),
        (156.0, 64.0),
        (142.0, 36.0),
        (220.0, 74.0),
        (166.0, 134.0),
        (164.0, 104.0),
        (56.0, 126.0),
    ];
    upper.extend(sample_cubic_bezier(
        (56.0, 126.0),
        (40.0, 129.0),
        (31.0, 107.0),
        (44.0, 102.0),
        16,
    ));

    let mut lower = vec![
        (212.0, 154.0),
        (100.0, 192.0),
        (114.0, 220.0),
        (36.0, 182.0),
        (90.0, 122.0),
        (92.0, 152.0),
        (200.0, 130.0),
    ];
    lower.extend(sample_cubic_bezier(
        (200.0, 130.0),
        (216.0, 127.0),
        (225.0, 149.0),
        (212.0, 154.0),
        16,
    ));

    (
        upper.into_iter().map(map_pt).collect(),
        lower.into_iter().map(map_pt).collect(),
    )
}

fn point_in_polygon(px: f32, py: f32, poly: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let n = poly.len();
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        let intersects = ((yi > py) != (yj > py))
            && (px < (xj - xi) * (py - yi) / (yj - yi) + xi);
        if intersects {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn lerp_rgb(a: (u8, u8, u8), b: (u8, u8, u8), t: f32) -> (f32, f32, f32) {
    let t = t.clamp(0.0, 1.0);
    (
        a.0 as f32 + (b.0 as f32 - a.0 as f32) * t,
        a.1 as f32 + (b.1 as f32 - a.1 as f32) * t,
        a.2 as f32 + (b.2 as f32 - a.2 as f32) * t,
    )
}

/// Renders QuickIP's approved Minimal C (Dual Swap Wings) icon on a transparent canvas
/// using 4x4 supersampled anti-aliasing. Shared by both the runtime window icon and 4-state tray icons.
pub fn render_minimal_swap_wings_rgba(
    size: usize,
    scale: f32,
    upper_light: (u8, u8, u8),
    upper_dark: (u8, u8, u8),
    lower_start: (u8, u8, u8),
    lower_mid: (u8, u8, u8),
    lower_end: (u8, u8, u8),
) -> Vec<u8> {
    let (upper_poly, lower_poly) = minimal_c_wing_polygons(size, scale);
    let mut rgba = vec![0u8; size * size * 4];
    let k = size as f32 / 256.0;

    let (ux0, uy0) = (44.0 * k, 48.0 * k);
    let (udx, udy) = ((210.0 - 44.0) * k, (128.0 - 48.0) * k);
    let udenom = (udx * udx + udy * udy).max(1.0);

    let (lx0, ly0) = (28.0 * k, 24.0 * k);
    let (ldx, ldy) = ((228.0 - 28.0) * k, (232.0 - 24.0) * k);
    let ldenom = (ldx * ldx + ldy * ldy).max(1.0);

    const SS: usize = 4;
    const INV_SAMPLES: f32 = 1.0 / (SS * SS) as f32;

    for y in 0..size {
        for x in 0..size {
            let mut acc_r = 0.0f32;
            let mut acc_g = 0.0f32;
            let mut acc_b = 0.0f32;
            let mut acc_a = 0.0f32;

            for sy in 0..SS {
                let py = y as f32 + (sy as f32 + 0.5) / SS as f32;
                for sx in 0..SS {
                    let px = x as f32 + (sx as f32 + 0.5) / SS as f32;
                    if point_in_polygon(px, py, &upper_poly) {
                        let t = ((px - ux0) * udx + (py - uy0) * udy) / udenom;
                        let (r, g, b) = lerp_rgb(upper_light, upper_dark, t);
                        acc_r += r;
                        acc_g += g;
                        acc_b += b;
                        acc_a += 1.0;
                    } else if point_in_polygon(px, py, &lower_poly) {
                        let t = ((px - lx0) * ldx + (py - ly0) * ldy) / ldenom;
                        let (r, g, b) = if t <= 0.52 {
                            lerp_rgb(lower_start, lower_mid, t / 0.52)
                        } else {
                            lerp_rgb(lower_mid, lower_end, (t - 0.52) / 0.48)
                        };
                        acc_r += r;
                        acc_g += g;
                        acc_b += b;
                        acc_a += 1.0;
                    }
                }
            }

            if acc_a > 0.0 {
                let idx = (y * size + x) * 4;
                rgba[idx] = (acc_r / acc_a).round().clamp(0.0, 255.0) as u8;
                rgba[idx + 1] = (acc_g / acc_a).round().clamp(0.0, 255.0) as u8;
                rgba[idx + 2] = (acc_b / acc_a).round().clamp(0.0, 255.0) as u8;
                rgba[idx + 3] = (acc_a * INV_SAMPLES * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    rgba
}

/// Generates a crisp 64x64 transparent-background RGBA app icon matching Minimal C (Dual Swap Wings).
pub fn build_app_icon() -> egui::IconData {
    const S: usize = 64;
    let rgba = render_minimal_swap_wings_rgba(
        S,
        0.72,
        (0x5E, 0xE2, 0xFF),
        (0x1C, 0xB8, 0xF2),
        (0x3A, 0xD4, 0xFA),
        (0x0E, 0x86, 0xE8),
        (0x00, 0x58, 0xB8),
    );
    egui::IconData {
        rgba,
        width: S as u32,
        height: S as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_material_alpha_and_clear_color_invariants() {
        // Solid and fallback modes MUST always be 100% opaque
        let solid_dark = WinUiTokens::from_appearance(true, WindowMaterial::Solid, true);
        assert!(!solid_dark.translucent);
        assert_eq!(solid_dark.shell_bg.a(), 255);
        assert_eq!(solid_dark.clear_color_rgba()[3], 1.0);

        let fallback = WinUiTokens::from_appearance(true, WindowMaterial::Mica, false);
        assert!(!fallback.translucent);
        assert_eq!(fallback.shell_bg.a(), 255);
        assert_eq!(fallback.clear_color_rgba()[3], 1.0);

        // Live Mica must have 0-alpha shell, low-alpha Argus layer, and transparent clear_color
        let mica_dark = WinUiTokens::from_appearance(true, WindowMaterial::Mica, true);
        assert!(mica_dark.translucent);
        assert_eq!(mica_dark.shell_bg.a(), 0);
        assert!(mica_dark.layer_bg.a() <= 16);
        assert_eq!(mica_dark.clear_color_rgba(), [0.0, 0.0, 0.0, 0.0]);

        // Light Acrylic must keep clearly visible control borders and opaque dialog fill
        let acrylic_light = WinUiTokens::from_appearance(false, WindowMaterial::Acrylic, true);
        assert!(acrylic_light.translucent);
        assert!(acrylic_light.control_stroke.a() >= 55);
        assert_eq!(acrylic_light.dialog_bg.a(), 255);
    }

    #[test]
    fn test_minimal_c_app_icon_transparent_margins() {
        let icon = build_app_icon();
        assert_eq!(icon.width, 64);
        assert_eq!(icon.height, 64);
        assert_eq!(icon.rgba.len(), 64 * 64 * 4);
        // Corners must be 100% transparent (freeform non-full-bleed Windows 11 icon)
        assert_eq!(icon.rgba[3], 0);
        assert_eq!(icon.rgba[(63 * 4) + 3], 0);
        assert_eq!(icon.rgba[(63 * 64 * 4) + 3], 0);
        assert_eq!(icon.rgba[((63 * 64 + 63) * 4) + 3], 0);
        // Centered swap wings must have opaque pixels
        let opaque_pixels = icon.rgba.chunks_exact(4).filter(|p| p[3] > 200).count();
        assert!(opaque_pixels > 400 && opaque_pixels < 2600);
    }
}
