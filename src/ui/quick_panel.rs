//! Standard WinUI 3 Tray Flyout (`QuickIP 快捷面板`).

use crate::model::{ipv4, Address, NetConfig};
use crate::network::{AdapterInfo, AdapterSnapshot};
use crate::platform::TrayAnchor;
use crate::ui::theme::{paint_brand_icon, winui_seg_btn, WinUiPalette};
use egui::{
    pos2, vec2, Color32, CornerRadius, Frame, Margin, RichText, Sense, Stroke, ViewportBuilder,
    ViewportId,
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
    palette: &WinUiPalette,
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
    const FLYOUT_H: f32 = 488.0;

    let mut action: Option<QuickPanelAction> = None;
    let id = ViewportId::from_hash_of("quickip_winui3_flyout");
    let mut builder = ViewportBuilder::default()
        .with_title("QuickIP 快捷面板")
        .with_inner_size([FLYOUT_W, FLYOUT_H])
        .with_resizable(false)
        .with_always_on_top()
        .with_taskbar(false)
        .with_decorations(false);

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

        let shell = Frame::new()
            .fill(palette.card_solid)
            .stroke(Stroke::new(1.0_f32, palette.stroke_strong))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(16));

        egui::CentralPanel::default().frame(shell).show(ctx, |ui| {
            // Header
            ui.horizontal(|ui| {
                paint_brand_icon(ui, palette, 24.0);
                ui.add_space(4.0);
                ui.label(
                    RichText::new("QuickIP 快捷面板")
                        .size(14.5)
                        .strong()
                        .color(palette.text),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("关闭").clicked() {
                        action = Some(QuickPanelAction::Close);
                    }
                    if ui.small_button("设置").clicked() {
                        action = Some(QuickPanelAction::OpenSettings);
                    }
                    if ui
                        .small_button(if palette.dark { "浅色" } else { "深色" })
                        .clicked()
                    {
                        action = Some(QuickPanelAction::CycleTheme);
                    }
                });
            });

            ui.add_space(10.0);

            // Adapter selector
            let current_name = adapters
                .iter()
                .find(|a| a.guid == selected_guid)
                .map(AdapterInfo::display_label)
                .unwrap_or_else(|| "未选择网卡".to_string());
            egui::ComboBox::from_id_salt("flyout_adapter_combo")
                .selected_text(current_name)
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for a in adapters {
                        if ui
                            .selectable_label(a.guid == selected_guid, a.display_label())
                            .clicked()
                        {
                            action = Some(QuickPanelAction::SelectAdapter(a.guid.clone()));
                        }
                    }
                });

            ui.add_space(10.0);

            // Current IP Card
            Frame::new()
                .fill(palette.subtle_bg)
                .stroke(Stroke::new(1.0_f32, palette.stroke))
                .corner_radius(CornerRadius::same(8))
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
                                        palette.success
                                    } else {
                                        palette.text_secondary
                                    }),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(if snap.settings.dhcp {
                                            "DHCP"
                                        } else {
                                            "静态 IP"
                                        })
                                        .size(12.0)
                                        .color(palette.text_secondary),
                                    );
                                },
                            );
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
                            .size(14.0)
                            .color(palette.text),
                        );
                    } else {
                        ui.label(
                            RichText::new("正在读取网卡状态…")
                                .size(12.5)
                                .color(palette.text_secondary),
                        );
                    }
                });

            ui.add_space(12.0);

            if state.show_temp_form {
                ui.label(RichText::new("临时 IP").size(13.5).strong());
                ui.add_space(8.0);
                let is_dhcp = snapshot.map(|s| s.settings.dhcp).unwrap_or(true);
                if is_dhcp {
                    state.temp_mode = TempIpMode::Replace;
                }
                Frame::new()
                    .fill(palette.subtle_bg)
                    .stroke(Stroke::new(1.0_f32, palette.stroke))
                    .corner_radius(CornerRadius::same(5))
                    .inner_margin(Margin::same(2))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.add_enabled_ui(!is_dhcp, |ui| {
                                if winui_seg_btn(
                                    ui,
                                    palette,
                                    state.temp_mode == TempIpMode::Append,
                                    "追加地址",
                                ) {
                                    state.temp_mode = TempIpMode::Append;
                                }
                            });
                            if winui_seg_btn(
                                ui,
                                palette,
                                state.temp_mode == TempIpMode::Replace,
                                "替换地址",
                            ) {
                                state.temp_mode = TempIpMode::Replace;
                            }
                        });
                    });

                ui.add_space(10.0);
                ui.label(RichText::new("IPv4 地址").size(12.0).color(palette.text_secondary));
                ui.add(
                    egui::TextEdit::singleline(&mut state.temp_ip)
                        .hint_text("192.168.10.200")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new("子网掩码或前缀长度")
                        .size(12.0)
                        .color(palette.text_secondary),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut state.temp_mask)
                        .hint_text("255.255.255.0 或 /24")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(6.0);
                let help = match state.temp_mode {
                    TempIpMode::Append => "保留现有静态 IP、默认网关和 DNS，仅追加此地址。",
                    TempIpMode::Replace => "替换当前 IPv4 地址，清除默认网关并保留 DNS。",
                };
                ui.label(RichText::new(help).size(12.0).color(palette.text_secondary));

                if let Some(err) = &state.temp_error {
                    ui.add_space(6.0);
                    ui.label(RichText::new(err).size(12.0).color(palette.danger));
                }

                ui.add_space(10.0);
                ui.columns(2, |cols| {
                    if cols[0]
                        .add_sized([cols[0].available_width(), 32.0], egui::Button::new("取消"))
                        .clicked()
                    {
                        state.show_temp_form = false;
                        state.temp_error = None;
                    }
                    let ok_btn = egui::Button::new(
                        RichText::new("立即应用").color(palette.accent_text).strong(),
                    )
                    .fill(palette.accent)
                    .min_size(vec2(cols[1].available_width(), 32.0));
                    if cols[1].add_enabled(!busy, ok_btn).clicked() {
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
                        .color(palette.text_secondary),
                );
                ui.add_space(6.0);

                egui::ScrollArea::vertical()
                    .max_height(215.0)
                    .show(ui, |ui| {
                        let dhcp = NetConfig::builtin_dhcp();
                        let dhcp_active = snapshot
                            .map(|s| dhcp.matches_full(&s.settings))
                            .unwrap_or(false);
                        if flyout_profile_tile(
                            ui,
                            palette,
                            "自动获取 (DHCP)",
                            "IPv4 与 DNS 均自动获取",
                            dhcp_active,
                            busy,
                        ) {
                            action = Some(QuickPanelAction::ApplyProfile(dhcp));
                        }
                        ui.add_space(5.0);
                        for prof in profiles {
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
                            if flyout_profile_tile(ui, palette, &prof.name, &sub, active, busy) {
                                action = Some(QuickPanelAction::ApplyProfile(prof.clone()));
                            }
                            ui.add_space(5.0);
                        }
                    });

                ui.add_space(10.0);
                ui.columns(2, |cols| {
                    if cols[0]
                        .add_enabled(
                            !busy && snapshot.is_some(),
                            egui::Button::new("+ 临时 IP")
                                .min_size(vec2(cols[0].available_width(), 32.0)),
                        )
                        .clicked()
                    {
                        state.show_temp_form = true;
                    }
                    if cols[1]
                        .add_enabled(
                            !busy && has_backup,
                            egui::Button::new("恢复上次")
                                .min_size(vec2(cols[1].available_width(), 32.0)),
                        )
                        .clicked()
                    {
                        action = Some(QuickPanelAction::RestorePrevious);
                    }
                });
            }

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            ui.vertical_centered(|ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("打开完整界面 ↗")
                                .size(12.5)
                                .color(palette.accent),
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

    action
}

fn flyout_profile_tile(
    ui: &mut egui::Ui,
    palette: &WinUiPalette,
    title: &str,
    detail: &str,
    active: bool,
    busy: bool,
) -> bool {
    let fill = if active {
        palette.accent_soft
    } else {
        palette.subtle_bg
    };
    let stroke = Stroke::new(
        1.0_f32,
        if active {
            palette.accent
        } else {
            palette.stroke
        },
    );
    let resp = Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(title).size(13.0).strong().color(palette.text));
                    ui.label(
                        RichText::new(detail)
                            .monospace()
                            .size(11.5)
                            .color(palette.text_secondary),
                    );
                });
                if active {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new("当前")
                                .size(11.5)
                                .strong()
                                .color(palette.accent),
                        );
                    });
                }
            });
        })
        .response
        .interact(Sense::click());
    !busy && resp.clicked()
}
