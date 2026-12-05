//! 本机管理接口：设置、共享目录、密钥、设备、存储。

use crate::config::{self, Share};
use crate::routes::Fail;
use crate::server::{Auth, Shared};
use crate::state::{now, App};
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::{json, Value};
use std::path::PathBuf;

fn snapshot(app: &App) -> Value {
    let cfg = app.cfg.read().clone();
    let outbox = app.outbox();
    let (shares, files) = crate::routes::files::counts(app);
    json!({
        "theme": cfg.theme,
        "language": cfg.language,
        "deviceName": cfg.device_name,
        "port": crate::state::PORT.load(std::sync::atomic::Ordering::Relaxed),
        "autoFreePort": cfg.auto_free_port,
        "autostart": cfg.autostart,
        "online": app.is_online(),
        "tray": cfg.tray,
        "notify": cfg.notify,
        "idleTimeout": cfg.idle_timeout_min,
        "pairTtl": cfg.pair_ttl_secs / 60,
        "pairTries": cfg.pair_max_tries,
        "allowUpload": cfg.allow_upload,
        "allowDelete": cfg.allow_delete,
        "allowMkdir": cfg.allow_mkdir,
        "maxFileGb": cfg.max_file_gb,
        "recvDir": cfg.recv_dir,
        "overwrite": cfg.overwrite,
        "verify": cfg.verify,
        "outboxDir": outbox.to_string_lossy(),
        "keepDays": cfg.keep_days,
        "capGb": cfg.cap_gb,
        "dataDir": config::data_dir().to_string_lossy(),
        "exeDir": config::exe_dir().to_string_lossy(),
        "key": cfg.key,
        "lanIp": crate::server::lan_ip(),
        "lanOk": crate::server::has_lan_ip(),
        "shareCount": shares,
        "fileCount": files,
        "outboxBytes": dir_size(&outbox),
        "freeSpace": free_space(&outbox),
        "version": env!("CARGO_PKG_VERSION"),
        "started": now().saturating_sub(app.uptime().as_secs()),
    })
}

fn free_space(p: &PathBuf) -> String {
    let _ = std::fs::create_dir_all(p);
    match (fs2::available_space(p), fs2::total_space(p)) {
        (Ok(free), Ok(total)) if total > 0 => {
            format!("{:.0} GB / {:.0} GB", free as f64 / 1073741824.0, total as f64 / 1073741824.0)
        }
        _ => "—".to_string(),
    }
}

fn dir_size(p: &PathBuf) -> u64 {
    let mut n = 0;
    if let Ok(rd) = std::fs::read_dir(p) {
        for e in rd.flatten() {
            if let Ok(m) = e.metadata() {
                if m.is_file() {
                    n += m.len();
                }
            }
        }
    }
    n
}

pub async fn get_settings(State(app): State<Shared>, a: Auth) -> Result<Response, Fail> {
    a.require_admin()?;
    Ok(Json(snapshot(&app)).into_response())
}

pub async fn put_settings(
    State(app): State<Shared>,
    a: Auth,
    Json(patch): Json<Value>,
) -> Result<Response, Fail> {
    a.require_admin()?;
    {
        let mut cfg = app.cfg.write();
        let obj = patch.as_object().cloned().unwrap_or_default();
        for (k, v) in obj {
            match k.as_str() {
                "theme" => cfg.theme = v.as_str().unwrap_or("system").into(),
                "language" => cfg.language = v.as_str().unwrap_or("zh").into(),
                "deviceName" => cfg.device_name = v.as_str().unwrap_or("RELAY").into(),
                "autostart" => cfg.autostart = v.as_bool().unwrap_or(false),
                "tray" => cfg.tray = v.as_bool().unwrap_or(true),
                "notify" => cfg.notify = v.as_bool().unwrap_or(true),
                "autoFreePort" => cfg.auto_free_port = v.as_bool().unwrap_or(true),
                "idleTimeout" => cfg.idle_timeout_min = v.as_u64().unwrap_or(30),
                "pairTtl" => cfg.pair_ttl_secs = v.as_u64().unwrap_or(5) * 60,
                "pairTries" => cfg.pair_max_tries = v.as_u64().unwrap_or(5) as u32,
                "allowUpload" => cfg.allow_upload = v.as_bool().unwrap_or(true),
                "allowDelete" => cfg.allow_delete = v.as_bool().unwrap_or(false),
                "allowMkdir" => cfg.allow_mkdir = v.as_bool().unwrap_or(true),
                "maxFileGb" => cfg.max_file_gb = v.as_u64().unwrap_or(4) as u32,
                "recvDir" => cfg.recv_dir = v.as_str().unwrap_or("").into(),
                "overwrite" => cfg.overwrite = v.as_str().unwrap_or("suffix").into(),
                "verify" => cfg.verify = v.as_bool().unwrap_or(true),
                "outboxDir" => cfg.outbox_dir = v.as_str().unwrap_or("").into(),
                "keepDays" => cfg.keep_days = v.as_u64().unwrap_or(7) as u32,
                "capGb" => cfg.cap_gb = v.as_u64().unwrap_or(20) as u32,
                "port" => {
                    if let Some(p) = v.as_u64() {
                        if (1024..=65535).contains(&p) {
                            cfg.port = p as u16;
                        }
                    }
                }
                _ => {}
            }
        }
        let _ = config::save(&cfg);
    }
    app.emit("settings", json!({}));
    Ok(Json(snapshot(&app)).into_response())
}

