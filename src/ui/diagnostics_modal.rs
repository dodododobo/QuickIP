//! Lightweight WinUI 3 Field Diagnostics Modal (`快速 Ping`, `ARP 邻居表`, `/24 网段快扫`).

use crate::network::{lookup_mac_vendor, AdapterSnapshot, ArpEntry, PingSummary, ScanResult};
use crate::ui::theme::{compact_badge, winui_pivot_tab, WinUiPalette};
use egui::{vec2, Color32, CornerRadius, Frame, Margin, RichText, Stroke};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DiagnosticsTab {
    #[default]
    Ping,
    Arp,
    Scan24,
}

#[derive(Debug, Clone)]
pub struct DiagnosticsState {
    pub open: bool,
    pub tab: DiagnosticsTab,
    pub ping_target: String,
    pub ping_count: u32,
    pub ping_busy: bool,
    pub ping_result: Option<PingSummary>,
    pub ping_error: Option<String>,
    pub arp_filter: String,
    pub arp_current_only: bool,
    pub arp_busy: bool,
    pub arp_entries: Vec<ArpEntry>,
    pub arp_error: Option<String>,
    pub scan_subnet: String,
    pub scan_busy: bool,
    pub scan_result: Option<ScanResult>,
    pub scan_error: Option<String>,
}

impl Default for DiagnosticsState {
    fn default() -> Self {
        Self {
            open: false,
            tab: DiagnosticsTab::Ping,
            ping_target: String::new(),
            ping_count: 4,
            ping_busy: false,
            ping_result: None,
            ping_error: None,
            arp_filter: String::new(),
            arp_current_only: true,
            arp_busy: false,
            arp_entries: Vec::new(),
            arp_error: None,
            scan_subnet: String::new(),
            scan_busy: false,
            scan_result: None,
            scan_error: None,
        }
    }
}

pub enum DiagnosticsAction {
    RunPing { target: String, count: u32 },
    RefreshArp,
    RunScan { subnet: String },
    CopyText { value: String, label: String },
    Close,
}

pub fn show_diagnostics_modal(
    ctx: &egui::Context,
    palette: &WinUiPalette,
    state: &mut DiagnosticsState,
    snapshot: Option<&AdapterSnapshot>,
) -> Option<DiagnosticsAction> {
    if !state.open {
        return None;
    }

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.open = false;
        return Some(DiagnosticsAction::Close);
    }

    let mut action: Option<DiagnosticsAction> = None;

    egui::Window::new("quickip_diagnostics_modal")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .default_width(660.0)
        .max_width(680.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(
            Frame::new()
                .fill(palette.card_solid)
                .stroke(Stroke::new(1.0_f32, palette.stroke_strong))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(0)),
        )
        .show(ctx, |ui| {
            // Header band with adapter summary + WinUI 3 Pivot tabs
            Frame::new()
                .fill(palette.shell_bg)
                .corner_radius(CornerRadius {
                    nw: 10,
                    ne: 10,
                    sw: 0,
                    se: 0,
                })
                .inner_margin(Margin {
                    left: 20,
                    right: 20,
                    top: 16,
                    bottom: 0,
                })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("现场诊断")
                                .size(17.0)
                                .strong()
                                .color(palette.text),
                        );
                        if let Some(snap) = snapshot {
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
                            compact_badge(
                                ui,
                                &format!("{adapter_name} · {primary_ip}"),
                                palette.subtle_hover,
                                palette.text_secondary,
                            );
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("关闭").clicked() {
                                state.open = false;
                                action = Some(DiagnosticsAction::Close);
                            }
                        });
                    });

                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if winui_pivot_tab(
                            ui,
                            palette,
                            state.tab == DiagnosticsTab::Ping,
                            "快速 Ping",
                        ) {
                            state.tab = DiagnosticsTab::Ping;
                        }
                        if winui_pivot_tab(
                            ui,
                            palette,
                            state.tab == DiagnosticsTab::Arp,
                            "ARP 邻居表",
                        ) {
                            state.tab = DiagnosticsTab::Arp;
                            if state.arp_entries.is_empty() && !state.arp_busy {
                                action = Some(DiagnosticsAction::RefreshArp);
                            }
                        }
                        if winui_pivot_tab(
                            ui,
                            palette,
                            state.tab == DiagnosticsTab::Scan24,
                            "/24 网段快扫",
                        ) {
                            state.tab = DiagnosticsTab::Scan24;
                        }
                    });
                });

            // Hairline divider between header and body
            let sep_rect = egui::Rect::from_min_size(
                ui.cursor().min,
                vec2(ui.available_width(), 1.0_f32),
            );
            ui.painter().rect_filled(sep_rect, 0.0, palette.divider);
            ui.allocate_space(vec2(ui.available_width(), 1.0_f32));

            // Main body container
            Frame::new()
                .fill(palette.layer_bg)
                .corner_radius(CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: 10,
                    se: 10,
                })
                .inner_margin(Margin::same(18))
                .show(ui, |ui| {
                    ui.set_min_height(340.0);
                    ui.set_width(ui.available_width());
                    match state.tab {
                        DiagnosticsTab::Ping => {
                            if let Some(a) = render_ping_tab(ui, palette, state, snapshot) {
                                action = Some(a);
                            }
                        }
                        DiagnosticsTab::Arp => {
                            if let Some(a) = render_arp_tab(ui, palette, state, snapshot) {
                                action = Some(a);
                            }
                        }
                        DiagnosticsTab::Scan24 => {
                            if let Some(a) = render_scan_tab(ui, palette, state) {
                                action = Some(a);
                            }
                        }
                    }
                });
        });

    action
}

