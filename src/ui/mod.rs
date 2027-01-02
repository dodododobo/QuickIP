pub mod diagnostics_modal;
pub mod quick_panel;
pub mod theme;

use crate::model::{ipv4, Address, Backup, NetConfig, Preferences, Storage, ThemeMode};
use crate::network::{
    apply_config, create_default_backend, AdapterInfo, AdapterSnapshot, ArpEntry, LinkStatus,
    NetworkBackend, PingSummary, ScanResult,
};
use crate::platform::dwm::apply_winui_mica;
use crate::platform::system::{
    is_startup_task_enabled, is_system_dark_mode, pick_json_open_file, pick_json_save_file,
    set_startup_task, NetworkChangeWatcher,
};
use crate::platform::tray::TrayController;
use crate::platform::{TrayEvent, TrayStatus};
use crate::ui::diagnostics_modal::{
    show_diagnostics_modal, DiagnosticsAction, DiagnosticsState, DiagnosticsTab,
};
use crate::ui::quick_panel::{
    show_quick_panel_viewport, QuickPanelAction, QuickPanelState, TempIpMode,
};
use crate::ui::theme::{
    compact_badge, configure_fonts, settings_card, winui_seg_btn, WinUiPalette,
};
use egui::{
    pos2, vec2, Color32, CornerRadius, Frame, Margin, RichText, Sense, Stroke, ViewportCommand,
};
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
    mismatch_warning: Option<String>,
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
    ScanDone(Result<ScanResult, String>),
    ImportDone(Option<Result<Vec<NetConfig>, String>>),
    ExportDone(Option<Result<String, String>>),
}

pub struct QuickIpApp {
    storage: Storage,
    backend: Arc<dyn NetworkBackend>,
    tray: TrayController,
    _net_watcher: NetworkChangeWatcher,
    tray_rx: Receiver<TrayEvent>,
    worker_tx: Sender<WorkerMessage>,
    worker_rx: Receiver<WorkerMessage>,

    prefs: Preferences,
    profiles: Vec<NetConfig>,
    adapters: Vec<AdapterInfo>,
    selected_guid: String,
    snapshot: Option<AdapterSnapshot>,

    // Profile Editor State (Proposal B: Dual-Pane WinUI 3 Efficiency Layout)
    profile_search: String,
    selected_profile_idx: Option<usize>,
    is_builtin_dhcp: bool,
    draft: NetConfig,
    editor_dirty: bool,
    manual_dns: bool,
    dns_input: String,
    status_text: String,
    status_is_error: bool,

    // Modals & Tray Flyout
    show_settings: bool,
    pending_confirm: Option<PendingConfirm>,
    quick_panel: QuickPanelState,
    diagnostics: DiagnosticsState,
    file_dialog_open: bool,

    busy: bool,
    exit_pending: bool,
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
        let _net_watcher = NetworkChangeWatcher::start(tray_tx.clone(), cc.egui_ctx.clone());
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
            _net_watcher,
            tray_rx,
            worker_tx,
            worker_rx,
            prefs,
            profiles,
            adapters: Vec::new(),
            selected_guid,
            snapshot: None,
            profile_search: String::new(),
            selected_profile_idx: None,
            is_builtin_dhcp: false,
            draft: NetConfig {
                name: String::new(),
                dhcp: false,
                addresses: vec![Address::new("", "255.255.255.0")],
                gateway: String::new(),
                dns: Vec::new(),
                ..Default::default()
            },
            editor_dirty: false,
            manual_dns: false,
            dns_input: String::new(),
            status_text: String::new(),
            status_is_error: false,
            show_settings: false,
            pending_confirm: None,
            quick_panel: QuickPanelState::default(),
            diagnostics: DiagnosticsState::default(),
            file_dialog_open: false,
            busy: false,
            exit_pending: false,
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
        self.editor_dirty = false;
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

