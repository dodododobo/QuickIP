//! Windows system integration: single-instance mutex, system theme query, and logon scheduled task.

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
        use windows::Win32::Foundation::{
            GetLastError, ERROR_ALREADY_EXISTS, LPARAM, WPARAM,
        };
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
            let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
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
