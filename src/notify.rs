//! 传输完成的系统通知。
//!
//! 复用托盘图标的通知区域（`NIF_INFO` 气泡），不需要注册 AppUserModelID，
//! 绿色版程序也能用。Windows 10/11 会把它显示为系统通知横幅并留在通知中心。
//!
//! 连续到达的多条通知会互相覆盖，同一时刻只保留最新一条，避免批量传文件时刷屏。

#[cfg(windows)]
mod imp {
    use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
    use windows::core::GUID;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconGetRect, Shell_NotifyIconW, NIF_INFO, NIIF_NONE, NIM_MODIFY,
        NOTIFYICONDATAW, NOTIFYICONIDENTIFIER,
    };

    static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);
    static TRAY_ID: AtomicU32 = AtomicU32::new(0);

    /// 记住托盘图标的窗口，之后发通知要用。
    pub fn attach(tray: &tray_icon::TrayIcon) {
        TRAY_HWND.store(tray.window_handle() as isize, Ordering::Relaxed);
        let _ = tray_id();
    }

    /// tray-icon 把通知区 id 藏在内部，用 GetRect 反查：能报告位置的 id 就是它。
    /// 探测不到（例如没有任务栏的环境）时退回 1，因为首个托盘图标的 id 恒为 1。
    fn tray_id() -> u32 {
        let cached = TRAY_ID.load(Ordering::Relaxed);
        if cached != 0 {
            return cached;
        }
        for id in 1..=8u32 {
            let ident = NOTIFYICONIDENTIFIER {
                cbSize: std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32,
                hWnd: hwnd(),
                uID: id,
                guidItem: GUID::zeroed(),
            };
            if unsafe { Shell_NotifyIconGetRect(&ident) }.is_ok() {
                TRAY_ID.store(id, Ordering::Relaxed);
                return id;
            }
        }
        1
    }

    fn hwnd() -> HWND {
        HWND(TRAY_HWND.load(Ordering::Relaxed) as *mut _)
    }

    fn put(dst: &mut [u16], s: &str) {
        let src: Vec<u16> = s.encode_utf16().collect();
        let n = src.len().min(dst.len().saturating_sub(1));
        dst[..n].copy_from_slice(&src[..n]);
    }

    /// 弹一条通知。托盘还没建好时静默跳过。
    pub fn send(title: &str, body: &str) {
        if TRAY_HWND.load(Ordering::Relaxed) == 0 {
            return;
        }
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd(),
            uID: tray_id(),
            uFlags: NIF_INFO,
            dwInfoFlags: NIIF_NONE,
            ..Default::default()
        };
        put(&mut nid.szInfoTitle, title);
        put(&mut nid.szInfo, body);
        nid.Anonymous.uTimeout = 6000;
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn send(_title: &str, _body: &str) {}
}

pub use imp::send;

#[cfg(windows)]
pub use imp::attach;

/// 文件大小，只取两位有效数字，通知里够用。
fn human(size: u64) -> String {
    const K: f64 = 1024.0;
    let s = size as f64;
    if s < K {
        return format!("{size} B");
    }
    if s < K * K {
        return format!("{:.1} KB", s / K);
    }
    if s < K * K * K {
        return format!("{:.1} MB", s / (K * K));
    }
    format!("{:.2} GB", s / (K * K * K))
}

/// 一条传输记录落库后调用。
pub fn transfer(dir: &str, name: &str, size: u64, device: &str) {
    let title = if dir == "up" { "已接收文件" } else { "已发送文件" };
    let body = format!("{name}\n{device} · {}", human(size));
    send(title, &body);
}