    fn trigger_adapter_control<F>(&mut self, ctx: &egui::Context, label: &str, f: F)
    where
        F: FnOnce(&dyn NetworkBackend, &AdapterInfo) -> Result<String, String> + Send + 'static,
    {
        if self.busy {
            return;
        }
        let Some(adapter) = self.current_adapter().cloned() else {
            self.set_status("请先选择目标网卡。", true);
            return;
        };
        self.busy = true;
        self.set_status(label, false);
        let backend = Arc::clone(&self.backend);
        let tx = self.worker_tx.clone();
        let ctx = ctx.clone();

        thread::spawn(move || {
            let res = f(backend.as_ref(), &adapter);
            let _ = tx.send(WorkerMessage::ControlDone { result: res });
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
        let mismatch = target.is_bound_mismatch(&adapter.guid);
        if mismatch || (!bypass_confirm && self.prefs.ask_before) {
            let title = if dns_only {
                format!("确认仅应用 DNS 到「{}」", adapter.name)
            } else {
                format!("确认应用配置到「{}」", adapter.name)
            };
            let mismatch_warning = if mismatch {
                Some(format!(
                    "⚠ 此方案已绑定网卡「{}」，但当前选中的是「{}」。请确认是否仍要写入当前网卡！",
                    target.bound_display_name(),
                    adapter.name
                ))
            } else {
                None
            };
            self.pending_confirm = Some(PendingConfirm {
                title,
                summary: target.describe(dns_only),
                target,
                dns_only,
                mismatch_warning,
            });
            if self.quick_panel.open {
                self.quick_panel.open = false;
                ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
            return;
        }
        self.execute_apply(ctx, adapter, target, dns_only);
    }

    fn load_from_current_adapter(&mut self) {
        let Some(snap) = self.snapshot.clone() else {
            self.set_status("尚未读取当前网卡状态，请先刷新。", true);
            return;
        };
        if self.is_builtin_dhcp {
            self.is_builtin_dhcp = false;
            self.selected_profile_idx = None;
            self.draft.name.clear();
            self.draft.bound_adapter_guid.clear();
            self.draft.bound_adapter_name.clear();
        }
        self.draft.dhcp = snap.settings.dhcp;
        if snap.settings.dhcp {
            self.draft.addresses = vec![Address::new("", "255.255.255.0")];
            self.draft.gateway.clear();
        } else {
            self.draft.addresses = if snap.settings.addresses.is_empty() {
                if snap.live_ipv4.is_empty() {
                    vec![Address::new("", "255.255.255.0")]
                } else {
                    snap.live_ipv4.clone()
                }
            } else {
                snap.settings.addresses.clone()
            };
            self.draft.gateway = if !snap.settings.gateway.is_empty() {
                snap.settings.gateway.clone()
            } else {
                snap.live_gateways.first().cloned().unwrap_or_default()
            };
        }
        let dns = if !snap.settings.dns.is_empty() {
            snap.settings.dns.clone()
        } else {
            snap.live_dns.clone()
        };
        self.draft.dns = dns.clone();
        self.manual_dns = !dns.is_empty();
        self.dns_input = dns.join(", ");
        self.editor_dirty = true;
        self.set_status("已从当前网卡载入配置，修改后点击「保存方案」即可保存。", false);
    }

    fn open_diagnostics(&mut self, ctx: &egui::Context) {
        self.diagnostics.open = true;
        if self.diagnostics.scan_subnet.trim().is_empty() {
            if let Some(snap) = &self.snapshot {
                let candidate = snap
                    .live_ipv4
                    .first()
                    .or_else(|| snap.settings.addresses.first())
                    .map(|a| a.ip.as_str())
                    .or_else(|| snap.live_gateways.first().map(String::as_str));
                if let Some(ip) = candidate {
                    if let Ok((_, cidr)) = ipv4::parse_cidr_24_base(ip) {
                        self.diagnostics.scan_subnet = cidr;
                    }
                }
            }
        }
        if self.diagnostics.ping_target.trim().is_empty() {
            if let Some(snap) = &self.snapshot {
                if let Some(gw) = snap.live_gateways.first().cloned().or_else(|| {
                    if snap.settings.gateway.trim().is_empty() {
                        None
                    } else {
                        Some(snap.settings.gateway.trim().to_string())
                    }
                }) {
                    self.diagnostics.ping_target = gw;
                }
            }
        }
        if self.diagnostics.arp_entries.is_empty() && !self.diagnostics.arp_busy {
            self.trigger_arp_refresh(ctx);
        }
    }

    fn trigger_ping(&mut self, ctx: &egui::Context, target: String, count: u32) {
        if self.diagnostics.ping_busy {
            return;
        }
        self.diagnostics.ping_busy = true;
        self.diagnostics.ping_error = None;
        let backend = Arc::clone(&self.backend);
        let tx = self.worker_tx.clone();
        let ctx = ctx.clone();

        thread::spawn(move || {
            let res = backend.ping(&target, count, 1000);
            let _ = tx.send(WorkerMessage::PingDone(res));
            ctx.request_repaint();
        });
    }

    fn trigger_arp_refresh(&mut self, ctx: &egui::Context) {
        if self.diagnostics.arp_busy {
            return;
        }
        self.diagnostics.arp_busy = true;
        self.diagnostics.arp_error = None;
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

    fn trigger_subnet_scan(&mut self, ctx: &egui::Context, subnet: String) {
        if self.diagnostics.scan_busy {
            return;
        }
        self.diagnostics.scan_busy = true;
        self.diagnostics.scan_error = None;
        let backend = Arc::clone(&self.backend);
        let mut adapters = self.adapters.clone();
        if let Some(pos) = adapters
            .iter()
            .position(|a| a.guid.eq_ignore_ascii_case(&self.selected_guid))
        {
            let active = adapters.remove(pos);
            adapters.insert(0, active);
        }
        let (self_ips, gateways) = if let Some(snap) = &self.snapshot {
            let ips: Vec<String> = snap.live_ipv4.iter().map(|a| a.ip.clone()).collect();
            let mut gws = snap.live_gateways.clone();
            if gws.is_empty() && !snap.settings.gateway.trim().is_empty() {
                gws.push(snap.settings.gateway.trim().to_string());
            }
            (ips, gws)
        } else {
            (Vec::new(), Vec::new())
        };
        let tx = self.worker_tx.clone();
        let ctx = ctx.clone();

        thread::spawn(move || {
            let res = backend.scan_subnet_24(&subnet, &adapters, &self_ips, &gateways);
            let _ = tx.send(WorkerMessage::ScanDone(res));
            ctx.request_repaint();
        });
    }

    fn trigger_import_profiles(&mut self, ctx: &egui::Context) {
        if self.file_dialog_open {
            return;
        }
        self.file_dialog_open = true;
        let storage = self.storage.clone();
        let tx = self.worker_tx.clone();
        let ctx = ctx.clone();

        thread::spawn(move || {
            let outcome = pick_json_open_file().map(|path| storage.import_profiles_from(&path));
            let _ = tx.send(WorkerMessage::ImportDone(outcome));
            ctx.request_repaint();
        });
    }

    fn trigger_export_profiles(&mut self, ctx: &egui::Context) {
        if self.file_dialog_open {
            return;
        }
        self.file_dialog_open = true;
        let storage = self.storage.clone();
        let profiles = self.profiles.clone();
        let tx = self.worker_tx.clone();
        let ctx = ctx.clone();

        thread::spawn(move || {
            let outcome = pick_json_save_file("quickip-profiles.json").map(|path| {
                storage
                    .export_profiles_to(&path, &profiles)
                    .map(|()| path.display().to_string())
            });
            let _ = tx.send(WorkerMessage::ExportDone(outcome));
            ctx.request_repaint();
        });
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
                            let msg = format!("已成功应用：{label}");
                            self.set_status(msg.clone(), false);
                            if self.prefs.notify {
                                self.tray.notify("QuickIP", &msg, false);
                            }
                            self.trigger_refresh(ctx);
                        }
                        Ok(false) => {
                            self.set_status("目标配置与当前网卡一致，无需写入。", false);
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
                    if self.exit_pending {
                        self.allow_exit = true;
                        self.tray.shutdown();
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                        return;
                    }
                }
                WorkerMessage::ControlDone { result } => {
                    self.busy = false;
                    match result {
                        Ok(msg) => {
                            self.set_status(msg, false);
                            self.trigger_refresh(ctx);
                        }
                        Err(e) => self.set_status(e, true),
                    }
                    if self.exit_pending {
                        self.allow_exit = true;
                        self.tray.shutdown();
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                        return;
                    }
                }
                WorkerMessage::PingDone(res) => {
                    self.diagnostics.ping_busy = false;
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
                    self.diagnostics.arp_busy = false;
                    match res {
                        Ok(entries) => {
                            self.diagnostics.arp_entries = entries;
                            self.diagnostics.arp_error = None;
                        }
                        Err(e) => {
                            self.diagnostics.arp_error = Some(e);
                        }
                    }
                }
                WorkerMessage::ScanDone(res) => {
                    self.diagnostics.scan_busy = false;
                    match res {
                        Ok(result) => {
                            self.diagnostics.scan_result = Some(result);
                            self.diagnostics.scan_error = None;
                        }
                        Err(e) => {
                            self.diagnostics.scan_error = Some(e);
                        }
                    }
                }
                WorkerMessage::ImportDone(outcome) => {
                    self.file_dialog_open = false;
                    match outcome {
                        None => {}
                        Some(Ok(imported)) => {
                            let mut added = 0usize;
                            let mut updated = 0usize;
                            for prof in imported {
                                let name = prof.name.trim().to_string();
                                if let Some(existing) = self
                                    .profiles
                                    .iter_mut()
                                    .find(|p| p.name.trim().eq_ignore_ascii_case(&name))
                                {
                                    *existing = prof;
                                    updated += 1;
                                } else {
                                    self.profiles.push(prof);
                                    added += 1;
                                }
                            }
                            self.save_profiles();
                            self.set_status(
                                format!(
                                    "已导入 {} 个方案（新增 {added} / 更新 {updated}）",
                                    added + updated
                                ),
                                false,
                            );
                        }
                        Some(Err(e)) => self.set_status(e, true),
                    }
                }
                WorkerMessage::ExportDone(outcome) => {
                    self.file_dialog_open = false;
                    match outcome {
                        None => {}
                        Some(Ok(path)) => {
                            self.set_status(format!("已导出方案至 {path}"), false);
                        }
                        Some(Err(e)) => self.set_status(e, true),
                    }
                }
            }
        }

        while let Ok(evt) = self.tray_rx.try_recv() {
            match evt {
                TrayEvent::ToggleQuickPanel(anchor) => {
                    self.quick_panel.open = !self.quick_panel.open;
                    if self.quick_panel.open {
                        self.quick_panel.anchor = anchor;
                        self.quick_panel.opened_at = Some(Instant::now());
                        self.quick_panel.had_focus = false;
                        self.quick_panel.show_temp_form = false;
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
                    if !self.busy {
                        self.trigger_refresh(ctx);
                    }
                }
                TrayEvent::ExitApp => {
                    if self.busy {
                        self.exit_pending = true;
                        self.set_status("正在等待当前网络操作完成，随后自动退出…", false);
                    } else {
                        self.allow_exit = true;
                        self.tray.shutdown();
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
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
            apply_winui_mica(frame, dark);
        }

        let palette = WinUiPalette::new(dark);
        palette.apply_to_egui(ctx);

        // 1. Top Compact Adapter Header (Proposal B)
        egui::TopBottomPanel::top("winui_b_header")
            .exact_height(52.0)
            .frame(
                Frame::new()
                    .fill(palette.shell_bg)
                    .stroke(Stroke::new(1.0_f32, palette.divider))
                    .inner_margin(Margin::symmetric(18, 0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        RichText::new("目标网卡")
                            .size(13.0)
                            .color(palette.text_secondary),
                    );
                    let selected_label = self
                        .current_adapter()
                        .map(AdapterInfo::display_label)
                        .unwrap_or_else(|| "未检测到可用网卡".to_string());
                    egui::ComboBox::from_id_salt("winui_b_adapter_combo")
                        .selected_text(selected_label)
                        .width(300.0)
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
                            (palette.danger_bg, palette.danger, "● IP 冲突".to_string())
                        } else if is_disabled {
                            (palette.danger_bg, palette.danger, "● 已禁用".to_string())
                        } else if snap.connected {
                            (
                                palette.success_bg,
                                palette.success,
                                format!("● 已连接 · {speed}"),
                            )
                        } else {
                            (
                                palette.subtle_bg,
                                palette.text_secondary,
                                "● 未连接".to_string(),
                            )
                        };
                        compact_badge(ui, &label, bg, fg);
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("设置").clicked() {
                            self.show_settings = true;
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("诊断")
                                        .size(13.0)
                                        .color(palette.accent),
                                )
                                .stroke(Stroke::new(1.0_f32, palette.accent))
                                .fill(palette.accent_soft),
                            )
                            .on_hover_text("打开现场诊断（快速 Ping / ARP 邻居表 / /24 网段快扫）")
                            .clicked()
                        {
                            self.open_diagnostics(ctx);
                        }
                        if ui
                            .add_enabled(!self.busy, egui::Button::new("刷 DNS"))
                            .on_hover_text("刷新 Windows DNS 解析缓存 (ipconfig /flushdns)")
                            .clicked()
                        {
                            self.trigger_adapter_control(
                                ctx,
                                "正在刷新 DNS 缓存…",
                                |b, _| b.flush_dns(),
                            );
                        }
                        if ui
                            .add_enabled(!self.busy, egui::Button::new("刷新"))
                            .on_hover_text("重新读取网卡状态与当前配置")
                            .clicked()
                        {
                            self.trigger_refresh(ctx);
                        }
                    });
                });
            });

