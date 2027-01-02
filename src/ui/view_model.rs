//! MVVM ViewModel for QuickIP (WinUI 3 Architecture).
//!
//! Decouples application state, background worker orchestration, tray/network event pumping,
//! profile validation, and command dispatch from the NavigationView page views.

use crate::model::{ipv4, Address, Backup, NetConfig, Preferences, Storage, ThemeMode, WindowMaterial};
use crate::network::{
    apply_config, create_default_backend, AdapterInfo, AdapterSnapshot, ArpEntry, NetworkBackend,
    PingSummary, ScanResult,
};
use crate::platform::dwm::BackdropReport;
use crate::platform::system::{
    is_startup_task_enabled, is_system_dark_mode, pick_json_open_file, pick_json_save_file,
    set_startup_task, NetworkChangeWatcher,
};
use crate::platform::tray::TrayController;
use crate::platform::{TrayEvent, TrayStatus};
use crate::ui::quick_panel::{QuickPanelAction, QuickPanelState, TempIpMode};
use egui::ViewportCommand;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NavPage {
    #[default]
    Profiles,
    Adapter,
    Diagnostics,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InfoBarSeverity {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Debug, Clone)]
pub struct InfoBarState {
    pub severity: InfoBarSeverity,
    pub title: String,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DiagnosticsTab {
    #[default]
    Ping,
    Arp,
    Scan24,
}

#[derive(Debug, Clone)]
pub struct DiagnosticsState {
    pub tab: DiagnosticsTab,
    pub ping_target: String,
    pub ping_count: u32,
    pub ping_busy: bool,
    pub ping_result: Option<PingSummary>,
    pub ping_error: Option<String>,
    pub arp_filter: String,
    pub arp_current_only: bool,
    pub arp_busy: bool,
    pub arp_entries: Vec<ArpEntry>,
    pub arp_error: Option<String>,
    pub scan_subnet: String,
    pub scan_busy: bool,
    pub scan_result: Option<ScanResult>,
    pub scan_error: Option<String>,
}

impl Default for DiagnosticsState {
    fn default() -> Self {
        Self {
            tab: DiagnosticsTab::Ping,
            ping_target: String::new(),
            ping_count: 4,
            ping_busy: false,
            ping_result: None,
            ping_error: None,
            arp_filter: String::new(),
            arp_current_only: true,
            arp_busy: false,
            arp_entries: Vec::new(),
            arp_error: None,
            scan_subnet: String::new(),
            scan_busy: false,
            scan_result: None,
            scan_error: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PendingConfirm {
    pub title: String,
    pub summary: String,
    pub target: NetConfig,
    pub dns_only: bool,
    pub mismatch_warning: Option<String>,
}

pub enum WorkerMessage {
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

pub struct QuickIpViewModel {
    pub storage: Storage,
    backend: Arc<dyn NetworkBackend>,
    tray: TrayController,
    _net_watcher: NetworkChangeWatcher,
    tray_rx: Receiver<TrayEvent>,
    worker_tx: Sender<WorkerMessage>,
    worker_rx: Receiver<WorkerMessage>,

    // NavigationView Shell State
    pub active_page: NavPage,
    pub nav_collapsed: bool,

    // Persistent Settings & Network Data
    pub prefs: Preferences,
    pub profiles: Vec<NetConfig>,
    pub adapters: Vec<AdapterInfo>,
    pub selected_guid: String,
    pub snapshot: Option<AdapterSnapshot>,

    // Profiles Page Editor State
    pub profile_search: String,
    pub selected_profile_idx: Option<usize>,
    pub is_builtin_dhcp: bool,
    pub draft: NetConfig,
    pub editor_dirty: bool,
    pub manual_dns: bool,
    pub dns_input: String,
    pub exp_ip: bool,
    pub exp_dns: bool,
    pub exp_cli: bool,

    // DWM Backdrop & Framebuffer Transparency State
    pub backdrop_report: BackdropReport,
    pub last_material: Option<WindowMaterial>,
    pub active_clear_color: [f32; 4],
    pub tray_hwnd_synced: bool,

    // Inline InfoBar & Dialogs & Tray Flyout
    pub info_bar: Option<InfoBarState>,
    pub pending_confirm: Option<PendingConfirm>,
    pub diagnostics: DiagnosticsState,
    pub quick_panel: QuickPanelState,
    pub file_dialog_open: bool,

    // Runtime & Lifecycle State
    pub busy: bool,
    pub busy_label: String,
    pub exit_pending: bool,
    pub startup_enabled: bool,
    pub startup_error: Option<String>,

    pub last_dark: Option<bool>,
    pub last_auto_refresh: Instant,
    pub allow_exit: bool,
    pub start_hidden_in_tray: bool,
    pub applied_initial_hide: bool,
}

impl QuickIpViewModel {
    pub fn new(ctx: &egui::Context, start_in_tray: bool) -> Self {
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
        let _net_watcher = NetworkChangeWatcher::start(tray_tx.clone(), ctx.clone());
        let tray = TrayController::start(tray_tx, ctx.clone());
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

        let initial_report = BackdropReport::solid(0, false);

        let mut vm = Self {
            storage,
            backend,
            tray,
            _net_watcher,
            tray_rx,
            worker_tx,
            worker_rx,
            active_page: NavPage::Profiles,
            nav_collapsed: false,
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
            exp_ip: true,
            exp_dns: true,
            exp_cli: true,
            backdrop_report: initial_report,
            last_material: None,
            active_clear_color: [0.0, 0.0, 0.0, 0.0],
            tray_hwnd_synced: false,
            info_bar: None,
            pending_confirm: None,
            diagnostics: DiagnosticsState::default(),
            quick_panel: QuickPanelState::default(),
            file_dialog_open: false,
            busy: false,
            busy_label: String::new(),
            exit_pending: false,
            startup_enabled,
            startup_error,
            last_dark: None,
            last_auto_refresh: Instant::now(),
            allow_exit: false,
            start_hidden_in_tray: start_in_tray,
            applied_initial_hide: false,
        };

        // Pre-select the first user profile if present for an immediately useful editor view
        if let Some((idx, first)) = vm
            .profiles
            .iter()
            .enumerate()
            .find(|(_, p)| !(p.dhcp && p.dns.is_empty() && p.name.trim() == "自动获取"))
            .map(|(i, p)| (i, p.clone()))
        {
            vm.load_into_editor(&first, Some(idx), false);
        }

        vm.trigger_refresh(ctx);
        vm
    }

    pub fn resolve_dark(&self) -> bool {
        match self.prefs.theme {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => is_system_dark_mode(),
        }
    }

    pub fn sync_tray_window_handle(&mut self, frame: &eframe::Frame) {
        if self.tray_hwnd_synced {
            return;
        }
        #[cfg(windows)]
        {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(handle) = frame.window_handle() {
                if let RawWindowHandle::Win32(h) = handle.as_raw() {
                    self.tray.set_main_hwnd(h.hwnd.get());
                    self.tray_hwnd_synced = true;
                }
            }
        }
        #[cfg(not(windows))]
        {
            let _ = frame;
            self.tray_hwnd_synced = true;
        }
    }

    pub fn sync_tray_busy(&self) {
        self.tray.set_busy(self.busy);
    }

    pub fn current_adapter(&self) -> Option<&AdapterInfo> {
        self.adapters
            .iter()
            .find(|a| a.guid.eq_ignore_ascii_case(&self.selected_guid))
    }

    pub fn has_backup_for_current(&self) -> bool {
        if self.selected_guid.is_empty() {
            return false;
        }
        let file = Storage::backup_filename(&self.selected_guid);
        matches!(self.storage.read::<Backup>(&file), Ok(Some(_)))
    }

    pub fn set_info(
        &mut self,
        severity: InfoBarSeverity,
        title: impl Into<String>,
        message: impl Into<String>,
    ) {
        self.info_bar = Some(InfoBarState {
            severity,
            title: title.into(),
            message: message.into(),
        });
    }

    pub fn clear_info(&mut self) {
        self.info_bar = None;
    }

    pub fn navigate_to(&mut self, ctx: &egui::Context, page: NavPage) {
        self.active_page = page;
        if page == NavPage::Diagnostics {
            self.prepare_diagnostics_defaults(ctx);
        }
    }

    pub fn select_adapter(&mut self, ctx: &egui::Context, guid: String) {
        if self.selected_guid.eq_ignore_ascii_case(&guid) {
            return;
        }
        self.selected_guid = guid;
        self.save_preferences();
        self.trigger_refresh(ctx);
    }

    pub fn load_into_editor(&mut self, cfg: &NetConfig, idx: Option<usize>, builtin: bool) {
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

    pub fn start_new_profile(&mut self) {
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
        self.exp_ip = true;
        self.exp_dns = true;
    }

    pub fn load_from_current_adapter(&mut self) {
        let Some(snap) = self.snapshot.clone() else {
            self.set_info(
                InfoBarSeverity::Warning,
                "尚未就绪",
                "尚未读取当前网卡状态，请先刷新。",
            );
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
        self.exp_ip = true;
        self.exp_dns = true;
        self.set_info(
            InfoBarSeverity::Info,
            "已从当前网卡载入",
            "保留了原方案名称与网卡绑定，修改后点击「保存方案」即可保存。",
        );
    }

    pub fn build_validated_draft(&mut self, dns_only: bool) -> Result<NetConfig, String> {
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
                self.set_info(InfoBarSeverity::Error, "配置校验失败", err.clone());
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
                self.set_info(InfoBarSeverity::Error, "配置校验失败", e.clone());
                Err(e)
            }
        }
    }

    pub fn save_current_draft(&mut self) {
        if self.draft.name.trim().is_empty() {
            self.set_info(InfoBarSeverity::Error, "无法保存", "请先填写方案名称。");
            return;
        }
        if let Ok(cfg) = self.build_validated_draft(false) {
            if let Some(idx) = self.selected_profile_idx {
                if idx < self.profiles.len() {
                    self.profiles[idx] = cfg.clone();
                }
            } else {
                self.profiles.push(cfg.clone());
                self.selected_profile_idx = Some(self.profiles.len() - 1);
            }
            self.editor_dirty = false;
            self.save_profiles();
            self.set_info(
                InfoBarSeverity::Success,
                "方案已保存",
                format!("已保存方案「{}」至 profiles.json。", cfg.name),
            );
        }
    }

    pub fn delete_selected_profile(&mut self) {
        if let Some(idx) = self.selected_profile_idx {
            if idx < self.profiles.len() {
                let removed = self.profiles.remove(idx);
                self.selected_profile_idx = None;
                self.editor_dirty = false;
                self.save_profiles();
                self.set_info(
                    InfoBarSeverity::Info,
                    "已删除方案",
                    format!("已删除方案「{}」。", removed.name),
                );
            }
        }
    }

    pub fn save_preferences(&mut self) {
        self.prefs.adapter_id = if self.prefs.remember {
            self.selected_guid.clone()
        } else {
            String::new()
        };
        if let Err(e) = self.storage.write(Storage::SETTINGS_FILE, &self.prefs) {
            self.set_info(InfoBarSeverity::Error, "保存偏好失败", e);
        }
    }

    pub fn save_profiles(&mut self) {
        if let Err(e) = self.storage.write(Storage::PROFILES_FILE, &self.profiles) {
            self.set_info(InfoBarSeverity::Error, "保存方案文件失败", e);
        }
    }

    pub fn toggle_startup(&mut self, enable: bool) {
        match set_startup_task(enable) {
            Ok(()) => {
                self.startup_enabled = enable;
                self.startup_error = None;
                self.set_info(
                    InfoBarSeverity::Success,
                    "开机自启已更新",
                    if enable {
                        "已创建管理员权限计划任务，下次登录将静默启动到系统托盘。"
                    } else {
                        "已取消开机自动启动任务。"
                    },
                );
            }
            Err(e) => {
                self.startup_error = Some(e.clone());
                self.set_info(InfoBarSeverity::Error, "计划任务设置失败", e);
            }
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

    pub fn trigger_refresh(&mut self, ctx: &egui::Context) {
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

    pub fn trigger_adapter_control<F>(&mut self, ctx: &egui::Context, label: &str, f: F)
    where
        F: FnOnce(&dyn NetworkBackend, &AdapterInfo) -> Result<String, String> + Send + 'static,
    {
        if self.busy {
            return;
        }
        let Some(adapter) = self.current_adapter().cloned() else {
            self.set_info(InfoBarSeverity::Warning, "未选择网卡", "请先选择目标网卡。");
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

    pub fn request_apply(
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
            self.set_info(InfoBarSeverity::Warning, "未选择网卡", "请先选择目标网卡。");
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
                    "此方案已绑定网卡「{}」，但当前选中的是「{}」。请确认是否仍要写入当前网卡！",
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

    pub fn confirm_pending_apply(&mut self, ctx: &egui::Context) {
        let Some(confirm) = self.pending_confirm.take() else {
            return;
        };
        if let Some(adapter) = self.current_adapter().cloned() {
            self.execute_apply(ctx, adapter, confirm.target, confirm.dns_only);
        }
    }

    pub fn execute_apply(
        &mut self,
        ctx: &egui::Context,
        adapter: AdapterInfo,
        target: NetConfig,
        dns_only: bool,
    ) {
        let Some(before) = self.snapshot.as_ref().map(|s| s.settings.clone()) else {
            self.set_info(
                InfoBarSeverity::Warning,
                "尚未就绪",
                "尚未读取当前网卡状态，请先刷新。",
            );
            return;
        };
        self.busy = true;
        self.busy_label = format!("正在写入「{}」…", adapter.name);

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

    pub fn trigger_restore_previous(&mut self, ctx: &egui::Context) {
        if self.busy || self.selected_guid.is_empty() {
            return;
        }
        let file = Storage::backup_filename(&self.selected_guid);
        match self.storage.read::<Backup>(&file) {
            Ok(Some(backup)) => {
                self.request_apply(ctx, backup.previous, backup.dns_only, false);
            }
            Ok(None) => self.set_info(
                InfoBarSeverity::Warning,
                "无可用备份",
                "当前网卡没有可恢复的历史备份。",
            ),
            Err(e) => self.set_info(InfoBarSeverity::Error, "读取备份失败", e),
        }
    }

    pub fn prepare_diagnostics_defaults(&mut self, ctx: &egui::Context) {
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

    pub fn trigger_ping(&mut self, ctx: &egui::Context, target: String, count: u32) {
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

    pub fn trigger_arp_refresh(&mut self, ctx: &egui::Context) {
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

    pub fn trigger_subnet_scan(&mut self, ctx: &egui::Context, subnet: String) {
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

    pub fn trigger_import_profiles(&mut self, ctx: &egui::Context) {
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

    pub fn trigger_export_profiles(&mut self, ctx: &egui::Context) {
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

    pub fn pump_messages(&mut self, ctx: &egui::Context) {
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
                        self.set_info(InfoBarSeverity::Error, "读取网卡失败", err);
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
                            let msg = format!("已成功应用方案「{label}」并通过回读校验。");
                            self.set_info(InfoBarSeverity::Success, "配置已生效", msg.clone());
                            if self.prefs.notify {
                                self.tray.notify("QuickIP", &msg, false);
                            }
                            self.trigger_refresh(ctx);
                        }
                        Ok(false) => {
                            self.set_info(
                                InfoBarSeverity::Info,
                                "无需更改",
                                "目标配置与当前网卡已一致。",
                            );
                        }
                        Err(e) => {
                            self.set_info(InfoBarSeverity::Error, "应用失败", e.clone());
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
                    self.busy_label.clear();
                    match result {
                        Ok(msg) => {
                            self.set_info(InfoBarSeverity::Success, "操作完成", msg);
                            self.trigger_refresh(ctx);
                        }
                        Err(e) => self.set_info(InfoBarSeverity::Error, "操作失败", e),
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
                            self.set_info(
                                InfoBarSeverity::Success,
                                "导入成功",
                                format!(
                                    "已导入 {} 个方案（新增 {added} / 更新 {updated}）。",
                                    added + updated
                                ),
                            );
                        }
                        Some(Err(e)) => self.set_info(InfoBarSeverity::Error, "导入失败", e),
                    }
                }
                WorkerMessage::ExportDone(outcome) => {
                    self.file_dialog_open = false;
                    match outcome {
                        None => {}
                        Some(Ok(path)) => {
                            self.set_info(
                                InfoBarSeverity::Success,
                                "导出成功",
                                format!("已导出所有方案至 {path}"),
                            );
                        }
                        Some(Err(e)) => self.set_info(InfoBarSeverity::Error, "导出失败", e),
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
                        self.quick_panel.dwm_synced = None;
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
                    self.active_page = NavPage::Settings;
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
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
                        self.set_info(
                            InfoBarSeverity::Info,
                            "正在安全退出",
                            "等待当前网络写入操作完成后自动退出…",
                        );
                    } else {
                        self.allow_exit = true;
                        self.tray.shutdown();
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                }
            }
        }
    }

    pub fn handle_quick_panel_action(
        &mut self,
        ctx: &egui::Context,
        action: QuickPanelAction,
        current_dark: bool,
    ) {
        match action {
            QuickPanelAction::SelectAdapter(guid) => self.select_adapter(ctx, guid),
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
            QuickPanelAction::RestorePrevious => self.trigger_restore_previous(ctx),
            QuickPanelAction::ShowMainWindow => {
                self.quick_panel.open = false;
                ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
            QuickPanelAction::OpenSettings => {
                self.quick_panel.open = false;
                self.active_page = NavPage::Settings;
                ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
            QuickPanelAction::CycleTheme => {
                self.prefs.theme = if current_dark {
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

    pub fn maybe_auto_refresh(&mut self, ctx: &egui::Context) {
        if self.last_auto_refresh.elapsed() >= Duration::from_secs(15) && !self.busy {
            self.last_auto_refresh = Instant::now();
            self.trigger_refresh(ctx);
        }
    }
}
