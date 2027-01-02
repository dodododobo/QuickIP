//! Microsoft WinUI 3 Architecture Shell (`QuickIpApp`) — Architecture A (Left NavigationView).
//!
//! Structure:
//! - `tokens.rs`: Official Fluent 2 color ramp, typography & app icon
//! - `controls/`: Reusable WinUI 3 controls (`NavigationView`, `SettingsCard`, `SettingsExpander`,
//!   `ToggleSwitch`, `InfoBar`, `ContentDialog`, Fluent vector icons)
//! - `view_model.rs`: Decoupled MVVM state & background worker orchestration
//! - `pages/`: Dedicated full-page views (`profiles`, `adapter`, `diagnostics`, `settings`)
//! - `quick_panel.rs`: System tray WinUI 3 Flyout

pub mod controls;
pub mod pages;
pub mod quick_panel;
pub mod tokens;
pub mod view_model;

use crate::network::{AdapterInfo, LinkStatus};
use crate::platform::dwm::apply_window_backdrop;
use crate::ui::controls::{
    winui_badge, winui_content_dialog, winui_hamburger_btn, winui_nav_item, DialogOutcome,
    FluentIcon,
};
use crate::ui::quick_panel::show_quick_panel_viewport;
use crate::ui::tokens::{configure_fonts, WinUiTokens, RADIUS_CONTROL, RADIUS_SURFACE};
use crate::ui::view_model::{NavPage, QuickIpViewModel};
use egui::{
    vec2, Align, CornerRadius, Frame, Layout, Margin, Rect, RichText, Stroke, ViewportCommand,
};

pub struct QuickIpApp {
    vm: QuickIpViewModel,
}

impl QuickIpApp {
    pub fn new(cc: &eframe::CreationContext<'_>, start_in_tray: bool) -> Self {
        configure_fonts(&cc.egui_ctx);
        let vm = QuickIpViewModel::new(&cc.egui_ctx, start_in_tray);
        Self { vm }
    }
}

