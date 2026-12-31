//! Exact QuickIP v1.1 Tray Quick Panel (`Quick.xaml`) in native Rust.

use crate::model::{ipv4, Address, NetConfig};
use crate::network::{AdapterInfo, AdapterSnapshot};
use crate::ui::theme::{paint_quickip_logo, segmented_option, Palette};
use egui::{Color32, CornerRadius, Frame, Margin, RichText, Sense, Stroke, ViewportBuilder, ViewportId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TempIpMode {
    Append,
    Replace,
}

#[derive(Debug, Clone)]
pub struct QuickPanelState {
    pub open: bool,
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
    palette: &Palette,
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

    let mut action: Option<QuickPanelAction> = None;
    let id = ViewportId::from_hash_of("quickip_v1_quick_panel");
    let builder = ViewportBuilder::default()
        .with_title("QuickIP 快速配置")
        .with_inner_size([368.0, 480.0])
        .with_resizable(false)
        .with_always_on_top()
        .with_decorations(false);

    ctx.show_viewport_immediate(id, builder, |ctx, _class| {
        if ctx.input(|i| i.viewport().close_requested() || i.key_pressed(egui::Key::Escape)) {
            action = Some(QuickPanelAction::Close);
            return;
        }

        let shell = Frame::new()
            .fill(palette.surface)
            .stroke(Stroke::new(1.0_f32, palette.line))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::symmetric(18, 14));

        egui::CentralPanel::default().frame(shell).show(ctx, |ui| {
            // Header: Logo + QuickIP | Theme + Settings
            ui.horizontal(|ui| {
                paint_quickip_logo(ui, palette, 28.0);
                ui.add_space(4.0);
                ui.label(
                    RichText::new("QuickIP")
                        .size(19.0)
                        .strong()
                        .color(palette.ink),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("设置").clicked() {
                        action = Some(QuickPanelAction::OpenSettings);
                    }
                    if ui
                        .button(if palette.dark { "浅色" } else { "深色" })
                        .clicked()
                    {
                        action = Some(QuickPanelAction::CycleTheme);
                    }
                });
            });

            ui.add_space(10.0);

            // Adapter ComboBox
            let current_name = adapters
                .iter()
                .find(|a| a.guid == selected_guid)
                .map(AdapterInfo::display_label)
                .unwrap_or_else(|| "未选择网卡".to_string());
            egui::ComboBox::from_id_salt("quick_cards_combo")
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

            // Current IP Card (PanelFill)
            Frame::new()
                .fill(palette.panel_fill)
                .corner_radius(CornerRadius::same(9))
                .inner_margin(Margin::symmetric(13, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if let Some(snap) = snapshot {
                        ui.horizontal(|ui| {
                            let state_text = if snap.connected { "已连接" } else { "未连接" };
                            let state_color = if snap.connected {
                                palette.online
                            } else {
                                palette.muted
                            };
                            ui.label(RichText::new(state_text).size(12.0).color(state_color));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(if snap.settings.dhcp {
                                            "自动获取 (DHCP)"
                                        } else {
                                            "静态 IP"
                                        })
                                        .size(12.0)
                                        .color(palette.muted),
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
                            .size(15.0)
                            .color(palette.ink),
                        );
                    } else {
                        ui.label(RichText::new("正在读取网卡状态…").color(palette.muted));
                    }
                });

            ui.add_space(12.0);

            if state.show_temp_form {
                ui.label(RichText::new("临时 IP").strong().size(14.0));
                ui.add_space(8.0);
                let is_dhcp = snapshot.map(|s| s.settings.dhcp).unwrap_or(true);
                if is_dhcp {
                    state.temp_mode = TempIpMode::Replace;
                }
                Frame::new()
                    .fill(palette.panel_fill)
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(Margin::same(3))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.add_enabled_ui(!is_dhcp, |ui| {
                                if segmented_option(
                                    ui,
                                    palette,
                                    state.temp_mode == TempIpMode::Append,
                                    "追加地址",
                                ) {
                                    state.temp_mode = TempIpMode::Append;
                                }
                            });
                            if segmented_option(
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
                ui.label(RichText::new("IP 地址").size(12.5).color(palette.muted));
                ui.add(
                    egui::TextEdit::singleline(&mut state.temp_ip)
                        .hint_text("192.168.10.200")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new("子网掩码或前缀长度")
                        .size(12.5)
                        .color(palette.muted),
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
                ui.label(RichText::new(help).size(12.0).color(palette.muted));

                if let Some(err) = &state.temp_error {
                    ui.add_space(6.0);
                    ui.label(RichText::new(err).size(12.0).color(palette.danger));
                }

                ui.add_space(10.0);
                ui.columns(2, |cols| {
                    if cols[0]
                        .add_sized([cols[0].available_width(), 34.0], egui::Button::new("取消"))
                        .clicked()
                    {
                        state.show_temp_form = false;
                        state.temp_error = None;
                    }
                    let ok_btn = egui::Button::new(
                        RichText::new("立即应用").color(Color32::WHITE).strong(),
                    )
                    .fill(palette.accent);
                    if cols[1]
                        .add_enabled(
                            !busy,
                            ok_btn,
                        )
                        .clicked()
                    {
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
                ui.label(RichText::new("快速切换").strong().size(14.0));
                ui.add_space(6.0);

                egui::ScrollArea::vertical()
                    .max_height(210.0)
                    .show(ui, |ui| {
                        let dhcp = NetConfig::builtin_dhcp();
                        let dhcp_active = snapshot
                            .map(|s| dhcp.matches_full(&s.settings))
                            .unwrap_or(false);
                        if quick_profile_tile(
                            ui,
                            palette,
                            "自动获取",
                            "IPv4 和 DNS 均自动获取",
                            dhcp_active,
                            busy,
                        ) {
                            action = Some(QuickPanelAction::ApplyProfile(dhcp));
                        }
                        ui.add_space(4.0);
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
                                    .join("、")
                            };
                            if quick_profile_tile(ui, palette, &prof.name, &sub, active, busy) {
                                action = Some(QuickPanelAction::ApplyProfile(prof.clone()));
                            }
                            ui.add_space(4.0);
                        }
                    });

                ui.add_space(10.0);
                ui.columns(2, |cols| {
                    if cols[0]
                        .add_enabled(
                            !busy && snapshot.is_some(),
                            egui::Button::new(
                                RichText::new("＋ 临时 IP").color(palette.blue),
                            ),
                        )
                        .clicked()
                    {
                        state.show_temp_form = true;
                    }
                    if cols[1]
                        .add_enabled(!busy && has_backup, egui::Button::new("恢复上次"))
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
                        egui::Button::new(RichText::new("打开完整界面   ↗").color(palette.blue))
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

fn quick_profile_tile(
    ui: &mut egui::Ui,
    palette: &Palette,
    title: &str,
    detail: &str,
    active: bool,
    busy: bool,
) -> bool {
    let fill = if active {
        palette.active
    } else {
        Color32::TRANSPARENT
    };
    let stroke = Stroke::new(1.0_f32, if active { palette.blue } else { palette.line });
    let resp = Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(title)
                            .strong()
                            .color(if active { palette.blue } else { palette.ink }),
                    );
                    ui.label(
                        RichText::new(detail)
                            .size(12.0)
                            .color(palette.muted),
                    );
                });
                if active {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new("当前").size(11.5).color(palette.online));
                    });
                }
            });
        })
        .response
        .interact(Sense::click());
    !busy && resp.clicked()
}
