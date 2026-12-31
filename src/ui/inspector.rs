use crate::network::{AdapterSnapshot, LinkStatus};
use crate::ui::theme::{glass_card, status_pill, Palette};
use egui::{RichText, Ui};

#[derive(Debug, Clone)]
pub enum InspectorAction {
    CopyText { label: String, value: String },
    ToggleAdapter { enable: bool },
    DhcpRelease,
    DhcpRenew,
    FlushDns,
    Refresh,
    QuickPing(String),
}

pub fn show_inspector(
    ui: &mut Ui,
    palette: &Palette,
    snapshot: Option<&AdapterSnapshot>,
    busy: bool,
) -> Option<InspectorAction> {
    let mut action: Option<InspectorAction> = None;

    let Some(snap) = snapshot else {
        glass_card(ui, palette, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(24.0);
                ui.label(
                    RichText::new("未检测到可用网卡或正在读取网络信息…")
                        .size(15.0)
                        .color(palette.text_muted),
                );
                ui.add_space(10.0);
                if ui.add_enabled(!busy, egui::Button::new("刷新网卡列表")).clicked() {
                    action = Some(InspectorAction::Refresh);
                }
                ui.add_space(24.0);
            });
        });
        return action;
    };

    let Some(info) = &snap.adapter else {
        return None;
    };

    egui::ScrollArea::vertical().show(ui, |ui| {
        // 1. Header overview card
        glass_card(ui, palette, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&info.name)
                                .size(18.0)
                                .strong()
                                .color(palette.text_primary),
                        );
                        let (s_bg, s_fg) = match info.status {
                            LinkStatus::Up => (palette.success_bg, palette.success),
                            LinkStatus::Disabled => (palette.danger_bg, palette.danger),
                            _ => (palette.warning_bg, palette.warning),
                        };
                        status_pill(ui, info.status.label(), s_bg, s_fg);
                        status_pill(
                            ui,
                            info.adapter_type.label(),
                            palette.accent_soft,
                            palette.accent,
                        );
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
                    });
                    ui.label(
                        RichText::new(&info.description)
                            .size(12.5)
                            .color(palette.text_muted),
                    );
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("📋 复制整份摘要").clicked() {
                        action = Some(InspectorAction::CopyText {
                            label: "整份网卡配置摘要".to_string(),
                            value: snap.format_summary(),
                        });
                    }
                    if ui
                        .add_enabled(!busy, egui::Button::new("🔄 刷新"))
                        .clicked()
                    {
                        action = Some(InspectorAction::Refresh);
                    }
                });
            });

            if snap.duplicate {
                ui.add_space(6.0);
                status_pill(
                    ui,
                    "⚠ Windows 检测到 IP 地址冲突 (DAD Duplicate)",
                    palette.danger_bg,
                    palette.danger,
                );
            } else if !snap.warning.is_empty() {
                ui.add_space(6.0);
                status_pill(ui, &format!("⚠ {}", snap.warning), palette.warning_bg, palette.warning);
            }
        });

        ui.add_space(10.0);

        // 2. Quick Adapter Controls
        glass_card(ui, palette, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("快捷网卡控制").strong().color(palette.text_primary));
                ui.separator();

                let is_disabled = info.status == LinkStatus::Disabled;
                let toggle_label = if is_disabled { "启用网卡" } else { "禁用网卡" };
                if ui
                    .add_enabled(!busy, egui::Button::new(toggle_label))
                    .clicked()
                {
                    action = Some(InspectorAction::ToggleAdapter {
                        enable: is_disabled,
                    });
                }

                if ui
                    .add_enabled(!busy, egui::Button::new("释放 DHCP"))
                    .on_hover_text("执行 ipconfig /release")
                    .clicked()
                {
                    action = Some(InspectorAction::DhcpRelease);
                }

                if ui
                    .add_enabled(!busy, egui::Button::new("续约 DHCP"))
                    .on_hover_text("执行 ipconfig /renew")
                    .clicked()
                {
                    action = Some(InspectorAction::DhcpRenew);
                }

                if ui
                    .add_enabled(!busy, egui::Button::new("刷新 DNS 缓存"))
                    .on_hover_text("执行 ipconfig /flushdns")
                    .clicked()
                {
                    action = Some(InspectorAction::FlushDns);
                }
            });
        });

        ui.add_space(10.0);

        // 3. Hardware & Link details
        glass_card(ui, palette, |ui| {
            ui.label(RichText::new("硬件与链路信息").size(14.5).strong());
            ui.add_space(8.0);
            egui::Grid::new("adapter_hw_grid")
                .num_columns(4)
                .spacing([18.0, 8.0])
                .striped(true)
                .show(ui, |ui| {
                    kv_copy_cell(ui, palette, "MAC 地址", &info.mac_address, &mut action);
                    kv_plain_cell(ui, palette, "链路速率", &info.format_speed());
                    ui.end_row();

                    kv_plain_cell(ui, palette, "MTU", &info.mtu.to_string());
                    kv_plain_cell(ui, palette, "接口索引", &format!("#{}", info.if_index));
                    ui.end_row();

                    kv_copy_cell(ui, palette, "接口 GUID", &info.guid, &mut action);
                    kv_plain_cell(
                        ui,
                        palette,
                        "DHCP 开关",
                        if snap.settings.dhcp { "已开启" } else { "已关闭 (手动)" },
                    );
                    ui.end_row();

                    let dhcp_srv = if info.dhcp_server.is_empty() {
                        "—"
                    } else {
                        &info.dhcp_server
                    };
                    kv_copy_cell(ui, palette, "DHCP 服务器", dhcp_srv, &mut action);
                    let lease_str = match (&info.lease_obtained, &info.lease_expires) {
                        (Some(o), Some(e)) => format!("{o} → {e}"),
                        (None, Some(e)) => format!("到期 {e}"),
                        _ => "—".to_string(),
                    };
                    kv_plain_cell(ui, palette, "DHCP 租约", &lease_str);
                    ui.end_row();
                });
        });

        ui.add_space(10.0);

        // 4. Live IPv4 / IPv6 / Gateway / DNS
        glass_card(ui, palette, |ui| {
            ui.label(RichText::new("当前生效网络配置").size(14.5).strong());
            ui.add_space(8.0);

            // IPv4
            ui.label(RichText::new("IPv4 地址（含掩码 / CIDR）").size(12.5).color(palette.text_muted));
            ui.add_space(4.0);
            if snap.live_ipv4.is_empty() {
                ui.label(RichText::new("无生效 IPv4 地址").color(palette.text_muted));
            } else {
                for addr in &snap.live_ipv4 {
                    let display = format!("{}   (掩码 {})", addr.cidr(), addr.mask);
                    copy_row(ui, palette, &display, &addr.ip, "IPv4 地址", None, &mut action);
                }
            }

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(6.0);

            // Gateways
            ui.label(RichText::new("默认网关").size(12.5).color(palette.text_muted));
            ui.add_space(4.0);
            if snap.live_gateways.is_empty() {
                ui.label(RichText::new("无默认网关").color(palette.text_muted));
            } else {
                for gw in &snap.live_gateways {
                    copy_row(ui, palette, gw, gw, "默认网关", Some(gw.clone()), &mut action);
                }
            }

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(6.0);

            // DNS
            ui.label(RichText::new("DNS 服务器").size(12.5).color(palette.text_muted));
            ui.add_space(4.0);
            if snap.live_dns.is_empty() {
                ui.label(RichText::new("自动获取 / 无").color(palette.text_muted));
            } else {
                for dns in &snap.live_dns {
                    copy_row(ui, palette, dns, dns, "DNS 服务器", Some(dns.clone()), &mut action);
                }
            }

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(6.0);

            // IPv6
            ui.label(RichText::new("IPv6 地址").size(12.5).color(palette.text_muted));
            ui.add_space(4.0);
            if snap.live_ipv6.is_empty() {
                ui.label(RichText::new("无生效 IPv6 地址").color(palette.text_muted));
            } else {
                for v6 in &snap.live_ipv6 {
                    copy_row(ui, palette, v6, v6, "IPv6 地址", None, &mut action);
                }
            }
        });
    });

    action
}

