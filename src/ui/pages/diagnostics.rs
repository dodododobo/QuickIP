//! WinUI 3 `现场诊断` (Field Diagnostics) Full Native Page (`快速 Ping` / `ARP 邻居表` / `/24 网段快扫`).

use crate::network::{lookup_mac_vendor, ArpEntry};
use crate::ui::controls::{
    winui_accent_btn, winui_badge, winui_infobar, winui_pivot_tab, winui_surface_card,
    winui_toggle_switch,
};
use crate::ui::pages::render_status_infobar;
use crate::ui::tokens::WinUiTokens;
use crate::ui::view_model::{DiagnosticsTab, InfoBarSeverity, QuickIpViewModel};
use egui::{vec2, Align, Color32, Frame, Layout, Margin, Rect, RichText, Stroke, Ui};

pub fn render(ctx: &egui::Context, ui: &mut Ui, tokens: &WinUiTokens, vm: &mut QuickIpViewModel) {
    // Header + Pivot Tabs
    Frame::new()
        .fill(Color32::TRANSPARENT)
        .inner_margin(Margin {
            left: 24,
            right: 24,
            top: 16,
            bottom: 0,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("现场诊断")
                        .size(20.0)
                        .strong()
                        .color(tokens.text),
                );
                if let Some(snap) = &vm.snapshot {
                    let adapter_name = snap
                        .adapter
                        .as_ref()
                        .map(|a| a.name.as_str())
                        .unwrap_or("未选定网卡");
                    let primary_ip = snap
                        .live_ipv4
                        .first()
                        .map(|a| a.cidr())
                        .unwrap_or_else(|| "无 IPv4".to_string());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        winui_badge(
                            ui,
                            &format!("{adapter_name} · {primary_ip}"),
                            tokens.subtle_hover,
                            tokens.text_secondary,
                        );
                    });
                }
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if winui_pivot_tab(
                    ui,
                    tokens,
                    vm.diagnostics.tab == DiagnosticsTab::Ping,
                    "快速 Ping",
                ) {
                    vm.diagnostics.tab = DiagnosticsTab::Ping;
                }
                if winui_pivot_tab(
                    ui,
                    tokens,
                    vm.diagnostics.tab == DiagnosticsTab::Arp,
                    "ARP 邻居表",
                ) {
                    vm.diagnostics.tab = DiagnosticsTab::Arp;
                    if vm.diagnostics.arp_entries.is_empty() && !vm.diagnostics.arp_busy {
                        vm.trigger_arp_refresh(ctx);
                    }
                }
                if winui_pivot_tab(
                    ui,
                    tokens,
                    vm.diagnostics.tab == DiagnosticsTab::Scan24,
                    "/24 网段快扫",
                ) {
                    vm.diagnostics.tab = DiagnosticsTab::Scan24;
                }
            });
        });

    // Hairline divider under Pivot strip
    let div_rect = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 1.0_f32));
    ui.painter().rect_filled(div_rect, 0.0, tokens.divider);
    ui.allocate_space(vec2(ui.available_width(), 1.0_f32));

    // Page Content
    Frame::new()
        .fill(Color32::TRANSPARENT)
        .inner_margin(Margin::symmetric(24, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            render_status_infobar(ui, tokens, vm);

            match vm.diagnostics.tab {
                DiagnosticsTab::Ping => render_ping_tab(ctx, ui, tokens, vm),
                DiagnosticsTab::Arp => render_arp_tab(ctx, ui, tokens, vm),
                DiagnosticsTab::Scan24 => render_scan_tab(ctx, ui, tokens, vm),
            }
        });
}

