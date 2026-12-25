#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(dead_code)]

mod access;
mod app;
mod backdrop;
mod clock;
mod drop_target;
mod fonts;
mod gfx;
mod i18n;
mod migration;
mod monitors;
mod settings;
mod startup;
mod ui;
mod wallpaper;
mod winutil;

use app::App;
use std::cell::{Cell, UnsafeCell};
use std::ffi::c_void;
use std::mem::size_of;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM, ERROR_ALREADY_EXISTS,
};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, InvalidateRect, ScreenToClient, UpdateWindow, PAINTSTRUCT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcess, SetProcessWorkingSetSize};
use windows::Win32::UI::HiDpi::{
    GetDpiForSystem, GetDpiForWindow, SetProcessDpiAwarenessContext,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Shell::{
    DragAcceptFiles, DragFinish, DragQueryFileW, DragQueryPoint, Shell_NotifyIconW, HDROP,
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::*;

const WM_TRAY: u32 = WM_APP + 1;
const WM_REOPEN: u32 = WM_APP + 2;
const TIMER_ID: usize = 1;

fn trim_working_set() {
    unsafe {
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}
const CLASS_NAME: PCWSTR = w!("GlasspaperNativeWindow");

/// Ask Windows 11's theme manager to draw popup menus in dark mode for this
/// process. These uxtheme ordinals are optional; older Windows builds simply
/// keep the standard light menu.
fn enable_dark_popup_menus() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryW(lp_lib_file_name: *const u16) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, proc_name: *const u8) -> *mut c_void;
    }
    let dll: Vec<u16> = "uxtheme.dll".encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let module = LoadLibraryW(dll.as_ptr());
        if module.is_null() { return; }
        let set_mode = GetProcAddress(module, 135usize as *const u8);
        if !set_mode.is_null() {
            let set_preferred_app_mode: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(set_mode);
            let _ = set_preferred_app_mode(2); // ForceDark
        }
        let flush = GetProcAddress(module, 136usize as *const u8);
        if !flush.is_null() {
            let flush_menu_themes: unsafe extern "system" fn() = std::mem::transmute(flush);
            flush_menu_themes();
        }
    }
}

fn diagnostic_scale() -> Option<f32> {
    std::env::var("GLASSPAPER_UI_SCALE")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|v| (0.5..=4.0).contains(v))
}

/// Logical 96-DPI units per physical pixel scale for a window. The optional
/// GLASSPAPER_UI_SCALE override exists for layout diagnostics on 96-DPI
/// machines; normal launches always follow the window's real DPI.
pub(crate) fn ui_scale_for_window(hwnd: HWND) -> f32 {
    if let Some(scale) = diagnostic_scale() {
        return scale;
    }
    unsafe { (GetDpiForWindow(hwnd).max(96) as f32) / 96.0 }
}

fn initial_ui_scale() -> f32 {
    if let Some(scale) = diagnostic_scale() {
        return scale;
    }
    unsafe { (GetDpiForSystem().max(96) as f32) / 96.0 }
}

thread_local! {
    static UI: UnsafeCell<Option<ui::Ui>> = UnsafeCell::new(None);
    static UI_BUSY: Cell<bool> = Cell::new(false);
    static TRAY: Cell<Option<(isize, isize)>> = Cell::new(None);
}

