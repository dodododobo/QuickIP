//! Native Windows system tray icon via Shell_NotifyIconW with dynamic status colors,
//! single/double-click debouncing, monitor work-area anchor capture, and popup menu.

use crate::platform::{TrayEvent, TrayStatus};
use std::sync::mpsc::Sender;

pub struct TrayController {
    #[cfg(windows)]
    inner: win::WinTrayHandle,
}

impl TrayController {
    pub fn start(event_tx: Sender<TrayEvent>, ctx: egui::Context) -> Self {
        #[cfg(windows)]
        {
            Self {
                inner: win::WinTrayHandle::spawn(event_tx, ctx),
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (event_tx, ctx);
            Self {}
        }
    }

    pub fn set_main_hwnd(&self, hwnd: isize) {
        #[cfg(windows)]
        self.inner.set_main_hwnd(hwnd);
        #[cfg(not(windows))]
        {
            let _ = hwnd;
        }
    }

    pub fn set_busy(&self, busy: bool) {
        #[cfg(windows)]
        self.inner.set_busy(busy);
        #[cfg(not(windows))]
        {
            let _ = busy;
        }
    }

    pub fn update(&self, status: TrayStatus, tooltip: &str) {
        #[cfg(windows)]
        self.inner.update(status, tooltip);
        #[cfg(not(windows))]
        {
            let _ = (status, tooltip);
        }
    }

    pub fn notify(&self, title: &str, body: &str, is_error: bool) {
        #[cfg(windows)]
        self.inner.notify(title, body, is_error);
        #[cfg(not(windows))]
        {
            let _ = (title, body, is_error);
        }
    }

    pub fn shutdown(&self) {
        #[cfg(windows)]
        self.inner.shutdown();
    }
}

#[cfg(windows)]
mod win {
    use super::*;
    use crate::platform::TrayAnchor;
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        CreateBitmap, CreateDIBSection, DeleteObject, GetMonitorInfoW, MonitorFromPoint,
        BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, MONITORINFO,
        MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_ERROR, NIIF_INFO,
        NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, BringWindowToTop, CreateIconIndirect, CreatePopupMenu, CreateWindowExW,
        DefWindowProcW, DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos,
        GetMessageW, GetWindowLongPtrW, KillTimer, PostMessageW, PostQuitMessage, RegisterClassW,
        RegisterWindowMessageW, SetForegroundWindow, SetTimer, SetWindowLongPtrW, ShowWindowAsync,
        TrackPopupMenu, TranslateMessage, CW_USEDEFAULT, GWLP_USERDATA, HICON, ICONINFO,
        MF_SEPARATOR, MF_STRING, MSG, SW_RESTORE, SW_SHOW, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
        TPM_NONOTIFY, TPM_RETURNCMD, WM_APP, WM_COMMAND, WM_DESTROY, WM_LBUTTONDBLCLK,
        WM_LBUTTONUP, WM_NULL, WM_PAINT, WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_OVERLAPPEDWINDOW,
    };

    const WM_TRAY_CALLBACK: u32 = WM_APP + 41;
    const WM_TRAY_UPDATE: u32 = WM_APP + 42;
    const WM_TRAY_NOTIFY: u32 = WM_APP + 43;
    const WM_TRAY_SHUTDOWN: u32 = WM_APP + 44;

    const TIMER_SINGLE_CLICK: usize = 1;

    const CMD_OPEN_MAIN: usize = 1001;
    const CMD_OPEN_QUICK: usize = 1002;
    const CMD_REFRESH: usize = 1003;
    const CMD_SETTINGS: usize = 1004;
    const CMD_EXIT: usize = 1005;

    struct SharedTrayState {
        status: TrayStatus,
        tooltip: String,
        balloon_title: String,
        balloon_body: String,
        balloon_error: bool,
    }

    struct WindowContext {
        tx: Sender<TrayEvent>,
        egui_ctx: egui::Context,
        shared: Arc<Mutex<SharedTrayState>>,
        main_hwnd: Arc<AtomicIsize>,
        busy_flag: Arc<AtomicBool>,
        taskbar_created_msg: u32,
        activate_msg: u32,
        nid: NOTIFYICONDATAW,
        icon_static: HICON,
        icon_dhcp: HICON,
        icon_disconnected: HICON,
        icon_error: HICON,
        pending_anchor: Option<TrayAnchor>,
        after_double_click: bool,
    }

