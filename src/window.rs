use std::ffi::c_void;
use std::mem::size_of;

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowLongW, GetWindowRect, IsHungAppWindow, IsIconic,
    IsWindowVisible, IsZoomed, SetWindowPos, ShowWindow, GWL_STYLE, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOZORDER, SW_MAXIMIZE, SW_RESTORE, WS_CHILD, WS_MAXIMIZEBOX, WS_THICKFRAME,
};

use crate::layout::{calculate_target_rect, Action, GapConfig, Rect};

const IGNORED_CLASSES: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Windows.UI.Core.CoreWindow",
];

/// Executes the given tiling `action` on the current foreground window.
pub fn apply_action(action: Action, gap: GapConfig) {
    // 1. Get and validate target foreground window
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() || !is_manageable_window(hwnd, action) {
        return;
    }

    // 2. Handle maximize or restore from maximized state before positioning
    if action == Action::Maximize {
        unsafe {
            let _ = ShowWindow(hwnd, SW_MAXIMIZE);
        }
        return;
    }

    // 3a. Resolve the monitor BEFORE restoring: a maximized window's restore rect
    //     may live on a different monitor (e.g. after Win+Shift+Arrow), and we want
    //     to tile on the monitor the user is currently looking at.
    let Some(work_area) = get_monitor_work_area(hwnd) else {
        return;
    };

    if unsafe { IsZoomed(hwnd) }.as_bool() {
        unsafe {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
    }

    // 3b. Get current window dimensions (after restore)
    let Some((win_rect, frame_rect)) = get_window_and_frame_rects(hwnd) else {
        return;
    };

    let current_visual_size = (
        frame_rect.right - frame_rect.left,
        frame_rect.bottom - frame_rect.top,
    );

    // 4. Calculate target visual rectangle
    let Some(target) = calculate_target_rect(work_area, gap, action, current_visual_size) else {
        return;
    };

    // 5. Compensate for DWM invisible borders and apply via SetWindowPos
    let border_left = frame_rect.left - win_rect.left;
    let border_top = frame_rect.top - win_rect.top;
    let border_right = win_rect.right - frame_rect.right;
    let border_bottom = win_rect.bottom - frame_rect.bottom;

    let adj_x = target.x - border_left;
    let adj_y = target.y - border_top;
    let adj_w = (target.width + border_left + border_right).max(1);
    let adj_h = (target.height + border_top + border_bottom).max(1);

    unsafe {
        let _ = SetWindowPos(
            hwnd,
            HWND::default(),
            adj_x,
            adj_y,
            adj_w,
            adj_h,
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

fn is_manageable_window(hwnd: HWND, action: Action) -> bool {
    if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
        return false;
    }

    if unsafe { IsIconic(hwnd) }.as_bool() || unsafe { IsHungAppWindow(hwnd) }.as_bool() {
        return false;
    }

    let mut class_buf = [0u16; 256];
    let len = unsafe { GetClassNameW(hwnd, &mut class_buf) };
    if len > 0 {
        let class_name = String::from_utf16_lossy(&class_buf[..len as usize]);
        if IGNORED_CLASSES.contains(&class_name.as_str()) {
            return false;
        }
    }

    let style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) };
    if (style & WS_CHILD.0 as i32) != 0 {
        return false;
    }

    match action {
        Action::Maximize => (style & WS_MAXIMIZEBOX.0 as i32) != 0,
        Action::Center => true,
        _ => (style & WS_THICKFRAME.0 as i32) != 0,
    }
}

fn get_monitor_work_area(hwnd: HWND) -> Option<Rect> {
    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    if monitor.is_invalid() {
        return None;
    }

    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };

    if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        return None;
    }

    let rc = info.rcWork;
    Some(Rect::from_ltrb(rc.left, rc.top, rc.right, rc.bottom))
}

fn get_window_and_frame_rects(hwnd: HWND) -> Option<(RECT, RECT)> {
    let mut win_rect = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut win_rect) }.is_err() {
        return None;
    }

    let mut frame_rect = RECT::default();
    let dwm_ok = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut frame_rect as *mut RECT).cast::<c_void>(),
            size_of::<RECT>() as u32,
        )
    }
    .is_ok();

    if dwm_ok {
        Some((win_rect, frame_rect))
    } else {
        Some((win_rect, win_rect))
    }
}
