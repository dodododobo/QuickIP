//! Standard Microsoft WinUI 3 Control Primitives for QuickIP.
//!
//! Provides authentic Fluent 2 controls matching the approved Architecture A review draft:
//! - `NavigationView` items & collapsible hamburger toggle
//! - `SettingsCard` & `SettingsExpander`
//! - `ToggleSwitch` (40x20 capsule switch)
//! - `InfoBar` (inline feedback & caution banner)
//! - `ContentDialog` (smoke backdrop + centered WinUI 3 footer dialog)
//! - `CommandBar` buttons, `Pivot` tabs, `SegmentedControl`, `Badge`, and `ProfileRow`.

pub mod icons;

use crate::ui::tokens::{WinUiTokens, RADIUS_CONTROL, RADIUS_INNER, RADIUS_SURFACE};
use crate::ui::view_model::InfoBarSeverity;
use egui::{
    pos2, vec2, Align, Color32, CornerRadius, FontFamily, FontId, Frame, Id, Layout, Margin,
    Order, Rect, RichText, Sense, Stroke, StrokeKind, Ui,
};
pub use icons::{draw_fluent_icon_in_rect, paint_fluent_icon, FluentIcon};

/// Paints QuickIP's Minimal C (Dual Swap Wings) icon directly on a transparent canvas using a gradient mesh.
pub fn paint_brand_badge(ui: &mut Ui, tokens: &WinUiTokens, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let scale = 0.88_f32;
    let k = size / 256.0;
    let pt = |x: f32, y: f32| {
        pos2(
            rect.left() + (128.0 + (x - 128.0) * scale) * k,
            rect.top() + (128.0 + (y - 128.0) * scale) * k,
        )
    };

    let upper_c = if tokens.dark {
        Color32::from_rgb(0x42, 0xD8, 0xFC)
    } else {
        Color32::from_rgb(0x1E, 0xBD, 0xF4)
    };
    let upper_tip_c = if tokens.dark {
        Color32::from_rgb(0x70, 0xE6, 0xFF)
    } else {
        Color32::from_rgb(0x38, 0xCF, 0xFA)
    };
    let lower_tail_c = Color32::from_rgb(0x16, 0x98, 0xEC);
    let lower_tip_c = Color32::from_rgb(0x00, 0x58, 0xB8);

    let add_wing = |mesh: &mut egui::epaint::Mesh,
                    mirror: bool,
                    tail_col: Color32,
                    tip_col: Color32| {
        let m = |x: f32, y: f32| -> egui::Pos2 {
            if mirror {
                pt(256.0 - x, 256.0 - y)
            } else {
                pt(x, y)
            }
        };
        let bez = [
            (56.0, 126.0),
            (46.0, 126.5),
            (38.8, 120.5),
            (37.5, 111.5),
            (40.2, 104.8),
            (44.0, 102.0),
        ];
        let base_idx = mesh.vertices.len() as u32;
        for (bx, by) in bez {
            mesh.colored_vertex(m(bx, by), tail_col);
        }
        let i_p1 = mesh.vertices.len() as u32;
        mesh.colored_vertex(m(156.0, 64.0), tip_col);
        let i_p2 = mesh.vertices.len() as u32;
        mesh.colored_vertex(m(142.0, 36.0), tip_col);
        let i_p3 = mesh.vertices.len() as u32;
        mesh.colored_vertex(m(220.0, 74.0), tip_col);
        let i_p4 = mesh.vertices.len() as u32;
        mesh.colored_vertex(m(166.0, 134.0), tip_col);
        let i_p5 = mesh.vertices.len() as u32;
        mesh.colored_vertex(m(164.0, 104.0), tail_col);

        for k_i in 0..(bez.len() as u32 - 1) {
            mesh.add_triangle(i_p5, base_idx + k_i, base_idx + k_i + 1);
        }
        mesh.add_triangle(i_p5, base_idx + (bez.len() as u32 - 1), i_p1);

        mesh.add_triangle(i_p1, i_p2, i_p3);
        mesh.add_triangle(i_p1, i_p3, i_p5);
        mesh.add_triangle(i_p5, i_p3, i_p4);
    };

    let mut mesh = egui::epaint::Mesh::default();
    add_wing(&mut mesh, true, lower_tail_c, lower_tip_c);
    add_wing(&mut mesh, false, upper_c, upper_tip_c);
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// WinUI 3 NavigationView hamburger toggle button (`32x32`).
pub fn winui_hamburger_btn(ui: &mut Ui, tokens: &WinUiTokens) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(RADIUS_CONTROL),
            tokens.subtle_hover,
        );
    }
    let icon_rect = Rect::from_center_size(rect.center(), vec2(16.0, 16.0));
    draw_fluent_icon_in_rect(ui.painter(), icon_rect, FluentIcon::Hamburger, tokens.text);
    resp.on_hover_text("折叠 / 展开导航栏").clicked()
}

