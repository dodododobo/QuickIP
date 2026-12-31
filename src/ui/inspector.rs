//! Argus-style Overview Workspace (Adapter Table + Live Config Table) & Right Detail Inspector Sidebar.

use crate::network::{AdapterInfo, AdapterSnapshot, AdapterType, LinkStatus};
use crate::ui::icons::{icon_button, paint_badge_icon, paint_icon, Icon};
use crate::ui::theme::{glass_card, status_pill, Palette};
use egui::{vec2, Color32, RichText, Sense, Ui};

#[derive(Debug, Clone)]
pub enum InspectorAction {
    SelectAdapter(String),
    CopyText { label: String, value: String },
    ToggleAdapter { enable: bool },
    DhcpRelease,
    DhcpRenew,
    FlushDns,
    Refresh,
    QuickPing(String),
}

/// Top 4-card Argus-style telemetry strip (IPv4 / Link Speed / Gateway & DNS / Field Diagnostics).
pub fn show_metric_strip(
    ui: &mut Ui,
    palette: &Palette,
    snapshot: Option<&AdapterSnapshot>,
    arp_count: usize,
    last_ping_ms: Option<u32>,
) {
    let total_w = ui.available_width();
    let gap = 8.0;
    let card_w = ((total_w - gap * 3.0) / 4.0).max(150.0);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;

        // Card 1: IPv4
        let (ip_big, ip_sub, ip_badge) = if let Some(snap) = snapshot {
            let primary = snap
                .live_ipv4
                .first()
                .map(|a| a.ip.clone())
                .or_else(|| snap.settings.addresses.first().map(|a| a.ip.clone()))
                .unwrap_or_else(|| "未分配".to_string());
            let mode = if snap.settings.dhcp { "DHCP" } else { "静态 IP" };
            let count = snap.live_ipv4.len().max(snap.settings.addresses.len());
            let sub = if count > 1 {
                format!("{mode} · 共 {count} 个地址")
            } else if let Some(first) = snap.live_ipv4.first() {
                format!("{mode} · {}", first.cidr())
            } else {
                mode.to_string()
            };
            (primary, sub, if snap.duplicate { "IP 冲突" } else { mode })
        } else {
            ("—".into(), "等待读取".into(), "IPv4")
        };
        metric_card(ui, palette, card_w, palette.cyan, "IPv4 地址", ip_badge, &ip_big, &ip_sub);

        // Card 2: Link Speed
        let (spd_big, spd_sub, spd_badge) = if let Some(info) = snapshot.and_then(|s| s.adapter.as_ref()) {
            (
                info.format_speed(),
                format!("{} · MTU {}", info.adapter_type.label(), info.mtu),
                info.status.label(),
            )
        } else {
            ("—".into(), "未选择网卡".into(), "离线")
        };
        metric_card(ui, palette, card_w, palette.emerald, "链路速率", spd_badge, &spd_big, &spd_sub);

        // Card 3: Gateway & DNS
        let (gw_big, gw_sub, gw_badge) = if let Some(snap) = snapshot {
            let gw = snap
                .live_gateways
                .first()
                .cloned()
                .or_else(|| {
                    if snap.settings.gateway.is_empty() {
                        None
                    } else {
                        Some(snap.settings.gateway.clone())
                    }
                })
                .unwrap_or_else(|| "无网关".to_string());
            let dns = snap
                .live_dns
                .first()
                .cloned()
                .or_else(|| snap.settings.dns.first().cloned())
                .unwrap_or_else(|| "DNS 自动".to_string());
            (gw, format!("DNS {dns}"), if snap.live_dns.len() > 1 { "多 DNS" } else { "路由" })
        } else {
            ("—".into(), "—".into(), "路由")
        };
        metric_card(ui, palette, card_w, palette.purple, "默认网关", gw_badge, &gw_big, &gw_sub);

        // Card 4: Field Diagnostics
        let (diag_big, diag_sub, diag_badge) = (
            format!("{arp_count} 台"),
            match last_ping_ms {
                Some(ms) => format!("最近 Ping 平均 {ms} ms"),
                None => "ARP 邻居表在线记录".to_string(),
            },
            "现场诊断",
        );
        metric_card(ui, palette, card_w, palette.amber, "ARP 邻居", diag_badge, &diag_big, &diag_sub);
    });
}

