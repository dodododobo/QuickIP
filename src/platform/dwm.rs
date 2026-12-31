//! Windows 11 DWM Backdrop Engine (Solid / Mica / Mica Alt / Acrylic / Liquid Glass).
//!
//! Key Windows 11 DWM rules for translucent OpenGL (`eframe`/`egui_glow`) windows:
//! 1. Extend DWM frame into client area (`MARGINS { -1, -1, -1, -1 }`) so DWM composites
//!    behind the per-pixel alpha OpenGL swapchain.
//! 2. On Windows 11 22H2+, `DWMWA_SYSTEMBACKDROP_TYPE` (`38`) is the authoritative backdrop API:
//!    - `DWMSBT_NONE (1)` = Solid
//!    - `DWMSBT_MAINWINDOW (2)` = Mica
//!    - `DWMSBT_TRANSIENTWINDOW (3)` = Acrylic (also used as the live blur base for Liquid Glass)
//!    - `DWMSBT_TABBEDWINDOW (4)` = Mica Alt
//! 3. Do NOT mix `DWMSBT_NONE` with `SetWindowCompositionAttribute` on Windows 11, because
//!    `DWMSBT_NONE` disables backdrop composition. Only fall back to `SetWindowCompositionAttribute`
//!    if `DWMWA_SYSTEMBACKDROP_TYPE` fails (e.g. Windows 10).

use crate::model::{GlassConfig, WindowMaterial};

#[cfg(windows)]
mod win {
    use super::*;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::ffi::c_void;
    use windows::core::PCSTR;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{
        DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWINDOWATTRIBUTE,
    };
    use windows::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
    use windows::Win32::UI::Controls::MARGINS;

    const DWMWA_USE_IMMERSIVE_DARK_MODE: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(20);
    const DWMWA_WINDOW_CORNER_PREFERENCE: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(33);
    const DWMWA_BORDER_COLOR: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(34);
    const DWMWA_SYSTEMBACKDROP_TYPE: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(38);

    const DWMWCP_ROUND: i32 = 2;
    const DWMSBT_NONE: i32 = 1;
    const DWMSBT_MAINWINDOW: i32 = 2; // Mica
    const DWMSBT_TRANSIENTWINDOW: i32 = 3; // Acrylic
    const DWMSBT_TABBEDWINDOW: i32 = 4; // Mica Alt

    const WCA_ACCENT_POLICY: u32 = 19;
    const ACCENT_DISABLED: u32 = 0;
    const ACCENT_ENABLE_ACRYLICBLURBEHIND: u32 = 4;

    #[repr(C)]
    struct AccentPolicy {
        accent_state: u32,
        accent_flags: u32,
        gradient_color: u32, // 0xAABBGGRR
        animation_id: u32,
    }

    #[repr(C)]
    struct WindowCompositionAttribData {
        attrib: u32,
        pv_data: *mut c_void,
        cb_data: usize,
    }

    type SetWindowCompositionAttributeFn =
        unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> i32;

    fn extract_hwnd(frame: &eframe::Frame) -> Option<HWND> {
        let handle = frame.window_handle().ok()?;
        match handle.as_raw() {
            RawWindowHandle::Win32(h) => Some(HWND(h.hwnd.get() as *mut c_void)),
            _ => None,
        }
    }

    fn set_composition_accent(hwnd: HWND, state: u32, gradient_abgr: u32) {
        unsafe {
            let Ok(hmod) = GetModuleHandleA(PCSTR(b"user32.dll\0".as_ptr())) else {
                return;
            };
            let Some(proc) = GetProcAddress(hmod, PCSTR(b"SetWindowCompositionAttribute\0".as_ptr()))
            else {
                return;
            };
            let func: SetWindowCompositionAttributeFn = std::mem::transmute(proc);
            let mut policy = AccentPolicy {
                accent_state: state,
                accent_flags: 0,
                gradient_color: gradient_abgr,
                animation_id: 0,
            };
            let mut data = WindowCompositionAttribData {
                attrib: WCA_ACCENT_POLICY,
                pv_data: (&mut policy as *mut AccentPolicy).cast(),
                cb_data: std::mem::size_of::<AccentPolicy>(),
            };
            let _ = func(hwnd, &mut data);
        }
    }

    pub fn apply(
        frame: &eframe::Frame,
        dark: bool,
        material: WindowMaterial,
        glass: GlassConfig,
    ) {
        let Some(hwnd) = extract_hwnd(frame) else {
            return;
        };

        unsafe {
            // 1. Dark / Light immersive mode (affects Mica/Acrylic tint & system menus)
            let dark_val: i32 = if dark { 1 } else { 0 };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&dark_val as *const i32).cast(),
                std::mem::size_of::<i32>() as u32,
            );