fn wide_vec(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn icon_from_png(bytes: &[u8], size: i32) -> Option<HICON> {
    use windows::Win32::UI::WindowsAndMessaging::CreateIconFromResourceEx;
    unsafe {
        CreateIconFromResourceEx(bytes, true, 0x0003_0000, size, size, LR_DEFAULTCOLOR).ok()
    }
}

unsafe fn tray_icon(hinstance: HINSTANCE) -> Option<HICON> {
    icon_from_png(include_bytes!("../icons/32x32.png"), 32)
        .or_else(|| LoadIconW(Some(hinstance), IDI_APPLICATION).ok())
}

unsafe fn add_tray(hwnd: HWND, hicon: HICON) {
    let mut nid = NOTIFYICONDATAW::default();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY;
    nid.hIcon = hicon;
    let tip: Vec<u16> = "Glasspaper Native".encode_utf16().collect();
    for (i, c) in tip.iter().take(127).enumerate() {
        nid.szTip[i] = *c;
    }
    let _ = Shell_NotifyIconW(NIM_ADD, &nid);
    TRAY.with(|t| t.set(Some((hwnd.0 as isize, hicon.0 as isize))));
}

unsafe fn remove_tray() {
    let tray = TRAY.with(|t| t.take());
    if let Some((hwnd_raw, hicon_raw)) = tray {
        let hwnd = HWND(hwnd_raw as *mut c_void);
        let hicon = windows::Win32::UI::WindowsAndMessaging::HICON(hicon_raw as *mut c_void);
        let mut nid = NOTIFYICONDATAW::default();
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        let _ = DestroyIcon(hicon);
    }
}

fn show_settings(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = ShowWindow(hwnd, SW_RESTORE);
        let _ = SetForegroundWindow(hwnd);
        let _ = SetTimer(Some(hwnd), TIMER_ID, 1000, None);
        with_ui(|ui| {
            ui.hwnd = hwnd;
            ui.on_show();
        });
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

pub(crate) fn hide_to_tray(hwnd: HWND) {
    unsafe {
        let _ = KillTimer(Some(hwnd), TIMER_ID);
        let _ = ShowWindow(hwnd, SW_HIDE);
        with_ui(|ui| ui.on_hide());
        // Hand the settings-window pages back to Windows shortly after hiding.
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(450));
            trim_working_set();
        });
    }
}

