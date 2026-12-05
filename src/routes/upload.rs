//! 分片上传与整包上传。

use crate::guard;
use crate::server::{Auth, Shared};
use crate::state::{now, Text, TxRecord, Upload};
use crate::routes::files::OUTBOX;
use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use futures_util::StreamExt;
use serde::Deserialize;
use std::path::PathBuf;
use tokio::io::AsyncWriteExt;

pub const CHUNK: u64 = 8 * 1024 * 1024;

#[derive(Deserialize)]
pub struct InitReq {
    pub sid: String,
    #[serde(default)]
    pub rel: String,
    pub name: String,
    pub size: u64,
}

#[derive(serde::Serialize)]
pub struct InitRes {
    pub id: String,
    pub chunk: u64,
    pub offset: u64,
    pub name: String,
}

fn can_write(app: &Shared, sid: &str) -> bool {
    if sid == OUTBOX {
        return true;
    }
    if sid == crate::routes::files::INBOX {
        return app.cfg.read().allow_upload;
    }
    app.find_share(sid).map(|s| s.writable).unwrap_or(false)
}

fn tmp_dir(_app: &Shared) -> PathBuf {
    let d = crate::config::data_dir().join("uploads");
    let _ = std::fs::create_dir_all(&d);
    d
}

/// 处理同名冲突，返回最终落盘路径。
fn unique_path(dir: &PathBuf, name: &str, mode: &str) -> PathBuf {
    let p = dir.join(name);
    if !p.exists() || mode == "overwrite" {
        return p;
    }
    if mode == "skip" {
        return p;
    }
    let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let ext = p.extension().map(|s| format!(".{}", s.to_string_lossy())).unwrap_or_default();
    for i in 1..10000 {
        let cand = dir.join(format!("{stem} ({i}){ext}"));
        if !cand.exists() {
            return cand;
        }
    }
    p
}

pub async fn init(
    State(app): State<Shared>,
    a: Auth,
    Json(req): Json<InitReq>,
) -> Result<Response, crate::routes::Fail> {
    a.require()?;
    if !can_write(&app, &req.sid) {
        return Err(crate::routes::denied("该目录为只读"));
    }
    let limit = app.cfg.read().max_file_gb as u64 * 1024 * 1024 * 1024;
    if limit > 0 && req.size > limit {
        return Err(crate::routes::bad("超过单文件大小上限"));
    }
    let name = guard::sanitize_name(&req.name);
    let rel = if req.rel.is_empty() {
        name.clone()
    } else {
        format!("{}/{}", req.rel.trim_end_matches('/'), name)
    };
    let (root, dest) = crate::routes::files::target(&app, &req.sid, &rel)?;
    let dir = dest.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| root.clone());
    tokio::fs::create_dir_all(&dir).await?;
    let mode = app.cfg.read().overwrite.clone();
    let dest = unique_path(&dir, &name, &mode);
    if mode == "skip" && dest.exists() {
        return Err(crate::routes::bad("同名文件已存在"));
    }
    let id = uuid::Uuid::new_v4().to_string();
    let tmp = tmp_dir(&app).join(format!("{id}.part"));
    let f = tokio::fs::File::create(&tmp).await?;
    drop(f);
    app.uploads.write().insert(
        id.clone(),
        Upload {
            id: id.clone(),
            tmp,
            target: dest.clone(),
            size: req.size,
            written: 0,
            sid: req.sid.clone(),
            rel: rel.clone(),
            started: std::time::Instant::now(),
        },
    );
    Ok(Json(InitRes {
        id,
        chunk: CHUNK,
        offset: 0,
        name: dest.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or(name),
    })
    .into_response())
}

#[derive(Deserialize)]
pub struct Off {
    #[serde(default)]
    pub off: u64,
}

pub async fn chunk(
    State(app): State<Shared>,
    a: Auth,
    Path(id): Path<String>,
    Query(q): Query<Off>,
    body: Body,
) -> Result<Response, crate::routes::Fail> {
    a.require()?;
    let (tmp, written) = {
        let up = app.uploads.read();
        let u = up.get(&id).ok_or_else(|| crate::routes::gone("上传任务不存在"))?;
        (u.tmp.clone(), u.written)
    };
    if q.off != written {
        return Ok((
            StatusCode::CONFLICT,
            Json(serde_json::json!({"error":"offset mismatch","offset": written})),
        )
            .into_response());
    }
    let mut f = tokio::fs::OpenOptions::new()
        .append(true)
        .open(&tmp)
        .await?;
    let mut stream = body.into_data_stream();
    let mut n = 0u64;
    while let Some(part) = stream.next().await {
        let bytes = part.map_err(|e| crate::routes::Fail(StatusCode::BAD_REQUEST, e.to_string()))?;
        f.write_all(&bytes).await?;
        n += bytes.len() as u64;
    }
    f.flush().await?;
    drop(f);
    if let Some(u) = app.uploads.write().get_mut(&id) {
        u.written += n;
    }
    Ok(Json(serde_json::json!({"offset": written + n})).into_response())
}

