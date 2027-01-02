//! Windows system integration: single-instance mutex, theme/accent query, OEM console decoding,
//! real-time IP interface change watcher, and logon scheduled task.

use crate::platform::TrayEvent;
use std::sync::mpsc::Sender;

pub struct SingleInstanceGuard {
    #[cfg(windows)]
    _handle: windows::Win32::Foundation::HANDLE,
}

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self._handle);
        }
    }
}

/// Attempts to acquire the single-instance mutex.
/// Returns `Some(guard)` if this is the primary instance, or `None` if another instance is already running
/// (in which case the existing instance is signaled to show its main window).
pub fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, LPARAM, WPARAM};
        use windows::Win32::System::Threading::CreateMutexW;
        use windows::Win32::UI::WindowsAndMessaging::{
            PostMessageW, RegisterWindowMessageW, HWND_BROADCAST,
        };

        let name: Vec<u16> = "Local\\QuickIP_v2_SingleInstance"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            let Ok(handle) = CreateMutexW(None, true, PCWSTR(name.as_ptr())) else {
                return None;
            };
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let msg_name: Vec<u16> = "QuickIP_v2_Activate_Instance"
                    .encode_utf16()
                    .chain(std::iter::once(0))
                    .collect();
                let msg = RegisterWindowMessageW(PCWSTR(msg_name.as_ptr()));
                if msg != 0 {
                    let _ = PostMessageW(HWND_BROADCAST, msg, WPARAM(0), LPARAM(0));
                }
                let _ = windows::Win32::Foundation::CloseHandle(handle);
                return None;
            }
            Some(SingleInstanceGuard { _handle: handle })
        }
    }
    #[cfg(not(windows))]
    {
        Some(SingleInstanceGuard {})
    }
}

/// Decodes Windows console stdout/stderr bytes using the active system OEM code page
/// (e.g. CP936/GBK on Simplified Chinese Windows, or UTF-8 when enabled), preventing garbled text.
#[allow(dead_code)]
pub fn decode_oem_bytes(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    #[cfg(windows)]
    {
        use windows::Win32::Globalization::{
            MultiByteToWideChar, CP_OEMCP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS,
        };
        unsafe {
            let needed = MultiByteToWideChar(
                CP_OEMCP,
                MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0),
                bytes,
                None,
            );
            if needed > 0 {
                let mut wide = vec![0u16; needed as usize];
                let written = MultiByteToWideChar(
                    CP_OEMCP,
                    MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0),
                    bytes,
                    Some(&mut wide),
                );
                if written > 0 {
                    return String::from_utf16_lossy(&wide[..written as usize]);
                }
            }
        }
    }
    String::from_utf8_lossy(bytes).into_owned()
}

pub fn is_system_dark_mode() -> bool {
    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::System::Registry::{
            RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
            REG_DWORD, REG_VALUE_TYPE,
        };
        let subkey: Vec<u16> =
            "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
        let val_name: Vec<u16> = "AppsUseLightTheme"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            let mut hkey = HKEY::default();
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                0,
                KEY_READ,
                &mut hkey,
            )
            .is_err()
            {
                return false;
            }
            let mut val_type = REG_VALUE_TYPE::default();
            let mut data: u32 = 1;
            let mut len = std::mem::size_of::<u32>() as u32;
            let ok = RegQueryValueExW(
                hkey,
                PCWSTR(val_name.as_ptr()),
                None,
                Some(&mut val_type),
                Some(&mut data as *mut u32 as *mut u8),
                Some(&mut len),
            )
            .is_ok();
            let _ = RegCloseKey(hkey);
            ok && val_type == REG_DWORD && data == 0
        }
    }
    #[cfg(not(windows))]
    {
        true
    }
}

/// Reads the Windows 11 system accent color `(r, g, b)` from `HKCU\Software\Microsoft\Windows\DWM\AccentColor`.
/// Returns `None` if unavailable, allowing fallback to official WinUI 3 blue (`#0067C0` / `#60CDFF`).
pub fn system_accent_rgb() -> Option<(u8, u8, u8)> {
    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::System::Registry::{
            RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
            REG_DWORD, REG_VALUE_TYPE,
        };
        let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\DWM"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let val_name: Vec<u16> = "AccentColor"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            let mut hkey = HKEY::default();
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                0,
                KEY_READ,
                &mut hkey,
            )
            .is_err()
            {
                return None;
            }
            let mut val_type = REG_VALUE_TYPE::default();
            let mut data: u32 = 0;
            let mut len = std::mem::size_of::<u32>() as u32;
            let ok = RegQueryValueExW(
                hkey,
                PCWSTR(val_name.as_ptr()),
                None,
                Some(&mut val_type),
                Some(&mut data as *mut u32 as *mut u8),
                Some(&mut len),
            )
            .is_ok();
            let _ = RegCloseKey(hkey);
            if ok && val_type == REG_DWORD && data != 0 {
                // DWM AccentColor is stored as 0xAABBGGRR
                let r = (data & 0xFF) as u8;
                let g = ((data >> 8) & 0xFF) as u8;
                let b = ((data >> 16) & 0xFF) as u8;
                return Some((r, g, b));
            }
            None
        }
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Real-time Windows network interface & IP address change watcher (cable plug/unplug, Wi-Fi switch).
pub struct NetworkChangeWatcher {
    #[cfg(windows)]
    _inner: win_watch::WatcherHandle,
}

