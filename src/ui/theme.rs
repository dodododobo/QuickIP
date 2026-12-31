//! Exact QuickIP v1.1 Light & Dark palette and shared widgets.

use egui::{
    pos2, vec2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Frame, Margin,
    Sense, Stroke, Ui,
};

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub canvas: Color32,
    pub surface: Color32,
    pub ink: Color32,
    pub blue: Color32,
    pub accent: Color32,
    pub outline: Color32,
    pub line: Color32,
    pub muted: Color32,
    pub secondary: Color32,
    pub field: Color32,
    pub hover: Color32,
    pub active: Color32,
    pub panel_fill: Color32,
    pub danger: Color32,
    pub online: Color32,
    pub online_fill: Color32,
}

impl Palette {
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                dark: true,
                canvas: Color32::from_rgb(0x10, 0x15, 0x1F),
                surface: Color32::from_rgb(0x1A, 0x22, 0x30),
                ink: Color32::from_rgb(0xF1, 0xF5, 0xFC),
                blue: Color32::from_rgb(0x91, 0xB8, 0xFF),
                accent: Color32::from_rgb(0x2A, 0x61, 0xDE),
                outline: Color32::from_rgb(0x42, 0x50, 0x66),
                line: Color32::from_rgb(0x30, 0x3D, 0x50),
                muted: Color32::from_rgb(0xAF, 0xBD, 0xD2),
                secondary: Color32::from_rgb(0xC8, 0xD4, 0xE9),
                field: Color32::from_rgb(0x12, 0x1A, 0x26),
                hover: Color32::from_rgb(0x26, 0x35, 0x4C),
                active: Color32::from_rgb(0x24, 0x3C, 0x60),
                panel_fill: Color32::from_rgb(0x11, 0x1A, 0x28),
                danger: Color32::from_rgb(0xFF, 0x9D, 0x9D),
                online: Color32::from_rgb(0x64, 0xE6, 0xBA),
                online_fill: Color32::from_rgb(0x17, 0x3B, 0x35),
            }
        } else {
            Self {
                dark: false,
                canvas: Color32::from_rgb(0xF4, 0xF6, 0xFA),
                surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                ink: Color32::from_rgb(0x17, 0x25, 0x3B),
                blue: Color32::from_rgb(0x20, 0x5B, 0xE7),
                accent: Color32::from_rgb(0x20, 0x5B, 0xE7),
                outline: Color32::from_rgb(0xD7, 0xDE, 0xEA),
                line: Color32::from_rgb(0xDF, 0xE5, 0xEF),
                muted: Color32::from_rgb(0x58, 0x6A, 0x82),
                secondary: Color32::from_rgb(0x44, 0x58, 0x72),
                field: Color32::from_rgb(0xFB, 0xFC, 0xFE),
                hover: Color32::from_rgb(0xF4, 0xF7, 0xFA),
                active: Color32::from_rgb(0xEA, 0xF1, 0xFF),
                panel_fill: Color32::from_rgb(0xEF, 0xF3, 0xF8),
                danger: Color32::from_rgb(0xA7, 0x3B, 0x40),
                online: Color32::from_rgb(0x11, 0x75, 0x53),
                online_fill: Color32::from_rgb(0xDC, 0xF5, 0xEA),
            }
        }
    }

    pub fn apply_to_egui(&self, ctx: &egui::Context) {
        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = vec2(8.0, 7.0);
        style.spacing.button_padding = vec2(12.0, 6.0);
        style.spacing.interact_size.y = 32.0;

        let mut visuals = if self.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        visuals.panel_fill = self.canvas;
        visuals.window_fill = self.surface;
        visuals.window_stroke = Stroke::new(1.0_f32, self.line);
        visuals.extreme_bg_color = self.field;
        visuals.override_text_color = Some(self.ink);
        visuals.selection.bg_fill = self.active;
        visuals.selection.stroke = Stroke::new(1.0_f32, self.blue);

        visuals.widgets.noninteractive.bg_fill = self.surface;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.line);
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(7);

        visuals.widgets.inactive.bg_fill = self.surface;
        visuals.widgets.inactive.weak_bg_fill = self.surface;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, self.outline);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(7);

        visuals.widgets.hovered.bg_fill = self.hover;
        visuals.widgets.hovered.weak_bg_fill = self.hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.outline);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(7);

        visuals.widgets.active.bg_fill = self.active;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, self.blue);
        visuals.widgets.active.corner_radius = CornerRadius::same(7);
        visuals.window_corner_radius = CornerRadius::same(12);

        style.visuals = visuals;
        ctx.set_style(style);
    }
}

/// Loads Windows Microsoft YaHei UI / Segoe UI / Consolas fonts matching QuickIP v1.1.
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

    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
        fonts
            .font_data
            .insert("segoe_ui".to_owned(), FontData::from_owned(bytes).into());
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "segoe_ui".to_owned());
    }

    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\consola.ttf") {
        fonts
            .font_data
            .insert("consolas".to_owned(), FontData::from_owned(bytes).into());
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "consolas".to_owned());
    }

    ctx.set_fonts(fonts);
}

/// Paints the exact QuickIP v1.1 rounded blue badge with two-way swap arrows.
pub fn paint_quickip_logo(ui: &mut Ui, palette: &Palette, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let rounding = (size * 0.26).round();
    ui.painter().rect_filled(rect, rounding, palette.accent);

    let s = size / 34.0;
    let pt = |x: f32, y: f32| pos2(rect.left() + x * s, rect.top() + y * s);
    let stroke = Stroke::new((2.1 * s).max(1.4), Color32::WHITE);

    // Top arrow: M 7,13 H 26 L 20,7
    ui.painter().line_segment([pt(7.0, 13.0), pt(26.0, 13.0)], stroke);
    ui.painter().line_segment([pt(26.0, 13.0), pt(20.0, 7.0)], stroke);
    // Bottom arrow: M 27,21 H 8 L 14,27
    ui.painter().line_segment([pt(27.0, 21.0), pt(8.0, 21.0)], stroke);
    ui.painter().line_segment([pt(8.0, 21.0), pt(14.0, 27.0)], stroke);
}

/// White/dark elevated card matching v1.1 `<Border Style="{StaticResource Panel}">`.
pub fn v1_panel<R>(
    ui: &mut Ui,
    palette: &Palette,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0_f32, palette.line))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(18, 16))
        .show(ui, add_contents)
}

/// Segmented radio button group matching v1.1 `PanelFill` pill switch.
pub fn segmented_option(
    ui: &mut Ui,
    palette: &Palette,
    selected: bool,
    label: &str,
) -> bool {
    let fill = if selected {
        palette.surface
    } else {
        Color32::TRANSPARENT
    };
    let text_color = if selected {
        palette.blue
    } else {
        palette.secondary
    };
    let stroke = if selected {
        Stroke::new(1.0_f32, palette.line)
    } else {
        Stroke::NONE
    };
    let btn = egui::Button::new(egui::RichText::new(label).size(13.0).color(text_color))
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(6));
    ui.add(btn).clicked()
}
