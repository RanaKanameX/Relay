//! 会话与登录。

use crate::auth;
use crate::server::{Auth, Shared};
use crate::state::{now, App};
use axum::extract::State;
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use std::sync::Arc;

#[derive(Deserialize)]
pub struct KeyReq {
    pub key: String,
}

#[derive(Deserialize)]
pub struct PairReq {
    pub code: String,
}

pub async fn session(State(app): State<Shared>, a: Auth) -> Response {
    let cfg = app.cfg.read().clone();
    let (shares, files) = crate::routes::files::counts(&app);
    let role = if a.local {
        "admin"
    } else if a.sess.is_some() {
        "guest"
    } else {
        "anon"
    };
    let mut body = serde_json::json!({
        "role": role,
        "local": a.local,
        "host": cfg.device_name,
        "ip": crate::server::lan_ip(),
        "port": crate::state::PORT.load(std::sync::atomic::Ordering::Relaxed),
        "shares": shares,
        "files": files,
        "since": a.sess.as_ref().map(|s| s.created).unwrap_or(0),
        "device": a.sess.as_ref().map(|s| s.name.clone()).unwrap_or_default(),
        "method": a.sess.as_ref().map(|s| s.method.clone()).unwrap_or_default(),
    });
    if a.local {
        body["key"] = serde_json::json!(cfg.key);
        body["addr"] = serde_json::json!(format!(
            "http://{}:{}",
            crate::server::lan_ip(),
            crate::state::PORT.load(std::sync::atomic::Ordering::Relaxed)
        ));
    }
    Json(body).into_response()
}

pub async fn login_key(
    State(app): State<Shared>,
    a: Auth,
    Json(req): Json<KeyReq>,
) -> Response {
    let cfg = app.cfg.read().clone();
    if !auth::key_matches(&cfg.key, req.key.trim()) {
        return crate::routes::Fail(
            axum::http::StatusCode::UNAUTHORIZED,
            "密钥不正确".into(),
        )
        .into_response();
    }
    let name = auth::guess_device(&a.ua);
    let s = auth::open_session(&app, &a.ip, &a.ua, "key", &name, false);
    let max = (cfg.idle_timeout_min.max(1) * 60).max(3600);
    ([(header::SET_COOKIE, auth::cookie_header(&s.id, max))], Json(serde_json::json!({
        "ok": true, "device": s.name, "session": s.id
    })))
        .into_response()
}

pub async fn login_pair(
    State(app): State<Shared>,
    a: Auth,
    Json(req): Json<PairReq>,
) -> Response {
    if !auth::verify_pair(&app, req.code.trim()) {
        return crate::routes::Fail(
            axum::http::StatusCode::UNAUTHORIZED,
            "配对码不正确或已过期".into(),
        )
        .into_response();
    }
    let name = auth::guess_device(&a.ua);
    let s = auth::open_session(&app, &a.ip, &a.ua, "pair", &name, false);
    let max = (app.cfg.read().idle_timeout_min.max(1) * 60).max(3600);
    ([(header::SET_COOKIE, auth::cookie_header(&s.id, max))], Json(serde_json::json!({
        "ok": true, "device": s.name, "session": s.id
    })))
        .into_response()
}

pub async fn logout(State(app): State<Shared>, a: Auth) -> Response {
    if let Some(sid) = a.sid {
        app.sessions.write().remove(&sid);
        app.emit("devices", serde_json::json!({}));
    }
    ([(header::SET_COOKIE, auth::clear_cookie())], Json(serde_json::json!({"ok": true})))
        .into_response()
}

/// 配对码：无有效码时自动生成，客户端倒计时到期后再取一次即可。
/// 配对码等价于一次性密钥，只允许本机读取。
pub async fn pair_info(
    State(app): State<Shared>,
    a: Auth,
) -> Result<Response, crate::routes::Fail> {
    a.require_admin()?;
    if !app.is_online() {
        // 关闭时不生成配对码，也不报错，界面用停止态覆盖这一块。
        return Ok(Json(serde_json::json!({
            "code": "", "raw": "", "left": 0,
        }))
        .into_response());
    }
    let p = auth::current_pair(&app).unwrap_or_else(|| auth::new_pair(&app));
    let left = p.expires.saturating_duration_since(std::time::Instant::now()).as_secs();
    let code = p.code.clone();
    let pretty = format!("{} {}", &code[..3], &code[3..]);
    Ok(Json(serde_json::json!({
        "code": pretty,
        "raw": code,
        "left": left,
    }))
    .into_response())
}

/// 手动换一个配对码。旧码立即失效。
pub async fn rotate_pair(
    State(app): State<Shared>,
    a: Auth,
) -> Result<Response, crate::routes::Fail> {
    a.require_admin()?;
    if !app.is_online() {
        return Err(crate::routes::Fail(
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
            "服务未开启".into(),
        ));
    }
    let p = auth::new_pair(&app);
    let left = p.expires.saturating_duration_since(std::time::Instant::now()).as_secs();
    let pretty = format!("{} {}", &p.code[..3], &p.code[3..]);
    app.emit("pair", serde_json::json!({}));
    Ok(Json(serde_json::json!({ "code": pretty, "raw": p.code, "left": left })).into_response())
}

/// 供测试与内部调用：确保配对码存在。
pub fn ensure_pair(app: &Arc<App>) {
    if auth::current_pair(app).is_none() {
        auth::new_pair(app);
    }
    let _ = now();
}

/// 二维码：内容为带密钥的直连地址，只允许本机读取。
pub async fn qr(State(app): State<Shared>, a: Auth) -> Response {
    if a.require_admin().is_err() {
        return crate::routes::Fail(
            axum::http::StatusCode::FORBIDDEN,
            "仅本机可操作".into(),
        )
        .into_response();
    }
    let cfg = app.cfg.read().clone();
    let port = crate::state::PORT.load(std::sync::atomic::Ordering::Relaxed);
    let url = format!("http://{}:{}/p#{}", crate::server::lan_ip(), port, cfg.key);
    match qrcode::QrCode::new(url.as_bytes()) {
        Ok(code) => {
            let svg = code
                .render::<qrcode::render::svg::Color>()
                .min_dimensions(256, 256)
                .quiet_zone(true)
                .dark_color(qrcode::render::svg::Color("#1A1917"))
                .light_color(qrcode::render::svg::Color("#FFFFFF"))
                .build();
            (
                [(axum::http::header::CONTENT_TYPE, "image/svg+xml")],
                svg,
            )
                .into_response()
        }
        Err(_) => (axum::http::StatusCode::INTERNAL_SERVER_ERROR, "qr").into_response(),
    }
}