impl eframe::App for QuickIpApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        self.vm.active_clear_color
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.vm.sync_tray_window_handle(frame);

        if self.vm.start_hidden_in_tray && !self.vm.applied_initial_hide {
            self.vm.applied_initial_hide = true;
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }

        if ctx.input(|i| i.viewport().close_requested()) && !self.vm.allow_exit {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }

        self.vm.pump_messages(ctx);
        self.vm.maybe_auto_refresh(ctx);
        self.vm.sync_tray_busy();

        let dark = self.vm.resolve_dark();
        let material = self.vm.prefs.material;
        if self.vm.last_dark != Some(dark) || self.vm.last_material != Some(material) {
            self.vm.last_dark = Some(dark);
            self.vm.last_material = Some(material);
            self.vm.backdrop_report = apply_window_backdrop(frame, dark, material);
            self.vm.quick_panel.dwm_synced = None;
        }

        let tokens = WinUiTokens::from_appearance(dark, material, self.vm.backdrop_report.applied);
        self.vm.active_clear_color = tokens.clear_color_rgba();
        tokens.apply_to_egui(ctx);

        // 1. Clean WinUI 3 Top Shell Bar (no duplicate QuickIP title or material label)
        egui::TopBottomPanel::top("winui3_shell_header")
            .exact_height(46.0)
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(tokens.shell_bg)
                    .inner_margin(Margin::symmetric(12, 0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if winui_hamburger_btn(ui, &tokens) {
                        self.vm.nav_collapsed = !self.vm.nav_collapsed;
                    }
                    ui.add_space(4.0);
                    let page_title = match self.vm.active_page {
                        NavPage::Profiles => "方案配置",
                        NavPage::Adapter => "网卡概览",
                        NavPage::Diagnostics => "现场诊断",
                        NavPage::Settings => "设置",
                    };
                    ui.label(
                        RichText::new(page_title)
                            .size(13.5)
                            .strong()
                            .color(tokens.text),
                    );

                    // Persistent Global Target Adapter Context Switcher
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(snap) = &self.vm.snapshot {
                            let speed = snap
                                .adapter
                                .as_ref()
                                .map(AdapterInfo::format_speed)
                                .unwrap_or_else(|| "—".into());
                            let is_disabled = snap
                                .adapter
                                .as_ref()
                                .map(|a| a.status == LinkStatus::Disabled)
                                .unwrap_or(false);
                            let (bg, fg, label) = if snap.duplicate {
                                (tokens.danger_bg, tokens.danger, "● IP 冲突".to_string())
                            } else if is_disabled {
                                (tokens.danger_bg, tokens.danger, "● 已禁用".to_string())
                            } else if snap.connected {
                                (
                                    tokens.success_bg,
                                    tokens.success,
                                    format!("● 已连接 · {speed}"),
                                )
                            } else {
                                (
                                    tokens.subtle_hover,
                                    tokens.text_secondary,
                                    "● 未连接".to_string(),
                                )
                            };
                            winui_badge(ui, &label, bg, fg);
                        }

                        let selected_label = self
                            .vm
                            .current_adapter()
                            .map(AdapterInfo::display_label)
                            .unwrap_or_else(|| "未检测到可用网卡".to_string());
                        let adapters_clone = self.vm.adapters.clone();
                        let cur_guid = self.vm.selected_guid.clone();
                        let mut picked_guid: Option<String> = None;

                        egui::ComboBox::from_id_salt("winui3_global_adapter_combo")
                            .selected_text(selected_label)
                            .width(290.0)
                            .show_ui(ui, |ui| {
                                for card in adapters_clone {
                                    let is_sel = card.guid.eq_ignore_ascii_case(&cur_guid);
                                    if ui
                                        .selectable_label(is_sel, card.display_label())
                                        .clicked()
                                        && !is_sel
                                    {
                                        picked_guid = Some(card.guid);
                                    }
                                }
                            });
                        if let Some(guid) = picked_guid {
                            self.vm.select_adapter(ctx, guid);
                        }

                        if tokens.translucent {
                            Frame::new()
                                .fill(tokens.subtle_active)
                                .stroke(Stroke::new(1.0_f32, tokens.card_stroke))
                                .corner_radius(CornerRadius::same(RADIUS_CONTROL))
                                .inner_margin(Margin::symmetric(8, 3))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new("目标网卡")
                                            .size(12.0)
                                            .color(tokens.text),
                                    );
                                });
                        } else {
                            ui.label(
                                RichText::new("目标网卡")
                                    .size(12.5)
                                    .color(tokens.text_secondary),
                            );
                        }
                    });
                });
            });

        // 2. Left Collapsible WinUI 3 NavigationView Rail (196px Expanded / 54px Compact)
        let nav_width = if self.vm.nav_collapsed { 54.0 } else { 196.0 };
        egui::SidePanel::left("winui3_navigation_view")
            .exact_width(nav_width)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(tokens.shell_bg)
                    .inner_margin(Margin::symmetric(8, 8)),
            )
            .show(ctx, |ui| {
                let collapsed = self.vm.nav_collapsed;
                let active = self.vm.active_page;

                // Primary NavigationView MenuItems (enforce min height so Settings stays pinned at bottom!)
                let top_h = (ui.available_height() - 52.0).max(120.0);
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), top_h),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.set_min_height(top_h);
                        ui.spacing_mut().item_spacing.y = 4.0;
                        if winui_nav_item(
                            ui,
                            &tokens,
                            FluentIcon::Profiles,
                            "方案配置",
                            active == NavPage::Profiles,
                            collapsed,
                        ) {
                            self.vm.navigate_to(ctx, NavPage::Profiles);
                        }
                        if winui_nav_item(
                            ui,
                            &tokens,
                            FluentIcon::Adapter,
                            "网卡概览",
                            active == NavPage::Adapter,
                            collapsed,
                        ) {
                            self.vm.navigate_to(ctx, NavPage::Adapter);
                        }
                        if winui_nav_item(
                            ui,
                            &tokens,
                            FluentIcon::Diagnostics,
                            "现场诊断",
                            active == NavPage::Diagnostics,
                            collapsed,
                        ) {
                            self.vm.navigate_to(ctx, NavPage::Diagnostics);
                        }
                    },
                );

                // Pinned Bottom Footer NavigationViewItem (Settings)
                let div_rect = Rect::from_min_size(
                    ui.cursor().min,
                    vec2(ui.available_width(), 1.0_f32),
                );
                ui.painter().rect_filled(div_rect, 0.0, tokens.divider);
                ui.allocate_space(vec2(ui.available_width(), 9.0));

                if winui_nav_item(
                    ui,
                    &tokens,
                    FluentIcon::Settings,
                    "设置",
                    active == NavPage::Settings,
                    collapsed,
                ) {
                    self.vm.navigate_to(ctx, NavPage::Settings);
                }
            });

        // 3. Signature WinUI 3 Rounded Content Frame (`NavigationViewContentGrid`)
        egui::CentralPanel::default()
            .frame(Frame::new().fill(tokens.shell_bg).inner_margin(Margin::same(0)))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(tokens.layer_bg)
                    .stroke(Stroke::new(1.0_f32, tokens.card_stroke))
                    .corner_radius(CornerRadius {
                        nw: RADIUS_SURFACE,
                        ne: 0,
                        sw: 0,
                        se: 0,
                    })
                    .inner_margin(Margin::same(0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.set_min_height(ui.available_height());

                        match self.vm.active_page {
                            NavPage::Profiles => {
                                pages::profiles::render(ctx, ui, &tokens, &mut self.vm);
                            }
                            NavPage::Adapter => {
                                pages::adapter::render(ctx, ui, &tokens, &mut self.vm);
                            }
                            NavPage::Diagnostics => {
                                pages::diagnostics::render(ctx, ui, &tokens, &mut self.vm);
                            }
                            NavPage::Settings => {
                                pages::settings::render(ctx, ui, &tokens, &mut self.vm);
                            }
                        }
                    });
            });

        // 4. WinUI 3 ContentDialog Confirmation Overlay
        if let Some(confirm) = self.vm.pending_confirm.clone() {
            let is_caution = confirm.mismatch_warning.is_some();
            let primary_label = if is_caution { "仍要写入" } else { "确认写入" };
            match winui_content_dialog(
                ctx,
                &tokens,
                &confirm.title,
                confirm.mismatch_warning.as_deref(),
                "写入前将自动备份当前网卡配置，并在写入后进行回读校验与 IP 冲突检测：",
                &confirm.summary,
                primary_label,
                is_caution,
                "取消",
            ) {
                DialogOutcome::Confirm => self.vm.confirm_pending_apply(ctx),
                DialogOutcome::Cancel => self.vm.pending_confirm = None,
                DialogOutcome::None => {}
            }
        }

        // 5. WinUI 3 System Tray Flyout Viewport
        let has_backup = self.vm.has_backup_for_current();
        if let Some(action) = show_quick_panel_viewport(
            ctx,
            &tokens,
            &mut self.vm.quick_panel,
            &self.vm.adapters,
            &self.vm.selected_guid,
            self.vm.snapshot.as_ref(),
            &self.vm.profiles,
            has_backup,
            self.vm.busy,
        ) {
            self.vm.handle_quick_panel_action(ctx, action, dark);
        }

        // Ensure immediate DWM backdrop sync if theme or material changed during this frame
        if self.vm.last_material != Some(self.vm.prefs.material)
            || self.vm.last_dark != Some(self.vm.resolve_dark())
        {
            ctx.request_repaint();
        }
    }
}
