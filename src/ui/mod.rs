pub mod quick_panel;
pub mod theme;

use crate::model::{Address, Backup, NetConfig, Preferences, Storage, ThemeMode};
use crate::network::{
    apply_config, create_default_backend, AdapterInfo, AdapterSnapshot, NetworkBackend,
};
use crate::platform::dwm::apply_titlebar_theme;
use crate::platform::system::{is_startup_task_enabled, is_system_dark_mode, set_startup_task};
use crate::platform::tray::TrayController;
use crate::platform::{TrayEvent, TrayStatus};
use crate::ui::quick_panel::{
    show_quick_panel_viewport, QuickPanelAction, QuickPanelState, TempIpMode,
};
use crate::ui::theme::{
    configure_fonts, paint_quickip_logo, segmented_option, v1_panel, Palette,
};
use egui::{Color32, CornerRadius, Frame, Margin, RichText, Sense, Stroke, ViewportCommand};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
struct PendingConfirm {
    title: String,
    summary: String,
    target: NetConfig,
    dns_only: bool,
}

enum WorkerMessage {
    Refreshed {
        adapters: Vec<AdapterInfo>,
        selected_guid: String,
        snapshot: Option<AdapterSnapshot>,
        error: Option<String>,
    },
    ApplyDone {
        result: Result<bool, String>,
        label: String,
    },
}

pub struct QuickIpApp {
    storage: Storage,
    backend: Arc<dyn NetworkBackend>,
    tray: TrayController,
    tray_rx: Receiver<TrayEvent>,
    worker_tx: Sender<WorkerMessage>,
    worker_rx: Receiver<WorkerMessage>,

    prefs: Preferences,
    profiles: Vec<NetConfig>,
    adapters: Vec<AdapterInfo>,
    selected_guid: String,
    snapshot: Option<AdapterSnapshot>,

    // Profile Editor State (exact v1.1 Main.xaml)
    selected_profile_idx: Option<usize>,
    is_builtin_dhcp: bool,
    draft: NetConfig,
    manual_dns: bool,
    dns_input: String,
    status_text: String,
    status_is_error: bool,

    // Modals & Tray Quick Panel
    show_settings: bool,
    pending_confirm: Option<PendingConfirm>,
    quick_panel: QuickPanelState,

    busy: bool,
    startup_enabled: bool,
    startup_error: Option<String>,

    last_dark: Option<bool>,
    last_auto_refresh: Instant,
    allow_exit: bool,
    start_hidden_in_tray: bool,
    applied_initial_hide: bool,
}

impl QuickIpApp {
    pub fn new(cc: &eframe::CreationContext<'_>, start_in_tray: bool) -> Self {
        configure_fonts(&cc.egui_ctx);

        let storage = Storage::open_default();
        let prefs: Preferences = storage
            .read(Storage::SETTINGS_FILE)
            .ok()
            .flatten()
            .unwrap_or_default();
        let profiles: Vec<NetConfig> = storage
            .read(Storage::PROFILES_FILE)
            .ok()
            .flatten()
            .unwrap_or_default();

        let (tray_tx, tray_rx) = mpsc::channel();
        let tray = TrayController::start(tray_tx, cc.egui_ctx.clone());
        let (worker_tx, worker_rx) = mpsc::channel();
        let backend: Arc<dyn NetworkBackend> = Arc::from(create_default_backend());

        let (startup_enabled, startup_error) = match is_startup_task_enabled() {
            Ok(v) => (v, None),
            Err(e) => (false, Some(e)),
        };

        let selected_guid = if prefs.remember {
            prefs.adapter_id.clone()
        } else {
            String::new()
        };

        let mut app = Self {
            storage,
            backend,
            tray,
            tray_rx,
            worker_tx,
            worker_rx,
            prefs,
            profiles,
            adapters: Vec::new(),
            selected_guid,
            snapshot: None,
            selected_profile_idx: None,
            is_builtin_dhcp: false,
            draft: NetConfig {
                name: String::new(),
                dhcp: false,
                addresses: vec![Address::new("", "255.255.255.0")],
                gateway: String::new(),
                dns: Vec::new(),
            },
            manual_dns: false,
            dns_input: String::new(),
            status_text: String::new(),
            status_is_error: false,
            show_settings: false,
            pending_confirm: None,
            quick_panel: QuickPanelState::default(),
            busy: false,
            startup_enabled,
            startup_error,
            last_dark: None,
            last_auto_refresh: Instant::now(),
            allow_exit: false,
            start_hidden_in_tray: start_in_tray,
            applied_initial_hide: false,
        };

        app.trigger_refresh(&cc.egui_ctx);
        app
    }