/// 开 / 关服务。关闭后只保留本机访问，其他设备一律被拒绝。
pub async fn set_service(
    State(app): State<Shared>,
    a: Auth,
    Json(body): Json<Value>,
) -> Result<Response, Fail> {
    a.require_admin()?;
    let on = body.get("on").and_then(|v| v.as_bool()).unwrap_or(true);
    app.online.store(on, std::sync::atomic::Ordering::Relaxed);
    if on {
        crate::routes::auth::ensure_pair(&app);
    } else {
        // 关掉就把配对码和在线会话一并清空，界面上的设备数才不会留着旧值。
        *app.pair.write() = None;
        app.sessions.write().clear();
    }
    app.emit("service", json!({ "online": on }));
    Ok(Json(snapshot(&app)).into_response())
}

pub async fn stats(State(app): State<Shared>, a: Auth) -> Result<Response, Fail> {
    a.require_admin()?;
    let hist = app.history.read().clone();
    let sessions: Vec<_> = app.sessions.read().values().cloned().collect();
    Ok(Json(json!({
        "uptime": app.uptime().as_secs(),
        "sent": app.sent.load(std::sync::atomic::Ordering::Relaxed),
        "recv": app.recv.load(std::sync::atomic::Ordering::Relaxed),
        "sessions": sessions.len(),
        "history": hist,
    }))
    .into_response())
}