#[allow(clippy::too_many_arguments)]
fn metric_card(
    ui: &mut Ui,
    palette: &Palette,
    width: f32,
    dot_color: Color32,
    title: &str,
    badge: &str,
    big_val: &str,
    sub_val: &str,
) {
    ui.allocate_ui_with_layout(
        vec2(width, 76.0),
        egui::Layout::top_down(egui::Align::LEFT),
        |ui| {
            let resp = glass_card(ui, palette, |ui| {
                ui.set_min_width(width - 26.0);
                ui.set_min_height(54.0);
                ui.horizontal(|ui| {
                    let (dot_r, _) = ui.allocate_exact_size(vec2(7.0, 7.0), Sense::hover());
                    ui.painter().circle_filled(dot_r.center(), 3.2, dot_color);
                    ui.label(RichText::new(title).size(11.5).color(palette.text_secondary));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(badge).size(10.5).color(palette.text_muted));
                    });
                });
                ui.add_space(3.0);
                ui.label(
                    RichText::new(big_val)
                        .size(18.5)
                        .strong()
                        .color(palette.text_primary),
                );
                ui.label(
                    RichText::new(sub_val)
                        .size(11.0)
                        .color(palette.text_muted),
                );
            });
            // Subtle bottom accent bar like Argus metric sparkline accent
            let rect = resp.response.rect;
            let bar_color = Color32::from_rgba_unmultiplied(
                dot_color.r(),
                dot_color.g(),
                dot_color.b(),
                if palette.dark { 75 } else { 95 },
            );
            ui.painter().line_segment(
                [
                    egui::pos2(rect.left() + 10.0, rect.bottom() - 1.0),
                    egui::pos2(rect.right() - 10.0, rect.bottom() - 1.0),
                ],
                egui::Stroke::new(1.5_f32, bar_color),
            );
        },
    );
}

