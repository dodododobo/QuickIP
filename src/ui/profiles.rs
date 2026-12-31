//! Argus-style Profiles & Static Multi-IPv4 Editor Panel (clean, emoji-free, high density).

use crate::model::{Address, NetConfig};
use crate::network::AdapterSnapshot;
use crate::ui::icons::{icon_button, Icon};
use crate::ui::theme::{glass_card, status_pill, Palette};
use egui::{Color32, RichText, Sense, Ui};

#[derive(Debug, Clone)]
pub struct ProfileEditorState {
    pub search_query: String,
    pub selected_index: Option<usize>,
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

#[allow(clippy::too_many_arguments)]
pub fn show_profiles(
    ui: &mut Ui,
    palette: &Palette,
    profiles: &[NetConfig],
    editor: &mut ProfileEditorState,
    snapshot: Option<&AdapterSnapshot>,
    global_search: &str,
    has_backup: bool,
    busy: bool,
) -> Option<ProfileAction> {
    let mut action: Option<ProfileAction> = None;

    let active_query = if !global_search.trim().is_empty() {
        global_search.trim().to_ascii_lowercase()
    } else {
        editor.search_query.trim().to_ascii_lowercase()
    };

    ui.columns(2, |cols| {
        // Left: Saved Profiles List
        glass_card(&mut cols[0], palette, |ui| {
            ui.set_min_height(ui.available_height() - 4.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("命名方案 ({})", profiles.len()))
                        .size(13.5)
                        .strong()
                        .color(palette.text_primary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(
                        ui,
                        Icon::Export,
                        24.0,
                        palette.text_secondary,
                        palette.card_hover,
                        "导出方案为 JSON",
                    )
                    .clicked()
                    {
                        action = Some(ProfileAction::ExportProfiles);
                    }
                    if icon_button(
                        ui,
                        Icon::Import,
                        24.0,
                        palette.text_secondary,
                        palette.card_hover,
                        "从 JSON 导入方案",
                    )
                    .clicked()
                    {
                        action = Some(ProfileAction::ImportProfiles);
                    }
                    if icon_button(
                        ui,
                        Icon::Plus,
                        24.0,
                        palette.accent,
                        palette.accent_soft,
                        "新建方案",
                    )
                    .clicked()
                    {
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
                    .hint_text("筛选方案名 / IP / DNS…")
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(8.0);

            egui::ScrollArea::vertical()
                .id_salt("profiles_list_scroll")
                .show(ui, |ui| {
                    let dhcp_cfg = NetConfig::builtin_dhcp();
                    let dhcp_active = snapshot
                        .map(|s| dhcp_cfg.matches_full(&s.settings))
                        .unwrap_or(false);
                    if active_query.is_empty() || "自动获取 dhcp".contains(&active_query) {
                        profile_row(
                            ui,
                            palette,
                            "自动获取 (DHCP)",
                            "IPv4 与 DNS 自动获取",
                            editor.is_builtin_dhcp,
                            dhcp_active,
                            false,
                            || editor.load_config(&dhcp_cfg, None, true),
                            || {},
                        );
                        ui.add_space(4.0);
                    }

                    for (idx, prof) in profiles.iter().enumerate() {
                        let subtitle = if prof.dhcp {
                            "DHCP 自动获取".to_string()
                        } else {
                            prof.addresses
                                .iter()
                                .map(Address::cidr)
                                .collect::<Vec<_>>()
                                .join(" · ")
                        };
                        if !active_query.is_empty() {
                            let hay = format!(
                                "{} {} {} {}",
                                prof.name,
                                subtitle,
                                prof.gateway,
                                prof.dns.join(" ")
                            )
                            .to_ascii_lowercase();
                            if !hay.contains(&active_query) {
                                continue;
                            }
                        }

                        let selected =
                            !editor.is_builtin_dhcp && editor.selected_index == Some(idx);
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

        // Right: Profile Editor Form
        glass_card(&mut cols[1], palette, |ui| {
            ui.set_min_height(ui.available_height() - 4.0);
            ui.horizontal(|ui| {
                let title = if editor.is_builtin_dhcp {
                    "内置方案 · 自动获取"
                } else if editor.selected_index.is_some() {
                    "编辑网络方案"
                } else {
                    "新建网络方案"
                };
                ui.label(RichText::new(title).size(13.5).strong().color(palette.text_primary));
                if let Some(snap) = snapshot {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("从当前网卡载入").clicked() {
                            let mut copied = snap.settings.clone();
                            copied.name = editor.draft.name.clone();
                            editor.load_config(&copied, editor.selected_index, false);
                        }
                    });
                }
            });

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(8.0);

            egui::ScrollArea::vertical()
                .id_salt("profile_editor_scroll")
                .show(ui, |ui| {
                    ui.add_enabled_ui(!editor.is_builtin_dhcp, |ui| {
                        ui.label(RichText::new("方案名称").size(11.5).color(palette.text_muted));
                        ui.add(
                            egui::TextEdit::singleline(&mut editor.draft.name)
                                .hint_text("例如：产线 A · PLC 与工业相机")
                                .desired_width(f32::INFINITY),
                        );
                        ui.add_space(8.0);

                        ui.horizontal(|ui| {
                            ui.label(RichText::new("IPv4 模式").size(11.5).color(palette.text_muted));
                            ui.radio_value(&mut editor.draft.dhcp, false, "手动静态");
                            ui.radio_value(&mut editor.draft.dhcp, true, "自动获取 (DHCP)");
                        });
                    });

                    ui.add_space(8.0);

                    if !editor.draft.dhcp {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("静态 IPv4 地址（支持 255.255.255.0 或 /24）")
                                    .size(11.5)
                                    .color(palette.text_muted),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("+ 添加 IP").clicked() {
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
                                        .desired_width(135.0),
                                );
                                ui.add(
                                    egui::TextEdit::singleline(&mut row.mask)
                                        .hint_text("255.255.255.0 / /24")
                                        .desired_width(115.0),
                                );
                                if count > 1
                                    && icon_button(
                                        ui,
                                        Icon::Trash,
                                        22.0,
                                        palette.danger,
                                        palette.danger_bg,
                                        "删除此 IP 行",
                                    )
                                    .clicked()
                                {
                                    remove_idx = Some(i);
                                }
                            });
                            ui.add_space(3.0);
                        }
                        if let Some(idx) = remove_idx {
                            editor.draft.addresses.remove(idx);
                        }

                        ui.add_space(8.0);
                        ui.label(RichText::new("默认网关（可选）").size(11.5).color(palette.text_muted));
                        ui.add(
                            egui::TextEdit::singleline(&mut editor.draft.gateway)
                                .hint_text("直连设备可留空，例如 192.168.10.1")
                                .desired_width(f32::INFINITY),
                        );
                    }

                    ui.add_space(8.0);
                    ui.add_enabled_ui(!editor.is_builtin_dhcp, |ui| {
                        ui.label(
                            RichText::new("DNS 服务器（多个用逗号分隔，留空自动获取）")
                                .size(11.5)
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
                        let apply_btn = egui::Button::new(
                            RichText::new("应用配置").color(Color32::WHITE).strong(),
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
                            && ui.add_enabled(!busy, egui::Button::new("保存方案")).clicked()
                        {
                            if editor.draft.name.trim().is_empty() {
                                editor.validation_error = Some("请先填写方案名称。".to_string());
                            } else if let Ok(cfg) = editor.build_validated(false) {
                                action = Some(ProfileAction::SaveProfile {
                                    index: editor.selected_index,
                                    config: cfg,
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
                            .add_enabled(!busy && has_backup, egui::Button::new("恢复上次"))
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
        Color32::TRANSPARENT
    };
    let stroke = if selected {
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
                            .size(11.0)
                            .color(palette.text_muted),
                    );
                });
                if deletable {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(
                            ui,
                            Icon::Trash,
                            22.0,
                            palette.text_muted,
                            palette.danger_bg,
                            "删除方案",
                        )
                        .clicked()
                        {
                            on_delete();
                        }
                    });
                }
            });
        })
        .response
        .interact(Sense::click());

    if resp.clicked() {
        on_select();
    }
}
