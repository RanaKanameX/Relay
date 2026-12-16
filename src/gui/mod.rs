//! GPUI 桌面外壳：自绘顶栏、托盘、窗口控制。

mod api;
mod app;
mod chart;
mod i18n;
mod icons;
mod kit;
mod qr;
mod text_input;
mod theme;
mod views;

pub use app::RelayApp;

use crate::server::Shared;
use gpui::{
    prelude::*, px, size, App, Bounds, KeyBinding, TitlebarOptions, Window, WindowAppearance,
    WindowBackgroundAppearance, WindowBounds, WindowOptions,
};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::OnceLock;
use tray_icon::menu::{Menu, MenuEvent, MenuItem};

pub static TRAY_ENABLED: AtomicBool = AtomicBool::new(true);
static HWND: AtomicIsize = AtomicIsize::new(0);
static TRAY_TX: OnceLock<async_channel::Sender<TrayAction>> = OnceLock::new();
static TRAY_RX: OnceLock<async_channel::Receiver<TrayAction>> = OnceLock::new();

#[derive(Clone, Copy)]
pub enum TrayAction {
    Show,
    Browser,
    Quit,
}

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

fn fonts() -> Vec<std::borrow::Cow<'static, [u8]>> {
    // DirectWrite keeps the raw buffer pointer of an in-memory font file for as
    // long as the font reference lives, so these must borrow the `'static`
    // embedded bytes instead of handing over an owned `Vec` that gets dropped.
    macro_rules! f {
        ($p:literal) => {
            std::borrow::Cow::Borrowed(&include_bytes!(concat!("../../assets/fonts/", $p))[..])
        };
    }
    vec![
        f!("SpaceGrotesk-400.ttf"),
        f!("SpaceGrotesk-500.ttf"),
        f!("SpaceGrotesk-600.ttf"),
        f!("SpaceGrotesk-700.ttf"),
        f!("Lora-400.ttf"),
        f!("Lora-600.ttf"),
        f!("JetBrainsMono-400.ttf"),
        f!("NotoSansSC-400.ttf"),
        f!("NotoSansSC-500.ttf"),
        f!("NotoSansSC-600.ttf"),
        f!("NotoSerifSC-400.ttf"),
    ]
}

pub fn run(port: u16, app: Shared) {
    let (tx, rx) = async_channel::unbounded::<TrayAction>();
    let _ = TRAY_TX.set(tx);
    let _ = TRAY_RX.set(rx);
    TRAY_ENABLED.store(app.cfg.read().tray, Ordering::Relaxed);
    let tray = build_tray();
    if let Some(t) = tray.as_ref() {
        crate::notify::attach(t);
    }

    gpui_platform::application().run(move |cx| {
        let _ = cx.text_system().add_fonts(fonts());
        cx.bind_keys([
            KeyBinding::new("backspace", text_input::Backspace, Some("RelayInput")),
            KeyBinding::new("delete", text_input::Delete, Some("RelayInput")),
            KeyBinding::new("left", text_input::Left, Some("RelayInput")),
            KeyBinding::new("right", text_input::Right, Some("RelayInput")),
            KeyBinding::new("shift-left", text_input::SelectLeft, Some("RelayInput")),
            KeyBinding::new("shift-right", text_input::SelectRight, Some("RelayInput")),
            KeyBinding::new("ctrl-a", text_input::SelectAll, Some("RelayInput")),
            KeyBinding::new("ctrl-v", text_input::Paste, Some("RelayInput")),
            KeyBinding::new("ctrl-c", text_input::Copy, Some("RelayInput")),
            KeyBinding::new("ctrl-x", text_input::Cut, Some("RelayInput")),
            KeyBinding::new("home", text_input::Home, Some("RelayInput")),
            KeyBinding::new("end", text_input::End, Some("RelayInput")),
        ]);

        let bounds = Bounds::centered(None, size(px(1060.), px(680.)), cx);
        let handle = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Relay".into()),
                        appears_transparent: true,
                        traffic_light_position: None,
                    }),
                    window_min_size: Some(size(px(880.), px(560.))),
                    window_background: WindowBackgroundAppearance::Opaque,
                    is_resizable: true,
                    is_minimizable: true,
                    app_id: Some("relay".into()),
                    ..Default::default()
                },
                move |window, cx| {
                    if let Ok(h) = raw_window_handle::HasWindowHandle::window_handle(window) {
                        if let raw_window_handle::RawWindowHandle::Win32(w) = h.as_raw() {
                            HWND.store(w.hwnd.get(), Ordering::Relaxed);
                        }
                    }
                    let url = format!("http://127.0.0.1:{port}");
                    window.on_window_should_close(cx, move |_window, _cx| {
                        if TRAY_ENABLED.load(Ordering::Relaxed) {
                            hide_window();
                            false
                        } else {
                            true
                        }
                    });
                    let entity = cx.new(|cx| RelayApp::new(port, window, cx));
                    entity.update(cx, |app, cx| app.attach_tray(receiver(), url, cx));
                    entity
                },
            )
            .detach();
        let _ = handle;
        // 最后一个窗口关闭即退出。
        cx.on_window_closed(|cx, _| {
            if TRAY_ENABLED.load(Ordering::Relaxed) {
                return;
            }
            cx.quit();
        })
        .detach();
        // 托盘图标需一直存活到进程结束。
        std::mem::forget(tray);
    });
}

