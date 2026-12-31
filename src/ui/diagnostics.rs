use crate::network::{AdapterSnapshot, ArpEntry, PingSummary};
use crate::ui::theme::{glass_card, status_pill, Palette};
use egui::{RichText, Ui};

#[derive(Debug, Clone)]
pub struct DiagnosticsState {
    pub ping_target: String,
    pub ping_count: u32,
    pub ping_running: bool,
    pub ping_result: Option<PingSummary>,
    pub ping_error: Option<String>,
    pub arp_entries: Vec<ArpEntry>,
    pub arp_loading: bool,
    pub arp_filter_current_adapter: bool,
    pub arp_search: String,
}

impl Default for DiagnosticsState {
    fn default() -> Self {
        Self {
            ping_target: String::new(),
            ping_count: 4,
            ping_running: false,
            ping_result: None,
            ping_error: None,
            arp_entries: Vec::new(),
            arp_loading: false,
            arp_filter_current_adapter: true,
            arp_search: String::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum DiagnosticsAction {
    RunPing { target: String, count: u32 },
    RefreshArp,
    CopyText { label: String, value: String },
}

pub fn show_diagnostics(
    ui: &mut Ui,
    palette: &Palette,
    state: &mut DiagnosticsState,
    snapshot: Option<&AdapterSnapshot>,
) -> Option<DiagnosticsAction> {
    let mut action: Option<DiagnosticsAction> = None;

    egui::ScrollArea::vertical().show(ui, |ui| {
        // 1. Quick Ping card
        glass_card(ui, palette, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("快速 Ping 连通性测试").size(15.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(snap) = snapshot {
                        if let Some(dns) = snap.live_dns.first() {
                            if ui.small_button(format!("测 DNS ({dns})")).clicked() {
                                state.ping_target = dns.clone();
                                action = Some(DiagnosticsAction::RunPing {
                                    target: dns.clone(),
                                    count: state.ping_count,
                                });
                            }
                        }
                        if let Some(gw) = snap.live_gateways.first() {
                            if ui.small_button(format!("测网关 ({gw})")).clicked() {
                                state.ping_target = gw.clone();
                                action = Some(DiagnosticsAction::RunPing {
                                    target: gw.clone(),
                                    count: state.ping_count,
                                });
                            }
                        }
                    }
                    if ui.small_button("测 223.5.5.5").clicked() {
                        state.ping_target = "223.5.5.5".to_string();
                        action = Some(DiagnosticsAction::RunPing {
                            target: "223.5.5.5".to_string(),
                            count: state.ping_count,
                        });
                    }
                });
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("目标 IP:");
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut state.ping_target)
                        .hint_text("输入设备/PLC/相机 IPv4 地址，如 192.168.10.1")
                        .desired_width(240.0),
                );
                ui.label("次数:");
                egui::ComboBox::from_id_salt("ping_count_combo")
                    .selected_text(format!("{} 次", state.ping_count))
                    .width(72.0)
                    .show_ui(ui, |ui| {
                        for c in [4u32, 8, 16] {
                            ui.selectable_value(&mut state.ping_count, c, format!("{c} 次"));
                        }
                    });

                let enter_pressed = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let btn = egui::Button::new(
                    RichText::new(if state.ping_running { "测试中…" } else { "开始 Ping" })
                        .color(egui::Color32::WHITE)
                        .strong(),
                )
                .fill(palette.accent);
                if ui
                    .add_enabled(!state.ping_running && !state.ping_target.trim().is_empty(), btn)
                    .clicked()
                    || (enter_pressed
                        && !state.ping_running
                        && !state.ping_target.trim().is_empty())
                {
                    action = Some(DiagnosticsAction::RunPing {
                        target: state.ping_target.trim().to_string(),
                        count: state.ping_count,
                    });
                }
            });

            if let Some(err) = &state.ping_error {
                ui.add_space(6.0);
                status_pill(ui, err, palette.danger_bg, palette.danger);
            }

            if let Some(summary) = &state.ping_result {
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    let ok = summary.received > 0;
                    status_pill(
                        ui,
                        &format!(
                            "目标 {} · 收到 {}/{} · 丢包 {}%",
                            summary.target,
                            summary.received,
                            summary.sent,
                            summary.loss_percent()
                        ),
                        if ok { palette.success_bg } else { palette.danger_bg },
                        if ok { palette.success } else { palette.danger },
                    );
                    if let (Some(min), Some(avg), Some(max)) =
                        (summary.min_ms, summary.avg_ms, summary.max_ms)
                    {
                        status_pill(
                            ui,
                            &format!("延迟 最小 {min}ms / 平均 {avg}ms / 最大 {max}ms"),
                            palette.accent_soft,
                            palette.accent,
                        );
                    }
                });
                ui.add_space(6.0);
                for hop in &summary.hops {
                    let color = if hop.success {
                        palette.text_secondary
                    } else {
                        palette.danger
                    };
                    ui.label(
                        RichText::new(format!("#{}  {}", hop.seq, hop.message))
                            .monospace()
                            .size(12.0)
                            .color(color),
                    );
                }
            }
        });

        ui.add_space(10.0);

        // 2. ARP Neighbor Table card
        glass_card(ui, palette, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("ARP 邻居表（现场设备发现）").size(15.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(!state.arp_loading, egui::Button::new("🔄 刷新 ARP 表"))
                        .clicked()
                    {
                        action = Some(DiagnosticsAction::RefreshArp);
                    }
                    ui.checkbox(&mut state.arp_filter_current_adapter, "仅看当前网卡");
                });
            });

            ui.add_space(6.0);
            ui.add(
                egui::TextEdit::singleline(&mut state.arp_search)
                    .hint_text("按 IP / MAC / 网卡名过滤…")
                    .desired_width(280.0),
            );
            ui.add_space(8.0);

            let current_if_idx = snapshot.and_then(|s| s.adapter.as_ref().map(|a| a.if_index));
            let q = state.arp_search.trim().to_ascii_lowercase();

            let filtered: Vec<&ArpEntry> = state
                .arp_entries
                .iter()
                .filter(|e| {
                    if state.arp_filter_current_adapter {
                        if let Some(idx) = current_if_idx {
                            if e.if_index != idx {
                                return false;
                            }
                        }
                    }
                    if !q.is_empty() {
                        let hay = format!("{} {} {}", e.ip, e.mac, e.adapter_name).to_ascii_lowercase();
                        return hay.contains(&q);
                    }
                    true
                })
                .collect();

            if filtered.is_empty() {
                ui.label(
                    RichText::new("暂无匹配的 ARP 记录。点击右上角「刷新 ARP 表」或先 Ping 目标网段设备。")
                        .color(palette.text_muted),
                );
            } else {
                egui::Grid::new("arp_table_grid")
                    .num_columns(5)
                    .spacing([14.0, 6.0])
                    .striped(true)
                    .show(ui, |ui| {
                        ui.label(RichText::new("IPv4 地址").strong().color(palette.text_muted));
                        ui.label(RichText::new("MAC 地址").strong().color(palette.text_muted));
                        ui.label(RichText::new("类型").strong().color(palette.text_muted));
                        ui.label(RichText::new("所属网卡").strong().color(palette.text_muted));
                        ui.label(RichText::new("快捷操作").strong().color(palette.text_muted));
                        ui.end_row();

                        for entry in filtered {
                            ui.label(RichText::new(&entry.ip).monospace());
                            ui.label(RichText::new(&entry.mac).monospace());
                            ui.label(&entry.entry_type);
                            ui.label(&entry.adapter_name);
                            ui.horizontal(|ui| {
                                if ui.small_button("Ping").clicked() {
                                    state.ping_target = entry.ip.clone();
                                    action = Some(DiagnosticsAction::RunPing {
                                        target: entry.ip.clone(),
                                        count: state.ping_count,
                                    });
                                }
                                if ui.small_button("复制 IP").clicked() {
                                    action = Some(DiagnosticsAction::CopyText {
                                        label: "ARP IP".to_string(),
                                        value: entry.ip.clone(),
                                    });
                                }
                                if ui.small_button("复制 MAC").clicked() {
                                    action = Some(DiagnosticsAction::CopyText {
                                        label: "ARP MAC".to_string(),
                                        value: entry.mac.clone(),
                                    });
                                }
                            });
                            ui.end_row();
                        }
                    });
            }
        });
    });

    action
}
