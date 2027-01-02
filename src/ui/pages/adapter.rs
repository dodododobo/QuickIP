//! WinUI 3 `网卡概览` (Adapter Inspector & Quick Controls) Page.

use crate::network::{AdapterInfo, AdapterSnapshot, LinkStatus};
use crate::ui::controls::{
    paint_fluent_icon, winui_badge, winui_command_btn, winui_settings_card, winui_surface_card,
    winui_toggle_switch, FluentIcon,
};
use crate::ui::pages::render_status_infobar;
use crate::ui::tokens::WinUiTokens;
use crate::ui::view_model::{InfoBarSeverity, QuickIpViewModel};
use egui::{vec2, Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Ui};

pub fn render(ctx: &egui::Context, ui: &mut Ui, tokens: &WinUiTokens, vm: &mut QuickIpViewModel) {
    Frame::new()
        .fill(Color32::TRANSPARENT)
        .inner_margin(Margin::symmetric(24, 16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            // Page Header + CommandBar
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("网卡概览")
                        .size(20.0)
                        .strong()
                        .color(tokens.text),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if winui_command_btn(
                        ui,
                        tokens,
                        Some(FluentIcon::Refresh),
                        "刷新",
                        !vm.busy,
                        "重新读取网卡实时状态",
                    ) {
                        vm.trigger_refresh(ctx);
                    }
                    if let Some(summary) = vm.snapshot.as_ref().map(AdapterSnapshot::format_summary)
                    {
                        if winui_command_btn(
                            ui,
                            tokens,
                            Some(FluentIcon::Copy),
                            "复制整份摘要",
                            true,
                            "复制网卡名称、速率、MAC、IPv4/IPv6、网关与 DNS 摘要",
                        ) {
                            ctx.copy_text(summary);
                            vm.set_info(
                                InfoBarSeverity::Success,
                                "已复制",
                                "已将当前网卡完整配置摘要复制到剪贴板。",
                            );
                        }
                    }
                });
            });

            ui.add_space(8.0);
            render_status_infobar(ui, tokens, vm);

            egui::ScrollArea::vertical()
                .id_salt("winui_adapter_page_scroll")
                .show(ui, |ui| {
                    let Some(snap) = vm.snapshot.clone() else {
                        winui_surface_card(ui, tokens, Margin::same(20), |ui| {
                            ui.label(
                                RichText::new("正在读取目标网卡实时状态…")
                                    .size(13.0)
                                    .color(tokens.text_secondary),
                            );
                        });
                        return;
                    };

                    let info = snap.adapter.clone();
                    let name = info
                        .as_ref()
                        .map(|a| a.name.clone())
                        .unwrap_or_else(|| "未选定网卡".to_string());
                    let desc = info
                        .as_ref()
                        .map(|a| a.description.clone())
                        .unwrap_or_else(|| "—".to_string());
                    let speed = info
                        .as_ref()
                        .map(AdapterInfo::format_speed)
                        .unwrap_or_else(|| "—".to_string());
                    let kind = info
                        .as_ref()
                        .map(|a| a.adapter_type.label())
                        .unwrap_or("网络适配器");
                    let mac = info
                        .as_ref()
                        .map(|a| a.mac_address.clone())
                        .unwrap_or_else(|| "—".to_string());
                    let mtu = info.as_ref().map(|a| a.mtu).unwrap_or(0);
                    let if_index = info.as_ref().map(|a| a.if_index).unwrap_or(0);
                    let guid = info
                        .as_ref()
                        .map(|a| a.guid.clone())
                        .unwrap_or_else(|| "—".to_string());
                    let is_disabled = info
                        .as_ref()
                        .map(|a| a.status == LinkStatus::Disabled)
                        .unwrap_or(false);

                    // 1. Hero Adapter Status Card
                    winui_surface_card(ui, tokens, Margin::same(16), |ui| {
                        ui.horizontal(|ui| {
                            Frame::new()
                                .fill(tokens.accent_soft)
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::same(12))
                                .show(ui, |ui| {
                                    paint_fluent_icon(ui, FluentIcon::Adapter, 20.0, tokens.accent);
                                });
                            ui.add_space(6.0);
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(&name)
                                            .size(15.5)
                                            .strong()
                                            .color(tokens.text),
                                    );
                                    let (bg, fg, lbl) = if snap.duplicate {
                                        (tokens.danger_bg, tokens.danger, "IP 冲突".to_string())
                                    } else if is_disabled {
                                        (tokens.danger_bg, tokens.danger, "已禁用".to_string())
                                    } else if snap.connected {
                                        (
                                            tokens.success_bg,
                                            tokens.success,
                                            format!("已连接 · {speed}"),
                                        )
                                    } else {
                                        (
                                            tokens.subtle_hover,
                                            tokens.text_secondary,
                                            "未连接".to_string(),
                                        )
                                    };
                                    winui_badge(ui, &lbl, bg, fg);
                                });
                                ui.label(
                                    RichText::new(format!("{desc} · {kind} · 接口 #{if_index}"))
                                        .size(12.0)
                                        .color(tokens.text_secondary),
                                );
                            });

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(format!("MAC  {mac}"))
                                            .monospace()
                                            .size(12.0)
                                            .color(tokens.text_secondary),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "MTU {mtu} · {}",
                                            if snap.settings.dhcp { "DHCP" } else { "静态配置" }
                                        ))
                                        .monospace()
                                        .size(12.0)
                                        .color(tokens.text_secondary),
                                    );
                                });
                            });
                        });

                        if !snap.warning.is_empty() {
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(&snap.warning)
                                    .size(12.0)
                                    .color(tokens.danger),
                            );
                        }
                    });

                    ui.add_space(12.0);

                    // 2. Two-Column Property Cards (IPv4/Gateway + DNS/DHCP/GUID)
                    let ips = snap.display_ipv4_list();
                    let gw_str = snap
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
                        .unwrap_or_else(|| "无".to_string());
                    let dns_str = if !snap.live_dns.is_empty() {
                        snap.live_dns.join(", ")
                    } else if !snap.settings.dns.is_empty() {
                        snap.settings.dns.join(", ")
                    } else {
                        "自动获取".to_string()
                    };
                    let dhcp_srv = info
                        .as_ref()
                        .map(|a| {
                            if a.dhcp_server.is_empty() {
                                "—".to_string()
                            } else {
                                a.dhcp_server.clone()
                            }
                        })
                        .unwrap_or_else(|| "—".to_string());
                    let lease = info
                        .as_ref()
                        .and_then(|a| a.lease_expires.clone())
                        .unwrap_or_else(|| {
                            if snap.settings.dhcp {
                                "自动租约".to_string()
                            } else {
                                "静态配置".to_string()
                            }
                        });

                    ui.columns(2, |cols| {
                        winui_surface_card(&mut cols[0], tokens, Margin::same(14), |ui| {
                            ui.label(
                                RichText::new("当前生效 IPv4（点击任意项复制）")
                                    .size(12.0)
                                    .strong()
                                    .color(tokens.text_secondary),
                            );
                            ui.add_space(6.0);
                            if ips.is_empty() {
                                ui.label(
                                    RichText::new("无有效 IPv4 地址")
                                        .size(12.5)
                                        .color(tokens.text_tertiary),
                                );
                            } else {
                                ui.horizontal_wrapped(|ui| {
                                    for ip in &ips {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new(ip).monospace().size(12.0),
                                                )
                                                .min_size(vec2(0.0, 26.0)),
                                            )
                                            .clicked()
                                        {
                                            ctx.copy_text(ip.clone());
                                            vm.set_info(
                                                InfoBarSeverity::Success,
                                                "已复制",
                                                format!("已复制 IPv4 地址 {ip}"),
                                            );
                                        }
                                    }
                                });
                            }
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("默认网关：")
                                        .size(12.0)
                                        .color(tokens.text_secondary),
                                );
                                ui.label(
                                    RichText::new(&gw_str)
                                        .monospace()
                                        .size(12.5)
                                        .color(tokens.text),
                                );
                            });
                            if let Some(v6) = snap.live_ipv6.first() {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("IPv6：")
                                            .size(12.0)
                                            .color(tokens.text_secondary),
                                    );
                                    ui.label(
                                        RichText::new(v6)
                                            .monospace()
                                            .size(11.5)
                                            .color(tokens.text_secondary),
                                    );
                                });
                            }
                        });

                        winui_surface_card(&mut cols[1], tokens, Margin::same(14), |ui| {
                            ui.label(
                                RichText::new("DNS 与 DHCP 信息")
                                    .size(12.0)
                                    .strong()
                                    .color(tokens.text_secondary),
                            );
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("DNS：")
                                        .size(12.0)
                                        .color(tokens.text_secondary),
                                );
                                ui.label(
                                    RichText::new(&dns_str)
                                        .monospace()
                                        .size(12.0)
                                        .color(tokens.text),
                                );
                            });
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("DHCP 服务器：")
                                        .size(12.0)
                                        .color(tokens.text_secondary),
                                );
                                ui.label(
                                    RichText::new(&dhcp_srv)
                                        .monospace()
                                        .size(12.0)
                                        .color(tokens.text),
                                );
                            });
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("租约状态：")
                                        .size(12.0)
                                        .color(tokens.text_secondary),
                                );
                                ui.label(
                                    RichText::new(&lease).size(12.0).color(tokens.text),
                                );
                            });
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("GUID：")
                                        .size(12.0)
                                        .color(tokens.text_secondary),
                                );
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(&guid)
                                                .monospace()
                                                .size(11.0)
                                                .color(tokens.text_secondary),
                                        )
                                        .fill(Color32::TRANSPARENT)
                                        .stroke(egui::Stroke::NONE),
                                    )
                                    .on_hover_text("点击复制网卡 GUID")
                                    .clicked()
                                {
                                    ctx.copy_text(guid.clone());
                                    vm.set_info(
                                        InfoBarSeverity::Success,
                                        "已复制",
                                        format!("已复制 GUID {guid}"),
                                    );
                                }
                            });
                        });
                    });

                    ui.add_space(16.0);
                    ui.label(
                        RichText::new("快捷网卡控制")
                            .size(12.5)
                            .strong()
                            .color(tokens.text_secondary),
                    );
                    ui.add_space(6.0);

                    // Control Card 1: Enable/Disable Adapter via WinUI 3 ToggleSwitch
                    let mut enabled_flag = !is_disabled;
                    let toggled = winui_settings_card(
                        ui,
                        tokens,
                        None,
                        "启用网络适配器",
                        "禁用后该网卡仍保留在列表中，可随时重新开启",
                        None,
                        |ui| {
                            let changed = winui_toggle_switch(ui, tokens, &mut enabled_flag, !vm.busy);
                            ui.label(
                                RichText::new(if !is_disabled { "已启用" } else { "已禁用" })
                                    .size(12.0)
                                    .color(tokens.text_secondary),
                            );
                            changed
                        },
                    );
                    if toggled {
                        let enable = enabled_flag;
                        vm.trigger_adapter_control(
                            ctx,
                            if enable { "正在启用网卡…" } else { "正在禁用网卡…" },
                            move |b, a| {
                                b.set_adapter_enabled(a, enable)?;
                                Ok(if enable {
                                    format!("已启用网卡「{}」", a.name)
                                } else {
                                    format!("已禁用网卡「{}」", a.name)
                                })
                            },
                        );
                    }

                    ui.add_space(8.0);

                    // Control Card 2: DHCP Release / Renew
                    winui_settings_card(
                        ui,
                        tokens,
                        None,
                        "DHCP 租约操作",
                        "快速释放或重新向路由器申请 IPv4 地址租约",
                        None,
                        |ui| {
                            if ui
                                .add_enabled(
                                    !vm.busy,
                                    egui::Button::new("续约地址").min_size(vec2(80.0, 30.0)),
                                )
                                .clicked()
                            {
                                vm.trigger_adapter_control(
                                    ctx,
                                    "正在续约 DHCP 地址…",
                                    |b, a| b.dhcp_renew(a),
                                );
                            }
                            if ui
                                .add_enabled(
                                    !vm.busy,
                                    egui::Button::new("释放租约").min_size(vec2(80.0, 30.0)),
                                )
                                .clicked()
                            {
                                vm.trigger_adapter_control(
                                    ctx,
                                    "正在释放 DHCP 租约…",
                                    |b, a| b.dhcp_release(a),
                                );
                            }
                        },
                    );

                    ui.add_space(8.0);

                    // Control Card 3: Flush DNS
                    winui_settings_card(
                        ui,
                        tokens,
                        None,
                        "刷新 DNS 解析缓存",
                        "立即执行 ipconfig /flushdns 清除本机过期域名解析缓存",
                        None,
                        |ui| {
                            if ui
                                .add_enabled(
                                    !vm.busy,
                                    egui::Button::new("立即刷新").min_size(vec2(80.0, 30.0)),
                                )
                                .clicked()
                            {
                                vm.trigger_adapter_control(
                                    ctx,
                                    "正在刷新 DNS 缓存…",
                                    |b, _| b.flush_dns(),
                                );
                            }
                        },
                    );

                    ui.add_space(10.0);
                });
        });
}
