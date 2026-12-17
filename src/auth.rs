//! 认证：密钥直连、配对码、会话 Cookie。

use crate::state::{now, App, Pair, Session};
use rand::Rng;
use std::time::{Duration, Instant};
use subtle::ConstantTimeEq;

pub const COOKIE: &str = "relay_sid";

pub fn cookie_value(headers: &axum::http::HeaderMap) -> Option<String> {
    let raw = headers.get(axum::http::header::COOKIE)?.to_str().ok()?;
    for part in raw.split(';') {
        let mut kv = part.trim().splitn(2, '=');
        if kv.next() == Some(COOKIE) {
            return kv.next().map(|v| v.trim().trim_matches('"').to_string());
        }
    }
    None
}

pub fn cookie_header(sid: &str, max_age: u64) -> String {
    format!("{COOKIE}={sid}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age}")
}

pub fn clear_cookie() -> String {
    format!("{COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0")
}

/// 常量时间比较，避免密钥逐字节探测。
pub fn key_matches(expected: &str, given: &str) -> bool {
    let a = expected.as_bytes();
    let b = given.as_bytes();
    if a.len() != b.len() {
        return false;
    }
    a.ct_eq(b).into()
}

pub fn open_session(app: &App, ip: &str, ua: &str, method: &str, name: &str, local: bool) -> Session {
    let s = Session {
        id: uuid::Uuid::new_v4().to_string(),
        name: name.to_string(),
        ip: ip.to_string(),
        ua: ua.to_string(),
        method: method.to_string(),
        created: now(),
        last_seen: now(),
        local,
    };
    app.sessions.write().insert(s.id.clone(), s.clone());
    app.emit("devices", serde_json::json!({}));
    s
}

pub fn session_of(app: &App, sid: &str) -> Option<Session> {
    let mut sessions = app.sessions.write();
    if let Some(s) = sessions.get_mut(sid) {
        s.last_seen = now();
        Some(s.clone())
    } else {
        None
    }
}

fn random_pair_code() -> String {
    let n: u32 = rand::thread_rng().gen_range(0..1_000_000);
    format!("{n:06}")
}

fn make_pair(ttl: u64) -> Pair {
    Pair {
        code: random_pair_code(),
        expires: Instant::now() + Duration::from_secs(ttl),
        tries: 0,
    }
}

pub fn new_pair(app: &App) -> Pair {
    let ttl = app.cfg.read().pair_ttl_secs.max(60);
    let p = make_pair(ttl);
    *app.pair.write() = Some(p.clone());
    p
}

pub fn current_pair(app: &App) -> Option<Pair> {
    let mut guard = app.pair.write();
    if let Some(p) = guard.as_ref() {
        if p.expires <= Instant::now() {
            *guard = None;
        }
    }
    guard.clone()
}

/// 取当前有效配对码，没有或已过期就生成一个。
/// 检查与生成在同一把写锁内完成，避免并发请求各自生成不同的码，
/// 导致界面刚显示的配对码被另一次请求覆盖而提前失效。
pub fn current_or_new_pair(app: &App) -> Pair {
    let ttl = app.cfg.read().pair_ttl_secs.max(60);
    let mut guard = app.pair.write();
    if let Some(p) = guard.as_ref() {
        if p.expires > Instant::now() {
            return p.clone();
        }
    }
    let p = make_pair(ttl);
    *guard = Some(p.clone());
    p
}

/// 校验配对码；连续错误达到上限后作废。
pub fn verify_pair(app: &App, code: &str) -> bool {
    let max = app.cfg.read().pair_max_tries.max(1);
    let mut guard = app.pair.write();
    let Some(p) = guard.as_mut() else {
        return false;
    };
    if p.expires <= Instant::now() {
        *guard = None;
        return false;
    }
    if p.code == code {
        *guard = None; // 一次性
        true
    } else {
        p.tries += 1;
        if p.tries >= max {
            *guard = None;
        }
        false
    }
}

pub fn pair_left(app: &App) -> Option<u64> {
    current_pair(app).map(|p| p.expires.saturating_duration_since(Instant::now()).as_secs())
}

/// 从 User-Agent 猜设备名，只用于列表展示。
pub fn guess_device(ua: &str) -> String {
    let u = ua.to_lowercase();
    if u.contains("iphone") {
        "iPhone".into()
    } else if u.contains("ipad") {
        "iPad".into()
    } else if u.contains("pixel") {
        "Pixel".into()
    } else if u.contains("android") {
        "Android".into()
    } else if u.contains("macintosh") || u.contains("mac os x") {
        "Mac".into()
    } else if u.contains("windows") {
        "Windows".into()
    } else if u.contains("linux") {
        "Linux".into()
    } else {
        "浏览器".into()
    }
}

pub fn ua_brief(ua: &str) -> String {
    let u = ua.to_lowercase();
    if u.contains("edg/") {
        "Edge".into()
    } else if u.contains("opr/") || u.contains("opera") {
        "Opera".into()
    } else if u.contains("firefox") {
        "Firefox".into()
    } else if u.contains("chrome") || u.contains("crios") {
        "Chrome".into()
    } else if u.contains("safari") {
        "Safari".into()
    } else {
        "浏览器".into()
    }
}