/// Left main workspace for Overview tab: clean Argus-style Adapter Table + Active Configuration Table.
pub fn show_overview_main(
    ui: &mut Ui,
    palette: &Palette,
    adapters: &[AdapterInfo],
    selected_guid: &str,
    snapshot: Option<&AdapterSnapshot>,
    search_query: &str,
) -> Option<InspectorAction> {
    let mut action: Option<InspectorAction> = None;
    let q = search_query.trim().to_ascii_lowercase();

    egui::ScrollArea::vertical().show(ui, |ui| {
        // 1. All Network Adapters Table (Argus process-table style)
        glass_card(ui, palette, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{} 个网络适配器", adapters.len()))
                        .size(13.5)
                        .strong()
                        .color(palette.text_primary),
                );
                ui.label(
                    RichText::new("· 单击行切换当前目标网卡")
                        .size(11.5)
                        .color(palette.text_muted),
                );
            });
            ui.add_space(6.0);

            // Table header
            ui.horizontal(|ui| {
                ui.add_sized([155.0, 18.0], egui::Label::new(RichText::new("名称").size(11.5).color(palette.text_muted)));
                ui.add_sized([68.0, 18.0], egui::Label::new(RichText::new("状态").size(11.5).color(palette.text_muted)));
                ui.add_sized([68.0, 18.0], egui::Label::new(RichText::new("类型").size(11.5).color(palette.text_muted)));
                ui.add_sized([82.0, 18.0], egui::Label::new(RichText::new("速率").size(11.5).color(palette.text_muted)));
                ui.add_sized([132.0, 18.0], egui::Label::new(RichText::new("MAC 地址").size(11.5).color(palette.text_muted)));
                ui.label(RichText::new("模式").size(11.5).color(palette.text_muted));
            });
            ui.separator();

            for (i, card) in adapters.iter().enumerate() {
                if !q.is_empty() {
                    let hay = format!("{} {} {} {}", card.name, card.description, card.mac_address, card.adapter_type.label())
                        .to_ascii_lowercase();
                    if !hay.contains(&q) {
                        continue;
                    }
                }
                let is_sel = card.guid == selected_guid;
                let bg = if is_sel {
                    palette.accent_soft
                } else if i % 2 == 1 {
                    palette.row_alt
                } else {
                    Color32::TRANSPARENT
                };

                let row_resp = egui::Frame::new()
                    .fill(bg)
                    .corner_radius(egui::CornerRadius::same(5))
                    .inner_margin(egui::Margin::symmetric(6, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let icon = match card.adapter_type {
                                AdapterType::WiFi => Icon::Wifi,
                                _ => Icon::Ethernet,
                            };
                            let (ir, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                            paint_icon(
                                ui.painter(),
                                icon,
                                ir,
                                if card.status == LinkStatus::Up {
                                    palette.accent
                                } else {
                                    palette.text_muted
                                },
                            );

                            ui.add_sized(
                                [134.0, 18.0],
                                egui::Label::new(
                                    RichText::new(&card.name)
                                        .strong()
                                        .color(palette.text_primary),
                                )
                                .truncate(),
                            );

                            let (s_bg, s_fg) = match card.status {
                                LinkStatus::Up => (palette.success_bg, palette.success),
                                LinkStatus::Disabled => (palette.danger_bg, palette.danger),
                                _ => (palette.warning_bg, palette.warning),
                            };
                            ui.allocate_ui(vec2(68.0, 20.0), |ui| {
                                status_pill(ui, card.status.label(), s_bg, s_fg);
                            });

                            ui.add_sized(
                                [68.0, 18.0],
                                egui::Label::new(
                                    RichText::new(card.adapter_type.label())
                                        .size(12.0)
                                        .color(palette.text_secondary),
                                ),
                            );
                            ui.add_sized(
                                [82.0, 18.0],
                                egui::Label::new(
                                    RichText::new(card.format_speed())
                                        .monospace()
                                        .size(12.0)
                                        .color(palette.text_primary),
                                ),
                            );
                            ui.add_sized(
                                [132.0, 18.0],
                                egui::Label::new(
                                    RichText::new(&card.mac_address)
                                        .monospace()
                                        .size(11.5)
                                        .color(palette.text_secondary),
                                ),
                            );
                            ui.label(
                                RichText::new(if card.dhcp_enabled { "DHCP" } else { "静态" })
                                    .size(11.5)
                                    .color(if card.dhcp_enabled {
                                        palette.emerald
                                    } else {
                                        palette.cyan
                                    }),
                            );
                        });
                    })
                    .response
                    .interact(Sense::click());

                if row_resp.clicked() && !is_sel {
                    action = Some(InspectorAction::SelectAdapter(card.guid.clone()));
                }
            }
        });

        ui.add_space(10.0);

        // 2. Active IPv4 / IPv6 / Gateway / DNS Details Table
        if let Some(snap) = snapshot {
            glass_card(ui, palette, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("当前生效网络配置")
                            .size(13.5)
                            .strong()
                            .color(palette.text_primary),
                    );
                    if snap.duplicate {
                        status_pill(ui, "检测到 IP 地址冲突", palette.danger_bg, palette.danger);
                    } else if !snap.warning.is_empty() {
                        status_pill(ui, &snap.warning, palette.warning_bg, palette.warning);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("复制整份摘要").clicked() {
                            action = Some(InspectorAction::CopyText {
                                label: "整份网卡配置摘要".to_string(),
                                value: snap.format_summary(),
                            });
                        }
                    });
                });
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(4.0);

                egui::Grid::new("overview_live_cfg_grid")
                    .num_columns(3)
                    .spacing([14.0, 6.0])
                    .show(ui, |ui| {
                        // IPv4 rows
                        if snap.live_ipv4.is_empty() {
                            ui.label(RichText::new("IPv4 地址").size(12.0).color(palette.text_muted));
                            ui.label(RichText::new("无生效 IPv4 地址").color(palette.text_muted));
                            ui.label("");
                            ui.end_row();
                        } else {
                            for (idx, addr) in snap.live_ipv4.iter().enumerate() {
                                ui.label(
                                    RichText::new(if idx == 0 { "IPv4 地址" } else { "" })
                                        .size(12.0)
                                        .color(palette.text_muted),
                                );
                                ui.label(
                                    RichText::new(format!("{}   (掩码 {})", addr.cidr(), addr.mask))
                                        .monospace()
                                        .size(12.5)
                                        .color(palette.text_primary),
                                );
                                if ui.small_button("复制").clicked() {
                                    action = Some(InspectorAction::CopyText {
                                        label: "IPv4 地址".into(),
                                        value: addr.ip.clone(),
                                    });
                                }
                                ui.end_row();
                            }
                        }

                        // Gateway rows
                        if snap.live_gateways.is_empty() {
                            ui.label(RichText::new("默认网关").size(12.0).color(palette.text_muted));
                            ui.label(RichText::new("无").color(palette.text_muted));
                            ui.label("");
                            ui.end_row();
                        } else {
                            for (idx, gw) in snap.live_gateways.iter().enumerate() {
                                ui.label(
                                    RichText::new(if idx == 0 { "默认网关" } else { "" })
                                        .size(12.0)
                                        .color(palette.text_muted),
                                );
                                ui.label(RichText::new(gw).monospace().size(12.5));
                                ui.horizontal(|ui| {
                                    if ui.small_button("复制").clicked() {
                                        action = Some(InspectorAction::CopyText {
                                            label: "默认网关".into(),
                                            value: gw.clone(),
                                        });
                                    }
                                    if ui.small_button("Ping").clicked() {
                                        action = Some(InspectorAction::QuickPing(gw.clone()));
                                    }
                                });
                                ui.end_row();
                            }
                        }

                        // DNS rows
                        if snap.live_dns.is_empty() {
                            ui.label(RichText::new("DNS 服务器").size(12.0).color(palette.text_muted));
                            ui.label(RichText::new("自动获取").color(palette.text_muted));
                            ui.label("");
                            ui.end_row();
                        } else {
                            for (idx, dns) in snap.live_dns.iter().enumerate() {
                                ui.label(
                                    RichText::new(if idx == 0 { "DNS 服务器" } else { "" })
                                        .size(12.0)
                                        .color(palette.text_muted),
                                );
                                ui.label(RichText::new(dns).monospace().size(12.5));
                                ui.horizontal(|ui| {
                                    if ui.small_button("复制").clicked() {
                                        action = Some(InspectorAction::CopyText {
                                            label: "DNS 服务器".into(),
                                            value: dns.clone(),
                                        });
                                    }
                                    if ui.small_button("Ping").clicked() {
                                        action = Some(InspectorAction::QuickPing(dns.clone()));
                                    }
                                });
                                ui.end_row();
                            }
                        }

                        // IPv6 rows
                        for (idx, v6) in snap.live_ipv6.iter().enumerate() {
                            ui.label(
                                RichText::new(if idx == 0 { "IPv6 地址" } else { "" })
                                    .size(12.0)
                                    .color(palette.text_muted),
                            );
                            ui.label(
                                RichText::new(v6)
                                    .monospace()
                                    .size(11.5)
                                    .color(palette.text_secondary),
                            );
                            if ui.small_button("复制").clicked() {
                                action = Some(InspectorAction::CopyText {
                                    label: "IPv6 地址".into(),
                                    value: v6.clone(),
                                });
                            }
                            ui.end_row();
                        }
                    });
            });
        }
    });

    action
}