fn render_ping_tab(
    ctx: &egui::Context,
    ui: &mut Ui,
    tokens: &WinUiTokens,
    vm: &mut QuickIpViewModel,
) {
    let mut trigger_target: Option<(String, u32)> = None;

    ui.horizontal(|ui| {
        let input_w = (ui.available_width() - 210.0).max(200.0);
        let resp = ui.add(
            egui::TextEdit::singleline(&mut vm.diagnostics.ping_target)
                .font(egui::TextStyle::Monospace)
                .hint_text("输入目标 IPv4，如 192.168.10.1")
                .desired_width(input_w),
        );
        let enter_hit = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

        egui::ComboBox::from_id_salt("diag_page_ping_count")
            .selected_text(format!("{} 次", vm.diagnostics.ping_count))
            .width(76.0)
            .show_ui(ui, |ui| {
                for c in [4u32, 8, 16] {
                    ui.selectable_value(&mut vm.diagnostics.ping_count, c, format!("{c} 次"));
                }
            });

        let can_run = !vm.diagnostics.ping_busy && !vm.diagnostics.ping_target.trim().is_empty();
        let label = if vm.diagnostics.ping_busy {
            "测试中…"
        } else {
            "开始 Ping"
        };
        if winui_accent_btn(ui, tokens, label, 96.0, can_run) || (enter_hit && can_run) {
            trigger_target = Some((
                vm.diagnostics.ping_target.trim().to_string(),
                vm.diagnostics.ping_count,
            ));
        }
        if vm.diagnostics.ping_busy {
            ui.spinner();
        }
    });

    ui.add_space(8.0);

    let gw_opt = vm.snapshot.as_ref().and_then(|s| {
        s.live_gateways.first().cloned().or_else(|| {
            if s.settings.gateway.trim().is_empty() {
                None
            } else {
                Some(s.settings.gateway.trim().to_string())
            }
        })
    });
    let dns_opt = vm
        .snapshot
        .as_ref()
        .and_then(|s| s.live_dns.first().cloned().or_else(|| s.settings.dns.first().cloned()));

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("快捷目标：")
                .size(12.0)
                .color(tokens.text_secondary),
        );
        if let Some(gw) = gw_opt {
            if ui
                .add_enabled(
                    !vm.diagnostics.ping_busy,
                    egui::Button::new(RichText::new(format!("网关 ({gw})")).size(12.0))
                        .min_size(vec2(0.0, 26.0)),
                )
                .clicked()
            {
                vm.diagnostics.ping_target = gw.clone();
                trigger_target = Some((gw, vm.diagnostics.ping_count));
            }
        }
        if let Some(dns) = dns_opt {
            if ui
                .add_enabled(
                    !vm.diagnostics.ping_busy,
                    egui::Button::new(RichText::new(format!("DNS ({dns})")).size(12.0))
                        .min_size(vec2(0.0, 26.0)),
                )
                .clicked()
            {
                vm.diagnostics.ping_target = dns.clone();
                trigger_target = Some((dns, vm.diagnostics.ping_count));
            }
        }
        if ui
            .add_enabled(
                !vm.diagnostics.ping_busy,
                egui::Button::new(RichText::new("223.5.5.5").size(12.0))
                    .min_size(vec2(0.0, 26.0)),
            )
            .clicked()
        {
            vm.diagnostics.ping_target = "223.5.5.5".to_string();
            trigger_target = Some(("223.5.5.5".to_string(), vm.diagnostics.ping_count));
        }
    });

    ui.add_space(12.0);

    if let Some(err) = vm.diagnostics.ping_error.clone() {
        let _ = winui_infobar(ui, tokens, InfoBarSeverity::Error, "Ping 失败", &err, None, false);
        ui.add_space(10.0);
    }

    if let Some(res) = vm.diagnostics.ping_result.clone() {
        let loss = res.loss_percent();
        let (badge_bg, badge_fg) = if res.received == 0 {
            (tokens.danger_bg, tokens.danger)
        } else if loss > 0 {
            (tokens.warning_bg, tokens.warning)
        } else {
            (tokens.success_bg, tokens.success)
        };
        let stats_text = match (res.min_ms, res.avg_ms, res.max_ms) {
            (Some(min), Some(avg), Some(max)) => {
                format!(
                    "已发 {} / 收到 {} · 最小 {min} / 平均 {avg} / 最大 {max} ms",
                    res.sent, res.received
                )
            }
            _ => format!("已发 {} / 收到 {}", res.sent, res.received),
        };

        winui_surface_card(ui, tokens, Margin::same(16), |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(&res.target)
                        .monospace()
                        .size(14.0)
                        .strong()
                        .color(tokens.text),
                );
                winui_badge(ui, &format!("{loss}% 丢包"), badge_bg, badge_fg);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("复制结果").size(12.0).color(tokens.accent),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE),
                        )
                        .clicked()
                    {
                        let mut lines = vec![format!("Ping {} ({stats_text})", res.target)];
                        for h in &res.hops {
                            lines.push(format!("#{} {}", h.seq, h.message));
                        }
                        ctx.copy_text(lines.join("\n"));
                        vm.set_info(
                            InfoBarSeverity::Success,
                            "已复制",
                            format!("已复制 {} 的 Ping 测试结果。", res.target),
                        );
                    }
                    ui.label(
                        RichText::new(&stats_text)
                            .size(12.0)
                            .color(tokens.text_secondary),
                    );
                });
            });
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);

            egui::ScrollArea::vertical()
                .id_salt("diag_page_ping_hops")
                .max_height((ui.available_height() - 16.0).max(180.0))
                .show(ui, |ui| {
                    for hop in &res.hops {
                        let line = match (hop.success, hop.rtt_ms, hop.ttl) {
                            (true, Some(rtt), Some(ttl)) => {
                                format!(
                                    "#{:<2} 来自 {} 的回复：时间 = {} ms  TTL = {}",
                                    hop.seq, res.target, rtt, ttl
                                )
                            }
                            (true, Some(rtt), None) => {
                                format!("#{:<2} 来自 {} 的回复：时间 = {} ms", hop.seq, res.target, rtt)
                            }
                            _ => format!("#{:<2} {}", hop.seq, hop.message),
                        };
                        ui.label(
                            RichText::new(line)
                                .monospace()
                                .size(12.5)
                                .color(if hop.success {
                                    tokens.text
                                } else {
                                    tokens.danger
                                }),
                        );
                        ui.add_space(3.0);
                    }
                });
        });
    } else if !vm.diagnostics.ping_busy {
        winui_surface_card(ui, tokens, Margin::same(22), |ui| {
            ui.label(
                RichText::new("输入目标 IP 或点击上方快捷目标，快速验证 PLC、工业相机、网关或 DNS 连通性。")
                    .size(13.0)
                    .color(tokens.text_secondary),
            );
        });
    }

    if let Some((target, count)) = trigger_target {
        vm.trigger_ping(ctx, target, count);
    }
}

