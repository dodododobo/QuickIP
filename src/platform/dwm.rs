//! Windows 11 native titlebar dark/light mode & Mica titlebar sync.

#[cfg(windows)]
pub fn apply_winui_mica(frame: &eframe::Frame, dark: bool) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::ffi::c_void;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};

    const DWMWA_USE_IMMERSIVE_DARK_MODE: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(20);
    const DWMWA_CAPTION_COLOR: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(35);

    let Ok(handle) = frame.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(h) = handle.as_raw() else {
        return;
    };
    let hwnd = HWND(h.hwnd.get() as *mut c_void);

    unsafe {
        let mode: i32 = if dark { 1 } else { 0 };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&mode as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );

        // Match native Windows 11 titlebar color seamlessly to WinUI 3 SolidBackgroundFillColorBase (#F3F3F3 light / #202020 dark)
        // DWMWA_CAPTION_COLOR expects COLORREF (0x00BBGGRR)
        let caption_color: u32 = if dark { 0x0020_2020 } else { 0x00F3_F3F3 };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR,
            (&caption_color as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
    }
}

#[cfg(not(windows))]
pub fn apply_winui_mica(_frame: &eframe::Frame, _dark: bool) {}