/// WinUI 3 NavigationView left rail item with 3px left accent indicator pill.
pub fn winui_nav_item(
    ui: &mut Ui,
    tokens: &WinUiTokens,
    icon: FluentIcon,
    label: &str,
    selected: bool,
    collapsed: bool,
) -> bool {
    let width = ui.available_width().max(36.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 36.0), Sense::click());

    let fill = if selected {
        tokens.subtle_active
    } else if resp.hovered() {
        tokens.subtle_hover
    } else {
        Color32::TRANSPARENT
    };
    let r = CornerRadius::same(RADIUS_CONTROL);
    ui.painter().rect_filled(rect, r, fill);
    if selected && tokens.translucent {
        ui.painter().rect_stroke(
            rect,
            r,
            Stroke::new(1.0_f32, tokens.card_stroke),
            StrokeKind::Inside,
        );
    }

    if selected {
        ui.painter().rect_filled(
            Rect::from_min_max(
                pos2(rect.left() + 2.0, rect.top() + 9.0),
                pos2(rect.left() + 5.0, rect.bottom() - 9.0),
            ),
            1.5_f32,
            tokens.accent,
        );
    }

    let icon_color = if selected {
        tokens.accent
    } else {
        tokens.text_secondary
    };
    let icon_center = if collapsed {
        rect.center()
    } else {
        pos2(rect.left() + 20.0, rect.center().y)
    };
    draw_fluent_icon_in_rect(
        ui.painter(),
        Rect::from_center_size(icon_center, vec2(16.0, 16.0)),
        icon,
        icon_color,
    );

    if !collapsed {
        let galley = ui.painter().layout_no_wrap(
            label.to_string(),
            FontId::new(13.0, FontFamily::Proportional),
            tokens.text,
        );
        let text_pos = pos2(
            rect.left() + 38.0,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(text_pos, galley, tokens.text);
        resp.clicked()
    } else {
        resp.on_hover_text(label).clicked()
    }
}

/// Subtle CommandBar action button with optional Fluent icon.
pub fn winui_command_btn(
    ui: &mut Ui,
    tokens: &WinUiTokens,
    icon: Option<FluentIcon>,
    label: &str,
    enabled: bool,
    hover: &str,
) -> bool {
    let text_color = if enabled {
        tokens.text
    } else {
        tokens.text_tertiary
    };
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        FontId::new(12.5, FontFamily::Proportional),
        text_color,
    );
    let icon_w = if icon.is_some() { 18.0 } else { 0.0 };
    let total_w = 20.0 + icon_w + galley.size().x;
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(total_w, 30.0), sense);

    if enabled && resp.hovered() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(RADIUS_CONTROL),
            tokens.subtle_hover,
        );
    }

    let mut x = rect.left() + 10.0;
    if let Some(ic) = icon {
        draw_fluent_icon_in_rect(
            ui.painter(),
            Rect::from_center_size(pos2(x + 7.0, rect.center().y), vec2(14.0, 14.0)),
            ic,
            text_color,
        );
        x += 18.0;
    }
    ui.painter().galley(
        pos2(x, rect.center().y - galley.size().y * 0.5),
        galley,
        text_color,
    );

    let resp = if hover.is_empty() {
        resp
    } else {
        resp.on_hover_text(hover)
    };
    enabled && resp.clicked()
}

/// Compact fixed-height WinUI 3 status pill badge (never stretches vertically inside toolbars).
pub fn winui_badge(ui: &mut Ui, text: &str, bg: Color32, fg: Color32) {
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

/// WinUI 3 Surface Card container (`CardBackgroundFillColorDefault` + `CardStrokeColorDefault`).
pub fn winui_surface_card<R>(
    ui: &mut Ui,
    tokens: &WinUiTokens,
    padding: Margin,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    Frame::new()
        .fill(tokens.card_bg)
        .stroke(Stroke::new(1.0_f32, tokens.card_stroke))
        .corner_radius(CornerRadius::same(RADIUS_SURFACE))
        .inner_margin(padding)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui)
        })
}

