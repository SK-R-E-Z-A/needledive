//! Win32 helpers for the floating orb that eframe/egui does not expose directly:
//! a native right-click menu, work-area queries, off-screen parking for background
//! mode and taskbar visibility for the compact window.

use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
        MONITOR_DEFAULTTOPRIMARY,
    },
    UI::WindowsAndMessaging::{
        AppendMenuW, BringWindowToTop, CreatePopupMenu, DestroyMenu, FindWindowW, GetCursorPos,
        GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, IsIconic,
        PostMessageW, SetForegroundWindow, SetWindowLongPtrW, ShowWindow, SystemParametersInfoW,
        TrackPopupMenuEx, GWL_EXSTYLE, MF_SEPARATOR, MF_STRING, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN, SPI_GETWORKAREA, SW_HIDE, SW_RESTORE, SW_SHOW, SW_SHOWNOACTIVATE,
        TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_CLOSE, WM_NULL, WS_EX_APPWINDOW,
        WS_EX_TOOLWINDOW,
    },
};

pub const MENU_OPEN: u32 = 1;
pub const MENU_BACKGROUND: u32 = 2;
pub const MENU_CANCEL_RECORDING: u32 = 3;
pub const MENU_STOP_LISTENING: u32 = 4;
pub const MENU_START_WAKE: u32 = 5;
pub const MENU_QUIT: u32 = 6;

const WINDOW_TITLE: &str = "NeedleDive";

/// A rectangle in physical pixels, used for monitor work areas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PxRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The top-level window owned by this process. eframe does not re-export the raw window handle,
/// so the window is located by its title and verified by process id.
pub fn app_window() -> Option<HWND> {
    let title = wide(WINDOW_TITLE);
    let hwnd = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
    if hwnd.is_null() {
        return None;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    (pid == std::process::id()).then_some(hwnd)
}

pub fn exstyle(hwnd: HWND) -> u32 {
    unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 }
}

/// True when the window is already hidden from the taskbar and Alt+Tab.
pub fn is_tool_window(exstyle: u32) -> bool {
    exstyle & WS_EX_TOOLWINDOW != 0 && exstyle & WS_EX_APPWINDOW == 0
}

/// Marks the window as a tool window so the orb and the background worker leave the taskbar and
/// Alt+Tab. The window is hidden and re-shown so Explorer picks up the style change.
pub fn make_tool_window(hwnd: HWND, exstyle: u32) {
    let want = (exstyle | WS_EX_TOOLWINDOW) & !WS_EX_APPWINDOW;
    unsafe {
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, want as isize);
        ShowWindow(hwnd, SW_HIDE);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
}

/// Restores the normal taskbar/Alt+Tab entry used by the full window.
pub fn make_app_window(hwnd: HWND, exstyle: u32) {
    let want = (exstyle | WS_EX_APPWINDOW) & !WS_EX_TOOLWINDOW;
    if want == exstyle {
        return;
    }
    unsafe {
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, want as isize);
        ShowWindow(hwnd, SW_HIDE);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
}

/// Brings the main window to the foreground (restoring it first if minimized). Used after
/// returning from the orb or background mode, where the restored window could otherwise open
/// behind the window the user was just looking at.
pub fn bring_to_front(hwnd: HWND) {
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        } else {
            ShowWindow(hwnd, SW_SHOW);
        }
        BringWindowToTop(hwnd);
        SetForegroundWindow(hwnd);
    }
}

/// Asks the window to close the same way the title-bar X button does.
pub fn close_window(hwnd: HWND) {
    unsafe {
        PostMessageW(hwnd, WM_CLOSE, 0, 0);
    }
}

fn px_rect(rect: RECT) -> PxRect {
    PxRect {
        x: rect.left,
        y: rect.top,
        w: rect.right - rect.left,
        h: rect.bottom - rect.top,
    }
}

/// Outer window rectangle (including any frame) in physical pixels.
pub fn window_outer_rect(hwnd: HWND) -> Option<PxRect> {
    let mut rect: RECT = unsafe { std::mem::zeroed() };
    (unsafe { GetWindowRect(hwnd, &mut rect) } != 0).then(|| px_rect(rect))
}

/// Work area of the primary monitor (excludes the taskbar).
pub fn primary_work_area() -> Option<PxRect> {
    let mut rect: RECT = unsafe { std::mem::zeroed() };
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            &mut rect as *mut RECT as *mut core::ffi::c_void,
            0,
        )
    };
    (ok != 0).then(|| px_rect(rect))
}

/// Work area of the monitor currently hosting `hwnd` (or the primary monitor when unknown).
pub fn work_area_near_window(hwnd: Option<HWND>) -> Option<PxRect> {
    let monitor = unsafe {
        match hwnd {
            Some(hwnd) => MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST),
            None => MonitorFromWindow(std::ptr::null_mut(), MONITOR_DEFAULTTOPRIMARY),
        }
    };
    if monitor.is_null() {
        return None;
    }
    let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
        return None;
    }
    Some(px_rect(info.rcWork))
}

/// Off-screen top-left corner (physical pixels) used while the window is in background mode.
/// Keeping the window visible off-screen lets eframe keep running its update loop, unlike
/// hiding it with `ViewportCommand::Visible(false)`.
pub fn park_position() -> (i32, i32) {
    unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN) - 4000,
            GetSystemMetrics(SM_YVIRTUALSCREEN) - 4000,
        )
    }
}

/// Shows a native popup menu at the cursor and returns the chosen command id.
/// Entries with an empty label are rendered as separators.
pub fn popup_menu(entries: &[(u32, &str)]) -> Option<u32> {
    let hwnd = app_window();
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return None;
        }
        for (id, label) in entries {
            if label.is_empty() {
                AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            } else {
                let text = wide(label);
                AppendMenuW(menu, MF_STRING, *id as usize, text.as_ptr());
            }
        }
        let mut point = POINT { x: 0, y: 0 };
        GetCursorPos(&mut point);
        if let Some(hwnd) = hwnd {
            SetForegroundWindow(hwnd);
        }
        let command = TrackPopupMenuEx(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            point.x,
            point.y,
            hwnd.unwrap_or(std::ptr::null_mut()),
            std::ptr::null(),
        );
        DestroyMenu(menu);
        if let Some(hwnd) = hwnd {
            PostMessageW(hwnd, WM_NULL, 0, 0);
        }
        (command > 0).then_some(command as u32)
    }
}