fn render_arp_tab(
    ctx: &egui::Context,
    ui: &mut Ui,
    tokens: &WinUiTokens,
    vm: &mut QuickIpViewModel,
) {
    let current_if = vm
        .snapshot
        .as_ref()
        .and_then(|s| s.adapter.as_ref().map(|a| a.if_index));

    let mut refresh_clicked = false;
    ui.horizontal(|ui| {
        let filter_w = (ui.available_width() - 230.0).max(180.0);
        ui.add(
            egui::TextEdit::singleline(&mut vm.diagnostics.arp_filter)
                .hint_text("筛选 IP / MAC / 厂商（如 Siemens, Hikvision）…")
                .desired_width(filter_w),
        );
        ui.add_space(4.0);
        let _ = winui_toggle_switch(ui, tokens, &mut vm.diagnostics.arp_current_only, true);
        ui.label(
            RichText::new("仅当前网卡")
                .size(12.5)
                .color(tokens.text),
        );

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add_enabled(
                    !vm.diagnostics.arp_busy,
                    egui::Button::new("刷新").min_size(vec2(64.0, 30.0)),
                )
                .clicked()
            {
                refresh_clicked = true;
            }
            if vm.diagnostics.arp_busy {
                ui.spinner();
            }
        });
    });

    ui.add_space(10.0);

    if let Some(err) = vm.diagnostics.arp_error.clone() {
        let _ = winui_infobar(ui, tokens, InfoBarSeverity::Error, "读取 ARP 失败", &err, None, false);
        ui.add_space(8.0);
    }

    let q = vm.diagnostics.arp_filter.trim().to_ascii_lowercase();
    let entries = vm.diagnostics.arp_entries.clone();
    let filtered: Vec<&ArpEntry> = entries
        .iter()
        .filter(|e| {
            if vm.diagnostics.arp_current_only {
                if let Some(idx) = current_if {
                    if e.if_index != idx {
                        return false;
                    }
                }
            }
            if q.is_empty() {
                return true;
            }
            let vendor = lookup_mac_vendor(&e.mac).to_ascii_lowercase();
            e.ip.to_ascii_lowercase().contains(&q)
                || e.mac.to_ascii_lowercase().contains(&q)
                || e.entry_type.to_ascii_lowercase().contains(&q)
                || e.adapter_name.to_ascii_lowercase().contains(&q)
                || vendor.contains(&q)
        })
        .collect();

    ui.label(
        RichText::new(format!(
            "显示 {} / 共 {} 条 ARP 邻居记录",
            filtered.len(),
            entries.len()
        ))
        .size(12.0)
        .color(tokens.text_secondary),
    );
    ui.add_space(6.0);

    let mut ping_ip: Option<String> = None;
    let mut copy_item: Option<(String, String)> = None;

    winui_surface_card(ui, tokens, Margin::same(12), |ui| {
        egui::ScrollArea::vertical()
            .id_salt("diag_page_arp_scroll")
            .max_height((ui.available_height() - 16.0).max(200.0))
            .show(ui, |ui| {
                if filtered.is_empty() {
                    ui.label(
                        RichText::new(if vm.diagnostics.arp_busy {
                            "正在读取系统 ARP 表…"
                        } else {
                            "暂无匹配的 ARP 邻居记录。"
                        })
                        .size(12.5)
                        .color(tokens.text_secondary),
                    );
                    return;
                }
                egui::Grid::new("diag_page_arp_grid")
                    .num_columns(4)
                    .striped(true)
                    .spacing([22.0, 8.0])
                    .min_col_width(88.0)
                    .show(ui, |ui| {
                        ui.label(RichText::new("IPv4 地址").size(12.0).strong().color(tokens.text_secondary));
                        ui.label(RichText::new("MAC 地址与厂商").size(12.0).strong().color(tokens.text_secondary));
                        ui.label(RichText::new("类型").size(12.0).strong().color(tokens.text_secondary));
                        ui.label(RichText::new("操作").size(12.0).strong().color(tokens.text_secondary));
                        ui.end_row();

                        for entry in filtered {
                            ui.label(RichText::new(&entry.ip).monospace().size(12.5).color(tokens.text));
                            let vendor = lookup_mac_vendor(&entry.mac);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&entry.mac)
                                        .monospace()
                                        .size(12.0)
                                        .color(tokens.text_secondary),
                                );
                                if !vendor.is_empty() {
                                    winui_badge(ui, vendor, tokens.subtle_hover, tokens.text);
                                }
                            });
                            let typ = if vm.diagnostics.arp_current_only {
                                entry.entry_type.clone()
                            } else {
                                format!("{} · {}", entry.adapter_name, entry.entry_type)
                            };
                            ui.label(RichText::new(typ).size(12.0).color(tokens.text_secondary));
                            ui.horizontal(|ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Ping").size(11.5).color(tokens.accent),
                                        )
                                        .min_size(vec2(0.0, 24.0)),
                                    )
                                    .clicked()
                                {
                                    ping_ip = Some(entry.ip.clone());
                                }
                                if ui
                                    .add(
                                        egui::Button::new(RichText::new("复制").size(11.5))
                                            .min_size(vec2(0.0, 24.0)),
                                    )
                                    .clicked()
                                {
                                    copy_item = Some((
                                        format!("{} {}", entry.ip, entry.mac),
                                        format!("已复制 {}", entry.ip),
                                    ));
                                }
                            });
                            ui.end_row();
                        }
                    });
            });
    });

    if refresh_clicked {
        vm.trigger_arp_refresh(ctx);
    }
    if let Some(ip) = ping_ip {
        vm.diagnostics.tab = DiagnosticsTab::Ping;
        vm.diagnostics.ping_target = ip.clone();
        let count = vm.diagnostics.ping_count;
        vm.trigger_ping(ctx, ip, count);
    }
    if let Some((val, msg)) = copy_item {
        ctx.copy_text(val);
        vm.set_info(InfoBarSeverity::Success, "已复制", msg);
    }
}

