//! WinUI 3 `设置` (Settings) Page pinned to the bottom Footer of NavigationView.
//!
//! Uses authentic Windows 11 Settings `SettingsCard`, `ToggleSwitch`, and `SettingsExpander`.

use crate::model::{ThemeMode, WindowMaterial};
use crate::ui::controls::{
    winui_seg_btn, winui_segmented_track, winui_settings_card, winui_settings_expander,
    winui_toggle_switch, FluentIcon,
};
use crate::ui::pages::render_status_infobar;
use crate::ui::tokens::WinUiTokens;
use crate::ui::view_model::{InfoBarSeverity, QuickIpViewModel};
use egui::{vec2, Color32, Frame, Margin, RichText, Ui};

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

                    let material_subtitle =
                        if vm.prefs.material != WindowMaterial::Solid && !vm.backdrop_report.applied && cfg!(windows) {
                            "当前系统未启用透明效果或版本低于 Win11 22H2，已自动使用实色"
                        } else {
                            "选择实色、云母（Mica）或亚克力（Acrylic）窗口背景"
                        };
                    let mut material_changed = false;
                    winui_settings_card(
                        ui,
                        tokens,
                        None,
                        "窗口材质",
                        material_subtitle,
                        None,
                        |ui| {
                            winui_segmented_track(ui, tokens, |ui| {
                                for mat in WindowMaterial::ALL {
                                    if winui_seg_btn(ui, tokens, vm.prefs.material == mat, mat.label())
                                        && vm.prefs.material != mat
                                    {
                                        vm.prefs.material = mat;
                                        material_changed = true;
                                    }
                                }
                            });
                        },
                    );
                    if material_changed {
                        vm.save_preferences();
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