    fn resolve_dark(&self) -> bool {
        match self.prefs.theme {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => is_system_dark_mode(),
        }
    }

    fn current_adapter(&self) -> Option<&AdapterInfo> {
        self.adapters.iter().find(|a| a.guid == self.selected_guid)
    }

    fn has_backup_for_current(&self) -> bool {
        if self.selected_guid.is_empty() {
            return false;
        }
        let file = Storage::backup_filename(&self.selected_guid);
        matches!(self.storage.read::<Backup>(&file), Ok(Some(_)))
    }

    fn set_status(&mut self, msg: impl Into<String>, is_error: bool) {
        self.status_text = msg.into();
        self.status_is_error = is_error;
    }

    fn load_into_editor(&mut self, cfg: &NetConfig, idx: Option<usize>, builtin: bool) {
        self.selected_profile_idx = idx;
        self.is_builtin_dhcp = builtin;
        self.draft = cfg.clone();
        if !self.draft.dhcp && self.draft.addresses.is_empty() {
            self.draft.addresses.push(Address::new("", "255.255.255.0"));
        }
        self.manual_dns = !self.draft.dns.is_empty();
        self.dns_input = self.draft.dns.join(", ");
    }

    fn build_validated_draft(&mut self, dns_only: bool) -> Result<NetConfig, String> {
        let mut cfg = self.draft.clone();
        cfg.name = cfg.name.trim().to_string();
        cfg.gateway = cfg.gateway.trim().to_string();
        if self.manual_dns {
            cfg.dns = self
                .dns_input
                .split(|c| matches!(c, ',' | '，' | ';' | '；' | ' ' | '\t'))
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect();
            if cfg.dns.is_empty() {
                let err = "已选择手动设置 DNS，请填写至少一个 IPv4 DNS 地址。".to_string();
                self.set_status(err.clone(), true);
                return Err(err);
            }
        } else {
            cfg.dns.clear();
        }
        if cfg.dhcp {
            cfg.addresses.clear();
            cfg.gateway.clear();
        } else {
            cfg.addresses
                .retain(|a| !a.ip.trim().is_empty() || !a.mask.trim().is_empty());
        }
        match cfg.validate(dns_only) {
            Ok(()) => Ok(cfg),
            Err(e) => {
                self.set_status(e.clone(), true);
                Err(e)
            }
        }
    }

    fn save_preferences(&mut self) {
        self.prefs.adapter_id = if self.prefs.remember {
            self.selected_guid.clone()
        } else {
            String::new()
        };
        if let Err(e) = self.storage.write(Storage::SETTINGS_FILE, &self.prefs) {
            self.set_status(format!("无法保存偏好设置：{e}"), true);
        }
    }

    fn save_profiles(&mut self) {
        if let Err(e) = self.storage.write(Storage::PROFILES_FILE, &self.profiles) {
            self.set_status(format!("无法保存方案文件：{e}"), true);
        }
    }

    fn update_tray_indicator(&self, last_error: bool) {
        let (status, tooltip) = if last_error {
            (TrayStatus::Error, "QuickIP · 配置异常或切换失败".to_string())
        } else if let Some(snap) = &self.snapshot {
            let name = snap
                .adapter
                .as_ref()
                .map(|a| a.name.as_str())
                .unwrap_or("未选定网卡");
            if snap.duplicate {
                (TrayStatus::Error, format!("QuickIP · {name} · IP 冲突"))
            } else if !snap.connected {
                (TrayStatus::Disconnected, format!("QuickIP · {name} · 未连接"))
            } else if snap.settings.dhcp {
                let ip = snap.live_ipv4.first().map(|a| a.ip.as_str()).unwrap_or("DHCP");
                (TrayStatus::Dhcp, format!("QuickIP · {name} · DHCP ({ip})"))
            } else {
                let ips = snap.display_ipv4_list().join(", ");
                (TrayStatus::StaticIp, format!("QuickIP · {name} · {ips}"))
            }
        } else {
            (TrayStatus::Disconnected, "QuickIP · 未检测到网卡".to_string())
        };
        self.tray.update(status, &tooltip);
    }

