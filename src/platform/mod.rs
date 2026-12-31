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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayEvent {
    ToggleQuickPanel,
    ShowMainWindow,
    OpenSettings,
    RefreshAdapters,
    ExitApp,
}
