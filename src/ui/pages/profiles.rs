//! WinUI 3 `方案配置` (Profiles & Editor) Page.
//!
//! Layout matches Architecture A in `quickip_winui3_arch_review.html`:
//! - Page Title + WinUI 3 `CommandBar` (`+ 新建`, `导入`, `导出`, `刷新`)
//! - Inline `InfoBar` (bound-adapter mismatch warning with one-click switch + operation feedback)
//! - Master-Detail split: searchable Profile List card (left) + `SettingsExpander`/`SettingsCard` editor (right)
//! - Sticky Bottom Action Footer (`恢复上次`, active IP readout, `仅应用 DNS`, Accent `应用配置`)

use crate::model::{Address, NetConfig};
use crate::ui::controls::{
    winui_accent_btn, winui_command_btn, winui_infobar, winui_profile_row, winui_seg_btn,
    winui_segmented_track, winui_settings_card, winui_settings_expander, FluentIcon,
};
use crate::ui::pages::render_status_infobar;
use crate::ui::tokens::{WinUiTokens, RADIUS_SURFACE};
use crate::ui::view_model::{InfoBarSeverity, QuickIpViewModel};
use egui::{
    vec2, Align, Color32, CornerRadius, Frame, Layout, Margin, Rect, RichText, Stroke, Ui,
};

