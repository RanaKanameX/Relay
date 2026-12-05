//! Windows 窗口外壳：无边框窗口 + WebView2 + 托盘。

use crate::server::Shared;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::OnceLock;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use tao::platform::windows::WindowExtWindows;
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{TrayIcon, TrayIconBuilder};
use wry::WebViewBuilder;

static HWND: AtomicIsize = AtomicIsize::new(0);

/// 已有实例在运行时，把它的窗口还原并叫到前台。
pub fn focus_existing() {
    use windows::core::w;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE,
    };
    unsafe {
        if let Ok(h) = FindWindowW(None, w!("Relay")) {
            let _ = ShowWindow(h, SW_RESTORE);
            let _ = SetForegroundWindow(h);
        }
    }
}

pub fn run(port: u16, app: Shared) {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("Relay")
        .with_decorations(false)
        .with_transparent(false)
        .with_inner_size(LogicalSize::new(1060.0, 680.0))
        .with_min_inner_size(LogicalSize::new(880.0, 560.0))
        .build(&event_loop)
        .expect("window");

    HWND.store(window.hwnd(), Ordering::Relaxed);

    let url = format!("http://127.0.0.1:{port}/");
    let proxy_ipc = proxy.clone();
    let built = WebViewBuilder::new()
        .with_url(&url)
        .with_background_color((0xFA, 0xF9, 0xF5, 255))
        .with_ipc_handler(move |req| {
            let body = req.body().to_string();
            let cmd = serde_json::from_str::<serde_json::Value>(&body)
                .ok()
                .and_then(|v| v.get("cmd").and_then(|c| c.as_str().map(str::to_string)))
                .unwrap_or_default();
            let _ = proxy_ipc.send_event(UserEvent::WinCmd(cmd));
        })
        .build(&window);

    // WebView2 缺失时退化为浏览器模式，服务照常运行。
    let webview = match built {
        Ok(w) => Some(w),
        Err(_) => {
            let _ = std::process::Command::new("cmd")
                .args(["/C", "start", "", &url])
                .spawn();
            window.set_visible(false);
            None
        }
    };

    // 托盘
    let menu = Menu::new();
    let m_show = MenuItem::new("显示窗口", true, None);
    let m_open = MenuItem::new("在浏览器中打开", true, None);
    let m_quit = MenuItem::new("退出", true, None);
    let _ = menu.append_items(&[&m_show, &m_open, &m_quit]);
    let _ = PROXY.set(proxy.clone());
    register_menu_events(&m_show, &m_open, &m_quit);
    let tray: Option<TrayIcon> = build_tray(menu);
    if let Some(t) = tray.as_ref() {
        crate::notify::attach(t);
    }

    let mut tray_keep = tray;
    let mut shown = true;
    let url2 = url.clone();

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                if app.cfg.read().tray && tray_keep.is_some() {
                    hide_window();
                    shown = false;
                } else {
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::UserEvent(UserEvent::WinCmd(cmd)) => match cmd.as_str() {
                "min" => minimize_window(),
                "max" => toggle_max(),
                "close" => {
                    if app.cfg.read().tray && tray_keep.is_some() {
                        hide_window();
                        shown = false;
                    } else {
                        *control_flow = ControlFlow::Exit;
                    }
                }
                "drag" => drag_window(),
                _ => {}
            },
            Event::UserEvent(UserEvent::TrayShow) => {
                show_window();
                shown = true;
            }
            Event::UserEvent(UserEvent::TrayOpen) => {
                let _ = std::process::Command::new("cmd")
                    .args(["/C", "start", "", &url2])
                    .spawn();
            }
            Event::UserEvent(UserEvent::TrayQuit) => {
                *control_flow = ControlFlow::Exit;
            }
            Event::LoopDestroyed => {
                drop(tray_keep.take());
                let _ = &webview;
                let _ = shown;
            }
            _ => {}
        }
    });
}

pub enum UserEvent {
    WinCmd(String),
    TrayShow,
    TrayOpen,
    TrayQuit,
}

static PROXY: OnceLock<tao::event_loop::EventLoopProxy<UserEvent>> = OnceLock::new();

fn register_menu_events(show: &MenuItem, open: &MenuItem, quit: &MenuItem) {
    let s_id = show.id().clone();
    let o_id = open.id().clone();
    let q_id = quit.id().clone();
    MenuEvent::set_event_handler(Some(move |ev: MenuEvent| {
        let Some(p) = PROXY.get() else { return };
        let id = ev.id();
        if *id == s_id {
            let _ = p.send_event(UserEvent::TrayShow);
        } else if *id == o_id {
            let _ = p.send_event(UserEvent::TrayOpen);
        } else if *id == q_id {
            let _ = p.send_event(UserEvent::TrayQuit);
        }
    }));
}

fn build_tray(menu: Menu) -> Option<TrayIcon> {
    let rgba = include_bytes!("../tray.rgba").to_vec();
    let icon = tray_icon::Icon::from_rgba(rgba, 32, 32).ok()?;
    TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("Relay · 局域网传输")
        .with_icon(icon)
        .build()
        .ok()
}

fn hwnd() -> windows::Win32::Foundation::HWND {
    windows::Win32::Foundation::HWND(HWND.load(Ordering::Relaxed) as *mut _)
}

fn minimize_window() {
    use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_MINIMIZE};
    unsafe { let _ = ShowWindow(hwnd(), SW_MINIMIZE); }
}

fn toggle_max() {
    use windows::Win32::UI::WindowsAndMessaging::{
        IsZoomed, ShowWindow, SW_MAXIMIZE, SW_RESTORE,
    };
    unsafe {
        if IsZoomed(hwnd()).as_bool() {
            let _ = ShowWindow(hwnd(), SW_RESTORE);
        } else {
            let _ = ShowWindow(hwnd(), SW_MAXIMIZE);
        }
    }
}

fn hide_window() {
    use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
    unsafe { let _ = ShowWindow(hwnd(), SW_HIDE); }
}

fn show_window() {
    use windows::Win32::UI::WindowsAndMessaging::{
        SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };
    unsafe {
        let _ = ShowWindow(hwnd(), SW_SHOW);
        let _ = ShowWindow(hwnd(), SW_RESTORE);
        let _ = SetForegroundWindow(hwnd());
    }
}

/// 让系统接管拖动，避免自己算鼠标偏移。
fn drag_window() {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
    use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, HTCAPTION, WM_NCLBUTTONDOWN};
    unsafe {
        let _ = ReleaseCapture();
        SendMessageW(
            hwnd(),
            WM_NCLBUTTONDOWN,
            WPARAM(HTCAPTION as usize),
            LPARAM(0),
        );
    }
}
