use crate::model::{Address, NetConfig};
use crate::network::AdapterSnapshot;
use crate::ui::theme::{glass_card, status_pill, Palette};
use egui::{RichText, Ui};

#[derive(Debug, Clone)]
pub struct ProfileEditorState {
    pub search_query: String,
    pub selected_index: Option<usize>, // None = builtin DHCP or new unsaved
    pub is_builtin_dhcp: bool,
    pub draft: NetConfig,
    pub dns_input: String,
    pub validation_error: Option<String>,
}

impl Default for ProfileEditorState {
    fn default() -> Self {
        Self {
            search_query: String::new(),
            selected_index: None,
            is_builtin_dhcp: false,
            draft: NetConfig {
                name: String::new(),
                dhcp: false,
                addresses: vec![Address::new("", "255.255.255.0")],
                gateway: String::new(),
                dns: Vec::new(),
            },
            dns_input: String::new(),
            validation_error: None,
        }
    }
}

impl ProfileEditorState {
    pub fn load_config(&mut self, cfg: &NetConfig, selected_index: Option<usize>, builtin: bool) {
        self.selected_index = selected_index;
        self.is_builtin_dhcp = builtin;
        self.draft = cfg.clone();
        if !self.draft.dhcp && self.draft.addresses.is_empty() {
            self.draft.addresses.push(Address::new("", "255.255.255.0"));
        }
        self.dns_input = self.draft.dns.join(", ");
        self.validation_error = None;
    }

    pub fn build_validated(&mut self, dns_only: bool) -> Result<NetConfig, String> {
        let mut cfg = self.draft.clone();
        cfg.name = cfg.name.trim().to_string();
        cfg.gateway = cfg.gateway.trim().to_string();
        cfg.dns = self
            .dns_input
            .split(|c| matches!(c, ',' | '，' | ';' | '；' | ' ' | '\t'))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect();
        if cfg.dhcp {
            cfg.addresses.clear();
            cfg.gateway.clear();
        } else {
            cfg.addresses
                .retain(|a| !a.ip.trim().is_empty() || !a.mask.trim().is_empty());
        }
        match cfg.validate(dns_only) {
            Ok(()) => {
                self.validation_error = None;
                Ok(cfg)
            }
            Err(e) => {
                self.validation_error = Some(e.clone());
                Err(e)
            }
        }
    }
}

#[derive(Debug, Clone)]
pub enum ProfileAction {
    SaveProfile {
        index: Option<usize>,
        config: NetConfig,
    },
    DeleteProfile(usize),
    ApplyConfig {
        config: NetConfig,
        dns_only: bool,
    },
    RestorePrevious,
    ImportProfiles,
    ExportProfiles,
}

