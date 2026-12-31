//! Argus-style Settings Panel (Theme, 5 DWM Materials, Live Liquid Glass Sliders, System Integration).

use crate::model::{GlassConfig, Preferences, ThemeMode, WindowMaterial};
use crate::ui::theme::{glass_card, Palette};
use egui::{Color32, RichText, Slider, Ui};
use std::path::Path;

#[derive(Debug, Clone)]
pub enum SettingsEvent {
    AppearanceChanged,
    PreferencesSaved,
    ToggleStartup(bool),
}

pub fn show_settings_panel(
    ui: &mut Ui,
    palette: &Palette,
    prefs: &mut Preferences,
    startup_enabled: &mut bool,
    startup_error: Option<&str>,
    data_dir: &Path,
) -> Vec<SettingsEvent> {
    let mut events = Vec::new();

    egui::ScrollArea::vertical().show(ui, |ui| {
        // 1. Theme & Material Engine
        glass_card(ui, palette, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("外观与材质引擎").size(14.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if prefs.material == WindowMaterial::LiquidGlass
                        && ui.small_button("重置默认参数").clicked()
                    {
                        prefs.glass = GlassConfig::default();
                        events.push(SettingsEvent::AppearanceChanged);
                        events.push(SettingsEvent::PreferencesSaved);
                    }
                });
            });
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.label(RichText::new("主题模式").size(12.0).color(palette.text_muted));
                ui.add_space(12.0);
                for mode in [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark] {
                    let sel = prefs.theme == mode;
                    let btn = egui::Button::new(RichText::new(mode.label()).color(if sel {
                        Color32::WHITE
                    } else {
                        palette.text_primary
                    }))
                    .fill(if sel {
                        palette.accent
                    } else {
                        Color32::TRANSPARENT
                    });
                    if ui.add(btn).clicked() {
                        prefs.theme = mode;
                        events.push(SettingsEvent::AppearanceChanged);
                        events.push(SettingsEvent::PreferencesSaved);
                    }
                }
            });

            ui.add_space(10.0);
            ui.label(RichText::new("窗口材质").size(12.0).color(palette.text_muted));
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for mat in WindowMaterial::ALL {
                    let selected = prefs.material == mat;
                    let btn = egui::Button::new(RichText::new(mat.label()).color(if selected {
                        Color32::WHITE
                    } else {
                        palette.text_primary
                    }))
                    .fill(if selected {
                        palette.accent
                    } else {
                        Color32::TRANSPARENT
                    });
                    if ui.add(btn).clicked() {
                        prefs.material = mat;
                        events.push(SettingsEvent::AppearanceChanged);
                        events.push(SettingsEvent::PreferencesSaved);
                    }
                }
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new(prefs.material.description())
                    .size(11.5)
                    .color(palette.text_muted),
            );

            if prefs.material == WindowMaterial::LiquidGlass {
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(8.0);
                ui.label(
                    RichText::new("液态玻璃实时调节（拖动立即生效）")
                        .size(12.5)
                        .strong()
                        .color(palette.text_primary),
                );
                ui.add_space(6.0);

                let mut changed = false;
                egui::Grid::new("glass_sliders_grid")
                    .num_columns(2)
                    .spacing([18.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("窗口底色浓度");
                        changed |= ui
                            .add(
                                Slider::new(&mut prefs.glass.window_opacity, 0.06..=0.85)
                                    .fixed_decimals(2),
                            )
                            .changed();
                        ui.end_row();

                        ui.label("毛玻璃冷色染色");
                        changed |= ui
                            .add(
                                Slider::new(&mut prefs.glass.tint_strength, 0.05..=0.95)
                                    .fixed_decimals(2),
                            )
                            .changed();
                        ui.end_row();

                        ui.label("液态高光顶边");
                        changed |= ui
                            .add(
                                Slider::new(&mut prefs.glass.specular_border, 0.0..=1.0)
                                    .fixed_decimals(2),
                            )
                            .changed();
                        ui.end_row();

                        ui.label("卡片磨砂质感");
                        changed |= ui
                            .add(
                                Slider::new(&mut prefs.glass.card_frost, 0.14..=0.92)
                                    .fixed_decimals(2),
                            )
                            .changed();
                        ui.end_row();
                    });

                if changed {
                    events.push(SettingsEvent::AppearanceChanged);
                    events.push(SettingsEvent::PreferencesSaved);
                }
            }
        });

        ui.add_space(10.0);

        // 2. System Integration & Preferences
        glass_card(ui, palette, |ui| {
            ui.label(RichText::new("操作偏好与系统集成").size(14.0).strong());
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(8.0);

            if ui
                .checkbox(&mut prefs.ask_before, "写入网络配置前弹出确认摘要")
                .changed()
            {
                events.push(SettingsEvent::PreferencesSaved);
            }
            if ui
                .checkbox(&mut prefs.notify, "切换完成后发送系统托盘通知")
                .changed()
            {
                events.push(SettingsEvent::PreferencesSaved);
            }
            if ui
                .checkbox(&mut prefs.remember, "记住上次选择的目标网卡 (按 GUID)")
                .changed()
            {
                events.push(SettingsEvent::PreferencesSaved);
            }

            ui.add_space(4.0);
            let mut want_startup = *startup_enabled;
            if ui
                .checkbox(
                    &mut want_startup,
                    "开机自动启动（以管理员权限通过计划任务在托盘静默运行）",
                )
                .changed()
            {
                events.push(SettingsEvent::ToggleStartup(want_startup));
            }
            if let Some(err) = startup_error {
                ui.label(RichText::new(err).size(11.5).color(palette.danger));
            }

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("配置目录").size(11.5).color(palette.text_muted));
                ui.label(
                    RichText::new(data_dir.display().to_string())
                        .monospace()
                        .size(11.5)
                        .color(palette.text_secondary),
                );
            });
        });
    });

    events
}
