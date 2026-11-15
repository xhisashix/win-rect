#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod hotkey;
mod layout;
mod tray;
mod window;

use std::cell::RefCell;

use windows::core::w;
use windows::Win32::Foundation::{
    GetLastError, ERROR_ALREADY_EXISTS, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    GetWindowLongPtrW, MessageBoxW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW,
    SetWindowLongPtrW, TranslateMessage, GWLP_USERDATA, MB_ICONERROR, MB_ICONINFORMATION,
    MB_ICONWARNING, MB_OK, MESSAGEBOX_STYLE, MSG,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_COMMAND, WM_CONTEXTMENU, WM_DESTROY, WM_HOTKEY, WM_RBUTTONUP,
    WNDCLASSW,
};

use crate::config::{load_config, AppConfig};
use crate::hotkey::HotkeyManager;
use crate::tray::{
    open_config_in_editor, show_context_menu, TrayIcon, ID_TRAY_EXIT, ID_TRAY_OPEN_CONFIG,
    ID_TRAY_RELOAD, WM_TRAYICON,
};

struct AppState {
    config: RefCell<AppConfig>,
    hotkeys: RefCell<HotkeyManager>,
    tray: RefCell<TrayIcon>,
    taskbar_created_msg: u32,
}

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    // Single-instance guard: the named mutex lives for the whole process lifetime
    // and is released automatically by the OS when the process exits.
    let mutex_result =
        unsafe { CreateMutexW(None, false, w!("Local\\win-rect-single-instance")) };
    let _instance_mutex = match mutex_result {
        Ok(handle) => {
            if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
                show_info_dialog("win-rect is already running.");
                return;
            }
            handle
        }
        Err(err) => {
            show_error_dialog(&format!("Failed to create single-instance mutex: {err}"));
            return;
        }
    };

    let app_config = match load_config() {
        Ok(cfg) => cfg,
        Err(err) => {
            show_error_dialog(&err);
            return;
        }
    };

    let hmodule = unsafe { GetModuleHandleW(None) }.expect("Failed to get module handle");
    let hinstance = HINSTANCE(hmodule.0);
    let class_name = w!("WinRectMessageWindow");

    let wnd_class = WNDCLASSW {
        lpfnWndProc: Some(wnd_proc),
        hInstance: hinstance,
        lpszClassName: class_name,
        ..Default::default()
    };

    if unsafe { RegisterClassW(&wnd_class) } == 0 {
        show_error_dialog("Failed to register window class.");
        return;
    }

    let hwnd = match unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class_name,
            w!("win-rect"),
            WINDOW_STYLE::default(),
            0,
            0,
            0,
            0,
            None,
            None,
            hinstance,
            None,
        )
    } {
        Ok(hwnd) => hwnd,
        Err(err) => {
            show_error_dialog(&format!("Failed to create message window: {err}"));
            return;
        }
    };

    let mut hotkeys = HotkeyManager::new();
    let warnings = hotkeys.register_all(hwnd, &app_config.bindings);
    let tray = TrayIcon::new(hwnd);
    let taskbar_created_msg = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };

    let state = Box::new(AppState {
        config: RefCell::new(app_config),
        hotkeys: RefCell::new(hotkeys),
        tray: RefCell::new(tray),
        taskbar_created_msg,
    });
    let state_ptr = Box::into_raw(state);
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
    }

    if !warnings.is_empty() {
        show_warning_dialog(&warnings.join("\n"));
    }

    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, HWND::default(), 0, 0) }.0 > 0 {
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    // Reclaim AppState so TrayIcon::drop cleans up if WM_DESTROY did not already
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        drop(Box::from_raw(state_ptr));
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const AppState;
    if state_ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &*state_ptr;

    match msg {
        WM_HOTKEY => {
            let id = wparam.0 as i32;
            let action_and_gap = {
                let hotkeys = state.hotkeys.borrow();
                let config = state.config.borrow();
                hotkeys.resolve(id).map(|action| (action, config.gap))
            };
            if let Some((action, gap)) = action_and_gap {
                window::apply_action(action, gap);
            }
            LRESULT(0)
        }
        WM_TRAYICON => {
            let event = (lparam.0 as u32) & 0xFFFF;
            if event == WM_RBUTTONUP || event == WM_CONTEXTMENU {
                show_context_menu(hwnd);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let cmd = (wparam.0 as u32 & 0xFFFF) as u16;
            match cmd {
                ID_TRAY_RELOAD => match load_config() {
                    Ok(new_cfg) => {
                        let warnings = {
                            let mut hotkeys = state.hotkeys.borrow_mut();
                            let mut config = state.config.borrow_mut();
                            let warnings = hotkeys.register_all(hwnd, &new_cfg.bindings);
                            *config = new_cfg;
                            warnings
                        };
                        if !warnings.is_empty() {
                            show_warning_dialog(&warnings.join("\n"));
                        }
                    }
                    Err(err) => show_error_dialog(&err),
                },
                ID_TRAY_OPEN_CONFIG => {
                    let config_path = state.config.borrow().path.clone();
                    if let Some(ref path) = config_path {
                        open_config_in_editor(hwnd, path);
                    }
                }
                ID_TRAY_EXIT => {
                    let _ = DestroyWindow(hwnd);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            state.hotkeys.borrow_mut().unregister_all(hwnd);
            state.tray.borrow_mut().remove();
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ if state.taskbar_created_msg != 0 && msg == state.taskbar_created_msg => {
            state.tray.borrow_mut().readd();
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn show_warning_dialog(message: &str) {
    show_dialog(message, MB_ICONWARNING);
}

fn show_info_dialog(message: &str) {
    show_dialog(message, MB_ICONINFORMATION);
}

fn show_error_dialog(message: &str) {
    show_dialog(message, MB_ICONERROR);
}

fn show_dialog(message: &str, icon: MESSAGEBOX_STYLE) {
    let wide_msg: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        MessageBoxW(
            HWND::default(),
            windows::core::PCWSTR(wide_msg.as_ptr()),
            w!("win-rect"),
            MB_OK | icon,
        );
    }
}
