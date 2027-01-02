//! WinUI 3 `设置` (Settings) Page pinned to the bottom Footer of NavigationView.
//!
//! Uses authentic Windows 11 Settings `SettingsCard`, `ToggleSwitch`, and `SettingsExpander`.

use crate::model::{ThemeMode, WindowMaterial};
use crate::ui::controls::{
    winui_badge, winui_seg_btn, winui_segmented_track, winui_settings_card,
    winui_settings_expander, winui_toggle_switch, FluentIcon,
};
use crate::ui::pages::render_status_infobar;
use crate::ui::tokens::WinUiTokens;
use crate::ui::view_model::{InfoBarSeverity, QuickIpViewModel};
use egui::{vec2, Align, Color32, CornerRadius, Frame, Layout, Margin, Rect, RichText, Stroke, Ui};

pub fn render(ctx: &egui::Context, ui: &mut Ui, tokens: &WinUiTokens, vm: &mut QuickIpViewModel) {
    Frame::new()
        .fill(Color32::TRANSPARENT)
        .inner_margin(Margin::symmetric(24, 16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("设置")
                    .size(20.0)
                    .strong()
                    .color(tokens.text),
            );
            ui.add_space(8.0);
            render_status_infobar(ui, tokens, vm);

            egui::ScrollArea::vertical()
                .id_salt("winui_settings_page_scroll")
                .show(ui, |ui| {
                    // Section 1: Appearance
                    ui.label(
                        RichText::new("外观")
                            .size(12.5)
                            .strong()
                            .color(tokens.text_secondary),
                    );
                    ui.add_space(6.0);

                    let mut theme_changed = false;
                    winui_settings_card(
                        ui,
                        tokens,
                        None,
                        "应用主题",
                        "自动同步 Windows 11 浅色 / 深色与系统强调色",
                        None,
                        |ui| {
                            winui_segmented_track(ui, tokens, |ui| {
                                for mode in [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark] {
                                    if winui_seg_btn(ui, tokens, vm.prefs.theme == mode, mode.label())
                                        && vm.prefs.theme != mode
                                    {
                                        vm.prefs.theme = mode;
                                        theme_changed = true;
                                    }
                                }
                            });
                        },
                    );
                    if theme_changed {
                        vm.save_preferences();
                    }

                    ui.add_space(8.0);

                    // Window Material 5-Tier DWM Expander
                    let cur_material = vm.prefs.material;
                    let mut next_material = cur_material;
                    let mut next_translucency = vm.prefs.material_translucency.clamp(15, 90);
                    let mut next_rim = vm.prefs.glass_rim_highlight;
                    let mut recheck_clicked = false;
                    let mut exp_material = vm.exp_material;
                    let report_applied = vm.backdrop_report.applied;
                    let report_summary = vm.backdrop_report.summary.clone();

                    let (status_lbl, status_bg, status_fg) = if cur_material == WindowMaterial::Solid {
                        ("实色模式", tokens.subtle_hover, tokens.text_secondary)
                    } else if report_applied {
                        ("DWM 已生效", tokens.success_bg, tokens.success)
                    } else {
                        ("已安全退回实色", tokens.warning_bg, tokens.warning)
                    };

                    winui_settings_expander(
                        ui,
                        tokens,
                        None,
                        "窗口材质",
                        "Windows 11 原生 DWM 云母 / 亚克力 / 液态玻璃（系统不支持时自动安全退回实色）",
                        &mut exp_material,
                        |ui| {
                            winui_badge(ui, status_lbl, status_bg, status_fg);
                        },
                        |ui| {
                            // 5-tier material selector bar
                            ui.columns(5, |cols| {
                                for (idx, mat) in WindowMaterial::ALL.into_iter().enumerate() {
                                    let selected = cur_material == mat;
                                    let fill = if selected {
                                        tokens.accent_soft
                                    } else {
                                        tokens.control_bg
                                    };
                                    let stroke = if selected {
                                        Stroke::new(1.5_f32, tokens.accent)
                                    } else {
                                        Stroke::new(1.0_f32, tokens.control_stroke)
                                    };
                                    let fg = if selected {
                                        tokens.accent
                                    } else {
                                        tokens.text
                                    };
                                    let mut label = RichText::new(mat.label()).size(12.5).color(fg);
                                    if selected {
                                        label = label.strong();
                                    }
                                    let w = cols[idx].available_width();
                                    if cols[idx]
                                        .add(
                                            egui::Button::new(label)
                                                .fill(fill)
                                                .stroke(stroke)
                                                .corner_radius(CornerRadius::same(5))
                                                .min_size(vec2(w, 32.0)),
                                        )
                                        .clicked()
                                        && !selected
                                    {
                                        next_material = mat;
                                    }
                                }
                            });

                            ui.add_space(10.0);

                            if cur_material.supports_glass_controls() {
                                Frame::new()
                                    .fill(tokens.card_secondary_bg)
                                    .stroke(Stroke::new(1.0_f32, tokens.card_stroke))
                                    .corner_radius(CornerRadius::same(5))
                                    .inner_margin(Margin::symmetric(12, 10))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.columns(2, |cols| {
                                            cols[0].horizontal(|ui| {
                                                ui.label(
                                                    RichText::new("玻璃通透度")
                                                        .size(12.5)
                                                        .strong()
                                                        .color(tokens.text),
                                                );
                                                ui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        ui.label(
                                                            RichText::new(format!(
                                                                "{next_translucency}%"
                                                            ))
                                                            .monospace()
                                                            .size(12.0)
                                                            .color(tokens.accent),
                                                        );
                                                    },
                                                );
                                            });
                                            cols[0].add_space(4.0);
                                            let slider_w =
                                                (cols[0].available_width() - 8.0).max(110.0);
                                            cols[0].spacing_mut().slider_width = slider_w;
                                            cols[0].add(
                                                egui::Slider::new(&mut next_translucency, 15..=90)
                                                    .show_value(false),
                                            );

                                            cols[1].horizontal(|ui| {
                                                ui.vertical(|ui| {
                                                    ui.label(
                                                        RichText::new("玻璃高光边框")
                                                            .size(12.5)
                                                            .strong()
                                                            .color(tokens.text),
                                                    );
                                                    ui.label(
                                                        RichText::new("1px 顶部高光折射边线")
                                                            .size(11.5)
                                                            .color(tokens.text_secondary),
                                                    );
                                                });
                                                ui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        winui_toggle_switch(
                                                            ui,
                                                            tokens,
                                                            &mut next_rim,
                                                            true,
                                                        );
                                                        ui.label(
                                                            RichText::new(if next_rim {
                                                                "开"
                                                            } else {
                                                                "关"
                                                            })
                                                            .size(12.0)
                                                            .color(tokens.text_secondary),
                                                        );
                                                    },
                                                );
                                            });
                                        });
                                    });
                            } else {
                                let hint = match cur_material {
                                    WindowMaterial::Solid => {
                                        "纯实色不透明 WinUI 3 表面，零透明合成开销，适合远程桌面或高对比度场景。"
                                    }
                                    WindowMaterial::Mica => {
                                        "Windows 11 官方默认云母（DWMSBT_MAINWINDOW），柔和采样桌面壁纸并保持低功耗与高可读性。"
                                    }
                                    WindowMaterial::MicaAlt => {
                                        "Windows 11 标签页级深层云母（DWMSBT_TABBEDWINDOW），桌面色彩渗透更显著。"
                                    }
                                    _ => "",
                                };
                                ui.label(
                                    RichText::new(hint)
                                        .size(12.0)
                                        .color(tokens.text_secondary),
                                );
                            }

                            ui.add_space(10.0);
                            let div = Rect::from_min_size(
                                ui.cursor().min,
                                vec2(ui.available_width(), 1.0_f32),
                            );
                            ui.painter().rect_filled(div, 0.0, tokens.divider);
                            ui.allocate_space(vec2(ui.available_width(), 8.0));

                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(format!("DWM 诊断：{report_summary}"))
                                            .monospace()
                                            .size(11.5)
                                            .color(tokens.text_secondary),
                                    );
                                    let flyout_desc = if tokens.translucent {
                                        "托盘快捷面板：Win11 Popup 亚克力（已同步启用）"
                                    } else {
                                        "托盘快捷面板：实色不透明模式"
                                    };
                                    ui.label(
                                        RichText::new(flyout_desc)
                                            .size(11.5)
                                            .color(tokens.text_tertiary),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui
                                        .add(
                                            egui::Button::new("重检 DWM")
                                                .min_size(vec2(78.0, 28.0)),
                                        )
                                        .clicked()
                                    {
                                        recheck_clicked = true;
                                    }
                                });
                            });
                        },
                    );
                    vm.exp_material = exp_material;

                    let mut mat_prefs_dirty = false;
                    if next_material != cur_material {
                        vm.prefs.material = next_material;
                        if next_material == WindowMaterial::LiquidGlass {
                            vm.prefs.glass_rim_highlight = true;
                        }
                        mat_prefs_dirty = true;
                    }
                    if next_translucency != vm.prefs.material_translucency {
                        vm.prefs.material_translucency = next_translucency;
                        mat_prefs_dirty = true;
                    }
                    if next_rim != vm.prefs.glass_rim_highlight {
                        vm.prefs.glass_rim_highlight = next_rim;
                        mat_prefs_dirty = true;
                    }
                    if mat_prefs_dirty {
                        vm.save_preferences();
                    }
                    if recheck_clicked {
                        vm.force_dwm_recheck = true;
                    }

                    ui.add_space(16.0);

                    // Section 2: Behavior & Safety
                    ui.label(
                        RichText::new("行为与安全")
                            .size(12.5)
                            .strong()
                            .color(tokens.text_secondary),
                    );
                    ui.add_space(6.0);

                    let mut want_startup = vm.startup_enabled;
                    let startup_toggled = winui_settings_card(
                        ui,
                        tokens,
                        None,
                        "开机自动启动",
                        "通过 Windows 计划任务以管理员身份静默启动到系统托盘",
                        None,
                        |ui| {
                            let c = winui_toggle_switch(ui, tokens, &mut want_startup, true);
                            ui.label(
                                RichText::new(if vm.startup_enabled { "开" } else { "关" })
                                    .size(12.0)
                                    .color(tokens.text_secondary),
                            );
                            c
                        },
                    );
                    if startup_toggled {
                        vm.toggle_startup(want_startup);
                    }
                    if let Some(err) = &vm.startup_error {
                        ui.add_space(3.0);
                        ui.label(RichText::new(err).size(12.0).color(tokens.danger));
                    }

                    ui.add_space(8.0);

                    let mut ask_before = vm.prefs.ask_before;
                    if winui_settings_card(
                        ui,
                        tokens,
                        None,
                        "切换配置前确认",
                        "写入网卡前弹出 WinUI 3 ContentDialog 核对 IP 与 DNS",
                        None,
                        |ui| {
                            let c = winui_toggle_switch(ui, tokens, &mut ask_before, true);
                            ui.label(
                                RichText::new(if ask_before { "开" } else { "关" })
                                    .size(12.0)
                                    .color(tokens.text_secondary),
                            );
                            c
                        },
                    ) {
                        vm.prefs.ask_before = ask_before;
                        vm.save_preferences();
                    }

                    ui.add_space(8.0);

                    let mut notify = vm.prefs.notify;
                    if winui_settings_card(
                        ui,
                        tokens,
                        None,
                        "切换完成后发送托盘通知",
                        "写入成功或失败自动回滚时发送系统通知",
                        None,
                        |ui| {
                            let c = winui_toggle_switch(ui, tokens, &mut notify, true);
                            ui.label(
                                RichText::new(if notify { "开" } else { "关" })
                                    .size(12.0)
                                    .color(tokens.text_secondary),
                            );
                            c
                        },
                    ) {
                        vm.prefs.notify = notify;
                        vm.save_preferences();
                    }

                    ui.add_space(8.0);

                    let mut remember = vm.prefs.remember;
                    if winui_settings_card(
                        ui,
                        tokens,
                        None,
                        "记住上次选择的目标网卡",
                        "下次启动时自动定位到同一张网络适配器",
                        None,
                        |ui| {
                            let c = winui_toggle_switch(ui, tokens, &mut remember, true);
                            ui.label(
                                RichText::new(if remember { "开" } else { "关" })
                                    .size(12.0)
                                    .color(tokens.text_secondary),
                            );
                            c
                        },
                    ) {
                        vm.prefs.remember = remember;
                        vm.save_preferences();
                    }

                    ui.add_space(16.0);

                    // Section 3: Automation & Data
                    ui.label(
                        RichText::new("自动化与数据")
                            .size(12.5)
                            .strong()
                            .color(tokens.text_secondary),
                    );
                    ui.add_space(6.0);

                    let example_name = if !vm.is_builtin_dhcp && !vm.draft.name.trim().is_empty() {
                        vm.draft.name.trim().to_string()
                    } else if let Some(first) = vm.profiles.first() {
                        first.name.trim().to_string()
                    } else {
                        "DHCP".to_string()
                    };
                    let cli_cmd = format!("QuickIP.exe --apply \"{example_name}\"");

                    let mut exp_cli = vm.exp_cli;
                    let mut copied_cli = false;
                    winui_settings_expander(
                        ui,
                        tokens,
                        Some(FluentIcon::Terminal),
                        "命令行静默切换 (CLI)",
                        "适用于现场批处理脚本与桌面快捷方式一键切网",
                        &mut exp_cli,
                        |ui| {
                            if ui
                                .add(egui::Button::new("复制命令").min_size(vec2(76.0, 28.0)))
                                .clicked()
                            {
                                copied_cli = true;
                            }
                        },
                        |ui| {
                            ui.label(
                                RichText::new(&cli_cmd)
                                    .monospace()
                                    .size(12.0)
                                    .color(tokens.text),
                            );
                            ui.add_space(3.0);
                            ui.label(
                                RichText::new(format!(
                                    "QuickIP.exe --apply \"{example_name}\" --adapter \"以太网\" --dns-only"
                                ))
                                .monospace()
                                .size(12.0)
                                .color(tokens.text_secondary),
                            );
                            ui.add_space(3.0);
                            ui.label(
                                RichText::new(
                                    "QuickIP.exe --list  |  退出码：0 成功 / 2 无此方案 / 3 网卡不可用",
                                )
                                .monospace()
                                .size(11.5)
                                .color(tokens.text_secondary),
                            );
                        },
                    );
                    vm.exp_cli = exp_cli;
                    if copied_cli {
                        ctx.copy_text(cli_cmd);
                        vm.set_info(
                            InfoBarSeverity::Success,
                            "已复制",
                            "已复制 CLI 静默切换命令到剪贴板。",
                        );
                    }

                    ui.add_space(8.0);

                    let data_dir = vm.storage.folder().display().to_string();
                    let mut copied_dir = false;
                    winui_settings_card(
                        ui,
                        tokens,
                        None,
                        "配置数据目录",
                        &format!("{data_dir} · 完整兼容 v1.1 profiles.json"),
                        None,
                        |ui| {
                            if ui
                                .add(egui::Button::new("复制路径").min_size(vec2(76.0, 28.0)))
                                .clicked()
                            {
                                copied_dir = true;
                            }
                        },
                    );
                    if copied_dir {
                        ctx.copy_text(data_dir);
                        vm.set_info(InfoBarSeverity::Success, "已复制", "已复制配置数据目录路径。");
                    }

                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("关闭窗口后将继续在系统托盘运行；右键托盘图标可退出程序。")
                            .size(12.0)
                            .color(tokens.text_tertiary),
                    );
                    ui.add_space(8.0);
                });
        });
}