        // 2. Left Sidebar (276px): Saved Profiles + Bottom "当前网卡详情" Inspector Card (Proposal B)
        egui::SidePanel::left("winui_b_sidebar")
            .exact_width(276.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(palette.shell_bg)
                    .stroke(Stroke::new(1.0_f32, palette.divider))
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("网络方案")
                            .size(14.5)
                            .strong()
                            .color(palette.text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.spacing_mut().button_padding = vec2(6.0, 3.0);
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("+ 新建").size(12.0).color(palette.accent),
                                )
                                .min_size(vec2(0.0, 26.0)),
                            )
                            .clicked()
                        {
                            self.load_into_editor(
                                &NetConfig {
                                    name: String::new(),
                                    dhcp: false,
                                    addresses: vec![Address::new("", "255.255.255.0")],
                                    gateway: String::new(),
                                    dns: Vec::new(),
                                    ..Default::default()
                                },
                                None,
                                false,
                            );
                        }
                        if ui
                            .add_enabled(
                                !self.file_dialog_open && !self.profiles.is_empty(),
                                egui::Button::new(RichText::new("导出").size(12.0))
                                    .min_size(vec2(0.0, 26.0)),
                            )
                            .on_hover_text("导出所有已保存方案为 JSON 文件")
                            .clicked()
                        {
                            self.trigger_export_profiles(ctx);
                        }
                        if ui
                            .add_enabled(
                                !self.file_dialog_open,
                                egui::Button::new(RichText::new("导入").size(12.0))
                                    .min_size(vec2(0.0, 26.0)),
                            )
                            .on_hover_text("从 JSON 文件导入并按名称合并网络方案")
                            .clicked()
                        {
                            self.trigger_import_profiles(ctx);
                        }
                    });
                });

                ui.add_space(6.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.profile_search)
                        .hint_text("搜索方案名 / IP / DNS…")
                        .desired_width(f32::INFINITY),
                );

                ui.add_space(8.0);

                // Profile list (WinUI 3 NavigationView style with 3px left accent pill)
                let query = self.profile_search.trim().to_ascii_lowercase();
                let list_h = (ui.available_height() - 242.0).max(130.0);
                egui::ScrollArea::vertical()
                    .id_salt("winui_b_profiles_scroll")
                    .max_height(list_h)
                    .show(ui, |ui| {
                        let mut shown = 0usize;
                        let dhcp_matches = query.is_empty()
                            || "自动获取 (dhcp)".contains(&query)
                            || "dhcp".contains(&query)
                            || "自动获取".contains(&query);
                        if dhcp_matches {
                            let dhcp_cfg = NetConfig::builtin_dhcp();
                            let dhcp_active = self
                                .snapshot
                                .as_ref()
                                .map(|s| dhcp_cfg.matches_full(&s.settings))
                                .unwrap_or(false);
                            if winui_profile_item(
                                ui,
                                &palette,
                                "自动获取 (DHCP)",
                                "IPv4 与 DNS 均自动获取",
                                self.is_builtin_dhcp,
                                dhcp_active,
                                None,
                            ) {
                                self.load_into_editor(&dhcp_cfg, None, true);
                            }
                            ui.add_space(3.0);
                            shown += 1;
                        }

                        let list = self.profiles.clone();
                        for (idx, prof) in list.iter().enumerate() {
                            // Avoid showing a duplicate "自动获取" entry from v1.1 profiles.json
                            if prof.dhcp && prof.dns.is_empty() && prof.name.trim() == "自动获取" {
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
                                let name_hit = prof.name.to_ascii_lowercase().contains(&query);
                                let detail_hit = detail.to_ascii_lowercase().contains(&query);
                                let dns_hit = prof
                                    .dns
                                    .iter()
                                    .any(|d| d.to_ascii_lowercase().contains(&query));
                                let bind_hit = prof
                                    .bound_display_name()
                                    .to_ascii_lowercase()
                                    .contains(&query);
                                if !name_hit && !detail_hit && !dns_hit && !bind_hit {
                                    continue;
                                }
                            }
                            let selected =
                                !self.is_builtin_dhcp && self.selected_profile_idx == Some(idx);
                            let active = self
                                .snapshot
                                .as_ref()
                                .map(|s| prof.matches_full(&s.settings))
                                .unwrap_or(false);
                            let bound_badge = if !prof.bound_adapter_guid.trim().is_empty() {
                                Some(prof.bound_display_name())
                            } else {
                                None
                            };
                            if winui_profile_item(
                                ui,
                                &palette,
                                &prof.name,
                                &detail,
                                selected,
                                active,
                                bound_badge,
                            ) {
                                self.load_into_editor(prof, Some(idx), false);
                            }
                            ui.add_space(3.0);
                            shown += 1;
                        }

                        if shown == 0 {
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new("未找到匹配的网络方案。")
                                    .size(12.0)
                                    .color(palette.text_tertiary),
                            );
                        }
                    });

                ui.add_space(10.0);

                // Bottom "当前网卡详情" WinUI 3 Card (Proposal B highlight!)
                Frame::new()
                    .fill(palette.card_bg)
                    .stroke(Stroke::new(1.0_f32, palette.stroke))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("当前网卡详情")
                                    .size(13.0)
                                    .strong()
                                    .color(palette.text),
                            );
                            if let Some(summary) =
                                self.snapshot.as_ref().map(AdapterSnapshot::format_summary)
                            {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("复制摘要")
                                                        .size(11.5)
                                                        .color(palette.accent),
                                                )
                                                .fill(Color32::TRANSPARENT)
                                                .stroke(Stroke::NONE),
                                            )
                                            .clicked()
                                        {
                                            ctx.copy_text(summary);
                                            self.set_status("已复制整份网卡配置摘要", false);
                                        }
                                    },
                                );
                            }
                        });
                        ui.add_space(6.0);

                        if let Some(snap) = &self.snapshot {
                            let ips = snap.display_ipv4_list();
                            let ip_str = if ips.is_empty() {
                                "无".to_string()
                            } else {
                                ips.join(", ")
                            };
                            let gw_str = snap
                                .live_gateways
                                .first()
                                .cloned()
                                .or_else(|| {
                                    if snap.settings.gateway.is_empty() {
                                        None
                                    } else {
                                        Some(snap.settings.gateway.clone())
                                    }
                                })
                                .unwrap_or_else(|| "无".into());
                            let dns_str = if !snap.live_dns.is_empty() {
                                snap.live_dns.join(", ")
                            } else if !snap.settings.dns.is_empty() {
                                snap.settings.dns.join(", ")
                            } else {
                                "自动获取".into()
                            };
                            let mac_str = snap
                                .adapter
                                .as_ref()
                                .map(|a| a.mac_address.as_str())
                                .unwrap_or("—");
                            let mtu_str = snap
                                .adapter
                                .as_ref()
                                .map(|a| format!("MTU {} · #{}", a.mtu, a.if_index))
                                .unwrap_or_else(|| "—".into());

                            ui.label(
                                RichText::new(format!(
                                    "IPv4: {ip_str}\n网关: {gw_str}\nDNS:  {dns_str}\nMAC:  {mac_str}\n链路: {mtu_str}"
                                ))
                                .monospace()
                                .size(11.5)
                                .color(palette.text_secondary),
                            );

                            if !snap.warning.is_empty() {
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(&snap.warning)
                                        .size(11.0)
                                        .color(palette.danger),
                                );
                            }

                            ui.add_space(8.0);
                            let is_disabled = snap
                                .adapter
                                .as_ref()
                                .map(|a| a.status == LinkStatus::Disabled)
                                .unwrap_or(false);
                            ui.columns(3, |cols| {
                                if cols[0]
                                    .add_enabled(
                                        !self.busy,
                                        egui::Button::new(RichText::new("释放").size(11.5))
                                            .min_size(vec2(cols[0].available_width(), 26.0)),
                                    )
                                    .clicked()
                                {
                                    self.trigger_adapter_control(
                                        ctx,
                                        "正在释放 DHCP 租约…",
                                        |b, a| b.dhcp_release(a),
                                    );
                                }
                                if cols[1]
                                    .add_enabled(
                                        !self.busy,
                                        egui::Button::new(RichText::new("续约").size(11.5))
                                            .min_size(vec2(cols[1].available_width(), 26.0)),
                                    )
                                    .clicked()
                                {
                                    self.trigger_adapter_control(
                                        ctx,
                                        "正在续约 DHCP 地址…",
                                        |b, a| b.dhcp_renew(a),
                                    );
                                }
                                if cols[2]
                                    .add_enabled(
                                        !self.busy,
                                        egui::Button::new(
                                            RichText::new(if is_disabled { "启用" } else { "禁用" })
                                                .size(11.5),
                                        )
                                        .min_size(vec2(cols[2].available_width(), 26.0)),
                                    )
                                    .clicked()
                                {
                                    let enable = is_disabled;
                                    self.trigger_adapter_control(
                                        ctx,
                                        if enable { "正在启用网卡…" } else { "正在禁用网卡…" },
                                        move |b, a| {
                                            b.set_adapter_enabled(a, enable)?;
                                            Ok(if enable {
                                                format!("已启用网卡 {}", a.name)
                                            } else {
                                                format!("已禁用网卡 {}", a.name)
                                            })
                                        },
                                    );
                                }
                            });
                        } else {
                            ui.label(
                                RichText::new("正在读取网卡信息…")
                                    .size(12.0)
                                    .color(palette.text_secondary),
                            );
                        }
                    });
            });

        // 3. Bottom Sticky Action Footer on Right Side (Proposal B)
        egui::TopBottomPanel::bottom("winui_b_footer")
            .exact_height(56.0)
            .frame(
                Frame::new()
                    .fill(palette.layer_bg)
                    .stroke(Stroke::new(1.0_f32, palette.divider))
                    .inner_margin(Margin::symmetric(20, 0)),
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
                                    palette.text_secondary
                                }),
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let apply_btn = egui::Button::new(
                            RichText::new("应用配置")
                                .size(13.5)
                                .strong()
                                .color(palette.accent_text),
                        )
                        .fill(palette.accent)
                        .min_size(vec2(96.0, 32.0));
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
                                    egui::Button::new("仅应用 DNS").min_size(vec2(92.0, 32.0)),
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

        // 4. Right Main Editor Layer (WinUI 3 SettingsCards over Mica)
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(palette.layer_bg)
                    .inner_margin(Margin::symmetric(20, 16)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    // Mismatch warning banner when selected profile is bound to another adapter
                    if !self.is_builtin_dhcp {
                        let mismatch_info = self.current_adapter().and_then(|cur| {
                            if self.draft.is_bound_mismatch(&cur.guid) {
                                let bound_guid = self.draft.bound_adapter_guid.clone();
                                let bound_name = self.draft.bound_display_name().to_string();
                                let can_switch = self
                                    .adapters
                                    .iter()
                                    .any(|a| a.guid.eq_ignore_ascii_case(&bound_guid));
                                Some((bound_guid, bound_name, cur.name.clone(), can_switch))
                            } else {
                                None
                            }
                        });
                        if let Some((bound_guid, bound_name, cur_name, can_switch)) = mismatch_info {
                            Frame::new()
                                .fill(palette.warning_bg)
                                .stroke(Stroke::new(1.0_f32, palette.warning))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(14, 10))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(format!(
                                                "⚠ 此方案已绑定网卡「{bound_name}」，当前选中的是「{cur_name}」。"
                                            ))
                                            .size(12.5)
                                            .color(palette.warning),
                                        );
                                        if can_switch {
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui
                                                        .add(
                                                            egui::Button::new(
                                                                RichText::new(format!(
                                                                    "切回 {bound_name}"
                                                                ))
                                                                .size(12.0)
                                                                .color(palette.warning),
                                                            )
                                                            .stroke(Stroke::new(
                                                                1.0_f32,
                                                                palette.warning,
                                                            ))
                                                            .fill(Color32::TRANSPARENT)
                                                            .min_size(vec2(0.0, 26.0)),
                                                        )
                                                        .clicked()
                                                    {
                                                        self.selected_guid = bound_guid;
                                                        self.save_preferences();
                                                        self.trigger_refresh(ctx);
                                                    }
                                                },
                                            );
                                        }
                                    });
                                });
                            ui.add_space(10.0);
                        }
                    }

                    // Profile Name Bar
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("方案名称")
                                .size(13.0)
                                .color(palette.text_secondary),
                        );
                        ui.add_enabled_ui(!self.is_builtin_dhcp, |ui| {
                            let reserve = if self.is_builtin_dhcp {
                                8.0
                            } else if self.selected_profile_idx.is_some() {
                                278.0
                            } else {
                                214.0
                            };
                            let w = (ui.available_width() - reserve).max(120.0);
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.draft.name)
                                        .hint_text("例如：产线 A · PLC 与相机")
                                        .desired_width(w),
                                )
                                .changed()
                            {
                                self.editor_dirty = true;
                            }
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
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
                                        self.editor_dirty = false;
                                        self.save_profiles();
                                        self.set_status(
                                            format!("已删除方案「{}」", removed.name),
                                            false,
                                        );
                                    }
                                }
                            }
                            if !self.is_builtin_dhcp {
                                let save_text = if self.editor_dirty {
                                    RichText::new("● 保存方案")
                                        .color(palette.accent)
                                        .strong()
                                } else {
                                    RichText::new("保存方案").color(palette.text)
                                };
                                let save_btn = if self.editor_dirty {
                                    egui::Button::new(save_text)
                                        .stroke(Stroke::new(1.0_f32, palette.accent))
                                        .fill(palette.accent_soft)
                                } else {
                                    egui::Button::new(save_text)
                                };
                                if ui.add_enabled(!self.busy, save_btn).clicked() {
                                    if self.draft.name.trim().is_empty() {
                                        self.set_status("请先填写方案名称。", true);
                                    } else if let Ok(cfg) = self.build_validated_draft(false) {
                                        if let Some(idx) = self.selected_profile_idx {
                                            if idx < self.profiles.len() {
                                                self.profiles[idx] = cfg.clone();
                                            }
                                        } else {
                                            self.profiles.push(cfg.clone());
                                            self.selected_profile_idx =
                                                Some(self.profiles.len() - 1);
                                        }
                                        self.editor_dirty = false;
                                        self.save_profiles();
                                        self.set_status(format!("已保存方案「{}」", cfg.name), false);
                                    }
                                }
                                if ui
                                    .add_enabled(
                                        !self.busy && self.snapshot.is_some(),
                                        egui::Button::new("从当前载入"),
                                    )
                                    .on_hover_text("将当前网卡的 IPv4、网关与 DNS 载入编辑器（保留方案名与网卡绑定）")
                                    .clicked()
                                {
                                    self.load_from_current_adapter();
                                }
                            }
                        });
                    });

                    ui.add_space(12.0);

                    // Card 1: IPv4 SettingsCard
                    settings_card(ui, &palette, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("IPv4 地址")
                                    .size(15.0)
                                    .strong()
                                    .color(palette.text),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.add_enabled_ui(!self.is_builtin_dhcp, |ui| {
                                        Frame::new()
                                            .fill(palette.subtle_bg)
                                            .stroke(Stroke::new(1.0_f32, palette.stroke))
                                            .corner_radius(CornerRadius::same(5))
                                            .inner_margin(Margin::same(2))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    if winui_seg_btn(
                                                        ui,
                                                        &palette,
                                                        !self.draft.dhcp,
                                                        "手动设置",
                                                    ) {
                                                        if self.draft.dhcp {
                                                            self.draft.dhcp = false;
                                                            self.editor_dirty = true;
                                                        }
                                                        if self.draft.addresses.is_empty() {
                                                            self.draft.addresses.push(
                                                                Address::new("", "255.255.255.0"),
                                                            );
                                                        }
                                                    }
                                                    if winui_seg_btn(
                                                        ui,
                                                        &palette,
                                                        self.draft.dhcp,
                                                        "自动获取 (DHCP)",
                                                    ) {
                                                        if !self.draft.dhcp {
                                                            self.draft.dhcp = true;
                                                            self.editor_dirty = true;
                                                        }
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
                                RichText::new("应用后，Windows 将通过 DHCP 自动获取 IPv4 地址与默认网关。")
                                    .size(13.0)
                                    .color(palette.text_secondary),
                            );
                        } else {
                            let mask_w = 165.0;
                            let ip_w = (ui.available_width() - mask_w - 50.0).max(160.0);
                            ui.horizontal(|ui| {
                                ui.allocate_ui_with_layout(
                                    vec2(ip_w, 18.0),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new("IPv4 地址")
                                                .size(12.0)
                                                .color(palette.text_secondary),
                                        );
                                    },
                                );
                                ui.label(
                                    RichText::new("子网掩码或前缀")
                                        .size(12.0)
                                        .color(palette.text_secondary),
                                );
                            });
                            ui.add_space(4.0);

                            let mut remove_idx = None;
                            let count = self.draft.addresses.len();
                            for (i, row) in self.draft.addresses.iter_mut().enumerate() {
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
                                        self.editor_dirty = true;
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
                                        self.editor_dirty = true;
                                    }
                                    if count > 1
                                        && ui
                                            .button(RichText::new("✕").color(palette.danger))
                                            .clicked()
                                    {
                                        remove_idx = Some(i);
                                    }
                                });
                                ui.add_space(4.0);
                            }
                            if let Some(idx) = remove_idx {
                                self.draft.addresses.remove(idx);
                                self.editor_dirty = true;
                            }

                            ui.add_space(4.0);
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("+ 添加 IP 地址")
                                            .size(12.5)
                                            .color(palette.accent),
                                    )
                                    .min_size(vec2(0.0, 28.0)),
                                )
                                .clicked()
                            {
                                self.draft
                                    .addresses
                                    .push(Address::new("", "255.255.255.0"));
                                self.editor_dirty = true;
                            }

                            ui.add_space(10.0);
                            ui.separator();
                            ui.add_space(10.0);

                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("默认网关")
                                        .size(13.0)
                                        .color(palette.text_secondary),
                                );
                                let gw_w = (ui.available_width() - 56.0).max(160.0);
                                if ui
                                    .add(
                                        egui::TextEdit::singleline(&mut self.draft.gateway)
                                            .font(egui::TextStyle::Monospace)
                                            .hint_text("直连设备可留空，如 192.168.10.1")
                                            .desired_width(gw_w),
                                    )
                                    .changed()
                                {
                                    self.editor_dirty = true;
                                }
                                ui.label(
                                    RichText::new("可留空")
                                        .size(12.0)
                                        .color(palette.text_tertiary),
                                );
                            });
                        }
                    });

                    ui.add_space(12.0);

                    // Card 2: DNS SettingsCard
                    settings_card(ui, &palette, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("DNS 服务器")
                                    .size(15.0)
                                    .strong()
                                    .color(palette.text),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.add_enabled_ui(!self.is_builtin_dhcp, |ui| {
                                        Frame::new()
                                            .fill(palette.subtle_bg)
                                            .stroke(Stroke::new(1.0_f32, palette.stroke))
                                            .corner_radius(CornerRadius::same(5))
                                            .inner_margin(Margin::same(2))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    if winui_seg_btn(
                                                        ui,
                                                        &palette,
                                                        self.manual_dns,
                                                        "手动设置",
                                                    ) {
                                                        if !self.manual_dns {
                                                            self.manual_dns = true;
                                                            self.editor_dirty = true;
                                                        }
                                                    }
                                                    if winui_seg_btn(
                                                        ui,
                                                        &palette,
                                                        !self.manual_dns,
                                                        "自动获取",
                                                    ) {
                                                        if self.manual_dns {
                                                            self.manual_dns = false;
                                                            self.editor_dirty = true;
                                                        }
                                                    }
                                                });
                                            });
                                    });
                                },
                            );
                        });

                        ui.add_space(10.0);
                        if self.manual_dns && !self.is_builtin_dhcp {
                            ui.label(
                                RichText::new("按优先级填写 IPv4 地址，多个地址用逗号分隔")
                                    .size(12.0)
                                    .color(palette.text_secondary),
                            );
                            ui.add_space(4.0);
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.dns_input)
                                        .font(egui::TextStyle::Monospace)
                                        .hint_text("223.5.5.5, 114.114.114.114")
                                        .desired_width(f32::INFINITY),
                                )
                                .changed()
                            {
                                self.editor_dirty = true;
                            }
                        } else {
                            ui.label(
                                RichText::new("DNS 将由当前网络自动分配。")
                                    .size(13.0)
                                    .color(palette.text_secondary),
                            );
                        }
                    });

                    // Card 3: P2 Optional Adapter Binding Card
                    if !self.is_builtin_dhcp {
                        ui.add_space(12.0);
                        settings_card(ui, &palette, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("绑定目标网卡")
                                        .size(15.0)
                                        .strong()
                                        .color(palette.text),
                                );
                                if !self.draft.bound_adapter_guid.trim().is_empty() {
                                    compact_badge(
                                        ui,
                                        "防误切保护",
                                        palette.accent_soft,
                                        palette.accent,
                                    );
                                }
                            });
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(
                                    "可选。绑定后在误选其他网卡时会强制弹窗警告；CLI 执行 --apply 时也会自动定位该网卡。",
                                )
                                .size(12.0)
                                .color(palette.text_secondary),
                            );
                            ui.add_space(8.0);

                            let cur_bound_guid = self.draft.bound_adapter_guid.clone();
                            let bound_label = if cur_bound_guid.trim().is_empty() {
                                "不绑定（适用于任意网卡）".to_string()
                            } else if let Some(found) = self
                                .adapters
                                .iter()
                                .find(|a| a.guid.eq_ignore_ascii_case(&cur_bound_guid))
                            {
                                found.display_label()
                            } else {
                                format!("已离线：{}", self.draft.bound_display_name())
                            };

                            egui::ComboBox::from_id_salt("winui_b_bind_adapter_combo")
                                .selected_text(bound_label)
                                .width((ui.available_width() - 4.0).max(200.0))
                                .show_ui(ui, |ui| {
                                    if ui
                                        .selectable_label(
                                            cur_bound_guid.trim().is_empty(),
                                            "不绑定（适用于任意网卡）",
                                        )
                                        .clicked()
                                        && !cur_bound_guid.trim().is_empty()
                                    {
                                        self.draft.bound_adapter_guid.clear();
                                        self.draft.bound_adapter_name.clear();
                                        self.editor_dirty = true;
                                    }
                                    let list = self.adapters.clone();
                                    for card in list {
                                        let is_sel =
                                            card.guid.eq_ignore_ascii_case(&cur_bound_guid);
                                        if ui
                                            .selectable_label(is_sel, card.display_label())
                                            .clicked()
                                            && !is_sel
                                        {
                                            self.draft.bound_adapter_guid = card.guid;
                                            self.draft.bound_adapter_name = card.name;
                                            self.editor_dirty = true;
                                        }
                                    }
                                });
                        });
                    }
                });
            });

        // 5. WinUI 3 Settings Dialog (Theme + 4 Checkboxes + CLI Helper Card)
        if self.show_settings {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.show_settings = false;
            }
            egui::Window::new("设置")
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .default_width(430.0)
                .max_width(430.0)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .frame(
                    Frame::new()
                        .fill(palette.card_solid)
                        .stroke(Stroke::new(1.0_f32, palette.stroke_strong))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(22)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("设置").size(18.0).strong().color(palette.text));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .button(RichText::new("完成").color(palette.accent))
                                .clicked()
                            {
                                self.show_settings = false;
                            }
                        });
                    });

                    ui.add_space(14.0);
                    ui.label(
                        RichText::new("应用主题")
                            .size(13.5)
                            .strong()
                            .color(palette.text),
                    );
                    ui.label(
                        RichText::new("跟随 Windows 11 深浅色外观、系统强调色与标准 Mica 材质")
                            .size(12.0)
                            .color(palette.text_secondary),
                    );
                    ui.add_space(8.0);

                    Frame::new()
                        .fill(palette.subtle_bg)
                        .stroke(Stroke::new(1.0_f32, palette.stroke))
                        .corner_radius(CornerRadius::same(5))
                        .inner_margin(Margin::same(2))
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
                                    if winui_seg_btn(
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
                    ui.separator();
                    ui.add_space(10.0);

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

                    if ui.checkbox(&mut self.prefs.ask_before, "切换配置前确认").changed() {
                        self.save_preferences();
                    }
                    if ui
                        .checkbox(&mut self.prefs.notify, "切换完成后发送托盘通知")
                        .changed()
                    {
                        self.save_preferences();
                    }
                    if ui
                        .checkbox(&mut self.prefs.remember, "记住上次选择的目标网卡")
                        .changed()
                    {
                        self.save_preferences();
                    }

                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(10.0);

                    // P2 CLI Silent Apply Helper Card
                    let example_name = if !self.is_builtin_dhcp && !self.draft.name.trim().is_empty()
                    {
                        self.draft.name.trim().to_string()
                    } else if let Some(first) = self.profiles.first() {
                        first.name.trim().to_string()
                    } else {
                        "DHCP".to_string()
                    };
                    let cli_cmd = format!("QuickIP.exe --apply \"{example_name}\"");

                    Frame::new()
                        .fill(palette.subtle_bg)
                        .stroke(Stroke::new(1.0_f32, palette.stroke))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("命令行静默切换 (CLI)")
                                        .size(12.5)
                                        .strong()
                                        .color(palette.text),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("复制命令")
                                                        .size(11.5)
                                                        .color(palette.accent),
                                                )
                                                .fill(Color32::TRANSPARENT)
                                                .stroke(Stroke::NONE),
                                            )
                                            .clicked()
                                        {
                                            ctx.copy_text(cli_cmd.clone());
                                            self.set_status("已复制 CLI 静默切换命令", false);
                                        }
                                    },
                                );
                            });
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(&cli_cmd)
                                    .monospace()
                                    .size(11.5)
                                    .color(palette.text),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(
                                    "可选参数：--adapter \"网卡名或GUID\" · --dns-only · --list · --help",
                                )
                                .size(11.0)
                                .color(palette.text_secondary),
                            );
                        });

                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("关闭窗口后将继续在系统托盘运行；右键托盘图标可退出程序。")
                            .size(11.5)
                            .color(palette.text_secondary),
                    );
                });
        }

        // 6. Apply Confirmation Modal (with mandatory adapter binding mismatch banner)
        if let Some(confirm) = self.pending_confirm.clone() {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.pending_confirm = None;
            }
            egui::Window::new(&confirm.title)
                .collapsible(false)
                .resizable(false)
                .default_width(420.0)
                .max_width(460.0)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    if let Some(warn) = &confirm.mismatch_warning {
                        Frame::new()
                            .fill(palette.warning_bg)
                            .stroke(Stroke::new(1.0_f32, palette.warning))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::same(10))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    RichText::new(warn)
                                        .size(12.5)
                                        .strong()
                                        .color(palette.warning),
                                );
                            });
                        ui.add_space(8.0);
                    }
                    ui.label(
                        RichText::new("即将写入以下配置：")
                            .size(12.5)
                            .color(palette.text_secondary),
                    );
                    ui.add_space(6.0);
                    Frame::new()
                        .fill(palette.subtle_bg)
                        .stroke(Stroke::new(1.0_f32, palette.stroke))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(&confirm.summary).monospace());
                        });
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        let confirm_label = if confirm.mismatch_warning.is_some() {
                            "仍要写入"
                        } else {
                            "确认写入"
                        };
                        let confirm_fill = if confirm.mismatch_warning.is_some() {
                            palette.warning
                        } else {
                            palette.accent
                        };
                        let confirm_fg = if confirm.mismatch_warning.is_some() {
                            if palette.dark {
                                Color32::from_rgb(20, 16, 0)
                            } else {
                                Color32::WHITE
                            }
                        } else {
                            palette.accent_text
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(confirm_label).color(confirm_fg).strong(),
                                )
                                .fill(confirm_fill),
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

        // 7. Standalone WinUI 3 Field Diagnostics Modal
        if let Some(dact) =
            show_diagnostics_modal(ctx, &palette, &mut self.diagnostics, self.snapshot.as_ref())
        {
            match dact {
                DiagnosticsAction::RunPing { target, count } => {
                    self.diagnostics.tab = DiagnosticsTab::Ping;
                    self.trigger_ping(ctx, target, count);
                }
                DiagnosticsAction::RefreshArp => {
                    self.trigger_arp_refresh(ctx);
                }
                DiagnosticsAction::RunScan { subnet } => {
                    self.trigger_subnet_scan(ctx, subnet);
                }
                DiagnosticsAction::CopyText { value, label } => {
                    ctx.copy_text(value);
                    self.set_status(label, false);
                }
                DiagnosticsAction::Close => {
                    self.diagnostics.open = false;
                }
            }
        }

        // 8. WinUI 3 Tray Flyout Viewport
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