            // 2. Native Windows 11 rounded corners + subtle border
            let corner: i32 = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&corner as *const i32).cast(),
                std::mem::size_of::<i32>() as u32,
            );

            let border_color: u32 = if material == WindowMaterial::LiquidGlass {
                if dark { 0x0060_4C3C } else { 0x00EA_DFD6 } // subtle glass rim (0x00BBGGRR)
            } else if dark {
                0x003E_322D
            } else {
                0x00E4_DDD6
            };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                (&border_color as *const u32).cast(),
                std::mem::size_of::<u32>() as u32,
            );

            // 3. Extend DWM glass sheet across entire client area
            let margins = if material == WindowMaterial::Solid {
                MARGINS {
                    cxLeftWidth: 0,
                    cxRightWidth: 0,
                    cyTopHeight: 0,
                    cyBottomHeight: 0,
                }
            } else {
                MARGINS {
                    cxLeftWidth: -1,
                    cxRightWidth: -1,
                    cyTopHeight: -1,
                    cyBottomHeight: -1,
                }
            };
            let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);

            // 4. Apply DWM System Backdrop (Win11 22H2+ native) with Win10 fallback
            match material {
                WindowMaterial::Solid => {
                    set_composition_accent(hwnd, ACCENT_DISABLED, 0);
                    let backdrop = DWMSBT_NONE;
                    let _ = DwmSetWindowAttribute(
                        hwnd,
                        DWMWA_SYSTEMBACKDROP_TYPE,
                        (&backdrop as *const i32).cast(),
                        std::mem::size_of::<i32>() as u32,
                    );
                }
                WindowMaterial::Mica => {
                    set_composition_accent(hwnd, ACCENT_DISABLED, 0);
                    let backdrop = DWMSBT_MAINWINDOW;
                    let _ = DwmSetWindowAttribute(
                        hwnd,
                        DWMWA_SYSTEMBACKDROP_TYPE,
                        (&backdrop as *const i32).cast(),
                        std::mem::size_of::<i32>() as u32,
                    );
                }
                WindowMaterial::MicaAlt => {
                    set_composition_accent(hwnd, ACCENT_DISABLED, 0);
                    let backdrop = DWMSBT_TABBEDWINDOW;
                    let _ = DwmSetWindowAttribute(
                        hwnd,
                        DWMWA_SYSTEMBACKDROP_TYPE,
                        (&backdrop as *const i32).cast(),
                        std::mem::size_of::<i32>() as u32,
                    );
                }
                WindowMaterial::Acrylic => {
                    set_composition_accent(hwnd, ACCENT_DISABLED, 0);
                    let backdrop = DWMSBT_TRANSIENTWINDOW;
                    let res = DwmSetWindowAttribute(
                        hwnd,
                        DWMWA_SYSTEMBACKDROP_TYPE,
                        (&backdrop as *const i32).cast(),
                        std::mem::size_of::<i32>() as u32,
                    );
                    if res.is_err() {
                        let abgr: u32 = if dark { 0x9920_1A16 } else { 0x99F8_F4F0 };
                        set_composition_accent(hwnd, ACCENT_ENABLE_ACRYLICBLURBEHIND, abgr);
                    }
                }
                WindowMaterial::LiquidGlass => {
                    // Use Windows 11 native Acrylic host blur (guaranteed real-time blur on 22H2/23H2/24H2)
                    // and layer our per-pixel adjustable liquid glass tint & specular rim in egui.
                    let backdrop = DWMSBT_TRANSIENTWINDOW;
                    let res = DwmSetWindowAttribute(
                        hwnd,
                        DWMWA_SYSTEMBACKDROP_TYPE,
                        (&backdrop as *const i32).cast(),
                        std::mem::size_of::<i32>() as u32,
                    );
                    if res.is_err() {
                        // Windows 10 fallback via SetWindowCompositionAttribute
                        let alpha = ((glass.tint_strength.clamp(0.08, 0.90)) * 180.0) as u32;
                        let (r, g, b): (u32, u32, u32) = if dark {
                            (18, 22, 30)
                        } else {
                            (244, 248, 255)
                        };
                        let abgr = (alpha << 24) | (b << 16) | (g << 8) | r;
                        set_composition_accent(hwnd, ACCENT_ENABLE_ACRYLICBLURBEHIND, abgr);
                    }
                }
            }
        }
    }
}

pub fn apply_window_material(
    frame: &eframe::Frame,
    dark: bool,
    material: WindowMaterial,
    glass: GlassConfig,
) {
    #[cfg(windows)]
    win::apply(frame, dark, material, glass);

    #[cfg(not(windows))]
    {
        let _ = (frame, dark, material, glass);
    }
}