fn kv_plain_cell(ui: &mut Ui, palette: &Palette, key: &str, val: &str) {
    ui.label(RichText::new(key).color(palette.text_muted));
    ui.label(RichText::new(val).monospace().color(palette.text_primary));
}

fn kv_copy_cell(
    ui: &mut Ui,
    palette: &Palette,
    key: &str,
    val: &str,
    action: &mut Option<InspectorAction>,
) {
    ui.label(RichText::new(key).color(palette.text_muted));
    ui.horizontal(|ui| {
        ui.label(RichText::new(val).monospace().color(palette.text_primary));
        if val != "—" && ui.small_button("复制").clicked() {
            *action = Some(InspectorAction::CopyText {
                label: key.to_string(),
                value: val.to_string(),
            });
        }
    });
}

fn copy_row(
    ui: &mut Ui,
    palette: &Palette,
    display: &str,
    copy_value: &str,
    label: &str,
    ping_target: Option<String>,
    action: &mut Option<InspectorAction>,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(display)
                .monospace()
                .size(13.5)
                .color(palette.text_primary),
        );
        if ui.small_button("复制").clicked() {
            *action = Some(InspectorAction::CopyText {
                label: label.to_string(),
                value: copy_value.to_string(),
            });
        }
        if let Some(target) = ping_target {
            if ui.small_button("Ping").clicked() {
                *action = Some(InspectorAction::QuickPing(target));
            }
        }
    });
}