fn render_ping_tab(
    ui: &mut egui::Ui,
    palette: &WinUiPalette,
    state: &mut DiagnosticsState,
    snapshot: Option<&AdapterSnapshot>,
) -> Option<DiagnosticsAction> {
    let mut action = None;

    ui.horizontal(|ui| {
        let input_w = (ui.available_width() - 208.0).max(180.0);
        let resp = ui.add(
            egui::TextEdit::singleline(&mut state.ping_target)
                .font(egui::TextStyle::Monospace)
                .hint_text("输入目标 IPv4，如 192.168.10.1")
                .desired_width(input_w),
        );
        let enter_hit = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

        egui::ComboBox::from_id_salt("diag_ping_count")
            .selected_text(format!("{} 次", state.ping_count))
            .width(74.0)
            .show_ui(ui, |ui| {
                for count in [4u32, 8, 16] {
                    ui.selectable_value(&mut state.ping_count, count, format!("{count} 次"));
                }
            });

        let can_run = !state.ping_busy && !state.ping_target.trim().is_empty();
        let btn = egui::Button::new(
            RichText::new(if state.ping_busy { "测试中…" } else { "开始 Ping" })
                .color(palette.accent_text)
                .strong(),
        )
        .fill(palette.accent)
        .min_size(vec2(96.0, 30.0));

        if ui.add_enabled(can_run, btn).clicked() || (enter_hit && can_run) {
            action = Some(DiagnosticsAction::RunPing {
                target: state.ping_target.trim().to_string(),
                count: state.ping_count,
            });
        }
        if state.ping_busy {
            ui.spinner();
        }
    });

    ui.add_space(8.0);

    // Quick targets row
    let gw_opt = snapshot.and_then(|s| {
        s.live_gateways
            .first()
            .cloned()
            .or_else(|| {
                if s.settings.gateway.trim().is_empty() {
                    None
                } else {
                    Some(s.settings.gateway.trim().to_string())
                }
            })
    });
    let dns_opt = snapshot.and_then(|s| {
        s.live_dns
            .first()
            .cloned()
            .or_else(|| s.settings.dns.first().cloned())
    });

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("快捷目标：")
                .size(12.0)
                .color(palette.text_secondary),
        );
        if let Some(gw) = gw_opt {
            if ui
                .add_enabled(
                    !state.ping_busy,
                    egui::Button::new(RichText::new(format!("网关 ({gw})")).size(12.0))
                        .min_size(vec2(0.0, 26.0)),
                )
                .clicked()
            {
                state.ping_target = gw.clone();
                action = Some(DiagnosticsAction::RunPing {
                    target: gw,
                    count: state.ping_count,
                });
            }
        }
        if let Some(dns) = dns_opt {
            if ui
                .add_enabled(
                    !state.ping_busy,
                    egui::Button::new(RichText::new(format!("DNS ({dns})")).size(12.0))
                        .min_size(vec2(0.0, 26.0)),
                )
                .clicked()
            {
                state.ping_target = dns.clone();
                action = Some(DiagnosticsAction::RunPing {
                    target: dns,
                    count: state.ping_count,
                });
            }
        }
        if ui
            .add_enabled(
                !state.ping_busy,
                egui::Button::new(RichText::new("223.5.5.5").size(12.0))
                    .min_size(vec2(0.0, 26.0)),
            )
            .clicked()
        {
            state.ping_target = "223.5.5.5".to_string();
            action = Some(DiagnosticsAction::RunPing {
                target: "223.5.5.5".to_string(),
                count: state.ping_count,
            });
        }
    });

    ui.add_space(12.0);

    if let Some(err) = &state.ping_error {
        Frame::new()
            .fill(palette.danger_bg)
            .stroke(Stroke::new(1.0_f32, palette.danger))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(err).size(12.5).color(palette.danger));
            });
        ui.add_space(10.0);
    }

    if let Some(res) = &state.ping_result {
        let loss = res.loss_percent();
        let (badge_bg, badge_fg) = if res.received == 0 {
            (palette.danger_bg, palette.danger)
        } else if loss > 0 {
            (palette.warning_bg, palette.warning)
        } else {
            (palette.success_bg, palette.success)
        };

        let stats_text = match (res.min_ms, res.avg_ms, res.max_ms) {
            (Some(min), Some(avg), Some(max)) => {
                format!("已发 {} / 收到 {} · 最小 {min} / 平均 {avg} / 最大 {max} ms", res.sent, res.received)
            }
            _ => format!("已发 {} / 收到 {}", res.sent, res.received),
        };

        Frame::new()
            .fill(palette.card_bg)
            .stroke(Stroke::new(1.0_f32, palette.stroke))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&res.target)
                            .monospace()
                            .size(14.0)
                            .strong()
                            .color(palette.text),
                    );
                    compact_badge(ui, &format!("{loss}% 丢包"), badge_bg, badge_fg);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("复制结果")
                                        .size(12.0)
                                        .color(palette.accent),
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
                            action = Some(DiagnosticsAction::CopyText {
                                value: lines.join("\n"),
                                label: format!("已复制 {} 的 Ping 结果", res.target),
                            });
                        }
                    });
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new(&stats_text)
                        .size(12.0)
                        .color(palette.text_secondary),
                );
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);

                egui::ScrollArea::vertical()
                    .id_salt("diag_ping_hops")
                    .max_height(210.0)
                    .show(ui, |ui| {
                        for hop in &res.hops {
                            let line = match (hop.success, hop.rtt_ms, hop.ttl) {
                                (true, Some(rtt), Some(ttl)) => {
                                    format!("#{:<2} 来自 {} 的回复：时间 = {} ms  TTL = {}", hop.seq, res.target, rtt, ttl)
                                }
                                (true, Some(rtt), None) => {
                                    format!("#{:<2} 来自 {} 的回复：时间 = {} ms", hop.seq, res.target, rtt)
                                }
                                _ => format!("#{:<2} {}", hop.seq, hop.message),
                            };
                            ui.label(
                                RichText::new(line)
                                    .monospace()
                                    .size(12.0)
                                    .color(if hop.success {
                                        palette.text
                                    } else {
                                        palette.danger
                                    }),
                            );
                            ui.add_space(2.0);
                        }
                    });
            });
    } else if !state.ping_busy {
        Frame::new()
            .fill(palette.card_bg)
            .stroke(Stroke::new(1.0_f32, palette.stroke))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(22))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("输入目标 IP 或点击上方快捷目标，快速验证 PLC、工业相机、网关或 DNS 连通性。")
                        .size(12.5)
                        .color(palette.text_secondary),
                );
            });
    }

    action
}