/// WinUI 3 NavigationView-style profile row with 3px left accent pill indicator when selected.
fn winui_profile_item(
    ui: &mut egui::Ui,
    palette: &WinUiPalette,
    title: &str,
    detail: &str,
    selected: bool,
    active: bool,
    bound_badge: Option<&str>,
) -> bool {
    let fill = if selected {
        palette.subtle_hover
    } else {
        Color32::TRANSPARENT
    };
    let resp = Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin {
            left: 12,
            right: 10,
            top: 8,
            bottom: 8,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(title)
                        .size(13.0)
                        .strong()
                        .color(palette.text),
                );
                if active || bound_badge.is_some() {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if active {
                            compact_badge(ui, "生效", palette.success_bg, palette.success);
                        }
                        if let Some(bound) = bound_badge {
                            let short: String = bound.chars().take(6).collect();
                            let label = if bound.chars().count() > 6 {
                                format!("绑:{short}…")
                            } else {
                                format!("绑:{short}")
                            };
                            compact_badge(ui, &label, palette.accent_soft, palette.accent);
                        }
                    });
                }
            });
            ui.label(
                RichText::new(detail)
                    .monospace()
                    .size(11.5)
                    .color(palette.text_secondary),
            );
        })
        .response;

    if selected {
        let r = resp.rect;
        ui.painter().rect_filled(
            egui::Rect::from_min_max(
                pos2(r.left() + 1.0, r.top() + 9.0),
                pos2(r.left() + 4.0, r.bottom() - 9.0),
            ),
            2.0,
            palette.accent,
        );
    }

    resp.interact(Sense::click()).clicked()
}
