//! Clean Argus-style Floating Tray Quick Panel Viewport (emoji-free, vector icons).

use crate::model::{ipv4, Address, NetConfig};
use crate::network::{AdapterInfo, AdapterSnapshot};
use crate::ui::icons::{icon_button, paint_icon, Icon};
use crate::ui::theme::{glass_card, status_pill, Palette};
use egui::{vec2, Color32, RichText, Sense, ViewportBuilder, ViewportId};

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
    let id = ViewportId::from_hash_of("quickip_tray_quick_panel");
    let builder = ViewportBuilder::default()
        .with_title("QuickIP 快捷面板")
        .with_inner_size([360.0, 460.0])
        .with_resizable(false)
        .with_always_on_top()
        .with_decorations(false)
        .with_transparent(true);

    ctx.show_viewport_immediate(id, builder, |ctx, _class| {
        if ctx.input(|i| i.viewport().close_requested() || i.key_pressed(egui::Key::Escape)) {
            action = Some(QuickPanelAction::Close);
            return;
        }

        let frame = egui::Frame::new()
            .fill(palette.panel_bg)
            .stroke(egui::Stroke::new(1.0_f32, palette.card_border))
            .corner_radius(egui::CornerRadius::same(10))
            .inner_margin(egui::Margin::same(12));

        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            // Header
            ui.horizontal(|ui| {
                let (lr, _) = ui.allocate_exact_size(vec2(15.0, 15.0), Sense::hover());
                paint_icon(ui.painter(), Icon::QuickBolt, lr, palette.accent);
                ui.label(
                    RichText::new("QuickIP 快捷面板")
                        .size(13.5)
                        .strong()
                        .color(palette.text_primary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(ui, Icon::Close, 24.0, palette.text_secondary, palette.danger_bg, "关闭").clicked() {
                        action = Some(QuickPanelAction::Close);
                    }
                    if ui.small_button("主窗口").clicked() {
                        action = Some(QuickPanelAction::ShowMainWindow);
                    }
                    if ui.small_button("设置").clicked() {
                        action = Some(QuickPanelAction::OpenSettings);
                    }
                    if icon_button(
                        ui,
                        if palette.dark { Icon::Sun } else { Icon::Moon },
                        24.0,
                        palette.text_secondary,
                        palette.card_hover,
                        "切换明暗主题",
                    )
                    .clicked()
                    {
                        action = Some(QuickPanelAction::CycleTheme);
                    }
                });
            });

            ui.add_space(8.0);

            // Adapter Selector
            let current_name = adapters
                .iter()
                .find(|a| a.guid == selected_guid)
                .map(AdapterInfo::display_label)
                .unwrap_or_else(|| "未选择网卡".to_string());
            egui::ComboBox::from_id_salt("quick_adapter_combo")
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

            ui.add_space(6.0);

            // Current IP Summary
            if let Some(snap) = snapshot {
                glass_card(ui, palette, |ui| {
                    let ips = snap.display_ipv4_list();
                    ui.horizontal_wrapped(|ui| {
                        status_pill(
                            ui,
                            if snap.settings.dhcp { "DHCP" } else { "静态 IP" },
                            if snap.settings.dhcp {
                                palette.success_bg
                            } else {
                                palette.accent_soft
                            },
                            if snap.settings.dhcp {
                                palette.success
                            } else {
                                palette.accent
                            },
                        );
                        ui.label(
                            RichText::new(if ips.is_empty() {
                                "无 IPv4".to_string()
                            } else {
                                ips.join(" · ")
                            })
                            .monospace()
                            .size(12.0),
                        );
                    });
                });
            }

            ui.add_space(8.0);

            // Temporary IP Drawer
            if state.show_temp_form {
                glass_card(ui, palette, |ui| {
                    ui.label(RichText::new("临时 IPv4 地址").size(12.5).strong());
                    ui.add_space(4.0);
                    let is_dhcp = snapshot.map(|s| s.settings.dhcp).unwrap_or(true);
                    if is_dhcp {
                        state.temp_mode = TempIpMode::Replace;
                    }
                    ui.horizontal(|ui| {
                        ui.add_enabled_ui(!is_dhcp, |ui| {
                            ui.radio_value(&mut state.temp_mode, TempIpMode::Append, "追加地址");
                        });
                        ui.radio_value(&mut state.temp_mode, TempIpMode::Replace, "替换地址");
                    });
                    let help = match state.temp_mode {
                        TempIpMode::Append => "保留现有静态 IP、默认网关与 DNS，仅追加此地址。",
                        TempIpMode::Replace => "替换当前 IPv4 地址并清除网关，保留 DNS 设置。",
                    };
                    ui.label(RichText::new(help).size(11.0).color(palette.text_muted));
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut state.temp_ip)
                                .hint_text("192.168.10.200")
                                .desired_width(145.0),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut state.temp_mask)
                                .hint_text("/24 或 255.255.255.0")
                                .desired_width(120.0),
                        );
                    });
                    if let Some(err) = &state.temp_error {
                        ui.label(RichText::new(err).size(11.0).color(palette.danger));
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                !busy,
                                egui::Button::new(RichText::new("立即写入").color(Color32::WHITE))
                                    .fill(palette.accent),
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
                        if ui.button("取消").clicked() {
                            state.show_temp_form = false;
                            state.temp_error = None;
                        }
                    });
                });
                ui.add_space(6.0);
            }

            // One-click Profiles List
            ui.label(RichText::new("一键切换方案").size(11.5).color(palette.text_muted));
            ui.add_space(4.0);
            egui::ScrollArea::vertical()
                .max_height(if state.show_temp_form { 120.0 } else { 225.0 })
                .show(ui, |ui| {
                    let dhcp = NetConfig::builtin_dhcp();
                    let dhcp_active = snapshot
                        .map(|s| dhcp.matches_full(&s.settings))
                        .unwrap_or(false);
                    if quick_profile_button(
                        ui,
                        palette,
                        "自动获取 (DHCP)",
                        "IPv4 / DNS 自动",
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
                            "DHCP".to_string()
                        } else {
                            prof.addresses
                                .iter()
                                .map(Address::cidr)
                                .collect::<Vec<_>>()
                                .join(" · ")
                        };
                        if quick_profile_button(ui, palette, &prof.name, &sub, active, busy) {
                            action = Some(QuickPanelAction::ApplyProfile(prof.clone()));
                        }
                        ui.add_space(4.0);
                    }
                });

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                if ui
                    .add_enabled(!busy && snapshot.is_some(), egui::Button::new("+ 临时 IP"))
                    .clicked()
                {
                    state.show_temp_form = !state.show_temp_form;
                }
                if ui
                    .add_enabled(!busy && has_backup, egui::Button::new("恢复上次"))
                    .clicked()
                {
                    action = Some(QuickPanelAction::RestorePrevious);
                }
            });
        });
    });

    action
}

fn quick_profile_button(
    ui: &mut egui::Ui,
    palette: &Palette,
    name: &str,
    sub: &str,
    active: bool,
    busy: bool,
) -> bool {
    let fill = if active {
        palette.accent_soft
    } else {
        palette.card_bg
    };
    let stroke = if active {
        egui::Stroke::new(1.0_f32, palette.accent)
    } else {
        egui::Stroke::new(1.0_f32, palette.hairline)
    };
    let resp = egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(name).strong().color(palette.text_primary));
                    ui.label(
                        RichText::new(sub)
                            .monospace()
                            .size(11.0)
                            .color(palette.text_muted),
                    );
                });
                if active {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        status_pill(ui, "当前", palette.success_bg, palette.success);
                    });
                }
            });
        })
        .response
        .interact(Sense::click());
    !busy && resp.clicked()
}