pub(crate) fn toggle_maximize(hwnd: HWND) {
    unsafe {
        if IsZoomed(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        } else {
            let _ = ShowWindow(hwnd, SW_MAXIMIZE);
        }
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

unsafe fn show_tray_menu(hwnd: HWND) {
    let Ok(menu) = CreatePopupMenu() else { return };
    let _ = AppendMenuW(menu, MF_STRING, 1, w!("Open Glasspaper"));
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    let _ = AppendMenuW(menu, MF_STRING, 2, w!("Quit Glasspaper Native"));
    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenuEx(menu, (TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_LEFTALIGN).0, pt.x, pt.y, hwnd, None);
    let _ = DestroyMenu(menu);
    let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
    match cmd.0 {
        1 => show_settings(hwnd),
        2 => quit_app(hwnd),
        _ => {}
    }
}

fn quit_app(hwnd: HWND) {
    unsafe {
        remove_tray();
        with_ui(|ui| ui.shutdown());
        let _ = KillTimer(Some(hwnd), TIMER_ID);
        let _ = DestroyWindow(hwnd);
        PostQuitMessage(0);
    }
}

fn lparam_xy(lparam: LPARAM) -> (i32, i32) {
    let v = lparam.0 as i64;
    ((v & 0xffff) as u16 as i16 as i32, ((v >> 16) & 0xffff) as u16 as i16 as i32)
}

fn with_ui<R>(f: impl FnOnce(&mut ui::Ui) -> R) -> Option<R> {
    // Win32 can dispatch messages re-entrantly (SetForegroundWindow, dialogs,
    // DWM callbacks). Never borrow the UI twice; the outer call repaints later.
    if UI_BUSY.with(|b| b.get()) {
        return None;
    }
    UI_BUSY.with(|b| b.set(true));
    let res = UI.with(|u| unsafe { (*u.get()).as_mut().map(f) });
    UI_BUSY.with(|b| b.set(false));
    res
}

/// Read-only access for MSAA/UI Automation callbacks. Returns None while the
/// UI is already mutably borrowed (for example during a repaint).
pub(crate) fn with_ui_ref<R>(f: impl FnOnce(&ui::Ui) -> R) -> Option<R> {
    if UI_BUSY.with(|b| b.get()) {
        return None;
    }
    UI_BUSY.with(|b| b.set(true));
    let res = UI.with(|u| unsafe { (*u.get()).as_ref().map(f) });
    UI_BUSY.with(|b| b.set(false));
    res
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_GETOBJECT {
        if let Some(result) = access::handle_wm_getobject(wparam, lparam) {
            return result;
        }
    }
    match msg {
        WM_NCCALCSIZE => LRESULT(0),
        WM_NCHITTEST => {
            let (sx, sy) = lparam_xy(lparam);
            let mut pt = POINT { x: sx, y: sy };
            let _ = ScreenToClient(hwnd, &mut pt);
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            if !IsZoomed(hwnd).as_bool() && !IsIconic(hwnd).as_bool() {
                let t = (7.0 * with_ui(|u| u.dpi_scale()).unwrap_or(1.0)).round() as i32;
                let left = pt.x < t;
                let right = pt.x >= rc.right - t;
                let top = pt.y < t;
                let bottom = pt.y >= rc.bottom - t;
                let hit = match (left, right, top, bottom) {
                    (true, _, true, _) => HTTOPLEFT,
                    (_, true, true, _) => HTTOPRIGHT,
                    (true, _, _, true) => HTBOTTOMLEFT,
                    (_, true, _, true) => HTBOTTOMRIGHT,
                    (true, _, _, _) => HTLEFT,
                    (_, true, _, _) => HTRIGHT,
                    (_, _, true, _) => HTTOP,
                    (_, _, _, true) => HTBOTTOM,
                    _ => HTCLIENT,
                };
                if hit != HTCLIENT {
                    return LRESULT(hit as isize);
                }
            }
            LRESULT(HTCLIENT as isize)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_SIZE => {
            if wparam.0 != SIZE_MINIMIZED as usize {
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                with_ui(|u| u.on_resize(rc.right - rc.left, rc.bottom - rc.top));
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let suggested = &*(lparam.0 as *const RECT);
            with_ui(|u| u.refresh_dpi(hwnd));
            let _ = SetWindowPos(
                hwnd,
                None,
                suggested.left,
                suggested.top,
                suggested.right - suggested.left,
                suggested.bottom - suggested.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            // Recompute the new client size immediately at the new scale.
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            with_ui(|u| u.on_resize(rc.right - rc.left, rc.bottom - rc.top));
            let _ = InvalidateRect(Some(hwnd), None, false);
            LRESULT(0)
        }
        WM_GETMINMAXINFO => {
            let mmi = &mut *(lparam.0 as *mut MINMAXINFO);
            let scale = ui_scale_for_window(hwnd);
            mmi.ptMinTrackSize.x = (1040.0 * scale).round() as i32;
            mmi.ptMinTrackSize.y = (700.0 * scale).round() as i32;
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let _ = BeginPaint(hwnd, &mut ps);
            with_ui(|u| u.render(hwnd));
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_ID {
                with_ui(|u| u.on_timer(hwnd));
            }
            LRESULT(0)
        }
        _ if msg == WM_REOPEN => {
            show_settings(hwnd);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let (x, y) = lparam_xy(lparam);
            with_ui(|u| u.on_mouse_move(hwnd, x as f32, y as f32));
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = lparam_xy(lparam);
            with_ui(|u| u.on_lbutton_down(hwnd, x as f32, y as f32));
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = lparam_xy(lparam);
            with_ui(|u| u.on_lbutton_up(hwnd, x as f32, y as f32));
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            let (x, y) = lparam_xy(lparam);
            let drag = with_ui(|u| u.in_drag_region(x as f32, y as f32)).unwrap_or(false);
            if drag {
                toggle_maximize(hwnd);
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xffff) as u16 as i16 as i32;
            with_ui(|u| u.on_wheel(hwnd, delta as f32 / 120.0));
            LRESULT(0)
        }
        WM_CHAR => {
            let ch = wparam.0 as u32;
            with_ui(|u| u.on_char(hwnd, ch));
            LRESULT(0)
        }
        WM_KEYDOWN => {
            with_ui(|u| u.on_keydown(hwnd, wparam.0 as u32));
            LRESULT(0)
        }
        WM_SETCURSOR => {
            if (lparam.0 & 0xffff) as u32 == HTCLIENT as u32 {
                with_ui(|u| u.apply_cursor()).unwrap_or(false);
                return LRESULT(1);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_DROPFILES => {
            let hdrop = HDROP(wparam.0 as *mut c_void);
            let mut pt = POINT::default();
            let _ = DragQueryPoint(hdrop, &mut pt);
            let len = DragQueryFileW(hdrop, 0, None);
            if len > 0 {
                let mut buf = vec![0u16; len as usize + 1];
                DragQueryFileW(hdrop, 0, Some(&mut buf));
                let path = String::from_utf16_lossy(&buf[..len as usize]);
                with_ui(|u| u.on_drop_file(hwnd, pt.x as f32, pt.y as f32, &path));
            }
            DragFinish(hdrop);
            LRESULT(0)
        }
        WM_DISPLAYCHANGE | WM_DEVICECHANGE => {
            // Re-enumerate displays on real layout changes; unrelated device
            // broadcasts are ignored by the signature check inside the UI.
            with_ui(|u| u.on_display_change(hwnd));
            LRESULT(0)
        }
        WM_CLOSE => {
            hide_to_tray(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            drop_target::unregister(hwnd);
            remove_tray();
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ if msg == WM_TRAY => {
            let ev = (lparam.0 & 0xffff) as u32;
            match ev {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => show_settings(hwnd),
                WM_RBUTTONUP | WM_CONTEXTMENU => show_tray_menu(hwnd),
                _ => {}
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        enable_dark_popup_menus();
        // Single instance: bring the existing window forward instead.
        if let Ok(_mutex) = CreateMutexW(None, true, w!("Local\\GlasspaperNativeSingleInstance")) {
            if GetLastError() == ERROR_ALREADY_EXISTS {
                if let Ok(existing) = FindWindowW(CLASS_NAME, PCWSTR::null()) {
                    let _ = PostMessageW(Some(existing), WM_REOPEN, WPARAM(0), LPARAM(0));
                    return;
                }
            }
            // The raw HANDLE stays open for the process lifetime; the wrapper is not
            // an owning RAII handle, so letting it drop keeps the single-instance mutex.
            let _ = _mutex;
        }

        let autostart = std::env::args().any(|a| a == "--autostart");
        let (app, startup_problems) = App::load();
        for p in &startup_problems {
            eprintln!("Glasspaper Native: {p}");
        }
        let mut ui = ui::Ui::new(app);
        let problems = ui.startup_apply();
        for p in &problems {
            eprintln!("Glasspaper Native: {p}");
        }
        let hinstance: HINSTANCE = GetModuleHandleW(None).unwrap().into();
        let hicon = tray_icon(hinstance);

        let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: WNDCLASS_STYLES(0),
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: hicon.unwrap_or_default(),
            hCursor: cursor,
            hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH::default(),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: CLASS_NAME,
            hIconSm: hicon.unwrap_or_default(),
        };
        let _ = RegisterClassExW(&wc);

        // Centre a 1210x800 logical window on the primary monitor's work area.
        // The backing window is created in physical pixels for the current DPI,
        // so 125%, 150% and 200% displays preserve the same logical layout.
        let scale = initial_ui_scale();
        let mut work = RECT::default();
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut work as *mut RECT as *mut c_void), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        let w_px = (1210.0 * scale).round() as i32;
        let h_px = (800.0 * scale).round() as i32;
        let x = work.left + ((work.right - work.left - w_px) / 2).max(0);
        let y = work.top + ((work.bottom - work.top - h_px) / 2).max(0);

        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW | WS_EX_WINDOWEDGE,
            CLASS_NAME,
            w!("Glasspaper"),
            WS_POPUP | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU | (if autostart { WS_VISIBLE } else { WS_VISIBLE }),
            x,
            y,
            w_px,
            h_px,
            None,
            None,
            Some(hinstance),
            None,
        )
        .expect("create window");

        // Dark, natively rounded window chrome with no system border line.
        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const i32 as *const c_void, 4);
        let corners = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corners as *const _ as *const c_void, size_of::<i32>() as u32);
        let border = DWMWA_COLOR_NONE;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &border as *const u32 as *const c_void, 4);
        let _ = SetWindowLongPtrW(hwnd, GWL_STYLE, GetWindowLongPtrW(hwnd, GWL_STYLE) | WS_MINIMIZEBOX.0 as isize | WS_MAXIMIZEBOX.0 as isize);
        let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED | SWP_NOACTIVATE);
        let _ = DragAcceptFiles(hwnd, true);
        // Live drag-over highlight; WM_DROPFILES above stays as a fallback if
        // OLE registration is unavailable on a locked-down machine.
        let _drop_target = drop_target::register(hwnd);

        if let Some(hi) = hicon {
            let _ = SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_BIG as usize)), Some(LPARAM(hi.0 as isize)));
            let _ = SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_SMALL as usize)), Some(LPARAM(hi.0 as isize)));
        }
        add_tray(hwnd, hicon.unwrap_or_default());

        UI.with(|u| { *u.get() = Some(ui); });
        with_ui(|u| u.refresh_dpi(hwnd));

        if autostart {
            let _ = ShowWindow(hwnd, SW_HIDE);
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(1200));
                trim_working_set();
            });
        } else {
            show_settings(hwnd);
        }
        let _ = UpdateWindow(hwnd);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        remove_tray();
        with_ui(|ui| ui.shutdown());
    }
}