    fn trigger_refresh(&mut self, ctx: &egui::Context) {
        let backend = Arc::clone(&self.backend);
        let tx = self.worker_tx.clone();
        let wanted = self.selected_guid.clone();
        let ctx = ctx.clone();

        thread::spawn(move || {
            match backend.list_adapters() {
                Ok(adapters) => {
                    let chosen = adapters
                        .iter()
                        .find(|a| a.guid.eq_ignore_ascii_case(&wanted))
                        .or_else(|| adapters.first())
                        .cloned();
                    let (guid, snapshot, error) = match chosen {
                        Some(card) => match backend.read_snapshot(&card) {
                            Ok(snap) => (card.guid, Some(snap), None),
                            Err(e) => (card.guid, None, Some(e)),
                        },
                        None => (String::new(), None, None),
                    };
                    let _ = tx.send(WorkerMessage::Refreshed {
                        adapters,
                        selected_guid: guid,
                        snapshot,
                        error,
                    });
                }
                Err(e) => {
                    let _ = tx.send(WorkerMessage::Refreshed {
                        adapters: Vec::new(),
                        selected_guid: wanted,
                        snapshot: None,
                        error: Some(e),
                    });
                }
            }
            ctx.request_repaint();
        });
    }

    fn request_apply(
        &mut self,
        ctx: &egui::Context,
        target: NetConfig,
        dns_only: bool,
        bypass_confirm: bool,
    ) {
        if self.busy {
            return;
        }
        let Some(adapter) = self.current_adapter().cloned() else {
            self.set_status("请先选择目标网卡。", true);
            return;
        };
        if !bypass_confirm && self.prefs.ask_before {
            let title = if dns_only {
                format!("确认仅应用 DNS 到「{}」", adapter.name)
            } else {
                format!("确认应用配置到「{}」", adapter.name)
            };
            self.pending_confirm = Some(PendingConfirm {
                title,
                summary: target.describe(dns_only),
                target,
                dns_only,
            });
            return;
        }
        self.execute_apply(ctx, adapter, target, dns_only);
    }

    fn execute_apply(
        &mut self,
        ctx: &egui::Context,
        adapter: AdapterInfo,
        target: NetConfig,
        dns_only: bool,
    ) {
        let Some(before) = self.snapshot.as_ref().map(|s| s.settings.clone()) else {
            self.set_status("尚未读取当前网卡状态，请先刷新。", true);
            return;
        };
        self.busy = true;
        self.set_status(format!("正在写入「{}」…", adapter.name), false);

        let backend = Arc::clone(&self.backend);
        let storage = self.storage.clone();
        let tx = self.worker_tx.clone();
        let ctx = ctx.clone();
        let label = if target.name.is_empty() {
            if dns_only {
                "DNS 设置".to_string()
            } else if target.dhcp {
                "自动获取".to_string()
            } else {
                "静态配置".to_string()
            }
        } else {
            target.name.clone()
        };

        thread::spawn(move || {
            let backup_file = Storage::backup_filename(&adapter.guid);
            let res = apply_config(
                backend.as_ref(),
                &adapter,
                before,
                target,
                dns_only,
                300,
                |backup| storage.write(&backup_file, &backup),
            );
            let _ = tx.send(WorkerMessage::ApplyDone { result: res, label });
            ctx.request_repaint();
        });
    }

    fn trigger_restore_previous(&mut self, ctx: &egui::Context) {
        if self.busy || self.selected_guid.is_empty() {
            return;
        }
        let file = Storage::backup_filename(&self.selected_guid);
        match self.storage.read::<Backup>(&file) {
            Ok(Some(backup)) => {
                self.request_apply(ctx, backup.previous, backup.dns_only, false);
            }
            Ok(None) => self.set_status("当前网卡没有可恢复的备份。", true),
            Err(e) => self.set_status(format!("读取备份失败：{e}"), true),
        }
    }