#[derive(Deserialize)]
pub struct DoneReq {
    #[serde(default)]
    pub sha256: Option<String>,
}

pub async fn done(
    State(app): State<Shared>,
    a: Auth,
    Path(id): Path<String>,
    Json(req): Json<DoneReq>,
) -> Result<Response, crate::routes::Fail> {
    a.require()?;
    let up = app
        .uploads
        .write()
        .remove(&id)
        .ok_or_else(|| crate::routes::gone("上传任务不存在"))?;
    let meta = tokio::fs::metadata(&up.tmp).await?;
    if up.size > 0 && meta.len() != up.size {
        let _ = tokio::fs::remove_file(&up.tmp).await;
        return Err(crate::routes::bad("文件不完整，请重试"));
    }
    if app.cfg.read().verify {
        if let Some(expect) = req.sha256 {
            let actual = sha256_file(&up.tmp).await?;
            if !actual.eq_ignore_ascii_case(expect.trim()) {
                let _ = tokio::fs::remove_file(&up.tmp).await;
                return Err(crate::routes::bad("校验失败，文件已丢弃"));
            }
        }
    }
    if let Some(dir) = up.target.parent() {
        tokio::fs::create_dir_all(dir).await?;
    }
    if tokio::fs::rename(&up.tmp, &up.target).await.is_err() {
        tokio::fs::copy(&up.tmp, &up.target).await?;
        let _ = tokio::fs::remove_file(&up.tmp).await;
    }
    let name = up
        .target
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let device = a.device();
    app.recv
        .fetch_add(meta.len(), std::sync::atomic::Ordering::Relaxed);
    app.record(TxRecord {
        id: id.clone(),
        name: name.clone(),
        path: up.target.to_string_lossy().to_string(),
        dir: "up".into(),
        device: device.clone(),
        size: meta.len(),
        at: now(),
        ok: true,
        ms: up.started.elapsed().as_millis() as u64,
    });
    app.emit(
        "transfer",
        serde_json::json!({"name": name, "size": meta.len(), "device": device, "dir": "up"}),
    );
    app.emit("files", serde_json::json!({}));
    Ok(Json(serde_json::json!({
        "ok": true,
        "name": name,
        "rel": crate::guard::display_rel(&PathBuf::from(&up.sid), &up.target),
    }))
    .into_response())
}

#[derive(Deserialize)]
pub struct SimpleQuery {
    pub sid: String,
    #[serde(default)]
    pub rel: String,
    pub name: String,
}

/// 整包上传：给不支持切片的环境用，一次写完。
pub async fn simple(
    State(app): State<Shared>,
    a: Auth,
    Query(q): Query<SimpleQuery>,
    body: Body,
) -> Result<Response, crate::routes::Fail> {
    a.require()?;
    if !can_write(&app, &q.sid) {
        return Err(crate::routes::denied("该目录为只读"));
    }
    let name = guard::sanitize_name(&q.name);
    let rel = if q.rel.is_empty() {
        name.clone()
    } else {
        format!("{}/{}", q.rel.trim_end_matches('/'), name)
    };
    let (root, dest) = crate::routes::files::target(&app, &q.sid, &rel)?;
    let dir = dest.parent().map(|p| p.to_path_buf()).unwrap_or(root);
    tokio::fs::create_dir_all(&dir).await?;
    let mode = app.cfg.read().overwrite.clone();
    let dest = unique_path(&dir, &name, &mode);
    let mut f = tokio::fs::File::create(&dest).await?;
    let mut stream = body.into_data_stream();
    let t0 = std::time::Instant::now();
    let mut total = 0u64;
    while let Some(part) = stream.next().await {
        let bytes = part.map_err(|e| crate::routes::Fail(StatusCode::BAD_REQUEST, e.to_string()))?;
        f.write_all(&bytes).await?;
        total += bytes.len() as u64;
    }
    f.flush().await?;
    drop(f);
    let device = a.device();
    let name = dest
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    app.record(TxRecord {
        id: uuid::Uuid::new_v4().to_string(),
        name: name.clone(),
        dir: "up".into(),
        path: dest.to_string_lossy().to_string(),
        device: device.clone(),
        size: total,
        at: now(),
        ok: true,
        ms: t0.elapsed().as_millis() as u64,
    });
    app.recv.fetch_add(total, std::sync::atomic::Ordering::Relaxed);
    app.emit(
        "transfer",
        serde_json::json!({"name": name, "size": total, "device": device, "dir": "up"}),
    );
    app.emit("files", serde_json::json!({}));
    Ok(Json(serde_json::json!({"ok": true, "size": total})).into_response())
}

pub async fn sha256_file(p: &PathBuf) -> Result<String, crate::routes::Fail> {
    use sha2::{Digest, Sha256};
    let mut f = tokio::fs::File::open(p).await?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = tokio::io::AsyncReadExt::read(&mut f, &mut buf).await?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// 文字发送走同一套事件，不需要单独文件。
pub fn text_event(t: &Text) -> serde_json::Value {
    serde_json::json!({"id": t.id, "body": t.body, "from": t.from, "at": t.at, "side": t.side})
}