pub fn show_profiles(
    ui: &mut Ui,
    palette: &Palette,
    profiles: &[NetConfig],
    editor: &mut ProfileEditorState,
    snapshot: Option<&AdapterSnapshot>,
    has_backup: bool,
    busy: bool,
) -> Option<ProfileAction> {
    let mut action: Option<ProfileAction> = None;

    ui.columns(2, |cols| {
        // Left column: Profile List + Search + Import/Export
        glass_card(&mut cols[0], palette, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("命名方案").size(15.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("导出").clicked() {
                        action = Some(ProfileAction::ExportProfiles);
                    }
                    if ui.small_button("导入").clicked() {
                        action = Some(ProfileAction::ImportProfiles);
                    }
                    if ui.small_button("＋ 新建").clicked() {
                        editor.load_config(
                            &NetConfig {
                                name: String::new(),
                                dhcp: false,
                                addresses: vec![Address::new("", "255.255.255.0")],
                                gateway: String::new(),
                                dns: Vec::new(),
                            },
                            None,
                            false,
                        );
                    }
                });
            });

            ui.add_space(6.0);
            ui.add(
                egui::TextEdit::singleline(&mut editor.search_query)
                    .hint_text("搜索方案名 / IP / DNS…")
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(8.0);

            egui::ScrollArea::vertical()
                .id_salt("profiles_list_scroll")
                .max_height(430.0)
                .show(ui, |ui| {
                    // Builtin DHCP profile
                    let dhcp_cfg = NetConfig::builtin_dhcp();
                    let dhcp_active = snapshot
                        .map(|s| dhcp_cfg.matches_full(&s.settings))
                        .unwrap_or(false);
                    let q = editor.search_query.trim().to_ascii_lowercase();
                    if q.is_empty() || "自动获取 dhcp".contains(&q) {
                        profile_row(
                            ui,
                            palette,
                            "自动获取 (DHCP)",
                            "IPv4 与 DNS 均自动获取",
                            editor.is_builtin_dhcp,
                            dhcp_active,
                            false,
                            || {
                                editor.load_config(&dhcp_cfg, None, true);
                            },
                            || {},
                        );
                        ui.add_space(4.0);
                    }

                    for (idx, prof) in profiles.iter().enumerate() {
                        let subtitle = if prof.dhcp {
                            "DHCP 自动获取".to_string()
                        } else {
                            let ips: Vec<String> = prof.addresses.iter().map(Address::cidr).collect();
                            ips.join(" · ")
                        };
                        if !q.is_empty() {
                            let hay = format!(
                                "{} {} {} {}",
                                prof.name,
                                subtitle,
                                prof.gateway,
                                prof.dns.join(" ")
                            )
                            .to_ascii_lowercase();
                            if !hay.contains(&q) {
                                continue;
                            }
                        }

                        let selected = !editor.is_builtin_dhcp && editor.selected_index == Some(idx);
                        let active = snapshot
                            .map(|s| prof.matches_full(&s.settings))
                            .unwrap_or(false);

                        let mut clicked_select = false;
                        let mut clicked_delete = false;
                        profile_row(
                            ui,
                            palette,
                            &prof.name,
                            &subtitle,
                            selected,
                            active,
                            true,
                            || clicked_select = true,
                            || clicked_delete = true,
                        );
                        if clicked_select {
                            editor.load_config(prof, Some(idx), false);
                        }
                        if clicked_delete {
                            action = Some(ProfileAction::DeleteProfile(idx));
                        }
                        ui.add_space(4.0);
                    }
                });
        });

        // Right column: Profile Editor & Apply
        glass_card(&mut cols[1], palette, |ui| {
            ui.horizontal(|ui| {
                let title = if editor.is_builtin_dhcp {
                    "内置方案 · 自动获取"
                } else if editor.selected_index.is_some() {
                    "编辑网络方案"
                } else {
                    "新建网络方案"
                };
                ui.label(RichText::new(title).size(15.0).strong());
                if let Some(snap) = snapshot {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button("从当前网卡载入")
                            .on_hover_text("将当前网卡的配置填入下方表单")
                            .clicked()
                        {
                            let mut copied = snap.settings.clone();
                            copied.name = editor.draft.name.clone();
                            editor.load_config(&copied, editor.selected_index, false);
                        }
                    });
                }
            });

            ui.add_space(8.0);

            egui::ScrollArea::vertical()
                .id_salt("profile_editor_scroll")
                .show(ui, |ui| {
                    ui.add_enabled_ui(!editor.is_builtin_dhcp, |ui| {
                        ui.label(RichText::new("方案名称").size(12.5).color(palette.text_muted));
                        ui.add(
                            egui::TextEdit::singleline(&mut editor.draft.name)
                                .hint_text("例如：产线 A · PLC 与相机")
                                .desired_width(f32::INFINITY),
                        );
                        ui.add_space(8.0);

                        ui.horizontal(|ui| {
                            ui.label(RichText::new("IPv4 模式").size(12.5).color(palette.text_muted));
                            ui.radio_value(&mut editor.draft.dhcp, false, "手动静态");
                            ui.radio_value(&mut editor.draft.dhcp, true, "自动获取 (DHCP)");
                        });
                    });

                    ui.add_space(8.0);

                    if !editor.draft.dhcp {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("静态 IPv4 地址（支持 255.255.255.0 或 /24）")
                                    .size(12.5)
                                    .color(palette.text_muted),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("＋ 添加 IP 地址").clicked() {
                                    editor
                                        .draft
                                        .addresses
                                        .push(Address::new("", "255.255.255.0"));
                                }
                            });
                        });
                        ui.add_space(4.0);

                        let mut remove_idx: Option<usize> = None;
                        let count = editor.draft.addresses.len();
                        for (i, row) in editor.draft.addresses.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut row.ip)
                                        .hint_text("192.168.10.100")
                                        .desired_width(145.0),
                                );
                                ui.add(
                                    egui::TextEdit::singleline(&mut row.mask)
                                        .hint_text("255.255.255.0 或 /24")
                                        .desired_width(120.0),
                                );
                                if count > 1 && ui.small_button("✕").clicked() {
                                    remove_idx = Some(i);
                                }
                            });
                            ui.add_space(3.0);
                        }
                        if let Some(idx) = remove_idx {
                            editor.draft.addresses.remove(idx);
                        }

                        ui.add_space(6.0);
                        ui.label(RichText::new("默认网关（可选）").size(12.5).color(palette.text_muted));
                        ui.add(
                            egui::TextEdit::singleline(&mut editor.draft.gateway)
                                .hint_text("直连设备可留空，如 192.168.10.1")
                                .desired_width(f32::INFINITY),
                        );
                    }

                    ui.add_space(8.0);
                    ui.add_enabled_ui(!editor.is_builtin_dhcp, |ui| {
                        ui.label(
                            RichText::new("DNS 服务器（多个用逗号分隔，留空为自动获取）")
                                .size(12.5)
                                .color(palette.text_muted),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut editor.dns_input)
                                .hint_text("例如：223.5.5.5, 114.114.114.114")
                                .desired_width(f32::INFINITY),
                        );
                    });

                    if let Some(err) = &editor.validation_error {
                        ui.add_space(8.0);
                        status_pill(ui, err, palette.danger_bg, palette.danger);
                    }

                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(10.0);

                    ui.horizontal_wrapped(|ui| {
                        if !editor.is_builtin_dhcp && ui.add_enabled(!busy, egui::Button::new("💾 保存方案")).clicked() {
                            if editor.draft.name.trim().is_empty() {
                                editor.validation_error = Some("请先填写方案名称。".to_string());
                            } else if let Ok(cfg) = editor.build_validated(false) {
                                action = Some(ProfileAction::SaveProfile {
                                    index: editor.selected_index,
                                    config: cfg,
                                });
                            }
                        }

                        let apply_btn = egui::Button::new(
                            RichText::new("⚡ 应用配置").color(egui::Color32::WHITE).strong(),
                        )
                        .fill(palette.accent);
                        if ui.add_enabled(!busy && snapshot.is_some(), apply_btn).clicked() {
                            if let Ok(cfg) = editor.build_validated(false) {
                                action = Some(ProfileAction::ApplyConfig {
                                    config: cfg,
                                    dns_only: false,
                                });
                            }
                        }

                        if !editor.is_builtin_dhcp
                            && ui
                                .add_enabled(!busy && snapshot.is_some(), egui::Button::new("仅应用 DNS"))
                                .clicked()
                        {
                            if let Ok(cfg) = editor.build_validated(true) {
                                action = Some(ProfileAction::ApplyConfig {
                                    config: cfg,
                                    dns_only: true,
                                });
                            }
                        }

                        if ui
                            .add_enabled(!busy && has_backup, egui::Button::new("↩ 恢复上次"))
                            .on_hover_text("将当前网卡恢复到最近一次修改前的备份")
                            .clicked()
                        {
                            action = Some(ProfileAction::RestorePrevious);
                        }
                    });
                });
        });
    });

    action
}

#[allow(clippy::too_many_arguments)]
fn profile_row(
    ui: &mut Ui,
    palette: &Palette,
    title: &str,
    subtitle: &str,
    selected: bool,
    active: bool,
    deletable: bool,
    mut on_select: impl FnMut(),
    mut on_delete: impl FnMut(),
) {
    let fill = if selected {
        palette.accent_soft
    } else {
        egui::Color32::TRANSPARENT
    };
    let stroke = if selected {
        egui::Stroke::new(1.0_f32, palette.accent)
    } else {
        egui::Stroke::new(1.0_f32, palette.card_border)
    };

    let resp = egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(title).strong().color(palette.text_primary));
                        if active {
                            status_pill(ui, "当前生效", palette.success_bg, palette.success);
                        }
                    });
                    ui.label(
                        RichText::new(subtitle)
                            .monospace()
                            .size(11.5)
                            .color(palette.text_muted),
                    );
                });
                if deletable {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("删除").clicked() {
                            on_delete();
                        }
                    });
                }
            });
        })
        .response
        .interact(egui::Sense::click());

    if resp.clicked() {
        on_select();
    }
}