    pub struct WinTrayHandle {
        hwnd: Arc<Mutex<Option<isize>>>,
        shared: Arc<Mutex<SharedTrayState>>,
        main_hwnd: Arc<AtomicIsize>,
        busy_flag: Arc<AtomicBool>,
    }

    impl WinTrayHandle {
        pub fn spawn(tx: Sender<TrayEvent>, egui_ctx: egui::Context) -> Self {
            let shared = Arc::new(Mutex::new(SharedTrayState {
                status: TrayStatus::Disconnected,
                tooltip: "QuickIP".to_string(),
                balloon_title: String::new(),
                balloon_body: String::new(),
                balloon_error: false,
            }));
            let hwnd_holder = Arc::new(Mutex::new(None));
            let main_hwnd = Arc::new(AtomicIsize::new(0));
            let busy_flag = Arc::new(AtomicBool::new(false));

            let shared_bg = Arc::clone(&shared);
            let hwnd_bg = Arc::clone(&hwnd_holder);
            let main_hwnd_bg = Arc::clone(&main_hwnd);
            let busy_flag_bg = Arc::clone(&busy_flag);

            thread::spawn(move || unsafe {
                let hinstance = GetModuleHandleW(None).unwrap_or_default();
                let class_name = to_wide("QuickIPv2TrayWindow");
                let wc = WNDCLASSW {
                    lpfnWndProc: Some(wnd_proc),
                    hInstance: hinstance.into(),
                    lpszClassName: PCWSTR(class_name.as_ptr()),
                    ..Default::default()
                };
                RegisterClassW(&wc);

                let Ok(hwnd) = CreateWindowExW(
                    Default::default(),
                    PCWSTR(class_name.as_ptr()),
                    PCWSTR(class_name.as_ptr()),
                    WS_OVERLAPPEDWINDOW,
                    CW_USEDEFAULT,
                    CW_USEDEFAULT,
                    0,
                    0,
                    None,
                    None,
                    hinstance,
                    None,
                ) else {
                    return;
                };

                *hwnd_bg.lock().unwrap() = Some(hwnd.0 as isize);

                let taskbar_msg =
                    RegisterWindowMessageW(PCWSTR(to_wide("TaskbarCreated").as_ptr()));
                let activate_msg = RegisterWindowMessageW(PCWSTR(
                    to_wide("QuickIP_v2_Activate_Instance").as_ptr(),
                ));

                let icon_static = create_status_icon(
                    (0x5E, 0xE2, 0xFF),
                    (0x26, 0xBD, 0xF8),
                    (0x38, 0xBD, 0xF8),
                    (0x0A, 0x84, 0xFF),
                    (0x00, 0x58, 0xB8),
                );
                let icon_dhcp = create_status_icon(
                    (0x6E, 0xEE, 0x9C),
                    (0x34, 0xD3, 0x99),
                    (0x4A, 0xDE, 0x80),
                    (0x16, 0xA3, 0x4A),
                    (0x0B, 0x6E, 0x24),
                );
                let icon_disconnected = create_status_icon(
                    (0xFD, 0xE0, 0x47),
                    (0xFA, 0xCC, 0x15),
                    (0xFA, 0xCC, 0x15),
                    (0xEA, 0x8C, 0x00),
                    (0xA1, 0x52, 0x00),
                );
                let icon_error = create_status_icon(
                    (0xFD, 0xA4, 0xAF),
                    (0xFB, 0x71, 0x85),
                    (0xFB, 0x71, 0x85),
                    (0xDC, 0x26, 0x26),
                    (0x99, 0x1B, 0x1B),
                );

                let mut nid = NOTIFYICONDATAW {
                    cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: hwnd,
                    uID: 1,
                    uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                    uCallbackMessage: WM_TRAY_CALLBACK,
                    hIcon: icon_disconnected,
                    ..Default::default()
                };
                write_wide_buf(&mut nid.szTip, "QuickIP");
                let _ = Shell_NotifyIconW(NIM_ADD, &nid);

                let ctx_box = Box::new(WindowContext {
                    tx,
                    egui_ctx,
                    shared: shared_bg,
                    main_hwnd: main_hwnd_bg,
                    busy_flag: busy_flag_bg,
                    taskbar_created_msg: taskbar_msg,
                    activate_msg,
                    nid,
                    icon_static,
                    icon_dhcp,
                    icon_disconnected,
                    icon_error,
                    pending_anchor: None,
                    after_double_click: false,
                });
                let ctx_ptr = Box::into_raw(ctx_box);
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, ctx_ptr as isize);

                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).into() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                let boxed = Box::from_raw(ctx_ptr);
                let _ = Shell_NotifyIconW(NIM_DELETE, &boxed.nid);
                let _ = DestroyIcon(boxed.icon_static);
                let _ = DestroyIcon(boxed.icon_dhcp);
                let _ = DestroyIcon(boxed.icon_disconnected);
                let _ = DestroyIcon(boxed.icon_error);
            });