/// Authentic Microsoft WinUI 3 `SettingsCard` with right-first layout preventing subtitle overlap.
pub fn winui_settings_card<R>(
    ui: &mut Ui,
    tokens: &WinUiTokens,
    icon: Option<FluentIcon>,
    title: &str,
    subtitle: &str,
    badge: Option<(&str, Color32, Color32)>,
    add_right: impl FnOnce(&mut Ui) -> R,
) -> R {
    winui_surface_card(ui, tokens, Margin::symmetric(16, 12), |ui| {
        let row_h = if subtitle.is_empty() { 30.0 } else { 38.0 };
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), row_h),
            Layout::right_to_left(Align::Center),
            |ui| {
                let res = add_right(ui);
                ui.add_space(12.0);
                let left_w = ui.available_width().max(80.0);
                ui.allocate_ui_with_layout(
                    vec2(left_w, row_h),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.set_max_width(left_w);
                        if let Some(ic) = icon {
                            paint_fluent_icon(ui, ic, 16.0, tokens.accent);
                            ui.add_space(6.0);
                        }
                        let text_w = (left_w - if icon.is_some() { 26.0 } else { 0.0 }).max(60.0);
                        ui.vertical(|ui| {
                            ui.set_max_width(text_w);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(title)
                                        .size(13.5)
                                        .strong()
                                        .color(tokens.text),
                                );
                                if let Some((lbl, bg, fg)) = badge {
                                    winui_badge(ui, lbl, bg, fg);
                                }
                            });
                            if !subtitle.is_empty() {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(subtitle)
                                            .size(12.0)
                                            .color(tokens.text_secondary),
                                    )
                                    .wrap(),
                                );
                            }
                        });
                    },
                );
                res
            },
        )
        .inner
    })
    .inner
}

/// Authentic Microsoft WinUI 3 `SettingsExpander` (overlap-proof header + collapsible rounded body).
#[allow(clippy::too_many_arguments)]
pub fn winui_settings_expander(
    ui: &mut Ui,
    tokens: &WinUiTokens,
    icon: Option<FluentIcon>,
    title: &str,
    subtitle: &str,
    expanded: &mut bool,
    add_header_right: impl FnOnce(&mut Ui),
    add_body: impl FnOnce(&mut Ui),
) {
    Frame::new()
        .fill(tokens.card_bg)
        .stroke(Stroke::new(1.0_f32, tokens.card_stroke))
        .corner_radius(CornerRadius::same(RADIUS_SURFACE))
        .inner_margin(Margin::same(0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            // Header band (allocates right controls first so left title/subtitle NEVER overlap!)
            Frame::new()
                .fill(Color32::TRANSPARENT)
                .inner_margin(Margin::symmetric(16, 12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let row_h = if subtitle.is_empty() { 30.0 } else { 38.0 };
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), row_h),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            // Expand/collapse chevron button
                            let (chev_rect, chev_resp) =
                                ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
                            if chev_resp.hovered() {
                                ui.painter().rect_filled(
                                    chev_rect,
                                    CornerRadius::same(RADIUS_INNER),
                                    tokens.subtle_hover,
                                );
                            }
                            draw_fluent_icon_in_rect(
                                ui.painter(),
                                Rect::from_center_size(chev_rect.center(), vec2(12.0, 12.0)),
                                if *expanded {
                                    FluentIcon::ChevronUp
                                } else {
                                    FluentIcon::ChevronDown
                                },
                                tokens.text_secondary,
                            );
                            if chev_resp.clicked() {
                                *expanded = !*expanded;
                            }

                            add_header_right(ui);
                            ui.add_space(12.0);

                            let left_w = ui.available_width().max(80.0);
                            ui.allocate_ui_with_layout(
                                vec2(left_w, row_h),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.set_max_width(left_w);
                                    if let Some(ic) = icon {
                                        paint_fluent_icon(ui, ic, 16.0, tokens.accent);
                                        ui.add_space(6.0);
                                    }
                                    let text_w = (left_w
                                        - if icon.is_some() { 26.0 } else { 0.0 })
                                    .max(60.0);
                                    ui.vertical(|ui| {
                                        ui.set_max_width(text_w);
                                        ui.label(
                                            RichText::new(title)
                                                .size(13.5)
                                                .strong()
                                                .color(tokens.text),
                                        );
                                        if !subtitle.is_empty() {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(subtitle)
                                                        .size(12.0)
                                                        .color(tokens.text_secondary),
                                                )
                                                .wrap(),
                                            );
                                        }
                                    });
                                },
                            );
                        },
                    );
                });

            if *expanded {
                let div_rect =
                    Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 1.0_f32));
                ui.painter().rect_filled(div_rect, 0.0, tokens.divider);
                ui.allocate_space(vec2(ui.available_width(), 1.0_f32));

                Frame::new()
                    .fill(tokens.card_secondary_bg)
                    .corner_radius(CornerRadius {
                        nw: 0,
                        ne: 0,
                        sw: RADIUS_SURFACE,
                        se: RADIUS_SURFACE,
                    })
                    .inner_margin(Margin::symmetric(16, 12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        add_body(ui);
                    });
            }
        });
}