    fn pump_messages(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.worker_rx.try_recv() {
            match msg {
                WorkerMessage::Refreshed {
                    adapters,
                    selected_guid,
                    snapshot,
                    error,
                } => {
                    self.adapters = adapters;
                    self.selected_guid = selected_guid;
                    self.snapshot = snapshot;
                    if let Some(err) = error {
                        self.set_status(err, true);
                        self.update_tray_indicator(true);
                    } else {
                        self.update_tray_indicator(false);
                    }
                }
                WorkerMessage::ApplyDone { result, label } => {
                    self.busy = false;
                    match result {
                        Ok(true) => {
                            let msg = format!("已应用：{label}");
                            self.set_status(msg.clone(), false);
                            if self.prefs.notify {
                                self.tray.notify("QuickIP", &msg, false);
                            }
                            self.trigger_refresh(ctx);
                        }
                        Ok(false) => {
                            self.set_status("目标配置与当前网卡一致，无需更改。", false);
                        }
                        Err(e) => {
                            self.set_status(e.clone(), true);
                            self.update_tray_indicator(true);
                            if self.prefs.notify {
                                self.tray.notify("QuickIP 应用失败", &e, true);
                            }
                            self.trigger_refresh(ctx);
                        }
                    }
                }
            }
        }

        while let Ok(evt) = self.tray_rx.try_recv() {
            match evt {
                TrayEvent::ToggleQuickPanel => {
                    self.quick_panel.open = !self.quick_panel.open;
                    if self.quick_panel.open {
                        self.trigger_refresh(ctx);
                    }
                }
                TrayEvent::ShowMainWindow => {
                    self.quick_panel.open = false;
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                TrayEvent::OpenSettings => {
                    self.quick_panel.open = false;
                    self.show_settings = true;
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                TrayEvent::RefreshAdapters => {
                    self.trigger_refresh(ctx);
                }
                TrayEvent::ExitApp => {
                    self.allow_exit = true;
                    self.tray.shutdown();
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }
    }
}

impl eframe::App for QuickIpApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if self.start_hidden_in_tray && !self.applied_initial_hide {
            self.applied_initial_hide = true;
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }

        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_exit {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }

        self.pump_messages(ctx);

        if self.last_auto_refresh.elapsed() >= Duration::from_secs(15) && !self.busy {
            self.last_auto_refresh = Instant::now();
            self.trigger_refresh(ctx);
        }

        let dark = self.resolve_dark();
        if self.last_dark != Some(dark) {
            self.last_dark = Some(dark);
            apply_titlebar_theme(frame, dark);
        }

        let palette = Palette::new(dark);
        palette.apply_to_egui(ctx);

        // 1. Top Header Bar (exact v1.1 Main.xaml)
        egui::TopBottomPanel::top("v1_top_bar")
            .exact_height(64.0)
            .frame(
                Frame::new()
                    .fill(palette.surface)
                    .stroke(Stroke::new(1.0_f32, palette.line))
                    .inner_margin(Margin::symmetric(20, 0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    paint_quickip_logo(ui, &palette, 32.0);
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("QuickIP")
                            .size(22.0)
                            .strong()
                            .color(palette.ink),
                    );
                    ui.add_space(28.0);

                    ui.label(RichText::new("目标网卡").size(13.5).color(palette.muted));
                    let selected_label = self
                        .current_adapter()
                        .map(AdapterInfo::display_label)
                        .unwrap_or_else(|| "未检测到可用网卡".to_string());
                    egui::ComboBox::from_id_salt("v1_cards_combo")
                        .selected_text(selected_label)
                        .width(260.0)
                        .show_ui(ui, |ui| {
                            let list = self.adapters.clone();
                            for card in list {
                                let is_sel = card.guid == self.selected_guid;
                                if ui.selectable_label(is_sel, card.display_label()).clicked()
                                    && !is_sel
                                {
                                    self.selected_guid = card.guid;
                                    self.save_preferences();
                                    self.trigger_refresh(ctx);
                                }
                            }
                        });

                    if let Some(snap) = &self.snapshot {
                        let (bg, fg, text) = if snap.connected {
                            (palette.online_fill, palette.online, "已连接")
                        } else {
                            (palette.panel_fill, palette.muted, "未连接")
                        };
                        Frame::new()
                            .fill(bg)
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::symmetric(10, 4))
                            .show(ui, |ui| {
                                ui.label(RichText::new(text).size(12.0).color(fg));
                            });
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("设置").clicked() {
                            self.show_settings = true;
                        }
                        if ui
                            .button(if dark { "浅色" } else { "深色" })
                            .on_hover_text("切换浅色 / 深色主题")
                            .clicked()
                        {
                            self.prefs.theme = if dark {
                                ThemeMode::Light
                            } else {
                                ThemeMode::Dark
                            };
                            self.save_preferences();
                        }
                        if ui
                            .add_enabled(!self.busy, egui::Button::new("刷新"))
                            .on_hover_text("重新读取网卡和当前配置")
                            .clicked()
                        {
                            self.trigger_refresh(ctx);
                        }
                    });
                });
            });

        // 2. Left Sidebar: Profiles List + Bottom "当前网卡" Summary (exact v1.1 Main.xaml)
        egui::SidePanel::left("v1_sidebar")
            .exact_width(268.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(palette.surface)
                    .stroke(Stroke::new(1.0_f32, palette.line))
                    .inner_margin(Margin::same(16)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("网络方案")
                            .size(16.0)
                            .strong()
                            .color(palette.ink),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button(RichText::new("＋ 新建").color(palette.blue))
                            .clicked()
                        {
                            self.load_into_editor(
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

                ui.add_space(10.0);

                // Reserve bottom height for "当前网卡" box
                let list_h = (ui.available_height() - 190.0).max(160.0);
                egui::ScrollArea::vertical()
                    .id_salt("v1_profiles_scroll")
                    .max_height(list_h)
                    .show(ui, |ui| {
                        let dhcp_cfg = NetConfig::builtin_dhcp();
                        if profile_list_tile(
                            ui,
                            &palette,
                            "自动获取",
                            "IPv4 和 DNS 自动获取",
                            self.is_builtin_dhcp,
                        ) {
                            self.load_into_editor(&dhcp_cfg, None, true);
                        }
                        ui.add_space(3.0);

                        let list = self.profiles.clone();
                        for (idx, prof) in list.iter().enumerate() {
                            let detail = if prof.dhcp {
                                "自动获取 (DHCP)".to_string()
                            } else {
                                prof.addresses
                                    .iter()
                                    .map(Address::cidr)
                                    .collect::<Vec<_>>()
                                    .join("、")
                            };
                            let selected =
                                !self.is_builtin_dhcp && self.selected_profile_idx == Some(idx);
                            if profile_list_tile(ui, &palette, &prof.name, &detail, selected) {
                                self.load_into_editor(prof, Some(idx), false);
                            }
                            ui.add_space(3.0);
                        }
                    });

                ui.add_space(10.0);

                // Bottom "当前网卡" info box (PanelFill)
                Frame::new()
                    .fill(palette.panel_fill)
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(14))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("当前网卡")
                                .size(14.0)
                                .strong()
                                .color(palette.ink),
                        );
                        ui.add_space(6.0);
                        if let Some(snap) = &self.snapshot {
                            let text = snap.settings.describe(false);
                            ui.label(
                                RichText::new(text)
                                    .size(12.5)
                                    .color(palette.secondary),
                            );
                            if !snap.warning.is_empty() {
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(&snap.warning)
                                        .size(11.5)
                                        .color(palette.danger),
                                );
                            }
                        } else {
                            ui.label(
                                RichText::new("正在读取网卡配置…")
                                    .size(12.5)
                                    .color(palette.muted),
                            );
                        }
                    });
            });

        // 3. Bottom Action Bar on Right Side (exact v1.1 Main.xaml)
        egui::TopBottomPanel::bottom("v1_bottom_bar")
            .exact_height(62.0)
            .frame(
                Frame::new()
                    .fill(palette.surface)
                    .stroke(Stroke::new(1.0_f32, palette.line))
                    .inner_margin(Margin::symmetric(22, 0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let has_backup = self.has_backup_for_current();
                    if ui
                        .add_enabled(!self.busy && has_backup, egui::Button::new("恢复上次"))
                        .clicked()
                    {
                        self.trigger_restore_previous(ctx);
                    }
                    if self.busy {
                        ui.spinner();
                    }
                    if !self.status_text.is_empty() {
                        ui.label(
                            RichText::new(&self.status_text)
                                .size(12.5)
                                .color(if self.status_is_error {
                                    palette.danger
                                } else {
                                    palette.muted
                                }),
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let apply_btn = egui::Button::new(
                            RichText::new("应用配置")
                                .size(14.0)
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .fill(palette.accent)
                        .min_size(egui::vec2(104.0, 38.0));
                        if ui
                            .add_enabled(!self.busy && self.snapshot.is_some(), apply_btn)
                            .clicked()
                        {
                            if let Ok(cfg) = self.build_validated_draft(false) {
                                self.request_apply(ctx, cfg, false, false);
                            }
                        }

                        if !self.is_builtin_dhcp
                            && ui
                                .add_enabled(
                                    !self.busy && self.snapshot.is_some(),
                                    egui::Button::new("仅应用 DNS")
                                        .min_size(egui::vec2(96.0, 38.0)),
                                )
                                .clicked()
                        {
                            if let Ok(cfg) = self.build_validated_draft(true) {
                                self.request_apply(ctx, cfg, true, false);
                            }
                        }
                    });
                });
            });

        // 4. Main Right Editor Canvas (exact v1.1 Main.xaml)
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(palette.canvas)
                    .inner_margin(Margin::symmetric(22, 16)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    // Row 1: Profile Name + Delete + Save
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("方案名称").size(14.0).color(palette.ink));
                        ui.add_enabled_ui(!self.is_builtin_dhcp, |ui| {
                            let w = (ui.available_width() - 175.0).max(160.0);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.draft.name)
                                    .hint_text("例如  产线 A · PLC 和相机")
                                    .desired_width(w),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if !self.is_builtin_dhcp
                                && ui
                                    .add_enabled(
                                        !self.busy,
                                        egui::Button::new(
                                            RichText::new("保存方案").color(palette.blue),
                                        ),
                                    )
                                    .clicked()
                            {
                                if self.draft.name.trim().is_empty() {
                                    self.set_status("请先填写方案名称。", true);
                                } else if let Ok(cfg) = self.build_validated_draft(false) {
                                    if let Some(idx) = self.selected_profile_idx {
                                        if idx < self.profiles.len() {
                                            self.profiles[idx] = cfg.clone();
                                        }
                                    } else {
                                        self.profiles.push(cfg.clone());
                                        self.selected_profile_idx = Some(self.profiles.len() - 1);
                                    }
                                    self.save_profiles();
                                    self.set_status(format!("已保存方案「{}」", cfg.name), false);
                                }
                            }
                            if !self.is_builtin_dhcp
                                && self.selected_profile_idx.is_some()
                                && ui
                                    .add_enabled(
                                        !self.busy,
                                        egui::Button::new(
                                            RichText::new("删除").color(palette.danger),
                                        ),
                                    )
                                    .clicked()
                            {
                                if let Some(idx) = self.selected_profile_idx {
                                    if idx < self.profiles.len() {
                                        let removed = self.profiles.remove(idx);
                                        self.selected_profile_idx = None;
                                        self.save_profiles();
                                        self.set_status(
                                            format!("已删除方案「{}」", removed.name),
                                            false,
                                        );
                                    }
                                }
                            }
                        });
                    });

                    ui.add_space(14.0);

                    // Panel 1: IPv4 Addresses
                    v1_panel(ui, &palette, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("IPv4 地址")
                                    .size(16.0)
                                    .strong()
                                    .color(palette.ink),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.add_enabled_ui(!self.is_builtin_dhcp, |ui| {
                                        Frame::new()
                                            .fill(palette.panel_fill)
                                            .corner_radius(CornerRadius::same(7))
                                            .inner_margin(Margin::same(3))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    if segmented_option(
                                                        ui,
                                                        &palette,
                                                        !self.draft.dhcp,
                                                        "手动设置",
                                                    ) {
                                                        self.draft.dhcp = false;
                                                        if self.draft.addresses.is_empty() {
                                                            self.draft.addresses.push(
                                                                Address::new("", "255.255.255.0"),
                                                            );
                                                        }
                                                    }
                                                    if segmented_option(
                                                        ui,
                                                        &palette,
                                                        self.draft.dhcp,
                                                        "自动获取 (DHCP)",
                                                    ) {
                                                        self.draft.dhcp = true;
                                                    }
                                                });
                                            });
                                    });
                                },
                            );
                        });

                        ui.add_space(12.0);

                        if self.draft.dhcp {
                            ui.label(
                                RichText::new("应用后，Windows 将通过 DHCP 获取地址和默认网关。")
                                    .size(13.0)
                                    .color(palette.muted),
                            );
                        } else {
                            let col_w = ((ui.available_width() - 48.0) / 2.0).max(140.0);
                            ui.horizontal(|ui| {
                                ui.add_sized(
                                    [col_w, 18.0],
                                    egui::Label::new(
                                        RichText::new("IP 地址").size(12.5).color(palette.muted),
                                    ),
                                );
                                ui.label(
                                    RichText::new("子网掩码或前缀长度")
                                        .size(12.5)
                                        .color(palette.muted),
                                );
                            });
                            ui.add_space(4.0);

                            let mut remove_idx = None;
                            let count = self.draft.addresses.len();
                            for (i, row) in self.draft.addresses.iter_mut().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut row.ip)
                                            .hint_text("192.168.10.100")
                                            .desired_width(col_w),
                                    );
                                    ui.add(
                                        egui::TextEdit::singleline(&mut row.mask)
                                            .hint_text("255.255.255.0 或 /24")
                                            .desired_width(col_w),
                                    );
                                    if count > 1 && ui.button("✕").clicked() {
                                        remove_idx = Some(i);
                                    }
                                });
                                ui.add_space(4.0);
                            }
                            if let Some(idx) = remove_idx {
                                self.draft.addresses.remove(idx);
                            }

                            ui.add_space(4.0);
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("＋ 添加 IP 地址").color(palette.blue),
                                    )
                                    .fill(palette.active)
                                    .stroke(Stroke::new(1.0_f32, palette.line)),
                                )
                                .clicked()
                            {
                                self.draft
                                    .addresses
                                    .push(Address::new("", "255.255.255.0"));
                            }

                            ui.add_space(10.0);
                            ui.separator();
                            ui.add_space(10.0);

                            ui.horizontal(|ui| {
                                ui.label(RichText::new("默认网关").size(13.5).color(palette.ink));
                                let gw_w = (ui.available_width() - 60.0).max(160.0);
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.draft.gateway)
                                        .hint_text("192.168.10.1")
                                        .desired_width(gw_w),
                                );
                                ui.label(RichText::new("可留空").size(12.5).color(palette.muted));
                            });
                        }
                    });

                    ui.add_space(14.0);

                    // Panel 2: DNS Servers
                    v1_panel(ui, &palette, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("DNS 服务器")
                                    .size(16.0)
                                    .strong()
                                    .color(palette.ink),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.add_enabled_ui(!self.is_builtin_dhcp, |ui| {
                                        Frame::new()
                                            .fill(palette.panel_fill)
                                            .corner_radius(CornerRadius::same(7))
                                            .inner_margin(Margin::same(3))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    if segmented_option(
                                                        ui,
                                                        &palette,
                                                        self.manual_dns,
                                                        "手动设置",
                                                    ) {
                                                        self.manual_dns = true;
                                                    }
                                                    if segmented_option(
                                                        ui,
                                                        &palette,
                                                        !self.manual_dns,
                                                        "自动获取",
                                                    ) {
                                                        self.manual_dns = false;
                                                    }
                                                });
                                            });
                                    });
                                },
                            );
                        });

                        if self.manual_dns && !self.is_builtin_dhcp {
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new("按优先级填写 IPv4 地址，多个地址用逗号分隔")
                                    .size(12.5)
                                    .color(palette.muted),
                            );
                            ui.add_space(4.0);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.dns_input)
                                    .hint_text("223.5.5.5, 114.114.114.114")
                                    .desired_width(f32::INFINITY),
                            );
                        }
                    });
                });
            });

        // 5. Settings Modal Overlay (exact v1.1 Preferences dialog: System/Light/Dark + 4 checkboxes)
        if self.show_settings {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.show_settings = false;
            }
            egui::Window::new("设置")
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .default_width(392.0)
                .max_width(392.0)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .frame(
                    Frame::new()
                        .fill(palette.surface)
                        .stroke(Stroke::new(1.0_f32, palette.line))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::same(24)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("设置").size(20.0).strong().color(palette.ink));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .button(RichText::new("完成").color(palette.blue))
                                .clicked()
                            {
                                self.show_settings = false;
                            }
                        });
                    });

                    ui.add_space(16.0);
                    ui.label(RichText::new("外观主题").size(14.0).color(palette.ink));
                    ui.add_space(8.0);

                    Frame::new()
                        .fill(palette.panel_fill)
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(Margin::same(3))
                        .show(ui, |ui| {
                            ui.columns(3, |cols| {
                                for (i, mode) in [
                                    ThemeMode::System,
                                    ThemeMode::Light,
                                    ThemeMode::Dark,
                                ]
                                .into_iter()
                                .enumerate()
                                {
                                    if segmented_option(
                                        &mut cols[i],
                                        &palette,
                                        self.prefs.theme == mode,
                                        mode.label(),
                                    ) {
                                        self.prefs.theme = mode;
                                        self.save_preferences();
                                    }
                                }
                            });
                        });

                    ui.add_space(14.0);

                    let mut want_startup = self.startup_enabled;
                    if ui.checkbox(&mut want_startup, "开机自动启动").changed() {
                        match set_startup_task(want_startup) {
                            Ok(()) => {
                                self.startup_enabled = want_startup;
                                self.startup_error = None;
                            }
                            Err(e) => {
                                self.startup_error = Some(e);
                            }
                        }
                    }
                    if let Some(err) = &self.startup_error {
                        ui.label(RichText::new(err).size(11.5).color(palette.danger));
                    }

                    if ui.checkbox(&mut self.prefs.ask_before, "切换前确认").changed() {
                        self.save_preferences();
                    }
                    if ui.checkbox(&mut self.prefs.notify, "切换结果通知").changed() {
                        self.save_preferences();
                    }
                    if ui
                        .checkbox(&mut self.prefs.remember, "记住上次选择的网卡")
                        .changed()
                    {
                        self.save_preferences();
                    }

                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("关闭或最小化窗口后，将继续在托盘运行。")
                            .size(12.0)
                            .color(palette.muted),
                    );
                    ui.label(
                        RichText::new("如需退出，请右键点击托盘图标，选择「退出」。")
                            .size(12.0)
                            .color(palette.muted),
                    );
                });
        }

        // 6. Apply Confirmation Modal
        if let Some(confirm) = self.pending_confirm.clone() {
            egui::Window::new(&confirm.title)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(RichText::new("即将写入以下配置：").color(palette.muted));
                    ui.add_space(6.0);
                    Frame::new()
                        .fill(palette.panel_fill)
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.label(RichText::new(&confirm.summary).monospace());
                        });
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("确认写入").color(Color32::WHITE).strong(),
                                )
                                .fill(palette.accent),
                            )
                            .clicked()
                        {
                            self.pending_confirm = None;
                            if let Some(adapter) = self.current_adapter().cloned() {
                                self.execute_apply(ctx, adapter, confirm.target, confirm.dns_only);
                            }
                        }
                        if ui.button("取消").clicked() {
                            self.pending_confirm = None;
                        }
                    });
                });
        }

        // 7. Tray Quick Panel Viewport
        let has_backup = self.has_backup_for_current();
        if let Some(qact) = show_quick_panel_viewport(
            ctx,
            &palette,
            &mut self.quick_panel,
            &self.adapters,
            &self.selected_guid,
            self.snapshot.as_ref(),
            &self.profiles,
            has_backup,
            self.busy,
        ) {
            match qact {
                QuickPanelAction::SelectAdapter(guid) => {
                    self.selected_guid = guid;
                    self.save_preferences();
                    self.trigger_refresh(ctx);
                }
                QuickPanelAction::ApplyProfile(cfg) => {
                    self.request_apply(ctx, cfg, false, true);
                }
                QuickPanelAction::ApplyTempIp { mode, address } => {
                    if let Some(snap) = &self.snapshot {
                        let mut target = snap.settings.clone();
                        target.name = "临时 IP".to_string();
                        target.dhcp = false;
                        match mode {
                            TempIpMode::Append => target.addresses.push(address),
                            TempIpMode::Replace => {
                                target.addresses = vec![address];
                                target.gateway.clear();
                            }
                        }
                        self.request_apply(ctx, target, false, true);
                    }
                }
                QuickPanelAction::RestorePrevious => {
                    self.trigger_restore_previous(ctx);
                }
                QuickPanelAction::ShowMainWindow => {
                    self.quick_panel.open = false;
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                QuickPanelAction::OpenSettings => {
                    self.quick_panel.open = false;
                    self.show_settings = true;
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                QuickPanelAction::CycleTheme => {
                    self.prefs.theme = if dark {
                        ThemeMode::Light
                    } else {
                        ThemeMode::Dark
                    };
                    self.save_preferences();
                }
                QuickPanelAction::Close => {
                    self.quick_panel.open = false;
                }
            }
        }
    }
}

fn profile_list_tile(
    ui: &mut egui::Ui,
    palette: &Palette,
    title: &str,
    detail: &str,
    selected: bool,
) -> bool {
    let fill = if selected {
        palette.active
    } else {
        Color32::TRANSPARENT
    };
    let resp = Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(title)
                    .size(14.0)
                    .strong()
                    .color(if selected { palette.blue } else { palette.ink }),
            );
            ui.label(RichText::new(detail).size(12.0).color(palette.muted));
        })
        .response
        .interact(Sense::click());
    resp.clicked()
}