fn receiver() -> async_channel::Receiver<TrayAction> {
    TRAY_RX
        .get_or_init(|| async_channel::unbounded().1)
        .clone()
}

fn build_tray() -> Option<tray_icon::TrayIcon> {
    let menu = Menu::new();
    let m_show = MenuItem::new("显示窗口", true, None);
    let m_open = MenuItem::new("在浏览器中打开", true, None);
    let m_quit = MenuItem::new("退出", true, None);
    let _ = menu.append_items(&[&m_show, &m_open, &m_quit]);
    let s_id = m_show.id().clone();
    let o_id = m_open.id().clone();
    let q_id = m_quit.id().clone();
    MenuEvent::set_event_handler(Some(move |ev: MenuEvent| {
        let Some(tx) = TRAY_TX.get() else { return };
        let id = ev.id();
        let action = if *id == s_id {
            TrayAction::Show
        } else if *id == o_id {
            TrayAction::Browser
        } else if *id == q_id {
            TrayAction::Quit
        } else {
            return;
        };
        let _ = tx.try_send(action);
    }));
    let rgba = include_bytes!("../../tray.rgba").to_vec();
    let icon = tray_icon::Icon::from_rgba(rgba, 32, 32).ok()?;
    tray_icon::TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("Relay · 局域网传输")
        .with_icon(icon)
        .build()
        .ok()
}

pub fn show_window() {
    use windows::Win32::UI::WindowsAndMessaging::{
        IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };
    unsafe {
        let h = hwnd();
        if h.0.is_null() {
            return;
        }
        let _ = ShowWindow(h, SW_SHOW);
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        let _ = SetForegroundWindow(h);
    }
}

fn hide_window() {
    use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
    unsafe {
        let h = hwnd();
        if !h.0.is_null() {
            let _ = ShowWindow(h, SW_HIDE);
        }
    }
}

pub fn minimize_window() {
    use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_MINIMIZE};
    unsafe {
        let _ = ShowWindow(hwnd(), SW_MINIMIZE);
    }
}

pub fn toggle_max() {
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

fn hwnd() -> windows::Win32::Foundation::HWND {
    windows::Win32::Foundation::HWND(HWND.load(Ordering::Relaxed) as *mut _)
}

pub fn open_in_browser(url: &str) {
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", url])
        .spawn();
}

pub fn is_dark(window: &Window) -> bool {
    matches!(
        window.appearance(),
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

pub fn quit(cx: &mut App) {
    cx.quit();
}
