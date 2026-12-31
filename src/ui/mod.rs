pub mod diagnostics;
pub mod icons;
pub mod inspector;
pub mod profiles;
pub mod quick_panel;
pub mod settings_modal;
pub mod theme;

use crate::model::{Backup, NetConfig, Preferences, Storage, ThemeMode};
use crate::network::{
    apply_config, create_default_backend, AdapterInfo, AdapterSnapshot, ArpEntry, NetworkBackend,
    PingSummary,
};
use crate::platform::dwm::apply_window_material;
use crate::platform::system::{is_startup_task_enabled, is_system_dark_mode, set_startup_task};
use crate::platform::tray::TrayController;
use crate::platform::{TrayEvent, TrayStatus};
use crate::ui::diagnostics::{show_diagnostics, DiagnosticsAction, DiagnosticsState};
use crate::ui::icons::{icon_button, paint_icon, Icon};
use crate::ui::inspector::{
    show_metric_strip, show_overview_main, show_right_inspector_sidebar, InspectorAction,
};
use crate::ui::profiles::{show_profiles, ProfileAction, ProfileEditorState};
use crate::ui::quick_panel::{
    show_quick_panel_viewport, QuickPanelAction, QuickPanelState, TempIpMode,
};
use crate::ui::settings_modal::{show_settings_panel, SettingsEvent};
use crate::ui::theme::{configure_fonts, Palette};
use egui::{pos2, vec2, Color32, ResizeDirection, RichText, Sense, Stroke, ViewportCommand};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Overview,
    Profiles,
    Diagnostics,
    Settings,
}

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
    ControlDone {
        result: Result<String, String>,
    },
    PingDone(Result<PingSummary, String>),
    ArpDone(Result<Vec<ArpEntry>, String>),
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

    active_tab: ActiveTab,
    global_search: String,
    show_right_sidebar: bool,
    always_on_top: bool,
    editor: ProfileEditorState,
    diagnostics: DiagnosticsState,
    quick_panel: QuickPanelState,
    pending_confirm: Option<PendingConfirm>,

    busy: bool,
    busy_label: String,
    toast: Option<(String, bool, Instant)>,
    startup_enabled: bool,
    startup_error: Option<String>,

    dwm_dirty: bool,
    last_dark: bool,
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
            active_tab: ActiveTab::Overview,
            global_search: String::new(),
            show_right_sidebar: true,
            always_on_top: false,
            editor: ProfileEditorState::default(),
            diagnostics: DiagnosticsState::default(),
            quick_panel: QuickPanelState::default(),
            pending_confirm: None,
            busy: false,
            busy_label: String::new(),
            toast: None,
            startup_enabled,
            startup_error,
            dwm_dirty: true,
            last_dark: false,
            last_auto_refresh: Instant::now(),
            allow_exit: false,
            start_hidden_in_tray: start_in_tray,
            applied_initial_hide: false,
        };

        app.trigger_refresh(&cc.egui_ctx);
        app.trigger_arp_refresh(&cc.egui_ctx);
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

    fn set_toast(&mut self, msg: impl Into<String>, is_error: bool) {
        self.toast = Some((msg.into(), is_error, Instant::now()));
    }

    fn save_preferences(&mut self) {
        self.prefs.adapter_id = if self.prefs.remember {
            self.selected_guid.clone()
        } else {
            String::new()
        };
        if let Err(e) = self.storage.write(Storage::SETTINGS_FILE, &self.prefs) {
            self.set_toast(format!("保存设置失败：{e}"), true);
        }
    }

    fn save_profiles(&mut self) {
        if let Err(e) = self.storage.write(Storage::PROFILES_FILE, &self.profiles) {
            self.set_toast(format!("保存方案失败：{e}"), true);
        }
    }

    fn update_tray_indicator(&self, last_error: bool) {
        let (status, tooltip) = if last_error {
            (TrayStatus::Error, "QuickIP v2.0 · 配置异常或切换失败".to_string())
        } else if let Some(snap) = &self.snapshot {
            let name = snap
                .adapter
                .as_ref()
                .map(|a| a.name.as_str())
                .unwrap_or("未选定网卡");
            if snap.duplicate {
                (TrayStatus::Error, format!("QuickIP · {name} · IP 冲突"))
            } else if !snap.connected {
                (
                    TrayStatus::Disconnected,
                    format!("QuickIP · {name} · 未连接"),
                )
            } else if snap.settings.dhcp {
                let ip = snap
                    .live_ipv4
                    .first()
                    .map(|a| a.ip.as_str())
                    .unwrap_or("DHCP");
                (TrayStatus::Dhcp, format!("QuickIP · {name} · DHCP ({ip})"))
            } else {
                let ips = snap.display_ipv4_list().join(", ");
                (TrayStatus::StaticIp, format!("QuickIP · {name} · {ips}"))
            }
        } else {
            (
                TrayStatus::Disconnected,
                "QuickIP v2.0 · 未检测到活动网卡".to_string(),
            )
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

    fn trigger_arp_refresh(&mut self, ctx: &egui::Context) {
        self.diagnostics.arp_loading = true;
        let backend = Arc::clone(&self.backend);
        let adapters = self.adapters.clone();
        let tx = self.worker_tx.clone();
        let ctx = ctx.clone();

        thread::spawn(move || {
            let res = backend.read_arp_table(&adapters);
            let _ = tx.send(WorkerMessage::ArpDone(res));
            ctx.request_repaint();
        });
    }

    fn trigger_ping(&mut self, ctx: &egui::Context, target: String, count: u32) {
        self.diagnostics.ping_running = true;
        self.diagnostics.ping_error = None;
        let backend = Arc::clone(&self.backend);
        let tx = self.worker_tx.clone();
        let ctx = ctx.clone();

        thread::spawn(move || {
            let res = backend.ping(&target, count, 1200);
            let _ = tx.send(WorkerMessage::PingDone(res));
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
            self.set_toast("请先选择目标网卡。", true);
            return;
        };
        if !bypass_confirm && self.prefs.ask_before {
            let title = if dns_only {
                format!("确认仅修改「{}」的 DNS", adapter.name)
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
            self.set_toast("尚未读取当前网卡状态，请先刷新。", true);
            return;
        };
        self.busy = true;
        self.busy_label = format!("正在应用到 {}…", adapter.name);

        let backend = Arc::clone(&self.backend);
        let storage = self.storage.clone();
        let tx = self.worker_tx.clone();
        let ctx = ctx.clone();
        let label = if target.name.is_empty() {
            if dns_only {
                "DNS 配置".to_string()
            } else if target.dhcp {
                "自动获取 (DHCP)".to_string()
            } else {
                "自定义 IPv4 配置".to_string()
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
            Ok(None) => self.set_toast("当前网卡没有可恢复的备份。", true),
            Err(e) => self.set_toast(format!("读取备份失败：{e}"), true),
        }
    }

    fn trigger_adapter_control<F>(&mut self, ctx: &egui::Context, label: &str, f: F)
    where
        F: FnOnce(&dyn NetworkBackend, &AdapterInfo) -> Result<String, String> + Send + 'static,
    {
        if self.busy {
            return;
        }
        let Some(adapter) = self.current_adapter().cloned() else {
            self.set_toast("请先选择目标网卡。", true);
            return;
        };
        self.busy = true;
        self.busy_label = label.to_string();
        let backend = Arc::clone(&self.backend);
        let tx = self.worker_tx.clone();
        let ctx = ctx.clone();

        thread::spawn(move || {
            let res = f(backend.as_ref(), &adapter);
            let _ = tx.send(WorkerMessage::ControlDone { result: res });
            ctx.request_repaint();
        });
    }

    fn handle_inspector_action(&mut self, ctx: &egui::Context, act: InspectorAction) {
        match act {
            InspectorAction::SelectAdapter(guid) => {
                self.selected_guid = guid;
                self.save_preferences();
                self.trigger_refresh(ctx);
            }
            InspectorAction::CopyText { label, value } => {
                ctx.copy_text(value);
                self.set_toast(format!("已复制 {label} 到剪贴板"), false);
            }
            InspectorAction::ToggleAdapter { enable } => {
                let label = if enable { "正在启用网卡…" } else { "正在禁用网卡…" };
                self.trigger_adapter_control(ctx, label, move |b, a| {
                    b.set_adapter_enabled(a, enable)?;
                    Ok(if enable {
                        format!("已启用网卡 {}", a.name)
                    } else {
                        format!("已禁用网卡 {}", a.name)
                    })
                });
            }
            InspectorAction::DhcpRelease => {
                self.trigger_adapter_control(ctx, "正在释放 DHCP 租约…", |b, a| {
                    b.dhcp_release(a)
                });
            }
            InspectorAction::DhcpRenew => {
                self.trigger_adapter_control(ctx, "正在续约 DHCP 地址…", |b, a| {
                    b.dhcp_renew(a)
                });
            }
            InspectorAction::FlushDns => {
                self.trigger_adapter_control(ctx, "正在刷新 DNS 缓存…", |b, _| b.flush_dns());
            }
            InspectorAction::Refresh => self.trigger_refresh(ctx),
            InspectorAction::QuickPing(target) => {
                self.active_tab = ActiveTab::Diagnostics;
                self.diagnostics.ping_target = target.clone();
                self.trigger_ping(ctx, target, self.diagnostics.ping_count);
            }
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
                        self.set_toast(err, true);
                        self.update_tray_indicator(true);
                    } else {
                        self.update_tray_indicator(false);
                    }
                }
                WorkerMessage::ApplyDone { result, label } => {
                    self.busy = false;
                    self.busy_label.clear();
                    match result {
                        Ok(true) => {
                            let msg = format!("已成功应用：{label}");
                            self.set_toast(msg.clone(), false);
                            if self.prefs.notify {
                                self.tray.notify("QuickIP 配置已更新", &msg, false);
                            }
                            self.trigger_refresh(ctx);
                        }
                        Ok(false) => {
                            self.set_toast("目标配置与当前网卡一致，无需写入。", false);
                        }
                        Err(e) => {
                            self.set_toast(e.clone(), true);
                            self.update_tray_indicator(true);
                            if self.prefs.notify {
                                self.tray.notify("QuickIP 应用失败", &e, true);
                            }
                            self.trigger_refresh(ctx);
                        }
                    }
                }
                WorkerMessage::ControlDone { result } => {
                    self.busy = false;
                    self.busy_label.clear();
                    match result {
                        Ok(msg) => {
                            self.set_toast(msg, false);
                            self.trigger_refresh(ctx);
                        }
                        Err(e) => self.set_toast(e, true),
                    }
                }
                WorkerMessage::PingDone(res) => {
                    self.diagnostics.ping_running = false;
                    match res {
                        Ok(summary) => {
                            self.diagnostics.ping_result = Some(summary);
                            self.diagnostics.ping_error = None;
                        }
                        Err(e) => {
                            self.diagnostics.ping_error = Some(e);
                        }
                    }
                }
                WorkerMessage::ArpDone(res) => {
                    self.diagnostics.arp_loading = false;
                    match res {
                        Ok(entries) => self.diagnostics.arp_entries = entries,
                        Err(e) => self.set_toast(e, true),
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
                    self.active_tab = ActiveTab::Settings;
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

    /// Invisible edge resize handles for borderless Argus-style window.
    fn handle_window_resize(&self, ctx: &egui::Context) {
        let screen = ctx.screen_rect();
        let edge = 5.0;
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let Some(pos) = pointer else {
            return;
        };
        let left = pos.x <= screen.left() + edge;
        let right = pos.x >= screen.right() - edge;
        let top = pos.y <= screen.top() + edge;
        let bottom = pos.y >= screen.bottom() - edge;

        let dir = match (left, right, top, bottom) {
            (true, _, true, _) => Some(ResizeDirection::NorthWest),
            (_, true, true, _) => Some(ResizeDirection::NorthEast),
            (true, _, _, true) => Some(ResizeDirection::SouthWest),
            (_, true, _, true) => Some(ResizeDirection::SouthEast),
            (true, _, _, _) => Some(ResizeDirection::West),
            (_, true, _, _) => Some(ResizeDirection::East),
            (_, _, true, _) => Some(ResizeDirection::North),
            (_, _, _, true) => Some(ResizeDirection::South),
            _ => None,
        };

        if let Some(d) = dir {
            let cursor = match d {
                ResizeDirection::North | ResizeDirection::South => egui::CursorIcon::ResizeVertical,
                ResizeDirection::East | ResizeDirection::West => egui::CursorIcon::ResizeHorizontal,
                ResizeDirection::NorthWest | ResizeDirection::SouthEast => {
                    egui::CursorIcon::ResizeNwSe
                }
                ResizeDirection::NorthEast | ResizeDirection::SouthWest => {
                    egui::CursorIcon::ResizeNeSw
                }
            };
            ctx.set_cursor_icon(cursor);
            if ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(d));
            }
        }
    }
}

impl eframe::App for QuickIpApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // Always return fully transparent clear color for translucent DWM materials so
        // Windows 11 Mica / Mica Alt / Acrylic / Liquid Glass composites cleanly behind egui!
        if self.prefs.material == crate::model::WindowMaterial::Solid {
            let p = Palette::build(self.resolve_dark(), self.prefs.material, self.prefs.glass);
            p.window_bg.to_normalized_gamma_f32()
        } else {
            [0.0, 0.0, 0.0, 0.0]
        }
    }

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
        self.handle_window_resize(ctx);

        if self.last_auto_refresh.elapsed() >= Duration::from_secs(15) && !self.busy {
            self.last_auto_refresh = Instant::now();
            self.trigger_refresh(ctx);
        }

        let dark = self.resolve_dark();
        if dark != self.last_dark {
            self.last_dark = dark;
            self.dwm_dirty = true;
        }
        if self.dwm_dirty {
            self.dwm_dirty = false;
            apply_window_material(frame, dark, self.prefs.material, self.prefs.glass);
        }

        let palette = Palette::build(dark, self.prefs.material, self.prefs.glass);
        palette.apply_to_egui(ctx);

        // Expire toast after 6s
        if let Some((_, _, since)) = &self.toast {
            if since.elapsed() > Duration::from_secs(6) {
                self.toast = None;
            }
        }

        // Paint translucent outer veil + subtle glass border over the entire window
        let screen = ctx.screen_rect();
        let bg_painter = ctx.layer_painter(egui::LayerId::background());
        bg_painter.rect_filled(screen, 0.0, palette.window_bg);
        if palette.specular_top.a() > 0 {
            bg_painter.line_segment(
                [
                    pos2(screen.left() + 10.0, screen.top() + 0.5),
                    pos2(screen.right() - 10.0, screen.top() + 0.5),
                ],
                Stroke::new(1.0_f32, palette.specular_top),
            );
        }

        // 1. Integrated Argus-style Custom Titlebar (38px)
        egui::TopBottomPanel::top("argus_titlebar")
            .exact_height(38.0)
            .frame(
                egui::Frame::new()
                    .fill(palette.titlebar_bg)
                    .inner_margin(egui::Margin::symmetric(12, 0)),
            )
            .show(ctx, |ui| {
                let bar_rect = ui.max_rect();
                let drag_resp = ui.interact(
                    bar_rect,
                    ui.id().with("titlebar_drag"),
                    Sense::click_and_drag(),
                );
                if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
                if drag_resp.double_clicked() {
                    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
                }

                ui.horizontal_centered(|ui| {
                    // Left: Brand Logo + Name
                    let (lr, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                    paint_icon(ui.painter(), Icon::BrandLogo, lr, palette.text_primary);
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new("QuickIP")
                            .size(13.5)
                            .strong()
                            .color(palette.text_primary),
                    );

                    // Center: Pill Search Bar (like Argus "搜索名称、PID、路径或服务  Ctrl+F")
                    let center_space = ((ui.available_width() - 420.0) / 2.0).max(16.0);
                    ui.add_space(center_space);

                    egui::Frame::new()
                        .fill(palette.input_bg)
                        .stroke(Stroke::new(1.0_f32, palette.hairline))
                        .corner_radius(egui::CornerRadius::same(6))
                        .inner_margin(egui::Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (sr, _) =
                                    ui.allocate_exact_size(vec2(13.0, 13.0), Sense::hover());
                                paint_icon(ui.painter(), Icon::Search, sr, palette.text_muted);
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.global_search)
                                        .frame(false)
                                        .hint_text("搜索网卡、方案、IP 或 ARP 设备…")
                                        .desired_width(220.0),
                                );
                                ui.label(
                                    RichText::new("Ctrl+F")
                                        .size(10.0)
                                        .color(palette.text_muted),
                                );
                            });
                        });

                    // Right: Pin + Window Controls (Minimize / Maximize / Close)
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(
                            ui,
                            Icon::Close,
                            28.0,
                            palette.text_secondary,
                            Color32::from_rgb(210, 48, 56),
                            "隐藏到系统托盘",
                        )
                        .clicked()
                        {
                            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                        }
                        if icon_button(
                            ui,
                            Icon::Maximize,
                            28.0,
                            palette.text_secondary,
                            palette.card_hover,
                            "最大化 / 还原",
                        )
                        .clicked()
                        {
                            let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
                        }
                        if icon_button(
                            ui,
                            Icon::Minimize,
                            28.0,
                            palette.text_secondary,
                            palette.card_hover,
                            "最小化",
                        )
                        .clicked()
                        {
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                        }
                        if icon_button(
                            ui,
                            Icon::Pin,
                            28.0,
                            if self.always_on_top {
                                palette.accent
                            } else {
                                palette.text_muted
                            },
                            palette.card_hover,
                            "窗口置顶",
                        )
                        .clicked()
                        {
                            self.always_on_top = !self.always_on_top;
                            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(
                                if self.always_on_top {
                                    egui::WindowLevel::AlwaysOnTop
                                } else {
                                    egui::WindowLevel::Normal
                                },
                            ));
                        }
                    });
                });
            });

        // 2. Clean Underline Tab Bar + Right Compact Toolbar (Argus style, 36px)
        egui::TopBottomPanel::top("argus_tabbar")
            .exact_height(36.0)
            .frame(
                egui::Frame::new()
                    .fill(palette.titlebar_bg)
                    .inner_margin(egui::Margin::symmetric(14, 0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    let tabs = [
                        (ActiveTab::Overview, "概览"),
                        (ActiveTab::Profiles, "IP 与方案"),
                        (ActiveTab::Diagnostics, "现场诊断"),
                        (ActiveTab::Settings, "设置"),
                    ];
                    for (tab, label) in tabs {
                        let sel = self.active_tab == tab;
                        let resp = ui.add(
                            egui::Label::new(
                                RichText::new(label)
                                    .size(13.0)
                                    .strong()
                                    .color(if sel {
                                        palette.text_primary
                                    } else {
                                        palette.text_muted
                                    }),
                            )
                            .sense(Sense::click()),
                        );
                        if sel {
                            let r = resp.rect;
                            ui.painter().line_segment(
                                [pos2(r.left(), r.bottom() + 6.0), pos2(r.right(), r.bottom() + 6.0)],
                                Stroke::new(2.0_f32, palette.accent),
                            );
                        }
                        if resp.clicked() {
                            self.active_tab = tab;
                            if tab == ActiveTab::Diagnostics
                                && self.diagnostics.arp_entries.is_empty()
                            {
                                self.trigger_arp_refresh(ctx);
                            }
                        }
                    }

                    // Right Toolbar: Adapter Selector + Icon-only buttons
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if icon_button(
                            ui,
                            Icon::Sidebar,
                            26.0,
                            if self.show_right_sidebar {
                                palette.accent
                            } else {
                                palette.text_muted
                            },
                            palette.card_hover,
                            "展开 / 收起右侧网卡详情面板",
                        )
                        .clicked()
                        {
                            self.show_right_sidebar = !self.show_right_sidebar;
                        }
                        if icon_button(
                            ui,
                            if dark { Icon::Sun } else { Icon::Moon },
                            26.0,
                            palette.text_secondary,
                            palette.card_hover,
                            if dark { "切换浅色主题" } else { "切换深色主题" },
                        )
                        .clicked()
                        {
                            self.prefs.theme = if dark {
                                ThemeMode::Light
                            } else {
                                ThemeMode::Dark
                            };
                            self.dwm_dirty = true;
                            self.save_preferences();
                        }
                        if icon_button(
                            ui,
                            Icon::QuickBolt,
                            26.0,
                            if self.quick_panel.open {
                                palette.accent
                            } else {
                                palette.text_secondary
                            },
                            palette.card_hover,
                            "打开悬浮快捷面板",
                        )
                        .clicked()
                        {
                            self.quick_panel.open = !self.quick_panel.open;
                        }
                        if icon_button(
                            ui,
                            Icon::Refresh,
                            26.0,
                            palette.text_secondary,
                            palette.card_hover,
                            "立即刷新网卡状态",
                        )
                        .clicked()
                            && !self.busy
                        {
                            self.trigger_refresh(ctx);
                        }

                        // Compact Adapter Selector
                        let selected_label = self
                            .current_adapter()
                            .map(|a| a.name.clone())
                            .unwrap_or_else(|| "未检测到网卡".to_string());
                        egui::ComboBox::from_id_salt("argus_adapter_combo")
                            .selected_text(selected_label)
                            .width(190.0)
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
                    });
                });
            });

        // 3. Bottom Argus-style Status Bar (26px)
        egui::TopBottomPanel::bottom("argus_statusbar")
            .exact_height(26.0)
            .frame(
                egui::Frame::new()
                    .fill(palette.titlebar_bg)
                    .stroke(Stroke::new(1.0_f32, palette.hairline))
                    .inner_margin(egui::Margin::symmetric(12, 0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(RichText::new("v2.0.0").size(11.0).color(palette.text_muted));
                    ui.separator();

                    if self.busy {
                        ui.spinner();
                        ui.label(
                            RichText::new(&self.busy_label)
                                .size(11.0)
                                .color(palette.accent),
                        );
                    } else if let Some((msg, is_err, _)) = &self.toast {
                        ui.label(
                            RichText::new(msg)
                                .size(11.0)
                                .color(if *is_err {
                                    palette.danger
                                } else {
                                    palette.success
                                }),
                        );
                    } else if let Some(info) = self.current_adapter() {
                        ui.label(
                            RichText::new(format!(
                                "{} · {} · {}",
                                info.name,
                                info.status.label(),
                                info.format_speed()
                            ))
                            .size(11.0)
                            .color(palette.text_secondary),
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (sr, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                        paint_icon(ui.painter(), Icon::Shield, sr, palette.text_muted);
                        ui.label(RichText::new("管理员权限").size(11.0).color(palette.text_muted));
                        ui.separator();
                        ui.label(
                            RichText::new("每 15 秒刷新")
                                .size(11.0)
                                .color(palette.text_muted),
                        );
                        let (dr, _) = ui.allocate_exact_size(vec2(6.0, 6.0), Sense::hover());
                        ui.painter().circle_filled(dr.center(), 2.8, palette.cyan);
                        ui.separator();
                        ui.label(
                            RichText::new(self.prefs.material.short_label())
                                .size(11.0)
                                .color(palette.text_secondary),
                        );
                    });
                });
            });

        // 4. Right Collapsible Detail Inspector Sidebar (like Argus's "本机配置")
        let show_sidebar = self.show_right_sidebar && self.active_tab != ActiveTab::Settings;
        if show_sidebar {
            egui::SidePanel::right("argus_right_inspector")
                .exact_width(292.0)
                .resizable(false)
                .frame(
                    egui::Frame::new()
                        .fill(Color32::TRANSPARENT)
                        .inner_margin(egui::Margin {
                            left: 0,
                            right: 12,
                            top: 8,
                            bottom: 8,
                        }),
                )
                .show(ctx, |ui| {
                    if let Some(act) = show_right_inspector_sidebar(
                        ui,
                        &palette,
                        self.snapshot.as_ref(),
                        self.busy,
                    ) {
                        self.handle_inspector_action(ctx, act);
                    }
                });
        }

        // 5. Main Central Area (Top 4-card Metric Strip + Active Tab Workspace)
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(egui::Margin::symmetric(12, 8)),
            )
            .show(ctx, |ui| {
                if self.active_tab != ActiveTab::Settings {
                    let last_ping_ms = self
                        .diagnostics
                        .ping_result
                        .as_ref()
                        .and_then(|p| p.avg_ms);
                    show_metric_strip(
                        ui,
                        &palette,
                        self.snapshot.as_ref(),
                        self.diagnostics.arp_entries.len(),
                        last_ping_ms,
                    );
                    ui.add_space(10.0);
                }

                match self.active_tab {
                    ActiveTab::Overview => {
                        if let Some(act) = show_overview_main(
                            ui,
                            &palette,
                            &self.adapters,
                            &self.selected_guid,
                            self.snapshot.as_ref(),
                            &self.global_search,
                        ) {
                            self.handle_inspector_action(ctx, act);
                        }
                    }
                    ActiveTab::Profiles => {
                        let has_backup = self.has_backup_for_current();
                        if let Some(act) = show_profiles(
                            ui,
                            &palette,
                            &self.profiles,
                            &mut self.editor,
                            self.snapshot.as_ref(),
                            &self.global_search,
                            has_backup,
                            self.busy,
                        ) {
                            match act {
                                ProfileAction::SaveProfile { index, config } => {
                                    if let Some(idx) = index {
                                        if idx < self.profiles.len() {
                                            self.profiles[idx] = config.clone();
                                        }
                                    } else {
                                        self.profiles.push(config.clone());
                                        self.editor.selected_index =
                                            Some(self.profiles.len() - 1);
                                    }
                                    self.save_profiles();
                                    self.set_toast(format!("已保存方案「{}」", config.name), false);
                                }
                                ProfileAction::DeleteProfile(idx) => {
                                    if idx < self.profiles.len() {
                                        let removed = self.profiles.remove(idx);
                                        if self.editor.selected_index == Some(idx) {
                                            self.editor.selected_index = None;
                                        }
                                        self.save_profiles();
                                        self.set_toast(
                                            format!("已删除方案「{}」", removed.name),
                                            false,
                                        );
                                    }
                                }
                                ProfileAction::ApplyConfig { config, dns_only } => {
                                    self.request_apply(ctx, config, dns_only, false);
                                }
                                ProfileAction::RestorePrevious => {
                                    self.trigger_restore_previous(ctx);
                                }
                                ProfileAction::ImportProfiles => {
                                    if let Some(path) = rfd::FileDialog::new()
                                        .add_filter("JSON 方案文件", &["json"])
                                        .pick_file()
                                    {
                                        match self.storage.import_profiles_from(&path) {
                                            Ok(imported) => {
                                                let count = imported.len();
                                                for item in imported {
                                                    if let Some(existing) = self
                                                        .profiles
                                                        .iter_mut()
                                                        .find(|p| p.name == item.name)
                                                    {
                                                        *existing = item;
                                                    } else {
                                                        self.profiles.push(item);
                                                    }
                                                }
                                                self.save_profiles();
                                                self.set_toast(
                                                    format!("成功导入 {count} 个网络方案"),
                                                    false,
                                                );
                                            }
                                            Err(e) => self.set_toast(e, true),
                                        }
                                    }
                                }
                                ProfileAction::ExportProfiles => {
                                    if let Some(path) = rfd::FileDialog::new()
                                        .set_file_name("quickip-profiles.json")
                                        .add_filter("JSON 方案文件", &["json"])
                                        .save_file()
                                    {
                                        match self.storage.export_profiles_to(&path, &self.profiles)
                                        {
                                            Ok(()) => self.set_toast("方案已成功导出", false),
                                            Err(e) => self.set_toast(e, true),
                                        }
                                    }
                                }
                            }
                        }
                    }
                    ActiveTab::Diagnostics => {
                        if let Some(act) = show_diagnostics(
                            ui,
                            &palette,
                            &mut self.diagnostics,
                            self.snapshot.as_ref(),
                            &self.global_search,
                        ) {
                            match act {
                                DiagnosticsAction::RunPing { target, count } => {
                                    self.trigger_ping(ctx, target, count);
                                }
                                DiagnosticsAction::RefreshArp => {
                                    self.trigger_arp_refresh(ctx);
                                }
                                DiagnosticsAction::CopyText { label, value } => {
                                    ctx.copy_text(value);
                                    self.set_toast(format!("已复制 {label}"), false);
                                }
                            }
                        }
                    }
                    ActiveTab::Settings => {
                        let events = show_settings_panel(
                            ui,
                            &palette,
                            &mut self.prefs,
                            &mut self.startup_enabled,
                            self.startup_error.as_deref(),
                            self.storage.folder(),
                        );
                        for ev in events {
                            match ev {
                                SettingsEvent::AppearanceChanged => {
                                    self.dwm_dirty = true;
                                }
                                SettingsEvent::PreferencesSaved => {
                                    self.save_preferences();
                                }
                                SettingsEvent::ToggleStartup(enable) => {
                                    match set_startup_task(enable) {
                                        Ok(()) => {
                                            self.startup_enabled = enable;
                                            self.startup_error = None;
                                            self.set_toast(
                                                if enable {
                                                    "已开启开机自启计划任务"
                                                } else {
                                                    "已关闭开机自启"
                                                },
                                                false,
                                            );
                                        }
                                        Err(e) => {
                                            self.startup_error = Some(e.clone());
                                            self.set_toast(e, true);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            });

        // Apply Confirmation Modal
        if let Some(confirm) = self.pending_confirm.clone() {
            egui::Window::new(&confirm.title)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(RichText::new("即将写入以下网络配置：").color(palette.text_muted));
                    ui.add_space(6.0);
                    egui::Frame::new()
                        .fill(palette.input_bg)
                        .corner_radius(egui::CornerRadius::same(6))
                        .inner_margin(egui::Margin::same(10))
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

        // Independent Tray Quick Panel Viewport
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
                            TempIpMode::Append => {
                                target.addresses.push(address);
                            }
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
                    self.active_tab = ActiveTab::Settings;
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                QuickPanelAction::CycleTheme => {
                    self.prefs.theme = if dark {
                        ThemeMode::Light
                    } else {
                        ThemeMode::Dark
                    };
                    self.dwm_dirty = true;
                    self.save_preferences();
                }
                QuickPanelAction::Close => {
                    self.quick_panel.open = false;
                }
            }
        }
    }
}