fn render_scan_tab(
    ctx: &egui::Context,
    ui: &mut Ui,
    tokens: &WinUiTokens,
    vm: &mut QuickIpViewModel,
) {
    let mut trigger_subnet: Option<String> = None;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("目标网段")
                .size(13.0)
                .color(tokens.text_secondary),
        );
        let input_w = (ui.available_width() - 224.0).max(180.0);
        let resp = ui.add(
            egui::TextEdit::singleline(&mut vm.diagnostics.scan_subnet)
                .font(egui::TextStyle::Monospace)
                .hint_text("192.168.10.0/24")
                .desired_width(input_w),
        );
        let enter_hit = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

        let can_scan = !vm.diagnostics.scan_busy && !vm.diagnostics.scan_subnet.trim().is_empty();
        let lbl = if vm.diagnostics.scan_busy {
            "扫描中…"
        } else {
            "开始快扫 (1–254)"
        };
        if winui_accent_btn(ui, tokens, lbl, 134.0, can_scan) || (enter_hit && can_scan) {
            trigger_subnet = Some(vm.diagnostics.scan_subnet.trim().to_string());
        }
        if vm.diagnostics.scan_busy {
            ui.spinner();
        }
    });

    ui.add_space(10.0);

    if let Some(err) = vm.diagnostics.scan_error.clone() {
        let _ = winui_infobar(ui, tokens, InfoBarSeverity::Error, "扫描失败", &err, None, false);
        ui.add_space(8.0);
    }

    let mut ping_ip: Option<String> = None;
    let mut copy_item: Option<(String, String)> = None;

    if let Some(res) = vm.diagnostics.scan_result.clone() {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "网段 {} · 发现 {} 台存活主机 · 耗时 {} ms（32 线程并发 ICMP + ARP）",
                    res.subnet,
                    res.hosts.len(),
                    res.duration_ms
                ))
                .size(12.0)
                .color(tokens.text_secondary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("复制列表").size(12.0).color(tokens.accent),
                        )
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE),
                    )
                    .clicked()
                {
                    let lines: Vec<String> = res
                        .hosts
                        .iter()
                        .map(|h| {
                            let rtt = if h.is_self {
                                "本机".to_string()
                            } else {
                                h.rtt_ms.map(|v| format!("{v}ms")).unwrap_or_else(|| "—".into())
                            };
                            format!("{}\t{}\t{}\t{}", h.ip, rtt, h.mac, h.note)
                        })
                        .collect();
                    copy_item = Some((lines.join("\n"), format!("已复制 {} 扫描结果", res.subnet)));
                }
            });
        });
        ui.add_space(6.0);
    }

    let scan_res = vm.diagnostics.scan_result.clone();
    winui_surface_card(ui, tokens, Margin::same(12), |ui| {
        egui::ScrollArea::vertical()
            .id_salt("diag_page_scan_scroll")
            .max_height((ui.available_height() - 16.0).max(200.0))
            .show(ui, |ui| {
                let Some(res) = &scan_res else {
                    ui.label(
                        RichText::new(if vm.diagnostics.scan_busy {
                            "正在并发探测 1–254 主机（ICMP + ARP 识别厂商）…"
                        } else {
                            "输入 /24 网段（如 192.168.10.0/24）后点击「开始快扫」，快速发现局域网存活设备与厂商。"
                        })
                        .size(12.5)
                        .color(tokens.text_secondary),
                    );
                    return;
                };
                if res.hosts.is_empty() {
                    ui.label(
                        RichText::new("未发现响应 ICMP 的存活主机（部分设备可能禁 ping）。")
                            .size(12.5)
                            .color(tokens.text_secondary),
                    );
                    return;
                }
                egui::Grid::new("diag_page_scan_grid")
                    .num_columns(5)
                    .striped(true)
                    .spacing([18.0, 8.0])
                    .min_col_width(68.0)
                    .show(ui, |ui| {
                        ui.label(RichText::new("存活 IP").size(12.0).strong().color(tokens.text_secondary));
                        ui.label(RichText::new("延迟").size(12.0).strong().color(tokens.text_secondary));
                        ui.label(RichText::new("ARP MAC").size(12.0).strong().color(tokens.text_secondary));
                        ui.label(RichText::new("设备 / 厂商").size(12.0).strong().color(tokens.text_secondary));
                        ui.label(RichText::new("操作").size(12.0).strong().color(tokens.text_secondary));
                        ui.end_row();

                        for host in &res.hosts {
                            ui.label(RichText::new(&host.ip).monospace().size(12.5).color(tokens.text));
                            if host.is_self {
                                winui_badge(ui, "本机", tokens.accent_soft, tokens.accent);
                            } else if let Some(rtt) = host.rtt_ms {
                                ui.label(
                                    RichText::new(format!("{rtt} ms"))
                                        .monospace()
                                        .size(12.0)
                                        .color(tokens.success),
                                );
                            } else {
                                ui.label(RichText::new("—").size(12.0).color(tokens.text_tertiary));
                            }
                            ui.label(
                                RichText::new(if host.mac.is_empty() { "—" } else { &host.mac })
                                    .monospace()
                                    .size(12.0)
                                    .color(tokens.text_secondary),
                            );
                            ui.label(
                                RichText::new(if host.note.is_empty() { "—" } else { &host.note })
                                    .size(12.0)
                                    .color(tokens.text_secondary),
                            );
                            ui.horizontal(|ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Ping").size(11.5).color(tokens.accent),
                                        )
                                        .min_size(vec2(0.0, 24.0)),
                                    )
                                    .clicked()
                                {
                                    ping_ip = Some(host.ip.clone());
                                }
                                if ui
                                    .add(
                                        egui::Button::new(RichText::new("复制").size(11.5))
                                            .min_size(vec2(0.0, 24.0)),
                                    )
                                    .clicked()
                                {
                                    copy_item = Some((
                                        host.ip.clone(),
                                        format!("已复制 {}", host.ip),
                                    ));
                                }
                            });
                            ui.end_row();
                        }
                    });
            });
    });

    if let Some(subnet) = trigger_subnet {
        vm.trigger_subnet_scan(ctx, subnet);
    }
    if let Some(ip) = ping_ip {
        vm.diagnostics.tab = DiagnosticsTab::Ping;
        vm.diagnostics.ping_target = ip.clone();
        let count = vm.diagnostics.ping_count;
        vm.trigger_ping(ctx, ip, count);
    }
    if let Some((val, msg)) = copy_item {
        ctx.copy_text(val);
        vm.set_info(InfoBarSeverity::Success, "已复制", msg);
    }
}