impl NetworkChangeWatcher {
    pub fn start(event_tx: Sender<TrayEvent>, ctx: egui::Context) -> Self {
        #[cfg(windows)]
        {
            Self {
                _inner: win_watch::WatcherHandle::start(event_tx, ctx),
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (event_tx, ctx);
            Self {}
        }
    }
}

#[cfg(windows)]
mod win_watch {
    use super::*;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::thread;
    use std::time::Duration;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::NetworkManagement::IpHelper::{
        CancelMibChangeNotify2, NotifyIpInterfaceChange, NotifyUnicastIpAddressChange,
        MIB_IPINTERFACE_ROW, MIB_NOTIFICATION_TYPE, MIB_UNICASTIPADDRESS_ROW,
    };
    use windows::Win32::Networking::WinSock::AF_UNSPEC;

    struct CallbackState {
        dirty: Arc<AtomicBool>,
    }

    pub struct WatcherHandle {
        iface_handle: HANDLE,
        addr_handle: HANDLE,
        stop: Arc<AtomicBool>,
        cb_state_ptr: *mut CallbackState,
    }

    unsafe impl Send for WatcherHandle {}

    impl WatcherHandle {
        pub fn start(tx: Sender<TrayEvent>, ctx: egui::Context) -> Self {
            let dirty = Arc::new(AtomicBool::new(false));
            let stop = Arc::new(AtomicBool::new(false));

            let cb_box = Box::new(CallbackState {
                dirty: Arc::clone(&dirty),
            });
            let cb_state_ptr = Box::into_raw(cb_box);

            let mut iface_handle = HANDLE::default();
            let mut addr_handle = HANDLE::default();

            unsafe {
                let _ = NotifyIpInterfaceChange(
                    AF_UNSPEC,
                    Some(on_iface_change),
                    Some(cb_state_ptr as *const c_void),
                    false,
                    &mut iface_handle,
                );
                let _ = NotifyUnicastIpAddressChange(
                    AF_UNSPEC,
                    Some(on_addr_change),
                    Some(cb_state_ptr as *const c_void),
                    false,
                    &mut addr_handle,
                );
            }

            // Debounce thread: coalesce bursts of Windows IP notifications within 450ms
            let dirty_bg = Arc::clone(&dirty);
            let stop_bg = Arc::clone(&stop);
            thread::spawn(move || {
                while !stop_bg.load(Ordering::Relaxed) {
                    if dirty_bg.swap(false, Ordering::AcqRel) {
                        thread::sleep(Duration::from_millis(450));
                        dirty_bg.store(false, Ordering::Release);
                        let _ = tx.send(TrayEvent::RefreshAdapters);
                        ctx.request_repaint();
                    } else {
                        thread::sleep(Duration::from_millis(200));
                    }
                }
            });

            Self {
                iface_handle,
                addr_handle,
                stop,
                cb_state_ptr,
            }
        }
    }

    impl Drop for WatcherHandle {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            unsafe {
                if !self.iface_handle.is_invalid() {
                    let _ = CancelMibChangeNotify2(self.iface_handle);
                }
                if !self.addr_handle.is_invalid() {
                    let _ = CancelMibChangeNotify2(self.addr_handle);
                }
                if !self.cb_state_ptr.is_null() {
                    let _ = Box::from_raw(self.cb_state_ptr);
                }
            }
        }
    }

    unsafe extern "system" fn on_iface_change(
        callercontext: *const c_void,
        _row: *const MIB_IPINTERFACE_ROW,
        _notificationtype: MIB_NOTIFICATION_TYPE,
    ) {
        if !callercontext.is_null() {
            let st = &*(callercontext as *const CallbackState);
            st.dirty.store(true, Ordering::Release);
        }
    }

    unsafe extern "system" fn on_addr_change(
        callercontext: *const c_void,
        _row: *const MIB_UNICASTIPADDRESS_ROW,
        _notificationtype: MIB_NOTIFICATION_TYPE,
    ) {
        if !callercontext.is_null() {
            let st = &*(callercontext as *const CallbackState);
            st.dirty.store(true, Ordering::Release);
        }
    }
}

#[allow(dead_code)]
const TASK_NAME: &str = "QuickIP-AutoStart";

pub fn is_startup_task_enabled() -> Result<bool, String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;
        let output = Command::new("schtasks.exe")
            .args(["/Query", "/TN", TASK_NAME])
            .creation_flags(0x0800_0000)
            .output()
            .map_err(|e| format!("无法查询计划任务：{e}"))?;
        Ok(output.status.success())
    }
    #[cfg(not(windows))]
    {
        Ok(false)
    }
}