pub fn render(ctx: &egui::Context, ui: &mut Ui, tokens: &WinUiTokens, vm: &mut QuickIpViewModel) {
    // 1. Page Header + WinUI 3 CommandBar
    Frame::new()
        .fill(Color32::TRANSPARENT)
        .inner_margin(Margin {
            left: 20,
            right: 20,
            top: 14,
            bottom: 8,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("方案配置")
                        .size(20.0)
                        .strong()
                        .color(tokens.text),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if winui_command_btn(
                        ui,
                        tokens,
                        Some(FluentIcon::Refresh),
                        "刷新",
                        !vm.busy,
                        "重新读取网卡状态与当前配置",
                    ) {
                        vm.trigger_refresh(ctx);
                    }
                    // Subtle vertical CommandBar separator
                    let (sep_r, _) = ui.allocate_exact_size(vec2(8.0, 16.0), egui::Sense::hover());
                    ui.painter().line_segment(
                        [
                            egui::pos2(sep_r.center().x, sep_r.top()),
                            egui::pos2(sep_r.center().x, sep_r.bottom()),
                        ],
                        Stroke::new(1.0_f32, tokens.divider),
                    );
                    if winui_command_btn(
                        ui,
                        tokens,
                        None,
                        "导出",
                        !vm.file_dialog_open && !vm.profiles.is_empty(),
                        "导出所有已保存方案为 JSON 文件",
                    ) {
                        vm.trigger_export_profiles(ctx);
                    }
                    if winui_command_btn(
                        ui,
                        tokens,
                        None,
                        "导入",
                        !vm.file_dialog_open,
                        "从 JSON 文件导入并按名称合并网络方案",
                    ) {
                        vm.trigger_import_profiles(ctx);
                    }
                    if winui_command_btn(
                        ui,
                        tokens,
                        Some(FluentIcon::Plus),
                        "新建",
                        !vm.busy,
                        "新建空白静态 IP 方案",
                    ) {
                        vm.start_new_profile();
                    }
                });
            });

            // 2. Inline InfoBars (Bound-Adapter Mismatch + Feedback)
            let mut has_banner = false;
            if !vm.is_builtin_dhcp {
                let mismatch = vm.current_adapter().and_then(|cur| {
                    if vm.draft.is_bound_mismatch(&cur.guid) {
                        let bound_guid = vm.draft.bound_adapter_guid.clone();
                        let bound_name = vm.draft.bound_display_name().to_string();
                        let can_switch = vm
                            .adapters
                            .iter()
                            .any(|a| a.guid.eq_ignore_ascii_case(&bound_guid));
                        Some((bound_guid, bound_name, cur.name.clone(), can_switch))
                    } else {
                        None
                    }
                });
                if let Some((bound_guid, bound_name, cur_name, can_switch)) = mismatch {
                    ui.add_space(6.0);
                    has_banner = true;
                    let btn_label = if can_switch {
                        Some(format!("切回 {bound_name}"))
                    } else {
                        None
                    };
                    let out = winui_infobar(
                        ui,
                        tokens,
                        InfoBarSeverity::Warning,
                        "目标网卡不匹配",
                        &format!("方案已绑定「{bound_name}」，当前选中的是「{cur_name}」。"),
                        btn_label.as_deref(),
                        false,
                    );
                    if out.action_clicked {
                        vm.select_adapter(ctx, bound_guid);
                    }
                }
            }
            if vm.info_bar.is_some() {
                if !has_banner {
                    ui.add_space(6.0);
                } else {
                    ui.add_space(4.0);
                }
                render_status_infobar(ui, tokens, vm);
            }
        });

    // 3. Master-Detail Split Body (reserves exact 53px for sticky bottom footer)
    let footer_h = 53.0;
    let body_h = (ui.available_height() - footer_h).max(160.0);

    Frame::new()
        .fill(Color32::TRANSPARENT)
        .inner_margin(Margin {
            left: 20,
            right: 20,
            top: 4,
            bottom: 10,
        })
        .show(ui, |ui| {
            let inner_h = (body_h - 14.0).max(140.0);
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), inner_h),
                Layout::left_to_right(Align::Min),
                |ui| {
                    // Left Master List Card (236px)
                    let master_w = 236.0;
                    ui.allocate_ui_with_layout(
                        vec2(master_w, inner_h),
                        Layout::top_down(Align::LEFT),
                        |ui| {
                            Frame::new()
                                .fill(tokens.card_bg)
                                .stroke(Stroke::new(1.0_f32, tokens.card_stroke))
                                .corner_radius(CornerRadius::same(RADIUS_SURFACE))
                                .inner_margin(Margin::same(10))
                                .show(ui, |ui| {
                                    ui.set_width(master_w - 22.0);
                                    ui.set_min_height((inner_h - 22.0).max(100.0));

                                    ui.add(
                                        egui::TextEdit::singleline(&mut vm.profile_search)
                                            .hint_text("搜索方案名 / IP / DNS…")
                                            .desired_width(f32::INFINITY),
                                    );
                                    ui.add_space(6.0);

                                    let query = vm.profile_search.trim().to_ascii_lowercase();
                                    let scroll_h = (inner_h - 66.0).max(80.0);
                                    egui::ScrollArea::vertical()
                                        .id_salt("winui_profiles_master_scroll")
                                        .max_height(scroll_h)
                                        .show(ui, |ui| {
                                            let mut shown = 0usize;
                                            let dhcp_matches = query.is_empty()
                                                || "自动获取 (dhcp)".contains(&query)
                                                || "dhcp".contains(&query)
                                                || "自动获取".contains(&query);
                                            if dhcp_matches {
                                                let dhcp_cfg = NetConfig::builtin_dhcp();
                                                let dhcp_active = vm
                                                    .snapshot
                                                    .as_ref()
                                                    .map(|s| dhcp_cfg.matches_full(&s.settings))
                                                    .unwrap_or(false);
                                                if winui_profile_row(
                                                    ui,
                                                    tokens,
                                                    "自动获取 (DHCP)",
                                                    "IPv4 与 DNS 均自动获取",
                                                    vm.is_builtin_dhcp,
                                                    dhcp_active,
                                                    None,
                                                ) {
                                                    vm.load_into_editor(&dhcp_cfg, None, true);
                                                }
                                                ui.add_space(2.0);
                                                shown += 1;
                                            }

                                            let list = vm.profiles.clone();
                                            for (idx, prof) in list.iter().enumerate() {
                                                if prof.dhcp
                                                    && prof.dns.is_empty()
                                                    && prof.name.trim() == "自动获取"
                                                {
                                                    continue;
                                                }
                                                let detail = if prof.dhcp {
                                                    "自动获取 (DHCP)".to_string()
                                                } else {
                                                    prof.addresses
                                                        .iter()
                                                        .map(Address::cidr)
                                                        .collect::<Vec<_>>()
                                                        .join(" · ")
                                                };
                                                if !query.is_empty() {
                                                    let name_hit = prof
                                                        .name
                                                        .to_ascii_lowercase()
                                                        .contains(&query);
                                                    let detail_hit = detail
                                                        .to_ascii_lowercase()
                                                        .contains(&query);
                                                    let dns_hit = prof.dns.iter().any(|d| {
                                                        d.to_ascii_lowercase().contains(&query)
                                                    });
                                                    let bind_hit = prof
                                                        .bound_display_name()
                                                        .to_ascii_lowercase()
                                                        .contains(&query);
                                                    if !name_hit
                                                        && !detail_hit
                                                        && !dns_hit
                                                        && !bind_hit
                                                    {
                                                        continue;
                                                    }
                                                }
                                                let selected = !vm.is_builtin_dhcp
                                                    && vm.selected_profile_idx == Some(idx);
                                                let active = vm
                                                    .snapshot
                                                    .as_ref()
                                                    .map(|s| prof.matches_full(&s.settings))
                                                    .unwrap_or(false);
                                                let bound_badge =
                                                    if !prof.bound_adapter_guid.trim().is_empty() {
                                                        Some(prof.bound_display_name())
                                                    } else {
                                                        None
                                                    };
                                                if winui_profile_row(
                                                    ui,
                                                    tokens,
                                                    &prof.name,
                                                    &detail,
                                                    selected,
                                                    active,
                                                    bound_badge,
                                                ) {
                                                    vm.load_into_editor(prof, Some(idx), false);
                                                }
                                                ui.add_space(2.0);
                                                shown += 1;
                                            }

                                            if shown == 0 {
                                                ui.add_space(16.0);
                                                ui.vertical_centered(|ui| {
                                                    ui.label(
                                                        RichText::new("无匹配方案")
                                                            .size(12.0)
                                                            .color(tokens.text_tertiary),
                                                    );
                                                });
                                            }
                                        });
                                });
                        },
                    );

                    ui.add_space(14.0);

                    // Right Detail Editor Scroll Pane
                    let detail_w = ui.available_width().max(260.0);
                    ui.allocate_ui_with_layout(
                        vec2(detail_w, inner_h),
                        Layout::top_down(Align::LEFT),
                        |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("winui_profiles_detail_scroll")
                                .max_height(inner_h)
                                .show(ui, |ui| {
                                    render_detail_editor(ui, tokens, vm);
                                });
                        },
                    );
                },
            );
        });

    // 4. Sticky Bottom Action Footer
    let div_rect = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 1.0_f32));
    ui.painter().rect_filled(div_rect, 0.0, tokens.divider);
    ui.allocate_space(vec2(ui.available_width(), 1.0_f32));

    Frame::new()
        .fill(tokens.footer_bg)
        .inner_margin(Margin::symmetric(20, 0))
        .show(ui, |ui| {
            ui.set_min_height((footer_h - 1.0).max(46.0));
            ui.horizontal_centered(|ui| {
                let has_backup = vm.has_backup_for_current();
                if ui
                    .add_enabled(!vm.busy && has_backup, egui::Button::new("恢复上次"))
                    .on_hover_text("一键回退当前网卡到上一次修改前的自动备份")
                    .clicked()
                {
                    vm.trigger_restore_previous(ctx);
                }

                if vm.busy {
                    ui.spinner();
                    if !vm.busy_label.is_empty() {
                        ui.label(
                            RichText::new(&vm.busy_label)
                                .size(12.0)
                                .color(tokens.text_secondary),
                        );
                    }
                } else if let Some(snap) = &vm.snapshot {
                    let active_ip = snap
                        .display_ipv4_list()
                        .first()
                        .cloned()
                        .unwrap_or_else(|| "无 IPv4".to_string());
                    ui.label(
                        RichText::new(format!("当前生效：{active_ip}"))
                            .size(12.0)
                            .color(tokens.text_secondary),
                    );
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if winui_accent_btn(
                        ui,
                        tokens,
                        "应用配置",
                        96.0,
                        !vm.busy && vm.snapshot.is_some(),
                    ) {
                        if let Ok(cfg) = vm.build_validated_draft(false) {
                            vm.request_apply(ctx, cfg, false, false);
                        }
                    }

                    if !vm.is_builtin_dhcp
                        && ui
                            .add_enabled(
                                !vm.busy && vm.snapshot.is_some(),
                                egui::Button::new("仅应用 DNS").min_size(vec2(92.0, 30.0)),
                            )
                            .clicked()
                    {
                        if let Ok(cfg) = vm.build_validated_draft(true) {
                            vm.request_apply(ctx, cfg, true, false);
                        }
                    }
                });
            });
        });
}