/// Right Collapsible Detail Inspector Sidebar (modeled directly on Argus's right "本机配置" panel!).
pub fn show_right_inspector_sidebar(
    ui: &mut Ui,
    palette: &Palette,
    snapshot: Option<&AdapterSnapshot>,
    busy: bool,
) -> Option<InspectorAction> {
    let mut action: Option<InspectorAction> = None;

    glass_card(ui, palette, |ui| {
        ui.set_min_height(ui.available_height() - 4.0);

        // Header
        ui.horizontal(|ui| {
            let (ir, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
            paint_icon(ui.painter(), Icon::Network, ir, palette.text_primary);
            ui.label(RichText::new("网卡详情").size(15.0).strong().color(palette.text_primary));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(snap) = snapshot {
                    if icon_button(
                        ui,
                        Icon::Copy,
                        26.0,
                        palette.text_secondary,
                        palette.card_hover,
                        "复制整份网卡配置摘要",
                    )
                    .clicked()
                    {
                        action = Some(InspectorAction::CopyText {
                            label: "整份网卡配置摘要".into(),
                            value: snap.format_summary(),
                        });
                    }
                }
                if icon_button(
                    ui,
                    Icon::Refresh,
                    26.0,
                    palette.text_secondary,
                    palette.card_hover,
                    "刷新当前网卡状态",
                )
                .clicked()
                    && !busy
                {
                    action = Some(InspectorAction::Refresh);
                }
            });
        });

        ui.add_space(6.0);
        ui.separator();
        ui.add_space(8.0);

        let Some(snap) = snapshot else {
            ui.label(RichText::new("正在读取网卡信息…").color(palette.text_muted));
            return;
        };
        let Some(info) = &snap.adapter else {
            return;
        };

        egui::ScrollArea::vertical()
            .id_salt("right_inspector_scroll")
            .show(ui, |ui| {
                // Row 1: Adapter Hardware
                let icon = match info.adapter_type {
                    AdapterType::WiFi => Icon::Wifi,
                    _ => Icon::Ethernet,
                };
                sidebar_spec_item(
                    ui,
                    palette,
                    icon,
                    Color32::from_rgba_unmultiplied(56, 189, 248, 30),
                    palette.cyan,
                    info.adapter_type.label(),
                    &info.name,
                    &info.description,
                );
                ui.add_space(10.0);

                // Row 2: Hardware / MAC / Speed / MTU
                sidebar_spec_item(
                    ui,
                    palette,
                    Icon::Hardware,
                    Color32::from_rgba_unmultiplied(167, 139, 250, 30),
                    palette.purple,
                    "硬件与链路",
                    &info.mac_address,
                    &format!("{} · MTU {} · 索引 #{}", info.format_speed(), info.mtu, info.if_index),
                );
                ui.add_space(10.0);

                // Row 3: IPv4
                let ips = snap.display_ipv4_list();
                let ip_line = if ips.is_empty() {
                    "无 IPv4".to_string()
                } else {
                    ips.join("\n")
                };
                sidebar_spec_item(
                    ui,
                    palette,
                    Icon::Gateway,
                    Color32::from_rgba_unmultiplied(52, 211, 153, 30),
                    palette.emerald,
                    if snap.settings.dhcp { "IPv4 (DHCP)" } else { "IPv4 (静态)" },
                    &ip_line,
                    &format!(
                        "网关 {}",
                        snap.live_gateways
                            .first()
                            .map(String::as_str)
                            .unwrap_or("无")
                    ),
                );
                ui.add_space(10.0);

                // Row 4: DNS
                let dns_line = if snap.live_dns.is_empty() {
                    "自动获取".to_string()
                } else {
                    snap.live_dns.join(" · ")
                };
                sidebar_spec_item(
                    ui,
                    palette,
                    Icon::Dns,
                    Color32::from_rgba_unmultiplied(245, 158, 11, 30),
                    palette.amber,
                    "DNS 服务器",
                    &dns_line,
                    &format!("GUID {}", &info.guid),
                );
                ui.add_space(10.0);

                // Row 5: DHCP Lease
                let dhcp_title = if snap.settings.dhcp { "DHCP 已启用" } else { "DHCP 已关闭" };
                let dhcp_sub = if !info.dhcp_server.is_empty() {
                    let lease = info.lease_expires.as_deref().unwrap_or("—");
                    format!("服务器 {} · 到期 {}", info.dhcp_server, lease)
                } else {
                    "手动静态地址模式".to_string()
                };
                sidebar_spec_item(
                    ui,
                    palette,
                    Icon::Dhcp,
                    Color32::from_rgba_unmultiplied(244, 114, 182, 28),
                    palette.rose,
                    "DHCP 租约",
                    dhcp_title,
                    &dhcp_sub,
                );

                ui.add_space(12.0);
                ui.separator();
                ui.add_space(8.0);

                // Quick Adapter Controls
                ui.label(RichText::new("快捷控制").size(11.5).color(palette.text_muted));
                ui.add_space(5.0);
                ui.horizontal_wrapped(|ui| {
                    let is_disabled = info.status == LinkStatus::Disabled;
                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(if is_disabled { "启用网卡" } else { "禁用网卡" }),
                        )
                        .clicked()
                    {
                        action = Some(InspectorAction::ToggleAdapter {
                            enable: is_disabled,
                        });
                    }
                    if ui
                        .add_enabled(!busy, egui::Button::new("释放 DHCP"))
                        .clicked()
                    {
                        action = Some(InspectorAction::DhcpRelease);
                    }
                    if ui
                        .add_enabled(!busy, egui::Button::new("续约 DHCP"))
                        .clicked()
                    {
                        action = Some(InspectorAction::DhcpRenew);
                    }
                    if ui
                        .add_enabled(!busy, egui::Button::new("刷新 DNS"))
                        .clicked()
                    {
                        action = Some(InspectorAction::FlushDns);
                    }
                });
            });
    });

    action
}

#[allow(clippy::too_many_arguments)]
fn sidebar_spec_item(
    ui: &mut Ui,
    palette: &Palette,
    icon: Icon,
    icon_bg: Color32,
    icon_fg: Color32,
    category: &str,
    primary: &str,
    secondary: &str,
) {
    ui.horizontal_top(|ui| {
        paint_badge_icon(ui, icon, icon_bg, icon_fg, 30.0);
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.label(RichText::new(category).size(11.0).color(palette.text_muted));
            ui.label(
                RichText::new(primary)
                    .size(12.5)
                    .strong()
                    .color(palette.text_primary),
            );
            ui.label(
                RichText::new(secondary)
                    .size(11.0)
                    .color(palette.text_secondary),
            );
        });
    });
}
