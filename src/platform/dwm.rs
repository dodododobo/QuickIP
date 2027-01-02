//! Windows 11 DWM System Backdrop Engine (Solid / Mica / Mica Alt / Acrylic / Liquid Glass).
//!
//! Resolves the 4 root causes that previously prevented DWM backdrops from showing in `eframe`:
//! 1. Explicitly disables `DwmEnableBlurBehindWindow` after setting `DWMWA_SYSTEMBACKDROP_TYPE`
//!    so `winit`'s default transparent-window blur-behind handle cannot block Windows 11 Mica/Acrylic.
//! 2. Extends the glass frame into the entire client area (`MARGINS { -1, -1, -1, -1 }`) and resets
//!    `DWMWA_CAPTION_COLOR` to `DWMWA_COLOR_DEFAULT (0xFFFF_FFFF)` so titlebar & client area fuse seamlessly.
//! 3. Verifies OS Build >= 22621 (Windows 11 22H2+) via `RtlGetVersion`, system `EnableTransparency`
//!    registry flag, and the actual `HRESULT` of `DwmSetWindowAttribute` before permitting translucent
//!    rendering — automatically falling back to high-contrast Solid with a clear diagnostic reason.
//! 4. Provides Popup Acrylic support for the borderless Tray Flyout viewport.

use crate::model::WindowMaterial;

/// Minimum Windows build that supports `DWMWA_SYSTEMBACKDROP_TYPE` (Windows 11 22H2).
pub const MIN_SYSTEM_BACKDROP_BUILD: u32 = 22621;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackdropReport {
    pub requested: WindowMaterial,
    pub applied: bool,
    pub os_build: u32,
    pub system_transparency_enabled: bool,
    pub backdrop_hr: i32,
    pub summary: String,
}

impl BackdropReport {
    pub fn solid(os_build: u32, system_transparency_enabled: bool) -> Self {
        Self {
            requested: WindowMaterial::Solid,
            applied: false,
            os_build,
            system_transparency_enabled,
            backdrop_hr: 0,
            summary: format!("DWMSBT_NONE (1) · Build {os_build} · 实色不透明模式"),
        }
    }

    pub fn fallback(
        requested: WindowMaterial,
        os_build: u32,
        system_transparency_enabled: bool,
        backdrop_hr: i32,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            requested,
            applied: false,
            os_build,
            system_transparency_enabled,
            backdrop_hr,
            summary: reason.into(),
        }
    }
}

/// Evaluates platform pre-checks before attempting translucent DWM backdrop composition.
pub fn evaluate_backdrop_eligibility(
    material: WindowMaterial,
    os_build: u32,
    system_transparency_enabled: bool,
) -> Result<(), String> {
    if material == WindowMaterial::Solid {
        return Err(format!("DWMSBT_NONE (1) · Build {os_build} · 实色不透明模式"));
    }
    if os_build < MIN_SYSTEM_BACKDROP_BUILD {
        return Err(format!(
            "当前系统 Build {os_build} 低于 Windows 11 22H2 ({MIN_SYSTEM_BACKDROP_BUILD})，已安全退回实色"
        ));
    }
    if !system_transparency_enabled {
        return Err(format!(
            "Build {os_build} · Windows 系统设置已关闭「透明效果」，已安全退回实色"
        ));
    }
    Ok(())
}

/// Applies the requested Win11 DWM backdrop (or clean Solid fallback) to the main `eframe` window.
pub fn apply_window_backdrop(
    frame: &eframe::Frame,
    dark: bool,
    material: WindowMaterial,
) -> BackdropReport {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use std::ffi::c_void;
        use windows::Win32::Foundation::HWND;

        let Ok(handle) = frame.window_handle() else {
            return BackdropReport::fallback(
                material,
                win::windows_build_number(),
                win::is_system_transparency_enabled(),
                -1,
                "无法获取窗口句柄，已退回实色",
            );
        };
        let RawWindowHandle::Win32(h) = handle.as_raw() else {
            return BackdropReport::fallback(
                material,
                win::windows_build_number(),
                win::is_system_transparency_enabled(),
                -1,
                "非 Win32 窗口句柄，已退回实色",
            );
        };
        let hwnd = HWND(h.hwnd.get() as *mut c_void);
        win::apply_backdrop_to_hwnd(hwnd, dark, material)
    }
    #[cfg(not(windows))]
    {
        let _ = (frame, dark);
        BackdropReport::fallback(
            material,
            0,
            false,
            0,
            "非 Windows 平台，使用 WinUI 3 实色表面",
        )
    }
}