/// 共享目录列表，附带一级条目统计。
pub async fn list_shares(State(app): State<Shared>, a: Auth) -> Result<Response, Fail> {
    a.require_admin()?;
    let shares = app.cfg.read().shares.clone();
    let mut items = Vec::new();
    for s in shares {
        let p = PathBuf::from(&s.path);
        let (mut count, mut size, mut mtime) = (0u64, 0u64, 0u64);
        if let Ok(rd) = std::fs::read_dir(&p) {
            for e in rd.flatten() {
                if count >= 5000 {
                    break;
                }
                if let Ok(m) = e.metadata() {
                    count += 1;
                    size += m.len();
                    let t = m
                        .modified()
                        .ok()
                        .and_then(|x| x.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    mtime = mtime.max(t);
                }
            }
        }
        items.push(json!({
            "id": s.id, "path": s.path, "writable": s.writable,
            "count": count, "size": size, "mtime": mtime,
        }));
    }
    Ok(Json(json!({"items": items})).into_response())
}

pub async fn clear_outbox(State(app): State<Shared>, a: Auth) -> Result<Response, Fail> {
    a.require_admin()?;
    let root = app.outbox();
    if let Ok(rd) = std::fs::read_dir(&root) {
        for e in rd.flatten() {
            if e.path().is_file() {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    app.emit("files", json!({}));
    Ok(Json(json!({"ok": true})).into_response())
}

pub async fn clear_history(State(app): State<Shared>, a: Auth) -> Result<Response, Fail> {
    a.require_admin()?;
    app.history.write().clear();
    app.persist_history();
    Ok(Json(json!({"ok": true})).into_response())
}

pub async fn devices(State(app): State<Shared>, a: Auth) -> Result<Response, Fail> {
    a.require_admin()?;
    let mut list: Vec<_> = app.sessions.read().values().cloned().collect();
    list.sort_by(|a, b| b.last_seen.cmp(&a.last_seen));
    Ok(Json(json!({"items": list})).into_response())
}

pub async fn kick(
    State(app): State<Shared>,
    a: Auth,
    Path(id): Path<String>,
) -> Result<Response, Fail> {
    a.require_admin()?;
    app.sessions.write().remove(&id);
    app.emit("devices", json!({}));
    Ok(Json(json!({"ok": true})).into_response())
}

pub async fn add_share(
    State(app): State<Shared>,
    a: Auth,
    Json(req): Json<Value>,
) -> Result<Response, Fail> {
    a.require_admin()?;
    let path = req.get("path").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let writable = req.get("writable").and_then(|v| v.as_bool()).unwrap_or(false);
    let p = PathBuf::from(&path);
    if !p.is_dir() {
        return Err(Fail(axum::http::StatusCode::BAD_REQUEST, "目录不存在".into()));
    }
    {
        let mut cfg = app.cfg.write();
        if cfg.shares.iter().any(|s| s.path.eq_ignore_ascii_case(&path)) {
            return Err(Fail(
                axum::http::StatusCode::BAD_REQUEST,
                "该目录已添加".into(),
            ));
        }
        // 新目录覆盖旧目录时，保留更具体的那个
        cfg.shares.retain(|s| {
            !path.starts_with(&s.path) || path.eq_ignore_ascii_case(&s.path)
        });
        cfg.shares.push(Share {
            id: uuid::Uuid::new_v4().to_string()[..8].to_string(),
            path,
            writable,
        });
        let _ = config::save(&cfg);
    }
    app.emit("shares", json!({}));
    Ok(Json(snapshot(&app)).into_response())
}

pub async fn del_share(
    State(app): State<Shared>,
    a: Auth,
    Path(id): Path<String>,
) -> Result<Response, Fail> {
    a.require_admin()?;
    {
        let mut cfg = app.cfg.write();
        cfg.shares.retain(|s| s.id != id);
        let _ = config::save(&cfg);
    }
    app.emit("shares", json!({}));
    Ok(Json(snapshot(&app)).into_response())
}

/// 刷新密钥：旧链接立即失效，已连接会话保留。
pub async fn rotate_key(State(app): State<Shared>, a: Auth) -> Result<Response, Fail> {
    a.require_admin()?;
    let key = {
        let mut cfg = app.cfg.write();
        cfg.key = config::new_key();
        let _ = config::save(&cfg);
        cfg.key.clone()
    };
    app.emit("key", json!({}));
    Ok(Json(json!({"key": key})).into_response())
}

/// 选目录：调用系统对话框。
pub async fn pick_folder(State(_app): State<Shared>, a: Auth) -> Result<Response, Fail> {
    a.require_admin()?;
    match crate::dialog::pick_folder() {
        Some(p) => Ok(Json(json!({"path": p})).into_response()),
        None => Err(Fail(axum::http::StatusCode::BAD_REQUEST, "未选择目录".into())),
    }
}

pub async fn reveal(
    State(_app): State<Shared>,
    a: Auth,
    Json(req): Json<Value>,
) -> Result<Response, Fail> {
    a.require_admin()?;
    let path = req.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if path.trim().is_empty() {
        return Err(Fail(axum::http::StatusCode::BAD_REQUEST, "路径为空".into()));
    }
    if crate::dialog::reveal(&path) {
        Ok(Json(json!({"ok": true})).into_response())
    } else {
        Err(Fail(
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "无法打开资源管理器".into(),
        ))
    }
}

/// 暂存清理：按保留天数与容量上限各删一轮。
pub async fn sweep_outbox(app: &App) {
    let (keep, cap) = {
        let cfg = app.cfg.read();
        (cfg.keep_days, cfg.cap_gb as u64 * 1024 * 1024 * 1024)
    };
    let root = app.outbox();
    let mut files: Vec<(PathBuf, u64, u64)> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&root) {
        for e in rd.flatten() {
            if let Ok(m) = e.metadata() {
                if m.is_file() {
                    let t = m
                        .modified()
                        .ok()
                        .and_then(|x| x.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    files.push((e.path(), m.len(), t));
                }
            }
        }
    }
    let now_t = now();
    for (p, _, t) in files.iter() {
        if keep > 0 && now_t.saturating_sub(*t) > keep as u64 * 86400 {
            let _ = std::fs::remove_file(p);
        }
    }
    if cap > 0 {
        let mut alive: Vec<(PathBuf, u64, u64)> = files
            .into_iter()
            .filter(|(p, _, _)| p.exists())
            .collect();
        let mut total: u64 = alive.iter().map(|f| f.1).sum();
        alive.sort_by_key(|f| f.2);
        for (p, sz, _) in alive {
            if total <= cap {
                break;
            }
            if std::fs::remove_file(&p).is_ok() {
                total -= sz;
            }
        }
    }
}
