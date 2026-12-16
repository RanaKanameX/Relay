//! 图标：与 `ui/index.html` 中的 `<symbol>` 完全同源（Lucide，1.5 描边）。

use gpui::prelude::*;
use gpui::{px, svg, Hsla, Svg};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum I {
    Link,
    Swap,
    Type,
    Folder,
    Gear,
    Copy,
    Refresh,
    X,
    Check,
    ChevR,
    ChevL,
    Down,
    Up,
    Phone,
    Monitor,
    Sun,
    Moon,
    Pause,
    Play,
    File,
    Trash,
    External,
    Shield,
    Send,
    Search,
    Plus,
    Wifi,
    Lock,
    Clock,
    Text,
}

const LINK: &str = r#"<path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71"/><path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/>"#;
const SWAP: &str = r#"<path d="m3 16 4 4 4-4"/><path d="M7 20V4"/><path d="m21 8-4-4-4 4"/><path d="M17 4v16"/>"#;
const TYPE_: &str = r#"<path d="M4 7V4h16v3"/><path d="M9 20h6"/><path d="M12 4v16"/>"#;
const FOLDER: &str = r#"<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/>"#;
const GEAR: &str = r#"<path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/>"#;
const COPY: &str = r#"<rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>"#;
const REFRESH: &str = r#"<path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"/><path d="M8 16H3v5"/>"#;
const X: &str = r#"<path d="M18 6 6 18"/><path d="m6 6 12 12"/>"#;
const CHECK: &str = r#"<path d="M20 6 9 17l-5-5"/>"#;
const CHEV_R: &str = r#"<path d="m9 18 6-6-6-6"/>"#;
const CHEV_L: &str = r#"<path d="m15 18-6-6 6-6"/>"#;
const DOWN: &str = r#"<path d="M12 3v14"/><path d="m6 11 6 6 6-6"/>"#;
const UP: &str = r#"<path d="M12 21V7"/><path d="m6 13 6-6 6 6"/>"#;
const PHONE: &str = r#"<rect x="6" y="2" width="12" height="20" rx="2"/><path d="M11 18h2"/>"#;
const MONITOR: &str = r#"<rect x="2" y="3" width="20" height="14" rx="2"/><path d="M8 21h8"/><path d="M12 17v4"/>"#;
const SUN: &str = r#"<circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/>"#;
const MOON: &str = r#"<path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/>"#;
const PAUSE: &str = r#"<rect x="6" y="5" width="4" height="14" rx="1"/><rect x="14" y="5" width="4" height="14" rx="1"/>"#;
const PLAY: &str = r#"<path d="m7 4 12 8-12 8Z"/>"#;
const FILE: &str = r#"<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v5h5"/>"#;
const TRASH: &str = r#"<path d="M3 6h18"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>"#;
const EXTERNAL: &str = r#"<path d="M15 3h6v6"/><path d="M10 14 21 3"/><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/>"#;
const SHIELD: &str = r#"<path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/>"#;
const SEND: &str = r#"<path d="M21.5 2.5 2.8 9.9a.7.7 0 0 0 .04 1.31l7.2 2.75 2.75 7.2a.7.7 0 0 0 1.31.04Z"/><path d="M21.5 2.5 10.04 14"/>"#;
const SEARCH: &str = r#"<circle cx="11" cy="11" r="7"/><path d="m20 20-3.2-3.2"/>"#;
const PLUS: &str = r#"<path d="M12 5v14"/><path d="M5 12h14"/>"#;
const WIFI: &str = r#"<path d="M12 20h.01"/><path d="M2 8.82a15 15 0 0 1 20 0"/><path d="M5 12.86a10 10 0 0 1 14 0"/><path d="M8.5 16.43a5 5 0 0 1 7 0"/>"#;
const LOCK: &str = r#"<rect x="3" y="11" width="18" height="10" rx="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>"#;
const CLOCK: &str = r#"<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>"#;
const TEXT: &str = r#"<path d="M4 6h16"/><path d="M4 12h12"/><path d="M4 18h8"/>"#;

/// 描边版图标（CSS `.i`：fill:none; stroke:currentColor; stroke-width:1.5）
fn stroke(body: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"##
    )
}

fn data(i: I) -> &'static str {
    match i {
        I::Link => LINK,
        I::Swap => SWAP,
        I::Type => TYPE_,
        I::Folder => FOLDER,
        I::Gear => GEAR,
        I::Copy => COPY,
        I::Refresh => REFRESH,
        I::X => X,
        I::Check => CHECK,
        I::ChevR => CHEV_R,
        I::ChevL => CHEV_L,
        I::Down => DOWN,
        I::Up => UP,
        I::Phone => PHONE,
        I::Monitor => MONITOR,
        I::Sun => SUN,
        I::Moon => MOON,
        I::Pause => PAUSE,
        I::Play => PLAY,
        I::File => FILE,
        I::Trash => TRASH,
        I::External => EXTERNAL,
        I::Shield => SHIELD,
        I::Send => SEND,
        I::Search => SEARCH,
        I::Plus => PLUS,
        I::Wifi => WIFI,
        I::Lock => LOCK,
        I::Clock => CLOCK,
        I::Text => TEXT,
    }
}

fn cache(i: I) -> &'static [u8] {
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::sync::OnceLock;
    static MAP: OnceLock<Mutex<HashMap<I, &'static [u8]>>> = OnceLock::new();
    let map = MAP.get_or_init(|| Mutex::new(HashMap::new()));
    let mut map = map.lock().unwrap();
    if let Some(b) = map.get(&i) {
        return b;
    }
    let svg = stroke(data(i)).into_bytes();
    let leaked: &'static [u8] = Box::leak(svg.into_boxed_slice());
    map.insert(i, leaked);
    leaked
}

pub fn icon(i: I, size: f32, color: Hsla) -> Svg {
    svg()
        .data(cache(i))
        .w(px(size))
        .h(px(size))
        .flex_none()
        .text_color(color)
}

/// 实心图标（服务停止态的大暂停按钮）
pub fn filled_pause(size: f32, color: Hsla) -> Svg {
    static BYTES: OnceLock<&'static [u8]> = OnceLock::new();
    let bytes = BYTES.get_or_init(|| {
        let s = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#000000" stroke="none">{PAUSE}</svg>"##
        );
        Box::leak(s.into_bytes().into_boxed_slice())
    });
    svg()
        .data(bytes)
        .w(px(size))
        .h(px(size))
        .flex_none()
        .text_color(color)
}

/// 品牌标记：描边方 + 实心方
pub fn brand(size: f32, color: Hsla) -> Svg {
    static BYTES: OnceLock<&'static [u8]> = OnceLock::new();
    let bytes = BYTES.get_or_init(|| {
        let s = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none"><rect x="3.76" y="3.10" width="14.98" height="14.98" rx="2" stroke="#000000" stroke-width="2.25"/><rect x="9.17" y="9.92" width="12.06" height="12.06" rx="1.58" fill="#000000"/></svg>"##;
        Box::leak(s.as_bytes().to_vec().into_boxed_slice())
    });
    svg()
        .data(bytes)
        .w(px(size))
        .h(px(size))
        .flex_none()
        .text_color(color)
}

use std::sync::OnceLock;