            Self {
                hwnd: hwnd_holder,
                shared,
                main_hwnd,
                busy_flag,
            }
        }

        pub fn set_main_hwnd(&self, hwnd: isize) {
            if hwnd != 0 {
                self.main_hwnd.store(hwnd, Ordering::Relaxed);
            }
        }

        pub fn set_busy(&self, busy: bool) {
            self.busy_flag.store(busy, Ordering::Relaxed);
        }

        pub fn update(&self, status: TrayStatus, tooltip: &str) {
            if let Ok(mut s) = self.shared.lock() {
                s.status = status;
                s.tooltip = tooltip.to_string();
            }
            if let Some(raw) = *self.hwnd.lock().unwrap() {
                unsafe {
                    let _ = PostMessageW(
                        HWND(raw as *mut std::ffi::c_void),
                        WM_TRAY_UPDATE,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            }
        }

        pub fn notify(&self, title: &str, body: &str, is_error: bool) {
            if let Ok(mut s) = self.shared.lock() {
                s.balloon_title = title.to_string();
                s.balloon_body = body.to_string();
                s.balloon_error = is_error;
            }
            if let Some(raw) = *self.hwnd.lock().unwrap() {
                unsafe {
                    let _ = PostMessageW(
                        HWND(raw as *mut std::ffi::c_void),
                        WM_TRAY_NOTIFY,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            }
        }

        pub fn shutdown(&self) {
            if let Some(raw) = *self.hwnd.lock().unwrap() {
                unsafe {
                    let _ = PostMessageW(
                        HWND(raw as *mut std::ffi::c_void),
                        WM_TRAY_SHUTDOWN,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            }
        }
    }

    unsafe fn wake_main_window(hwnd_raw: isize, reveal: bool) {
        if hwnd_raw == 0 {
            return;
        }
        let main_hwnd = HWND(hwnd_raw as *mut std::ffi::c_void);
        if reveal {
            let _ = ShowWindowAsync(main_hwnd, SW_SHOW);
            let _ = ShowWindowAsync(main_hwnd, SW_RESTORE);
            let _ = BringWindowToTop(main_hwnd);
            let _ = SetForegroundWindow(main_hwnd);
        }
        // Explicitly enqueue WM_PAINT so winit delivers WindowEvent::RedrawRequested
        // even while the main window is hidden (SW_HIDE suppresses synthetic WM_PAINT).
        let _ = PostMessageW(main_hwnd, WM_PAINT, WPARAM(0), LPARAM(0));
    }

    unsafe fn dispatch_menu_command(ctx: &mut WindowContext, cmd: usize) {
        let main_hwnd = ctx.main_hwnd.load(Ordering::Relaxed);
        match cmd {
            CMD_OPEN_MAIN => {
                let _ = ctx.tx.send(TrayEvent::ShowMainWindow);
                wake_main_window(main_hwnd, true);
                ctx.egui_ctx.request_repaint();
            }
            CMD_OPEN_QUICK => {
                let _ = ctx.tx.send(TrayEvent::ToggleQuickPanel(capture_anchor()));
                wake_main_window(main_hwnd, false);
                ctx.egui_ctx.request_repaint();
            }
            CMD_REFRESH => {
                let _ = ctx.tx.send(TrayEvent::RefreshAdapters);
                wake_main_window(main_hwnd, false);
                ctx.egui_ctx.request_repaint();
            }
            CMD_SETTINGS => {
                let _ = ctx.tx.send(TrayEvent::OpenSettings);
                wake_main_window(main_hwnd, true);
                ctx.egui_ctx.request_repaint();
            }
            CMD_EXIT => {
                if ctx.busy_flag.load(Ordering::Relaxed) {
                    let _ = ctx.tx.send(TrayEvent::ExitApp);
                    wake_main_window(main_hwnd, true);
                    ctx.egui_ctx.request_repaint();
                } else {
                    // Cleanly remove the tray icon and exit immediately so hidden windows never stall Exit.
                    let _ = Shell_NotifyIconW(NIM_DELETE, &ctx.nid);
                    let _ = DestroyIcon(ctx.icon_static);
                    let _ = DestroyIcon(ctx.icon_dhcp);
                    let _ = DestroyIcon(ctx.icon_disconnected);
                    let _ = DestroyIcon(ctx.icon_error);
                    std::process::exit(0);
                }
            }
            _ => {}
        }
    }

    unsafe fn capture_anchor() -> Option<TrayAnchor> {
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_err() {
            return None;
        }
        let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut mi).as_bool() {
            Some(TrayAnchor {
                cursor_x: pt.x,
                cursor_y: pt.y,
                work_left: mi.rcWork.left,
                work_top: mi.rcWork.top,
                work_right: mi.rcWork.right,
                work_bottom: mi.rcWork.bottom,
            })
        } else {
            None
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WindowContext;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let ctx = &mut *ptr;

        if msg == ctx.taskbar_created_msg && msg != 0 {
            let _ = Shell_NotifyIconW(NIM_ADD, &ctx.nid);
            return LRESULT(0);
        }
        if msg == ctx.activate_msg && msg != 0 {
            dispatch_menu_command(ctx, CMD_OPEN_MAIN);
            return LRESULT(0);
        }

        match msg {
            WM_TRAY_CALLBACK => {
                let mouse_msg = (lparam.0 & 0xFFFF) as u32;
                match mouse_msg {
                    WM_LBUTTONUP => {
                        if ctx.after_double_click {
                            ctx.after_double_click = false;
                        } else {
                            ctx.pending_anchor = capture_anchor();
                            let delay = GetDoubleClickTime().clamp(180, 420);
                            let _ = SetTimer(hwnd, TIMER_SINGLE_CLICK, delay, None);
                        }
                    }
                    WM_LBUTTONDBLCLK => {
                        let _ = KillTimer(hwnd, TIMER_SINGLE_CLICK);
                        ctx.after_double_click = true;
                        ctx.pending_anchor = None;
                        dispatch_menu_command(ctx, CMD_OPEN_MAIN);
                    }
                    WM_RBUTTONUP => {
                        let _ = KillTimer(hwnd, TIMER_SINGLE_CLICK);
                        let cmd = show_context_menu(hwnd);
                        if cmd != 0 {
                            dispatch_menu_command(ctx, cmd);
                        }
                    }
                    _ => {}
                }
                LRESULT(0)
            }
            WM_TIMER => {
                if wparam.0 == TIMER_SINGLE_CLICK {
                    let _ = KillTimer(hwnd, TIMER_SINGLE_CLICK);
                    let anchor = ctx.pending_anchor.take();
                    let main_hwnd = ctx.main_hwnd.load(Ordering::Relaxed);
                    let _ = ctx.tx.send(TrayEvent::ToggleQuickPanel(anchor));
                    wake_main_window(main_hwnd, false);
                    ctx.egui_ctx.request_repaint();
                }
                LRESULT(0)
            }
            WM_COMMAND => {
                let cmd = wparam.0 & 0xFFFF;
                dispatch_menu_command(ctx, cmd);
                LRESULT(0)
            }
            WM_TRAY_UPDATE => {
                if let Ok(s) = ctx.shared.lock() {
                    ctx.nid.hIcon = match s.status {
                        TrayStatus::StaticIp => ctx.icon_static,
                        TrayStatus::Dhcp => ctx.icon_dhcp,
                        TrayStatus::Disconnected => ctx.icon_disconnected,
                        TrayStatus::Error => ctx.icon_error,
                    };
                    ctx.nid.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE;
                    write_wide_buf(&mut ctx.nid.szTip, &s.tooltip);
                    let _ = Shell_NotifyIconW(NIM_MODIFY, &ctx.nid);
                }
                LRESULT(0)
            }
            WM_TRAY_NOTIFY => {
                if let Ok(s) = ctx.shared.lock() {
                    ctx.nid.uFlags = NIF_INFO;
                    ctx.nid.dwInfoFlags = if s.balloon_error { NIIF_ERROR } else { NIIF_INFO };
                    write_wide_buf(&mut ctx.nid.szInfoTitle, &s.balloon_title);
                    write_wide_buf(&mut ctx.nid.szInfo, &s.balloon_body);
                    let _ = Shell_NotifyIconW(NIM_MODIFY, &ctx.nid);
                }
                LRESULT(0)
            }
            WM_TRAY_SHUTDOWN => {
                let _ = KillTimer(hwnd, TIMER_SINGLE_CLICK);
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    unsafe fn show_context_menu(hwnd: HWND) -> usize {
        let Ok(menu) = CreatePopupMenu() else {
            return 0;
        };
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            CMD_OPEN_MAIN,
            PCWSTR(to_wide("打开 QuickIP 主窗口").as_ptr()),
        );
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            CMD_OPEN_QUICK,
            PCWSTR(to_wide("打开快捷面板").as_ptr()),
        );
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            CMD_REFRESH,
            PCWSTR(to_wide("刷新网卡状态").as_ptr()),
        );
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            CMD_SETTINGS,
            PCWSTR(to_wide("设置").as_ptr()),
        );
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            CMD_EXIT,
            PCWSTR(to_wide("退出 QuickIP").as_ptr()),
        );

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD | TPM_NONOTIFY,
            pt.x,
            pt.y,
            0,
            hwnd,
            None,
        )
        .0;
        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        if cmd > 0 { cmd as usize } else { 0 }
    }

    unsafe fn create_status_icon(
        upper_light: (u8, u8, u8),
        upper_dark: (u8, u8, u8),
        lower_start: (u8, u8, u8),
        lower_mid: (u8, u8, u8),
        lower_end: (u8, u8, u8),
    ) -> HICON {
        const SIZE: i32 = 32;
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: SIZE,
                biHeight: -SIZE,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let Ok(color_bmp) = CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
            return HICON::default();
        };

        if !bits.is_null() {
            let rgba = crate::ui::tokens::render_minimal_swap_wings_rgba(
                SIZE as usize,
                0.82,
                upper_light,
                upper_dark,
                lower_start,
                lower_mid,
                lower_end,
            );
            let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (SIZE * SIZE) as usize);
            for (dst, src) in pixels.iter_mut().zip(rgba.chunks_exact(4)) {
                let a = src[3] as u32;
                // Premultiply RGB by alpha for clean Windows 11 alpha-blended HICON edges on light/dark taskbars.
                let pr = (src[0] as u32 * a + 127) / 255;
                let pg = (src[1] as u32 * a + 127) / 255;
                let pb = (src[2] as u32 * a + 127) / 255;
                *dst = (a << 24) | (pr << 16) | (pg << 8) | pb;
            }
        }

        let mask_bmp: HBITMAP = CreateBitmap(SIZE, SIZE, 1, 1, None);
        let ii = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask_bmp,
            hbmColor: color_bmp,
        };
        let icon = CreateIconIndirect(&ii).unwrap_or_default();
        let _ = DeleteObject(color_bmp);
        let _ = DeleteObject(mask_bmp);
        icon
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn write_wide_buf(buf: &mut [u16], text: &str) {
        buf.fill(0);
        for (i, ch) in text
            .encode_utf16()
            .take(buf.len().saturating_sub(1))
            .enumerate()
        {
            buf[i] = ch;
        }
    }
}