fn render_arp_tab(
    ui: &mut egui::Ui,
    palette: &WinUiPalette,
    state: &mut DiagnosticsState,
    snapshot: Option<&AdapterSnapshot>,
) -> Option<DiagnosticsAction> {
    let mut action = None;
    let current_if = snapshot.and_then(|s| s.adapter.as_ref().map(|a| a.if_index));

    ui.horizontal(|ui| {
        let filter_w = (ui.available_width() - 210.0).max(150.0);
        ui.add(
            egui::TextEdit::singleline(&mut state.arp_filter)
                .hint_text("筛选 IP / MAC / 厂商 / 类型…")
                .desired_width(filter_w),
        );
        ui.checkbox(&mut state.arp_current_only, "仅当前网卡");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add_enabled(!state.arp_busy, egui::Button::new("刷新"))
                .clicked()
            {
                action = Some(DiagnosticsAction::RefreshArp);
            }
            if state.arp_busy {
                ui.spinner();
            }
        });
    });

    ui.add_space(10.0);

    if let Some(err) = &state.arp_error {
        ui.label(RichText::new(err).size(12.0).color(palette.danger));
        ui.add_space(6.0);
    }

    let q = state.arp_filter.trim().to_ascii_lowercase();
    let filtered: Vec<&ArpEntry> = state
        .arp_entries
        .iter()
        .filter(|e| {
            if state.arp_current_only {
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
        RichText::new(format!("显示 {} / 共 {} 条 ARP 邻居记录", filtered.len(), state.arp_entries.len()))
            .size(12.0)
            .color(palette.text_secondary),
    );
    ui.add_space(6.0);

    Frame::new()
        .fill(palette.card_bg)
        .stroke(Stroke::new(1.0_f32, palette.stroke))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical()
                .id_salt("diag_arp_scroll")
                .max_height(255.0)
                .show(ui, |ui| {
                    if filtered.is_empty() {
                        ui.label(
                            RichText::new(if state.arp_busy {
                                "正在读取系统 ARP 表…"
                            } else {
                                "暂无匹配的 ARP 邻居记录。"
                            })
                            .size(12.5)
                            .color(palette.text_secondary),
                        );
                        return;
                    }
                    egui::Grid::new("diag_arp_grid")
                        .num_columns(4)
                        .striped(true)
                        .spacing([18.0, 6.0])
                        .min_col_width(72.0)
                        .show(ui, |ui| {
                            ui.label(RichText::new("IPv4 地址").size(12.0).strong().color(palette.text_secondary));
                            ui.label(RichText::new("MAC 地址").size(12.0).strong().color(palette.text_secondary));
                            ui.label(RichText::new("类型").size(12.0).strong().color(palette.text_secondary));
                            ui.label(RichText::new("操作").size(12.0).strong().color(palette.text_secondary));
                            ui.end_row();

                            for entry in filtered {
                                ui.label(RichText::new(&entry.ip).monospace().size(12.0).color(palette.text));
                                let vendor = lookup_mac_vendor(&entry.mac);
                                let mac_label = if vendor.is_empty() {
                                    entry.mac.clone()
                                } else {
                                    format!("{} ({vendor})", entry.mac)
                                };
                                ui.label(RichText::new(mac_label).monospace().size(12.0).color(palette.text_secondary));
                                let typ = if state.arp_current_only {
                                    entry.entry_type.clone()
                                } else {
                                    format!("{} · {}", entry.adapter_name, entry.entry_type)
                                };
                                ui.label(RichText::new(typ).size(12.0).color(palette.text_secondary));
                                ui.horizontal(|ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(RichText::new("Ping").size(11.5).color(palette.accent))
                                                .min_size(vec2(0.0, 22.0)),
                                        )
                                        .clicked()
                                    {
                                        state.tab = DiagnosticsTab::Ping;
                                        state.ping_target = entry.ip.clone();
                                        action = Some(DiagnosticsAction::RunPing {
                                            target: entry.ip.clone(),
                                            count: state.ping_count,
                                        });
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(RichText::new("复制").size(11.5))
                                                .min_size(vec2(0.0, 22.0)),
                                        )
                                        .clicked()
                                    {
                                        action = Some(DiagnosticsAction::CopyText {
                                            value: format!("{} {}", entry.ip, entry.mac),
                                            label: format!("已复制 {}", entry.ip),
                                        });
                                    }
                                });
                                ui.end_row();
                            }
                        });
                });
        });

    action
}