pub fn set_startup_task(enabled: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;
        if !enabled {
            let _ = Command::new("schtasks.exe")
                .args(["/Delete", "/TN", TASK_NAME, "/F"])
                .creation_flags(0x0800_0000)
                .output();
            return Ok(());
        }
        let exe = std::env::current_exe()
            .map_err(|e| format!("无法获取当前程序路径：{e}"))?;
        let cmd = format!("\"{}\" --tray", exe.display());
        let output = Command::new("schtasks.exe")
            .args([
                "/Create",
                "/TN",
                TASK_NAME,
                "/SC",
                "ONLOGON",
                "/RL",
                "HIGHEST",
                "/TR",
                &cmd,
                "/F",
            ])
            .creation_flags(0x0800_0000)
            .output()
            .map_err(|e| format!("创建开机自启计划任务失败：{e}"))?;
        if !output.status.success() {
            let err = decode_oem_bytes(&output.stderr).trim().to_string();
            return Err(format!("创建开机自启计划任务失败：{err}"));
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        Ok(())
    }
}

/// Attaches to the parent console process on Windows so CLI flags print output in GUI subsystem builds.
pub fn attach_parent_console() {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

/// Opens a native Win32 Open File dialog filtered to JSON files (`OFN_NOCHANGEDIR` keeps CWD intact).
pub fn pick_json_open_file() -> Option<std::path::PathBuf> {
    #[cfg(windows)]
    {
        use std::ffi::OsString;
        use std::os::windows::ffi::OsStringExt;
        use windows::core::{PCWSTR, PWSTR};
        use windows::Win32::UI::Controls::Dialogs::{
            GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST,
            OPENFILENAMEW,
        };

        let filter: Vec<u16> = "JSON 方案文件 (*.json)\0*.json\0所有文件 (*.*)\0*.*\0\0"
            .encode_utf16()
            .collect();
        let def_ext: Vec<u16> = "json\0".encode_utf16().collect();
        let title: Vec<u16> = "导入 QuickIP 网络方案\0".encode_utf16().collect();
        let mut file_buf = vec![0u16; 1024];

        let mut ofn = OPENFILENAMEW {
            lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
            lpstrFilter: PCWSTR(filter.as_ptr()),
            nFilterIndex: 1,
            lpstrFile: PWSTR(file_buf.as_mut_ptr()),
            nMaxFile: file_buf.len() as u32,
            lpstrTitle: PCWSTR(title.as_ptr()),
            lpstrDefExt: PCWSTR(def_ext.as_ptr()),
            Flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
            ..Default::default()
        };

        let ok = unsafe { GetOpenFileNameW(&mut ofn) }.as_bool();
        if !ok {
            return None;
        }
        let end = file_buf
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(file_buf.len());
        if end == 0 {
            return None;
        }
        Some(std::path::PathBuf::from(OsString::from_wide(
            &file_buf[..end],
        )))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Opens a native Win32 Save File dialog filtered to JSON files (`OFN_NOCHANGEDIR` keeps CWD intact).
pub fn pick_json_save_file(default_name: &str) -> Option<std::path::PathBuf> {
    #[cfg(windows)]
    {
        use std::ffi::OsString;
        use std::os::windows::ffi::OsStringExt;
        use windows::core::{PCWSTR, PWSTR};
        use windows::Win32::UI::Controls::Dialogs::{
            GetSaveFileNameW, OFN_EXPLORER, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT,
            OFN_PATHMUSTEXIST, OPENFILENAMEW,
        };

        let filter: Vec<u16> = "JSON 方案文件 (*.json)\0*.json\0所有文件 (*.*)\0*.*\0\0"
            .encode_utf16()
            .collect();
        let def_ext: Vec<u16> = "json\0".encode_utf16().collect();
        let title: Vec<u16> = "导出 QuickIP 网络方案\0".encode_utf16().collect();
        let mut file_buf = vec![0u16; 1024];
        for (i, ch) in default_name
            .encode_utf16()
            .take(file_buf.len().saturating_sub(1))
            .enumerate()
        {
            file_buf[i] = ch;
        }

        let mut ofn = OPENFILENAMEW {
            lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
            lpstrFilter: PCWSTR(filter.as_ptr()),
            nFilterIndex: 1,
            lpstrFile: PWSTR(file_buf.as_mut_ptr()),
            nMaxFile: file_buf.len() as u32,
            lpstrTitle: PCWSTR(title.as_ptr()),
            lpstrDefExt: PCWSTR(def_ext.as_ptr()),
            Flags: OFN_EXPLORER | OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
            ..Default::default()
        };

        let ok = unsafe { GetSaveFileNameW(&mut ofn) }.as_bool();
        if !ok {
            return None;
        }
        let end = file_buf
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(file_buf.len());
        if end == 0 {
            return None;
        }
        Some(std::path::PathBuf::from(OsString::from_wide(
            &file_buf[..end],
        )))
    }
    #[cfg(not(windows))]
    {
        let _ = default_name;
        None
    }
}