/// Authentic Windows 11 WinUI 3 `ToggleSwitch` (`40x20` capsule with inner circle thumb).
/// Returns `true` when toggled by user interaction.
pub fn winui_toggle_switch(ui: &mut Ui, tokens: &WinUiTokens, on: &mut bool, enabled: bool) -> bool {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(40.0, 20.0), sense);
    let mut changed = false;
    if enabled && resp.clicked() {
        *on = !*on;
        changed = true;
    }

    let radius = CornerRadius::same(10);
    if *on {
        let fill = if enabled {
            tokens.accent
        } else {
            tokens.subtle_active
        };
        ui.painter().rect_filled(rect, radius, fill);
        let thumb_x = rect.right() - 10.0;
        let thumb_r = if enabled && resp.hovered() { 6.5 } else { 6.0 };
        ui.painter().circle_filled(
            pos2(thumb_x, rect.center().y),
            thumb_r,
            if enabled {
                tokens.accent_text
            } else {
                tokens.text_tertiary
            },
        );
    } else {
        let fill = if enabled && resp.hovered() {
            tokens.subtle_hover
        } else {
            tokens.track_bg
        };
        ui.painter().rect_filled(rect, radius, fill);
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(
                1.0_f32,
                if enabled {
                    tokens.control_bottom_stroke
                } else {
                    tokens.text_tertiary
                },
            ),
            StrokeKind::Inside,
        );
        let thumb_x = rect.left() + 10.0;
        let thumb_r = if enabled && resp.hovered() { 6.5 } else { 6.0 };
        ui.painter().circle_filled(
            pos2(thumb_x, rect.center().y),
            thumb_r,
            if enabled {
                tokens.text_secondary
            } else {
                tokens.text_tertiary
            },
        );
    }

    changed
}

/// WinUI 3 Segmented control button inside a `track_bg` rounded pill track.
pub fn winui_seg_btn(ui: &mut Ui, tokens: &WinUiTokens, selected: bool, label: &str) -> bool {
    let fill = if selected {
        tokens.control_bg
    } else {
        Color32::TRANSPARENT
    };
    let fg = if selected {
        tokens.text
    } else {
        tokens.text_secondary
    };
    let stroke = if selected {
        Stroke::new(1.0_f32, tokens.control_stroke)
    } else {
        Stroke::NONE
    };
    let mut text = RichText::new(label).size(12.0).color(fg);
    if selected {
        text = text.strong();
    }
    ui.add(
        egui::Button::new(text)
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(RADIUS_INNER))
            .min_size(vec2(0.0, 24.0)),
    )
    .clicked()
}

/// WinUI 3 Segmented track wrapper (forces left-to-right button order even inside right-to-left containers).
pub fn winui_segmented_track(ui: &mut Ui, tokens: &WinUiTokens, add_buttons: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(tokens.track_bg)
        .stroke(Stroke::new(1.0_f32, tokens.card_stroke))
        .corner_radius(CornerRadius::same(RADIUS_CONTROL))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                add_buttons(ui);
            });
        });
}

/// WinUI 3 Pivot/SelectorBar tab with bottom 3px accent underline when selected.
pub fn winui_pivot_tab(ui: &mut Ui, tokens: &WinUiTokens, selected: bool, label: &str) -> bool {
    let fg = if selected {
        tokens.text
    } else {
        tokens.text_secondary
    };
    let mut text = RichText::new(label).size(13.0).color(fg);
    if selected {
        text = text.strong();
    }
    let resp = ui.add(
        egui::Button::new(text)
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(RADIUS_CONTROL))
            .min_size(vec2(0.0, 32.0)),
    );
    if selected {
        let r = resp.rect;
        ui.painter().rect_filled(
            Rect::from_min_max(
                pos2(r.left() + 10.0, r.bottom() - 3.0_f32),
                pos2(r.right() - 10.0, r.bottom()),
            ),
            1.5_f32,
            tokens.accent,
        );
    }
    resp.clicked()
}

