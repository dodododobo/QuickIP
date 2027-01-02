//! Standard WinUI 3 System Tray Flyout (`QuickIP 快捷面板`).

use crate::model::{ipv4, Address, NetConfig};
use crate::network::{AdapterInfo, AdapterSnapshot};
use crate::platform::TrayAnchor;
use crate::ui::controls::{
    paint_brand_badge, winui_accent_btn, winui_badge, winui_profile_row, winui_seg_btn,
    winui_segmented_track,
};
use crate::ui::tokens::WinUiTokens;
use egui::{
    pos2, vec2, Align, Color32, CornerRadius, Frame, Layout, Margin, Rect, RichText, Stroke,
    ViewportBuilder, ViewportId,
};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TempIpMode {
    Append,
    Replace,
}

#[derive(Debug, Clone)]
pub struct QuickPanelState {
    pub open: bool,
    pub anchor: Option<TrayAnchor>,
    pub opened_at: Option<Instant>,
    pub had_focus: bool,
    pub show_temp_form: bool,
    pub temp_mode: TempIpMode,
    pub temp_ip: String,
    pub temp_mask: String,
    pub temp_error: Option<String>,
    pub dwm_synced: Option<(bool, bool)>,
    pub dwm_translucent: bool,
}

impl Default for QuickPanelState {
    fn default() -> Self {
        Self {
            open: false,
            anchor: None,
            opened_at: None,
            had_focus: false,
            show_temp_form: false,
            temp_mode: TempIpMode::Append,
            temp_ip: String::new(),
            temp_mask: "255.255.255.0".to_string(),
            temp_error: None,
            dwm_synced: None,
            dwm_translucent: false,
        }
    }
}

#[derive(Debug, Clone)]
pub enum QuickPanelAction {
    SelectAdapter(String),
    ApplyProfile(NetConfig),
    ApplyTempIp {
        mode: TempIpMode,
        address: Address,
    },
    RestorePrevious,
    ShowMainWindow,
    OpenSettings,
    CycleTheme,
    Close,
}