/// Applies Windows 11 Popup Acrylic + rounded corners to the QuickIP Tray Flyout by window title.
pub fn apply_popup_acrylic_by_title(title: &str, dark: bool, enable_translucent: bool) -> bool {
    #[cfg(windows)]
    {
        win::apply_popup_acrylic_by_title(title, dark, enable_translucent)
    }
    #[cfg(not(windows))]
    {
        let _ = (title, dark, enable_translucent);
        false
    }
}

#[cfg(windows)]
pub mod win {
    use super::*;
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::sync::OnceLock;
    use windows::core::{PCSTR, PCWSTR};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{
        DwmEnableBlurBehindWindow, DwmExtendFrameIntoClientArea, DwmGetWindowAttribute,
        DwmSetWindowAttribute, DWMWINDOWATTRIBUTE, DWM_BB_ENABLE, DWM_BLURBEHIND,
    };
    use windows::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD,
        REG_VALUE_TYPE,
    };
    use windows::Win32::UI::Controls::MARGINS;
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;

    pub const DWMWA_USE_IMMERSIVE_DARK_MODE: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(20);
    pub const DWMWA_WINDOW_CORNER_PREFERENCE: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(33);
    pub const DWMWA_CAPTION_COLOR: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(35);
    pub const DWMWA_SYSTEMBACKDROP_TYPE: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(38);

    pub const DWMWA_COLOR_DEFAULT: u32 = 0xFFFF_FFFF;
    pub const DWMWCP_ROUND: i32 = 2;
    pub const DWMSBT_NONE: i32 = 1;
    pub const DWMSBT_TRANSIENTWINDOW: i32 = 3;

    #[repr(C)]
    struct OsVersionInfoW {
        dw_os_version_info_size: u32,
        dw_major_version: u32,
        dw_minor_version: u32,
        dw_build_number: u32,
        dw_platform_id: u32,
        sz_csd_version: [u16; 128],
    }

    type RtlGetVersionFn = unsafe extern "system" fn(*mut OsVersionInfoW) -> i32;

    /// Returns the real Windows OS build number via `ntdll!RtlGetVersion` (unspoofed by compat shims).
    pub fn windows_build_number() -> u32 {
        static BUILD: OnceLock<u32> = OnceLock::new();
        *BUILD.get_or_init(|| unsafe {
            let Ok(ntdll) = GetModuleHandleA(PCSTR(b"ntdll.dll\0".as_ptr())) else {
                return 0;
            };
            let Some(proc) = GetProcAddress(ntdll, PCSTR(b"RtlGetVersion\0".as_ptr())) else {
                return 0;
            };
            let func: RtlGetVersionFn = std::mem::transmute(proc);
            let mut info = OsVersionInfoW {
                dw_os_version_info_size: size_of::<OsVersionInfoW>() as u32,
                dw_major_version: 0,
                dw_minor_version: 0,
                dw_build_number: 0,
                dw_platform_id: 0,
                sz_csd_version: [0u16; 128],
            };
            if func(&mut info) == 0 {
                info.dw_build_number
            } else {
                0
            }
        })
    }

    /// Reads Windows Settings -> Personalization -> Colors -> Transparency effects (`EnableTransparency`).
    pub fn is_system_transparency_enabled() -> bool {
        let subkey: Vec<u16> =
            "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
        let val_name: Vec<u16> = "EnableTransparency"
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
                return true;
            }
            let mut val_type = REG_VALUE_TYPE::default();
            let mut data: u32 = 1;
            let mut len = size_of::<u32>() as u32;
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
            if ok && val_type == REG_DWORD {
                data != 0
            } else {
                true
            }
        }
    }

    fn set_dwm_i32(hwnd: HWND, attr: DWMWINDOWATTRIBUTE, value: i32) -> i32 {
        match unsafe {
            DwmSetWindowAttribute(
                hwnd,
                attr,
                (&value as *const i32).cast::<c_void>(),
                size_of::<i32>() as u32,
            )
        } {
            Ok(()) => 0,
            Err(e) => e.code().0,
        }
    }

    fn set_dwm_u32(hwnd: HWND, attr: DWMWINDOWATTRIBUTE, value: u32) -> i32 {
        match unsafe {
            DwmSetWindowAttribute(
                hwnd,
                attr,
                (&value as *const u32).cast::<c_void>(),
                size_of::<u32>() as u32,
            )
        } {
            Ok(()) => 0,
            Err(e) => e.code().0,
        }
    }

    pub fn read_dwm_backdrop_type(hwnd: HWND) -> Result<i32, i32> {
        let mut value: i32 = 0;
        match unsafe {
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                (&mut value as *mut i32).cast::<c_void>(),
                size_of::<i32>() as u32,
            )
        } {
            Ok(()) => Ok(value),
            Err(e) => Err(e.code().0),
        }
    }

    /// Clears `winit`'s default `DwmEnableBlurBehindWindow(TRUE)` so Windows 11
    /// `DWMWA_SYSTEMBACKDROP_TYPE` is never shadowed or blocked.
    fn disable_legacy_blur_behind(hwnd: HWND) {
        let bb = DWM_BLURBEHIND {
            dwFlags: DWM_BB_ENABLE,
            fEnable: false.into(),
            hRgnBlur: Default::default(),
            fTransitionOnMaximized: false.into(),
        };
        let _ = unsafe { DwmEnableBlurBehindWindow(hwnd, &bb) };
    }

    fn apply_solid_hwnd(hwnd: HWND, dark: bool) {
        disable_legacy_blur_behind(hwnd);
        let _ = set_dwm_i32(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_NONE);
        let margins = MARGINS {
            cxLeftWidth: 0,
            cxRightWidth: 0,
            cyTopHeight: 0,
            cyBottomHeight: 0,
        };
        let _ = unsafe { DwmExtendFrameIntoClientArea(hwnd, &margins) };
        let caption_color: u32 = if dark { 0x0020_2020 } else { 0x00F3_F3F3 };
        let _ = set_dwm_u32(hwnd, DWMWA_CAPTION_COLOR, caption_color);
    }

    pub fn apply_backdrop_to_hwnd(
        hwnd: HWND,
        dark: bool,
        material: WindowMaterial,
    ) -> BackdropReport {
        let build = windows_build_number();
        let transparency_on = is_system_transparency_enabled();

        // Always synchronize dark/light immersive titlebar & system menus + Win11 rounded corners.
        let _ = set_dwm_i32(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, i32::from(dark));
        let _ = set_dwm_i32(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND);

        if material == WindowMaterial::Solid {
            apply_solid_hwnd(hwnd, dark);
            return BackdropReport::solid(build, transparency_on);
        }

        if let Err(reason) = evaluate_backdrop_eligibility(material, build, transparency_on) {
            apply_solid_hwnd(hwnd, dark);
            return BackdropReport::fallback(material, build, transparency_on, 0, reason);
        }

        // 1. Extend DWM frame across the full client area.
        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        if let Err(err) = unsafe { DwmExtendFrameIntoClientArea(hwnd, &margins) } {
            let hr = err.code().0;
            apply_solid_hwnd(hwnd, dark);
            return BackdropReport::fallback(
                material,
                build,
                transparency_on,
                hr,
                format!("DwmExtendFrameIntoClientArea 失败 (0x{:08X})，已退回实色", hr as u32),
            );
        }

        // 2. Apply authoritative Windows 11 system backdrop attribute.
        let code = material.dwm_backdrop_code();
        let hr = set_dwm_i32(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, code);
        if hr < 0 {
            apply_solid_hwnd(hwnd, dark);
            return BackdropReport::fallback(
                material,
                build,
                transparency_on,
                hr,
                format!(
                    "DWMWA_SYSTEMBACKDROP_TYPE 设置失败 (0x{:08X})，已安全退回实色",
                    hr as u32
                ),
            );
        }

        // 3. CRITICAL: Disable legacy blur-behind injected by winit on transparent windows.
        disable_legacy_blur_behind(hwnd);

        // 4. Reset caption color to default so Windows 11 renders live Mica/Acrylic into the titlebar too.
        let _ = set_dwm_u32(hwnd, DWMWA_CAPTION_COLOR, DWMWA_COLOR_DEFAULT);

        let readback_note = match read_dwm_backdrop_type(hwnd) {
            Ok(actual) => format!("readback={actual}"),
            Err(err) => format!("readback=0x{:08X}", err as u32),
        };

        BackdropReport {
            requested: material,
            applied: true,
            os_build: build,
            system_transparency_enabled: transparency_on,
            backdrop_hr: hr,
            summary: format!(
                "{} · Build {build} · S_OK ({readback_note})",
                material.dwm_backdrop_name()
            ),
        }
    }

    pub fn apply_popup_acrylic_hwnd(hwnd: HWND, dark: bool, enable_translucent: bool) -> bool {
        let _ = set_dwm_i32(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, i32::from(dark));
        let _ = set_dwm_i32(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND);

        if !enable_translucent {
            disable_legacy_blur_behind(hwnd);
            let _ = set_dwm_i32(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_NONE);
            let zero = MARGINS {
                cxLeftWidth: 0,
                cxRightWidth: 0,
                cyTopHeight: 0,
                cyBottomHeight: 0,
            };
            let _ = unsafe { DwmExtendFrameIntoClientArea(hwnd, &zero) };
            return false;
        }

        let build = windows_build_number();
        let transparency_on = is_system_transparency_enabled();
        if evaluate_backdrop_eligibility(WindowMaterial::Acrylic, build, transparency_on).is_err() {
            return false;
        }

        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        if unsafe { DwmExtendFrameIntoClientArea(hwnd, &margins) }.is_err() {
            return false;
        }
        let hr = set_dwm_i32(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_TRANSIENTWINDOW);
        if hr < 0 {
            return false;
        }
        disable_legacy_blur_behind(hwnd);
        true
    }

    pub fn apply_popup_acrylic_by_title(
        title: &str,
        dark: bool,
        enable_translucent: bool,
    ) -> bool {
        let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        let Ok(hwnd) = (unsafe { FindWindowW(PCWSTR::null(), PCWSTR(wide.as_ptr())) }) else {
            return false;
        };
        if hwnd.0.is_null() {
            return false;
        }
        apply_popup_acrylic_hwnd(hwnd, dark, enable_translucent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_backdrop_eligibility_rules() {
        assert!(evaluate_backdrop_eligibility(WindowMaterial::Solid, 22631, true).is_err());
        assert!(evaluate_backdrop_eligibility(WindowMaterial::Mica, 22000, true).is_err());
        assert!(evaluate_backdrop_eligibility(WindowMaterial::Mica, 19045, true).is_err());
        assert!(evaluate_backdrop_eligibility(WindowMaterial::Mica, 22631, false).is_err());

        for mat in [
            WindowMaterial::Mica,
            WindowMaterial::MicaAlt,
            WindowMaterial::Acrylic,
            WindowMaterial::LiquidGlass,
        ] {
            assert!(evaluate_backdrop_eligibility(mat, 22621, true).is_ok());
            assert!(evaluate_backdrop_eligibility(mat, 26100, true).is_ok());
        }
    }

    #[cfg(windows)]
    #[test]
    fn test_real_win32_hwnd_dwm_backdrop_transitions() {
        use windows::core::PCWSTR;
        use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, CW_USEDEFAULT,
            WNDCLASSW, WS_OVERLAPPEDWINDOW,
        };

        unsafe extern "system" fn test_wndproc(
            hwnd: HWND,
            msg: u32,
            wparam: WPARAM,
            lparam: LPARAM,
        ) -> LRESULT {
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }

        let class_name: Vec<u16> = "QuickIPDwmTestWindowClass\0".encode_utf16().collect();
        let title: Vec<u16> = "QuickIP DWM Test\0".encode_utf16().collect();

        unsafe {
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            let wc = WNDCLASSW {
                lpfnWndProc: Some(test_wndproc),
                hInstance: hinst.into(),
                lpszClassName: PCWSTR(class_name.as_ptr()),
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);

            let hwnd = CreateWindowExW(
                Default::default(),
                PCWSTR(class_name.as_ptr()),
                PCWSTR(title.as_ptr()),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                320,
                200,
                None,
                None,
                hinst,
                None,
            )
            .expect("CreateWindowExW must succeed for DWM test");

            let build = win::windows_build_number();
            assert!(build >= 10000, "RtlGetVersion returned invalid build {build}");

            // Exercise all 5 materials in both light & dark modes without crashing
            for dark in [false, true] {
                for mat in WindowMaterial::ALL {
                    let report = win::apply_backdrop_to_hwnd(hwnd, dark, mat);
                    assert_eq!(report.requested, mat);
                    assert!(!report.summary.is_empty());
                    if mat == WindowMaterial::Solid {
                        assert!(!report.applied);
                    } else if report.applied {
                        // On Windows 11 22H2+ / Server 2025 with DWM active, readback must match requested code!
                        if let Ok(actual) = win::read_dwm_backdrop_type(hwnd) {
                            assert_eq!(actual, mat.dwm_backdrop_code());
                        }
                    }
                }
            }

            // Exercise Popup Acrylic toggle on the same HWND
            let _ = win::apply_popup_acrylic_hwnd(hwnd, true, true);
            assert!(!win::apply_popup_acrylic_hwnd(hwnd, true, false));

            let _ = DestroyWindow(hwnd);
        }
    }
}