pub struct InfoBarOutcome {
    pub action_clicked: bool,
    pub dismissed: bool,
}

/// Authentic Microsoft WinUI 3 inline `InfoBar`.
#[allow(clippy::too_many_arguments)]
pub fn winui_infobar(
    ui: &mut Ui,
    tokens: &WinUiTokens,
    severity: InfoBarSeverity,
    title: &str,
    message: &str,
    action_label: Option<&str>,
    dismissible: bool,
) -> InfoBarOutcome {
    let (bg, fg, icon) = match severity {
        InfoBarSeverity::Success => (tokens.success_bg, tokens.success, FluentIcon::Check),
        InfoBarSeverity::Warning => (tokens.warning_bg, tokens.warning, FluentIcon::Warning),
        InfoBarSeverity::Error => (tokens.danger_bg, tokens.danger, FluentIcon::Error),
        InfoBarSeverity::Info => (tokens.info_bg, tokens.info, FluentIcon::Info),
    };

    let mut out = InfoBarOutcome {
        action_clicked: false,
        dismissed: false,
    };

    Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, fg))
        .corner_radius(CornerRadius::same(RADIUS_SURFACE))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                paint_fluent_icon(ui, icon, 15.0, fg);
                ui.add_space(2.0);
                if !title.is_empty() {
                    ui.label(RichText::new(title).size(12.5).strong().color(fg));
                }
                ui.label(RichText::new(message).size(12.5).color(fg));

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if dismissible
                        && ui
                            .add(
                                egui::Button::new(RichText::new("✕").size(12.0).color(fg))
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE)
                                    .corner_radius(CornerRadius::same(RADIUS_INNER))
                                    .min_size(vec2(22.0, 22.0)),
                            )
                            .clicked()
                    {
                        out.dismissed = true;
                    }
                    if let Some(lbl) = action_label {
                        if ui
                            .add(
                                egui::Button::new(RichText::new(lbl).size(12.0).color(fg))
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::new(1.0_f32, fg))
                                    .corner_radius(CornerRadius::same(RADIUS_INNER))
                                    .min_size(vec2(0.0, 24.0)),
                            )
                            .clicked()
                        {
                            out.action_clicked = true;
                        }
                    }
                });
            });
        });

    out
}

/// WinUI 3 master-list profile row with 3px left accent indicator pill.
pub fn winui_profile_row(
    ui: &mut Ui,
    tokens: &WinUiTokens,
    title: &str,
    detail: &str,
    selected: bool,
    active: bool,
    bound_badge: Option<&str>,
) -> bool {
    let fill = if selected {
        tokens.subtle_active
    } else {
        Color32::TRANSPARENT
    };
    let stroke = if selected {
        Stroke::new(1.0_f32, tokens.card_stroke)
    } else {
        Stroke::NONE
    };
    let resp = Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(RADIUS_CONTROL))
        .inner_margin(Margin {
            left: 12,
            right: 10,
            top: 8,
            bottom: 8,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(title)
                        .size(13.0)
                        .strong()
                        .color(tokens.text),
                );
                if active || bound_badge.is_some() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if active {
                            winui_badge(ui, "生效", tokens.success_bg, tokens.success);
                        }
                        if let Some(bound) = bound_badge {
                            let short: String = bound.chars().take(5).collect();
                            let label = if bound.chars().count() > 5 {
                                format!("绑:{short}…")
                            } else {
                                format!("绑:{short}")
                            };
                            winui_badge(ui, &label, tokens.accent_soft, tokens.accent);
                        }
                    });
                }
            });
            ui.label(
                RichText::new(detail)
                    .monospace()
                    .size(11.5)
                    .color(tokens.text_secondary),
            );
        })
        .response;

    if selected {
        let r = resp.rect;
        ui.painter().rect_filled(
            Rect::from_min_max(
                pos2(r.left() + 2.0, r.top() + 9.0),
                pos2(r.left() + 5.0, r.bottom() - 9.0),
            ),
            1.5_f32,
            tokens.accent,
        );
    }

    resp.interact(Sense::click()).clicked()
}