#[allow(clippy::too_many_arguments)]
pub fn show_quick_panel_viewport(
    ctx: &egui::Context,
    tokens: &WinUiTokens,
    state: &mut QuickPanelState,
    adapters: &[AdapterInfo],
    selected_guid: &str,
    snapshot: Option<&AdapterSnapshot>,
    profiles: &[NetConfig],
    has_backup: bool,
    busy: bool,
) -> Option<QuickPanelAction> {
    if !state.open {
        return None;
    }

    const FLYOUT_W: f32 = 364.0;
    const FLYOUT_H: f32 = 492.0;

    let mut action: Option<QuickPanelAction> = None;
    let id = ViewportId::from_hash_of("quickip_winui3_flyout");
    let mut builder = ViewportBuilder::default()
        .with_title("QuickIP 快捷面板")
        .with_inner_size([FLYOUT_W, FLYOUT_H])
        .with_resizable(false)
        .with_always_on_top()
        .with_taskbar(false)
        .with_decorations(false)
        .with_transparent(cfg!(windows));

    if let Some(a) = state.anchor {
        let ppp = ctx.pixels_per_point().max(0.5);
        let work_l = a.work_left as f32 / ppp;
        let work_t = a.work_top as f32 / ppp;
        let work_r = a.work_right as f32 / ppp;
        let work_b = a.work_bottom as f32 / ppp;
        let cx = a.cursor_x as f32 / ppp;
        let cy = a.cursor_y as f32 / ppp;
        let margin = 10.0;

        let x = (cx - FLYOUT_W * 0.5)
            .clamp(work_l + margin, (work_r - FLYOUT_W - margin).max(work_l + margin));
        let mid_y = (work_t + work_b) * 0.5;
        let preferred_y = if cy < mid_y {
            cy + 8.0
        } else {
            (cy - FLYOUT_H - 8.0).min(work_b - FLYOUT_H - margin)
        };
        let y = preferred_y
            .clamp(work_t + margin, (work_b - FLYOUT_H - margin).max(work_t + margin));
        builder = builder.with_position(pos2(x, y));
    }

    ctx.show_viewport_immediate(id, builder, |ctx, _class| {
        if state.dwm_synced != Some((tokens.dark, tokens.translucent)) {
            let applied = crate::platform::dwm::apply_popup_acrylic_by_title(
                "QuickIP 快捷面板",
                tokens.dark,
                tokens.translucent,
            );
            state.dwm_translucent = tokens.translucent && applied;
            let retry_window_over = state
                .opened_at
                .map(|t| t.elapsed() > Duration::from_millis(600))
                .unwrap_or(true);
            if applied || !tokens.translucent || !cfg!(windows) || retry_window_over {
                state.dwm_synced = Some((tokens.dark, tokens.translucent));
            } else {
                ctx.request_repaint();
            }
        }

        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        if focused {
            state.had_focus = true;
        }
        let grace_over = state
            .opened_at
            .map(|t| t.elapsed() > Duration::from_millis(450))
            .unwrap_or(true);
        if ctx.input(|i| i.viewport().close_requested() || i.key_pressed(egui::Key::Escape))
            || (!busy && grace_over && state.had_focus && !focused)
        {
            action = Some(QuickPanelAction::Close);
            return;
        }

        let (outer_fill, header_fill, body_fill, outer_stroke) = if state.dwm_translucent {
            let header = if tokens.dark {
                Color32::from_rgba_unmultiplied(24, 26, 32, 72)
            } else {
                Color32::from_rgba_unmultiplied(248, 250, 254, 138)
            };
            let stroke_col = if tokens.glass_rim_enabled {
                tokens.glass_rim_stroke
            } else {
                tokens.control_stroke
            };
            (Color32::TRANSPARENT, header, tokens.layer_bg, stroke_col)
        } else {
            (
                tokens.dialog_footer_bg,
                tokens.dialog_footer_bg,
                tokens.dialog_bg,
                tokens.control_stroke,
            )
        };

        let outer = Frame::new()
            .fill(outer_fill)
            .stroke(Stroke::new(1.0_f32, outer_stroke))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(0));

        egui::CentralPanel::default().frame(outer).show(ctx, |ui| {
            // Top Shell Header Band
            let header_resp = Frame::new()
                .fill(header_fill)
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        paint_brand_badge(ui, tokens, 20.0);
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("QuickIP 快捷面板")
                                .size(13.5)
                                .strong()
                                .color(tokens.text),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("关闭").clicked() {
                                action = Some(QuickPanelAction::Close);
                            }
                            if ui.small_button("设置").clicked() {
                                action = Some(QuickPanelAction::OpenSettings);
                            }
                            if ui
                                .small_button(if tokens.dark { "浅色" } else { "深色" })
                                .clicked()
                            {
                                action = Some(QuickPanelAction::CycleTheme);
                            }
                        });
                    });
                });
            if state.dwm_translucent && tokens.glass_rim_enabled {
                let r = header_resp.response.rect;
                ui.painter().line_segment(
                    [pos2(r.left() + 8.0, r.top() + 1.0), pos2(r.right() - 8.0, r.top() + 1.0)],
                    Stroke::new(1.0_f32, tokens.glass_rim_top),
                );
            }

            let div_rect =
                Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 1.0_f32));
            ui.painter().rect_filled(div_rect, 0.0, tokens.divider);
            ui.allocate_space(vec2(ui.available_width(), 1.0_f32));

            // Main Layer Body
            Frame::new()
                .fill(body_fill)
                .corner_radius(CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: 8,
                    se: 8,
                })
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(ui.available_height());

                    // Adapter selector
                    let current_name = adapters
                        .iter()
                        .find(|a| a.guid.eq_ignore_ascii_case(selected_guid))
                        .map(AdapterInfo::display_label)
                        .unwrap_or_else(|| "未选择网卡".to_string());
                    egui::ComboBox::from_id_salt("flyout_adapter_combo")
                        .selected_text(current_name)
                        .width(ui.available_width())
                        .show_ui(ui, |ui| {
                            for a in adapters {
                                if ui
                                    .selectable_label(
                                        a.guid.eq_ignore_ascii_case(selected_guid),
                                        a.display_label(),
                                    )
                                    .clicked()
                                {
                                    action = Some(QuickPanelAction::SelectAdapter(a.guid.clone()));
                                }
                            }
                        });

                    ui.add_space(10.0);

                    // Current IP Card
                    Frame::new()
                        .fill(tokens.card_bg)
                        .stroke(Stroke::new(1.0_f32, tokens.card_stroke))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            if let Some(snap) = snapshot {
                                ui.horizontal(|ui| {
                                    let speed = snap
                                        .adapter
                                        .as_ref()
                                        .map(AdapterInfo::format_speed)
                                        .unwrap_or_else(|| "—".into());
                                    let status_lbl = if snap.connected {
                                        format!("● 已连接 · {speed}")
                                    } else {
                                        "● 未连接".to_string()
                                    };
                                    ui.label(
                                        RichText::new(status_lbl)
                                            .size(12.0)
                                            .color(if snap.connected {
                                                tokens.success
                                            } else {
                                                tokens.text_secondary
                                            }),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        winui_badge(
                                            ui,
                                            if snap.settings.dhcp { "DHCP" } else { "静态 IP" },
                                            tokens.accent_soft,
                                            tokens.accent,
                                        );
                                    });
                                });
                                ui.add_space(4.0);
                                let ips = snap.display_ipv4_list();
                                ui.label(
                                    RichText::new(if ips.is_empty() {
                                        "暂无 IPv4 地址".to_string()
                                    } else {
                                        ips.join("\n")
                                    })
                                    .monospace()
                                    .size(13.5)
                                    .color(tokens.text),
                                );
                            } else {
                                ui.label(
                                    RichText::new("正在读取网卡状态…")
                                        .size(12.5)
                                        .color(tokens.text_secondary),
                                );
                            }
                        });

                    ui.add_space(10.0);

                    if state.show_temp_form {
                        ui.label(RichText::new("临时 IP").size(13.5).strong().color(tokens.text));
                        ui.add_space(8.0);
                        let is_dhcp = snapshot.map(|s| s.settings.dhcp).unwrap_or(true);
                        if is_dhcp {
                            state.temp_mode = TempIpMode::Replace;
                        }
                        winui_segmented_track(ui, tokens, |ui| {
                            ui.add_enabled_ui(!is_dhcp, |ui| {
                                if winui_seg_btn(
                                    ui,
                                    tokens,
                                    state.temp_mode == TempIpMode::Append,
                                    "追加地址",
                                ) {
                                    state.temp_mode = TempIpMode::Append;
                                }
                            });
                            if winui_seg_btn(
                                ui,
                                tokens,
                                state.temp_mode == TempIpMode::Replace,
                                "替换地址",
                            ) {
                                state.temp_mode = TempIpMode::Replace;
                            }
                        });

                        ui.add_space(10.0);
                        ui.label(RichText::new("IPv4 地址").size(12.0).color(tokens.text_secondary));
                        ui.add(
                            egui::TextEdit::singleline(&mut state.temp_ip)
                                .font(egui::TextStyle::Monospace)
                                .hint_text("192.168.10.200")
                                .desired_width(f32::INFINITY),
                        );
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("子网掩码或前缀长度")
                                .size(12.0)
                                .color(tokens.text_secondary),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut state.temp_mask)
                                .font(egui::TextStyle::Monospace)
                                .hint_text("255.255.255.0 或 /24")
                                .desired_width(f32::INFINITY),
                        );
                        ui.add_space(6.0);
                        let help = match state.temp_mode {
                            TempIpMode::Append => "保留现有静态 IP、默认网关和 DNS，仅追加此地址。",
                            TempIpMode::Replace => "替换当前 IPv4 地址，清除默认网关并保留 DNS。",
                        };
                        ui.label(RichText::new(help).size(12.0).color(tokens.text_secondary));

                        if let Some(err) = &state.temp_error {
                            ui.add_space(6.0);
                            ui.label(RichText::new(err).size(12.0).color(tokens.danger));
                        }

                        ui.add_space(10.0);
                        ui.columns(2, |cols| {
                            if cols[0]
                                .add_sized(
                                    [cols[0].available_width(), 30.0],
                                    egui::Button::new("取消"),
                                )
                                .clicked()
                            {
                                state.show_temp_form = false;
                                state.temp_error = None;
                            }
                            let w = cols[1].available_width();
                            if winui_accent_btn(&mut cols[1], tokens, "立即应用", w, !busy) {
                                match (
                                    ipv4::parse_usable(state.temp_ip.trim(), "临时 IP"),
                                    ipv4::normalize_mask(state.temp_mask.trim()),
                                ) {
                                    (Ok(_), Ok(norm_mask)) => {
                                        state.temp_error = None;
                                        action = Some(QuickPanelAction::ApplyTempIp {
                                            mode: state.temp_mode,
                                            address: Address::new(
                                                state.temp_ip.trim().to_string(),
                                                norm_mask,
                                            ),
                                        });
                                        state.show_temp_form = false;
                                    }
                                    (Err(e), _) | (_, Err(e)) => {
                                        state.temp_error = Some(e);
                                    }
                                }
                            }
                        });
                    } else {
                        ui.label(
                            RichText::new("快速切换方案")
                                .size(12.0)
                                .color(tokens.text_secondary),
                        );
                        ui.add_space(6.0);

                        Frame::new()
                            .fill(tokens.card_bg)
                            .stroke(Stroke::new(1.0_f32, tokens.card_stroke))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::same(6))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                egui::ScrollArea::vertical()
                                    .max_height(206.0)
                                    .show(ui, |ui| {
                                        let dhcp = NetConfig::builtin_dhcp();
                                        let dhcp_active = snapshot
                                            .map(|s| dhcp.matches_full(&s.settings))
                                            .unwrap_or(false);
                                        if winui_profile_row(
                                            ui,
                                            tokens,
                                            "自动获取 (DHCP)",
                                            "IPv4 与 DNS 均自动获取",
                                            dhcp_active,
                                            dhcp_active,
                                            None,
                                        ) && !busy
                                        {
                                            action = Some(QuickPanelAction::ApplyProfile(dhcp));
                                        }
                                        ui.add_space(2.0);
                                        for prof in profiles {
                                            if prof.dhcp
                                                && prof.dns.is_empty()
                                                && prof.name.trim() == "自动获取"
                                            {
                                                continue;
                                            }
                                            let active = snapshot
                                                .map(|s| prof.matches_full(&s.settings))
                                                .unwrap_or(false);
                                            let sub = if prof.dhcp {
                                                "自动获取 (DHCP)".to_string()
                                            } else {
                                                prof.addresses
                                                    .iter()
                                                    .map(Address::cidr)
                                                    .collect::<Vec<_>>()
                                                    .join(" · ")
                                            };
                                            let bound = if prof.bound_adapter_guid.trim().is_empty()
                                            {
                                                None
                                            } else {
                                                Some(prof.bound_display_name())
                                            };
                                            if winui_profile_row(
                                                ui, tokens, &prof.name, &sub, active, active, bound,
                                            ) && !busy
                                            {
                                                action = Some(QuickPanelAction::ApplyProfile(
                                                    prof.clone(),
                                                ));
                                            }
                                            ui.add_space(2.0);
                                        }
                                    });
                            });

                        ui.add_space(10.0);
                        ui.columns(2, |cols| {
                            if cols[0]
                                .add_enabled(
                                    !busy && snapshot.is_some(),
                                    egui::Button::new("+ 临时 IP")
                                        .min_size(vec2(cols[0].available_width(), 30.0)),
                                )
                                .clicked()
                            {
                                state.show_temp_form = true;
                            }
                            if cols[1]
                                .add_enabled(
                                    !busy && has_backup,
                                    egui::Button::new("恢复上次")
                                        .min_size(vec2(cols[1].available_width(), 30.0)),
                                )
                                .clicked()
                            {
                                action = Some(QuickPanelAction::RestorePrevious);
                            }
                        });
                    }

                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(4.0);
                    ui.vertical_centered(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("打开完整界面 ↗")
                                        .size(12.5)
                                        .color(tokens.accent),
                                )
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE),
                            )
                            .clicked()
                        {
                            action = Some(QuickPanelAction::ShowMainWindow);
                        }
                    });
                });
        });
    });

    action
}