fn render_scan_tab(
    ui: &mut egui::Ui,
    palette: &WinUiPalette,
    state: &mut DiagnosticsState,
) -> Option<DiagnosticsAction> {
    let mut action = None;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("目标网段")
                .size(13.0)
                .color(palette.text_secondary),
        );
        let input_w = (ui.available_width() - 220.0).max(160.0);
        let resp = ui.add(
            egui::TextEdit::singleline(&mut state.scan_subnet)
                .font(egui::TextStyle::Monospace)
                .hint_text("192.168.10.0/24")
                .desired_width(input_w),
        );
        let enter_hit = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

        let can_scan = !state.scan_busy && !state.scan_subnet.trim().is_empty();
        let btn = egui::Button::new(
            RichText::new(if state.scan_busy {
                "扫描中…"
            } else {
                "开始快扫 (1–254)"
            })
            .color(palette.accent_text)
            .strong(),
        )
        .fill(palette.accent)
        .min_size(vec2(130.0, 30.0));

        if ui.add_enabled(can_scan, btn).clicked() || (enter_hit && can_scan) {
            action = Some(DiagnosticsAction::RunScan {
                subnet: state.scan_subnet.trim().to_string(),
            });
        }
        if state.scan_busy {
            ui.spinner();
        }
    });

    ui.add_space(8.0);

    if let Some(err) = &state.scan_error {
        Frame::new()
            .fill(palette.danger_bg)
            .stroke(Stroke::new(1.0_f32, palette.danger))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(err).size(12.0).color(palette.danger));
            });
        ui.add_space(8.0);
    }

    if let Some(res) = &state.scan_result {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "网段 {} · 发现 {} 台存活主机 · 耗时 {} ms",
                    res.subnet,
                    res.hosts.len(),
                    res.duration_ms
                ))
                .size(12.0)
                .color(palette.text_secondary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("复制列表")
                                .size(12.0)
                                .color(palette.accent),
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
                    action = Some(DiagnosticsAction::CopyText {
                        value: lines.join("\n"),
                        label: format!("已复制 {} 扫描结果", res.subnet),
                    });
                }
            });
        });
        ui.add_space(6.0);
    }

    Frame::new()
        .fill(palette.card_bg)
        .stroke(Stroke::new(1.0_f32, palette.stroke))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical()
                .id_salt("diag_scan_scroll")
                .max_height(250.0)
                .show(ui, |ui| {
                    let Some(res) = &state.scan_result else {
                        ui.label(
                            RichText::new(if state.scan_busy {
                                "正在并发探测 1–254 主机（ICMP + ARP 识别厂商）…"
                            } else {
                                "输入 /24 网段（如 192.168.10.0/24）后点击「开始快扫」，快速发现局域网存活设备与厂商。"
                            })
                            .size(12.5)
                            .color(palette.text_secondary),
                        );
                        return;
                    };
                    if res.hosts.is_empty() {
                        ui.label(
                            RichText::new("未发现响应 ICMP 的存活主机（部分设备可能禁 ping）。")
                                .size(12.5)
                                .color(palette.text_secondary),
                        );
                        return;
                    }
                    egui::Grid::new("diag_scan_grid")
                        .num_columns(5)
                        .striped(true)
                        .spacing([14.0, 6.0])
                        .min_col_width(58.0)
                        .show(ui, |ui| {
                            ui.label(RichText::new("存活 IP").size(12.0).strong().color(palette.text_secondary));
                            ui.label(RichText::new("延迟").size(12.0).strong().color(palette.text_secondary));
                            ui.label(RichText::new("ARP MAC").size(12.0).strong().color(palette.text_secondary));
                            ui.label(RichText::new("备注").size(12.0).strong().color(palette.text_secondary));
                            ui.label(RichText::new("操作").size(12.0).strong().color(palette.text_secondary));
                            ui.end_row();

                            for host in &res.hosts {
                                ui.label(RichText::new(&host.ip).monospace().size(12.0).color(palette.text));
                                if host.is_self {
                                    compact_badge(ui, "本机", palette.accent_soft, palette.accent);
                                } else if let Some(rtt) = host.rtt_ms {
                                    ui.label(RichText::new(format!("{rtt} ms")).monospace().size(12.0).color(palette.success));
                                } else {
                                    ui.label(RichText::new("—").size(12.0).color(palette.text_tertiary));
                                }
                                ui.label(
                                    RichText::new(if host.mac.is_empty() { "—" } else { &host.mac })
                                        .monospace()
                                        .size(12.0)
                                        .color(palette.text_secondary),
                                );
                                ui.label(
                                    RichText::new(if host.note.is_empty() { "—" } else { &host.note })
                                        .size(12.0)
                                        .color(palette.text_secondary),
                                );
                                ui.horizontal(|ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(RichText::new("Ping").size(11.5).color(palette.accent))
                                                .min_size(vec2(0.0, 22.0)),
                                        )
                                        .clicked()
                                    {
                                        state.tab = DiagnosticsTab::Ping;
                                        state.ping_target = host.ip.clone();
                                        action = Some(DiagnosticsAction::RunPing {
                                            target: host.ip.clone(),
                                            count: state.ping_count,
                                        });
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(RichText::new("复制").size(11.5))
                                                .min_size(vec2(0.0, 22.0)),
                                        )
                                        .clicked()
                                    {
                                        action = Some(DiagnosticsAction::CopyText {
                                            value: host.ip.clone(),
                                            label: format!("已复制 {}", host.ip),
                                        });
                                    }
                                });
                                ui.end_row();
                            }
                        });
                });
        });

    action
}