fn render_detail_editor(ui: &mut Ui, tokens: &WinUiTokens, vm: &mut QuickIpViewModel) {
    // Name & Quick Actions Row
    ui.horizontal(|ui| {
        let reserve = if vm.is_builtin_dhcp {
            4.0
        } else if vm.selected_profile_idx.is_some() {
            258.0
        } else {
            198.0
        };
        let input_w = (ui.available_width() - reserve).max(120.0);
        ui.add_enabled_ui(!vm.is_builtin_dhcp, |ui| {
            if ui
                .add(
                    egui::TextEdit::singleline(&mut vm.draft.name)
                        .hint_text("输入方案名称，例如：产线 A · PLC 与相机")
                        .desired_width(input_w),
                )
                .changed()
            {
                vm.editor_dirty = true;
            }
        });

        if !vm.is_builtin_dhcp {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if vm.selected_profile_idx.is_some()
                    && ui
                        .add_enabled(
                            !vm.busy,
                            egui::Button::new(RichText::new("删除").color(tokens.danger)),
                        )
                        .clicked()
                {
                    vm.delete_selected_profile();
                }

                let save_clicked = if vm.editor_dirty {
                    winui_accent_btn(ui, tokens, "● 保存方案", 88.0, !vm.busy)
                } else {
                    ui.add_enabled(
                        !vm.busy,
                        egui::Button::new("保存方案").min_size(vec2(82.0, 30.0)),
                    )
                    .clicked()
                };
                if save_clicked {
                    vm.save_current_draft();
                }

                if ui
                    .add_enabled(
                        !vm.busy && vm.snapshot.is_some(),
                        egui::Button::new("从当前载入").min_size(vec2(86.0, 30.0)),
                    )
                    .on_hover_text("将当前网卡的 IPv4、网关与 DNS 载入表单（保留方案名与网卡绑定）")
                    .clicked()
                {
                    vm.load_from_current_adapter();
                }
            });
        }
    });

    ui.add_space(10.0);

    // SettingsExpander 1: IPv4 Addresses & Gateway
    let mut exp_ip = vm.exp_ip;
    let cur_dhcp = vm.draft.dhcp;
    let is_builtin = vm.is_builtin_dhcp;
    let mut next_dhcp: Option<bool> = None;
    winui_settings_expander(
        ui,
        tokens,
        Some(FluentIcon::GlobeIp),
        "IPv4 地址与网关",
        "支持同网卡配置多个网段静态地址与 /24 前缀",
        &mut exp_ip,
        |ui| {
            ui.add_enabled_ui(!is_builtin, |ui| {
                winui_segmented_track(ui, tokens, |ui| {
                    if winui_seg_btn(ui, tokens, cur_dhcp, "自动获取") && !cur_dhcp {
                        next_dhcp = Some(true);
                    }
                    if winui_seg_btn(ui, tokens, !cur_dhcp, "手动设置") && cur_dhcp {
                        next_dhcp = Some(false);
                    }
                });
            });
        },
        |ui| {
            if vm.draft.dhcp {
                ui.label(
                    RichText::new("应用后，Windows 将通过 DHCP 自动获取 IPv4 地址与默认网关。")
                        .size(12.5)
                        .color(tokens.text_secondary),
                );
            } else {
                let mask_w = 154.0;
                let ip_w = (ui.available_width() - mask_w - 46.0).max(150.0);
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        vec2(ip_w, 16.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.set_min_width(ip_w);
                            ui.label(
                                RichText::new("IPv4 地址")
                                    .size(12.0)
                                    .color(tokens.text_secondary),
                            );
                        },
                    );
                    ui.label(
                        RichText::new("子网掩码或前缀")
                            .size(12.0)
                            .color(tokens.text_secondary),
                    );
                });
                ui.add_space(4.0);

                let mut remove_idx = None;
                let count = vm.draft.addresses.len();
                for (i, row) in vm.draft.addresses.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut row.ip)
                                    .font(egui::TextStyle::Monospace)
                                    .hint_text("192.168.10.100")
                                    .desired_width(ip_w),
                            )
                            .changed()
                        {
                            vm.editor_dirty = true;
                        }
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut row.mask)
                                    .font(egui::TextStyle::Monospace)
                                    .hint_text("255.255.255.0 或 /24")
                                    .desired_width(mask_w),
                            )
                            .changed()
                        {
                            vm.editor_dirty = true;
                        }
                        if count > 1
                            && ui
                                .add(
                                    egui::Button::new(RichText::new("✕").color(tokens.danger))
                                        .fill(Color32::TRANSPARENT)
                                        .stroke(Stroke::NONE),
                                )
                                .clicked()
                        {
                            remove_idx = Some(i);
                        }
                    });
                    ui.add_space(4.0);
                }
                if let Some(idx) = remove_idx {
                    vm.draft.addresses.remove(idx);
                    vm.editor_dirty = true;
                }

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("+ 添加 IP 地址")
                                    .size(12.0)
                                    .color(tokens.accent),
                            )
                            .min_size(vec2(0.0, 28.0)),
                        )
                        .clicked()
                    {
                        vm.draft.addresses.push(Address::new("", "255.255.255.0"));
                        vm.editor_dirty = true;
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut vm.draft.gateway)
                                    .font(egui::TextStyle::Monospace)
                                    .hint_text("直连可留空")
                                    .desired_width(168.0),
                            )
                            .changed()
                        {
                            vm.editor_dirty = true;
                        }
                        ui.label(
                            RichText::new("默认网关")
                                .size(12.0)
                                .color(tokens.text_secondary),
                        );
                    });
                });
            }
        },
    );
    vm.exp_ip = exp_ip;
    if let Some(dhcp) = next_dhcp {
        vm.draft.dhcp = dhcp;
        vm.editor_dirty = true;
        if !dhcp && vm.draft.addresses.is_empty() {
            vm.draft.addresses.push(Address::new("", "255.255.255.0"));
        }
    }

    ui.add_space(10.0);

    // SettingsExpander 2: DNS Servers
    let mut exp_dns = vm.exp_dns;
    let cur_manual_dns = vm.manual_dns;
    let mut next_manual_dns: Option<bool> = None;
    winui_settings_expander(
        ui,
        tokens,
        Some(FluentIcon::DnsServer),
        "DNS 服务器",
        "可单独执行「仅应用 DNS」，不中断现有静态 IP 连接",
        &mut exp_dns,
        |ui| {
            ui.add_enabled_ui(!is_builtin, |ui| {
                winui_segmented_track(ui, tokens, |ui| {
                    if winui_seg_btn(ui, tokens, !cur_manual_dns, "自动获取") && cur_manual_dns {
                        next_manual_dns = Some(false);
                    }
                    if winui_seg_btn(ui, tokens, cur_manual_dns, "手动设置") && !cur_manual_dns {
                        next_manual_dns = Some(true);
                    }
                });
            });
        },
        |ui| {
            if vm.manual_dns && !vm.is_builtin_dhcp {
                ui.label(
                    RichText::new("按优先级填写 IPv4 地址，多个地址用逗号分隔")
                        .size(12.0)
                        .color(tokens.text_secondary),
                );
                ui.add_space(4.0);
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut vm.dns_input)
                            .font(egui::TextStyle::Monospace)
                            .hint_text("223.5.5.5, 114.114.114.114")
                            .desired_width(f32::INFINITY),
                    )
                    .changed()
                {
                    vm.editor_dirty = true;
                }
            } else {
                ui.label(
                    RichText::new("DNS 将由当前网络自动分配。")
                        .size(12.5)
                        .color(tokens.text_secondary),
                );
            }
        },
    );
    vm.exp_dns = exp_dns;
    if let Some(manual) = next_manual_dns {
        vm.manual_dns = manual;
        vm.editor_dirty = true;
    }

    // SettingsCard 3: Optional Adapter Binding (hidden for built-in DHCP)
    if !vm.is_builtin_dhcp {
        ui.add_space(10.0);
        let cur_bound_guid = vm.draft.bound_adapter_guid.clone();
        let badge = if cur_bound_guid.trim().is_empty() {
            None
        } else {
            Some(("防误切保护", tokens.accent_soft, tokens.accent))
        };
        let bound_label = if cur_bound_guid.trim().is_empty() {
            "不绑定（任意网卡）".to_string()
        } else if let Some(found) = vm
            .adapters
            .iter()
            .find(|a| a.guid.eq_ignore_ascii_case(&cur_bound_guid))
        {
            found.name.clone()
        } else {
            format!("已离线：{}", vm.draft.bound_display_name())
        };
        let adapters_clone = vm.adapters.clone();

        winui_settings_card(
            ui,
            tokens,
            Some(FluentIcon::Shield),
            "绑定目标网卡",
            "误选其他网卡时顶部警示并强制二次确认；CLI 自动定位",
            badge,
            |ui| {
                egui::ComboBox::from_id_salt("winui_profile_bind_adapter")
                    .selected_text(bound_label)
                    .width(178.0)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(
                                cur_bound_guid.trim().is_empty(),
                                "不绑定（任意网卡）",
                            )
                            .clicked()
                            && !cur_bound_guid.trim().is_empty()
                        {
                            vm.draft.bound_adapter_guid.clear();
                            vm.draft.bound_adapter_name.clear();
                            vm.editor_dirty = true;
                        }
                        for card in adapters_clone {
                            let is_sel = card.guid.eq_ignore_ascii_case(&cur_bound_guid);
                            if ui
                                .selectable_label(is_sel, card.display_label())
                                .clicked()
                                && !is_sel
                            {
                                vm.draft.bound_adapter_guid = card.guid;
                                vm.draft.bound_adapter_name = card.name;
                                vm.editor_dirty = true;
                            }
                        }
                    });
            },
        );
    }

    ui.add_space(8.0);
}
