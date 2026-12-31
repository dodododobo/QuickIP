pub mod dwm;
pub mod system;
pub mod tray;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayStatus {
    StaticIp,
    Dhcp,
    Disconnected,
    Error,
}

/// Physical screen coordinates (pixels) captured when clicking the tray icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrayAnchor {
    pub cursor_x: i32,
    pub cursor_y: i32,
    pub work_left: i32,
    pub work_top: i32,
    pub work_right: i32,
    pub work_bottom: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
pub enum TrayEvent {
    ToggleQuickPanel(Option<TrayAnchor>),
    ShowMainWindow,
    OpenSettings,
    RefreshAdapters,
    ExitApp,
}