/// Primary Accent WinUI 3 button.
pub fn winui_accent_btn(
    ui: &mut Ui,
    tokens: &WinUiTokens,
    label: &str,
    min_width: f32,
    enabled: bool,
) -> bool {
    let btn = egui::Button::new(
        RichText::new(label)
            .size(12.5)
            .strong()
            .color(tokens.accent_text),
    )
    .fill(tokens.accent)
    .stroke(Stroke::NONE)
    .corner_radius(CornerRadius::same(RADIUS_CONTROL))
    .min_size(vec2(min_width, 30.0));
    ui.add_enabled(enabled, btn).clicked()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogOutcome {
    None,
    Confirm,
    Cancel,
}

/// Authentic Microsoft WinUI 3 `ContentDialog` with full-window smoke layer & bottom footer strip.
#[allow(clippy::too_many_arguments)]
pub fn winui_content_dialog(
    ctx: &egui::Context,
    tokens: &WinUiTokens,
    title: &str,
    warning: Option<&str>,
    subtitle: &str,
    summary_mono: &str,
    primary_label: &str,
    is_caution: bool,
    cancel_label: &str,
) -> DialogOutcome {
    let mut outcome = DialogOutcome::None;
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        return DialogOutcome::Cancel;
    }

    let screen = ctx.screen_rect();
    egui::Area::new(Id::new("winui_content_dialog_smoke"))
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .interactable(true)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(rect, 0.0, tokens.smoke);
        });

    egui::Window::new("winui_content_dialog_surface")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(Order::Foreground)
        .default_width(440.0)
        .max_width(460.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(
            Frame::new()
                .fill(tokens.dialog_bg)
                .stroke(Stroke::new(1.0_f32, tokens.control_stroke))
                .corner_radius(CornerRadius::same(RADIUS_SURFACE))
                .inner_margin(Margin::same(0)),
        )
        .show(ctx, |ui| {
            Frame::new()
                .fill(Color32::TRANSPARENT)
                .inner_margin(Margin::same(22))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(title).size(18.0).strong().color(tokens.text));
                    ui.add_space(10.0);

                    if let Some(warn) = warning {
                        let _ = winui_infobar(
                            ui,
                            tokens,
                            InfoBarSeverity::Warning,
                            "",
                            warn,
                            None,
                            false,
                        );
                        ui.add_space(10.0);
                    }

                    ui.label(
                        RichText::new(subtitle)
                            .size(12.5)
                            .color(tokens.text_secondary),
                    );
                    ui.add_space(8.0);

                    Frame::new()
                        .fill(tokens.card_secondary_bg)
                        .stroke(Stroke::new(1.0_f32, tokens.card_stroke))
                        .corner_radius(CornerRadius::same(RADIUS_CONTROL))
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(summary_mono)
                                    .monospace()
                                    .size(12.5)
                                    .color(tokens.text),
                            );
                        });
                });

            let div_rect =
                Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 1.0_f32));
            ui.painter().rect_filled(div_rect, 0.0, tokens.divider);
            ui.allocate_space(vec2(ui.available_width(), 1.0_f32));

            Frame::new()
                .fill(tokens.dialog_footer_bg)
                .corner_radius(CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: RADIUS_SURFACE,
                    se: RADIUS_SURFACE,
                })
                .inner_margin(Margin::symmetric(22, 16))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let fill = if is_caution {
                        tokens.warning
                    } else {
                        tokens.accent
                    };
                    let fg = if is_caution {
                        if tokens.dark {
                            Color32::from_rgb(20, 16, 0)
                        } else {
                            Color32::WHITE
                        }
                    } else {
                        tokens.accent_text
                    };

                    ui.columns(2, |cols| {
                        let primary_btn = egui::Button::new(
                            RichText::new(primary_label).size(13.0).strong().color(fg),
                        )
                        .fill(fill)
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(RADIUS_CONTROL))
                        .min_size(vec2(cols[0].available_width(), 32.0));
                        if cols[0].add(primary_btn).clicked() {
                            outcome = DialogOutcome::Confirm;
                        }
                        if cols[1]
                            .add(
                                egui::Button::new(RichText::new(cancel_label).size(13.0))
                                    .corner_radius(CornerRadius::same(RADIUS_CONTROL))
                                    .min_size(vec2(cols[1].available_width(), 32.0)),
                            )
                            .clicked()
                        {
                            outcome = DialogOutcome::Cancel;
                        }
                    });
                });
        });

    outcome
}
