//! 文件列表、下载、预览、删除与新建文件夹。

use crate::guard;
use crate::server::{Auth, Shared};
use crate::state::{now, App};
use axum::body::Body;
use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use futures_util::StreamExt;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio_util::io::ReaderStream;

pub const OUTBOX: &str = "__outbox";
/// 浏览器上传的落点，对应设置里的「接收位置」。
pub const INBOX: &str = "__inbox";

#[derive(Deserialize)]
pub struct Loc {
    pub sid: String,
    #[serde(default)]
    pub rel: String,
}

#[derive(serde::Serialize)]
pub struct Entry {
    pub name: String,
    pub dir: bool,
    pub size: u64,
    pub mtime: u64,
    pub count: Option<u64>,
}

/// 解析请求指向的根目录与目标路径。
pub fn target(app: &App, sid: &str, rel: &str) -> Result<(PathBuf, PathBuf), crate::routes::Fail> {
    if sid == OUTBOX || sid == INBOX {
        let root = if sid == OUTBOX { app.outbox() } else { app.inbox() };
        let p = guard::resolve(&root, rel).ok_or_else(|| crate::routes::denied("路径不合法"))?;
        return Ok((root, p));
    }
    let share = app
        .find_share(sid)
        .ok_or_else(|| crate::routes::gone("共享目录不存在"))?;
    let root = PathBuf::from(&share.path);
    let p = guard::resolve(&root, rel).ok_or_else(|| crate::routes::denied("路径不合法"))?;
    Ok((root, p))
}

fn writable(app: &App, sid: &str) -> bool {
    if sid == OUTBOX {
        return true;
    }
    if sid == INBOX {
        return app.cfg.read().allow_upload;
    }
    app.find_share(sid).map(|s| s.writable).unwrap_or(false)
}

/// guest 可见的共享目录清单（只给名字与权限，不暴露完整路径）。
pub async fn shares(State(app): State<Shared>, a: Auth) -> Result<Response, crate::routes::Fail> {
    a.require()?;
    let list: Vec<_> = app
        .cfg
        .read()
        .shares
        .iter()
        .map(|s| {
            let p = PathBuf::from(&s.path);
            let name = p
                .file_name()
                .map(|x| x.to_string_lossy().to_string())
                .unwrap_or_else(|| s.path.clone());
            serde_json::json!({"id": s.id, "name": name, "writable": s.writable})
        })
        .collect();
    Ok(Json(serde_json::json!({"items": list})).into_response())
}

pub async fn list(
    State(app): State<Shared>,
    a: Auth,
    Query(q): Query<Loc>,
) -> Result<Response, crate::routes::Fail> {
    a.require()?;
    if q.sid.is_empty() {
        return outbox(State(app), a).await;
    }
    let (_root, dir) = target(&app, &q.sid, &q.rel)?;
    if !dir.is_dir() {
        return Err(crate::routes::gone("目录不存在"));
    }
    let mut rd = tokio::fs::read_dir(&dir).await?;
    let mut entries = Vec::new();
    while let Some(e) = rd.next_entry().await? {
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with(".relay") {
            continue;
        }
        let meta = match e.metadata().await {
            Ok(m) => m,
            Err(_) => continue,
        };
        let is_dir = meta.is_dir();
        let count = if is_dir {
            let mut n = 0u64;
            if let Ok(mut sub) = tokio::fs::read_dir(e.path()).await {
                while let Ok(Some(_)) = sub.next_entry().await {
                    n += 1;
                    if n >= 5000 {
                        break;
                    }
                }
            }
            Some(n)
        } else {
            None
        };
        entries.push(Entry {
            name,
            dir: is_dir,
            size: if is_dir { 0 } else { meta.len() },
            mtime: mtime_of(&meta),
            count,
        });
    }
    entries.sort_by(|x, y| match (x.dir, y.dir) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => x.name.to_lowercase().cmp(&y.name.to_lowercase()),
    });
    Ok(Json(serde_json::json!({
        "sid": q.sid,
        "rel": q.rel,
        "writable": writable(&app, &q.sid),
        "entries": entries,
    }))
    .into_response())
}

pub async fn outbox(State(app): State<Shared>, a: Auth) -> Result<Response, crate::routes::Fail> {
    a.require()?;
    let root = app.outbox();
    let _ = tokio::fs::create_dir_all(&root).await;
    let keep = app.cfg.read().keep_days;
    let mut entries = Vec::new();
    if let Ok(mut rd) = tokio::fs::read_dir(&root).await {
        while let Some(e) = rd.next_entry().await? {
            let meta = match e.metadata().await {
                Ok(m) => m,
                Err(_) => continue,
            };
            if meta.is_dir() {
                continue;
            }
            let mtime = mtime_of(&meta);
            if keep > 0 && now().saturating_sub(mtime) > keep as u64 * 86400 {
                let _ = tokio::fs::remove_file(e.path()).await;
                continue;
            }
            entries.push(Entry {
                name: e.file_name().to_string_lossy().to_string(),
                dir: false,
                size: meta.len(),
                mtime,
                count: None,
            });
        }
    }
    entries.sort_by(|a, b| b.mtime.cmp(&a.mtime));
    Ok(Json(serde_json::json!({
        "sid": OUTBOX,
        "rel": "",
        "writable": true,
        "entries": entries,
        "keepDays": keep,
    }))
    .into_response())
}

/// 下载计量：响应体结束或被丢弃时落一条传输记录，字节数取自实际发出的分片。
struct Meter {
    app: Shared,
    name: String,
    /// 本机源文件路径，供「传输」页定位使用。
    path: String,
    device: String,
    started: std::time::Instant,
    moved: Arc<AtomicU64>,
}

impl Drop for Meter {
    fn drop(&mut self) {
        let moved = self.moved.load(Ordering::Relaxed);
        if moved == 0 {
            return;
        }
        let ms = self.started.elapsed().as_millis() as u64;
        self.app.record(crate::state::TxRecord {
            id: uuid::Uuid::new_v4().to_string(),
            name: self.name.clone(),
            path: self.path.clone(),
            dir: "down".into(),
            device: self.device.clone(),
            size: moved,
            at: now(),
            ok: true,
            ms,
        });
        self.app.emit(
            "transfer",
            serde_json::json!({"name": self.name, "size": moved, "device": self.device, "dir": "down"}),
        );
    }
}

/// 把文件流包成带计量的响应体。
fn metered<S>(stream: S, meter: Arc<Meter>) -> impl futures_util::Stream<Item = Result<axum::body::Bytes, std::io::Error>>
where
    S: futures_util::Stream<Item = Result<axum::body::Bytes, std::io::Error>>,
{
    stream.map(move |chunk| {
        if let Ok(ref b) = chunk {
            meter.moved.fetch_add(b.len() as u64, Ordering::Relaxed);
            meter.app.sent.fetch_add(b.len() as u64, Ordering::Relaxed);
        }
        chunk
    })
}

pub async fn download(
    State(app): State<Shared>,
    a: Auth,
    Query(q): Query<Loc>,
    headers: HeaderMap,
) -> Result<Response, crate::routes::Fail> {
    a.require()?;
    let (_root, path) = target(&app, &q.sid, &q.rel)?;
    let meta = tokio::fs::metadata(&path).await.map_err(|_| crate::routes::gone("文件不存在"))?;
    if meta.is_dir() {
        return Err(crate::routes::bad("不能下载目录"));
    }
    let total = meta.len();
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "download".into());
    let mime = mime_guess::from_path(&path).first_or_octet_stream();
    let range = headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| parse_range(v, total));

    let meter = Arc::new(Meter {
        app: app.clone(),
        name: name.clone(),
        path: path.to_string_lossy().to_string(),
        device: a.device(),
        started: std::time::Instant::now(),
        moved: Arc::new(AtomicU64::new(0)),
    });

    if let Some((start, end)) = range {
        let mut f = tokio::fs::File::open(&path).await?;
        f.seek(std::io::SeekFrom::Start(start)).await?;
        let len = end - start + 1;
        let stream = metered(ReaderStream::new(f.take(len)), meter.clone());
        let body = Body::from_stream(stream);
        let disposition = format!(
            "attachment; filename*=UTF-8''{}",
            percent_encoding::utf8_percent_encode(&name, percent_encoding::NON_ALPHANUMERIC)
        );
        let headers = [
            (header::CONTENT_TYPE, mime.as_ref().to_string()),
            (header::CONTENT_RANGE, format!("bytes {start}-{end}/{total}")),
            (header::ACCEPT_RANGES, "bytes".into()),
            (header::CONTENT_LENGTH, len.to_string()),
            (header::CONTENT_DISPOSITION, disposition),
        ];
        return Ok((StatusCode::PARTIAL_CONTENT, headers, body).into_response());
    }

    let f = tokio::fs::File::open(&path).await?;
    let body = Body::from_stream(metered(ReaderStream::new(f), meter));
    let disposition = format!(
        "attachment; filename*=UTF-8''{}",
        percent_encoding::utf8_percent_encode(&name, percent_encoding::NON_ALPHANUMERIC)
    );
    let headers = [
        (header::CONTENT_TYPE, mime.as_ref().to_string()),
        (header::ACCEPT_RANGES, "bytes".into()),
        (header::CONTENT_LENGTH, total.to_string()),
        (header::CONTENT_DISPOSITION, disposition),
    ];
    Ok((headers, body).into_response())
}

fn parse_range(v: &str, total: u64) -> Option<(u64, u64)> {
    let v = v.trim();
    let rest = v.strip_prefix("bytes=")?;
    let (a, b) = rest.split_once('-')?;
    let start: u64 = a.trim().parse().ok()?;
    let end = if b.trim().is_empty() {
        total.saturating_sub(1)
    } else {
        b.trim().parse::<u64>().ok()?.min(total.saturating_sub(1))
    };
    if start > end {
        return None;
    }
    Some((start, end))
}

/// 内联预览：图片、文本、PDF 直接返回，其他类型交给前端降级页。
pub async fn preview(
    State(app): State<Shared>,
    a: Auth,
    Query(q): Query<Loc>,
) -> Result<Response, crate::routes::Fail> {
    a.require()?;
    let (_root, path) = target(&app, &q.sid, &q.rel)?;
    let meta = tokio::fs::metadata(&path).await.map_err(|_| crate::routes::gone("文件不存在"))?;
    if meta.is_dir() {
        return Err(crate::routes::bad("目录无法预览"));
    }
    if meta.len() > 64 * 1024 * 1024 {
        return Err(crate::routes::bad("文件过大，请下载后查看"));
    }
    let mime = mime_guess::from_path(&path).first_or_octet_stream();
    let bytes = tokio::fs::read(&path).await?;
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    Ok((
        [
            (header::CONTENT_TYPE, mime.as_ref().to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!(
                    "inline; filename*=UTF-8''{}",
                    percent_encoding::utf8_percent_encode(&name, percent_encoding::NON_ALPHANUMERIC)
                ),
            ),
        ],
        bytes,
    )
        .into_response())
}

#[derive(Deserialize)]
pub struct MkdirReq {
    pub sid: String,
    pub rel: String,
    pub name: String,
}

pub async fn mkdir(
    State(app): State<Shared>,
    a: Auth,
    Json(req): Json<MkdirReq>,
) -> Result<Response, crate::routes::Fail> {
    a.require()?;
    if !app.cfg.read().allow_mkdir {
        return Err(crate::routes::denied("已关闭新建文件夹"));
    }
    if !writable(&app, &req.sid) {
        return Err(crate::routes::denied("该目录为只读"));
    }
    let name = guard::sanitize_name(&req.name);
    let rel = if req.rel.is_empty() {
        name
    } else {
        format!("{}/{}", req.rel.trim_end_matches('/'), name)
    };
    let (_root, p) = target(&app, &req.sid, &rel)?;
    tokio::fs::create_dir_all(&p).await?;
    app.emit("files", serde_json::json!({}));
    Ok(Json(serde_json::json!({"ok": true, "rel": rel})).into_response())
}

pub async fn remove(
    State(app): State<Shared>,
    a: Auth,
    Query(q): Query<Loc>,
) -> Result<Response, crate::routes::Fail> {
    a.require()?;
    if !app.cfg.read().allow_delete {
        return Err(crate::routes::denied("已关闭删除"));
    }
    if !writable(&app, &q.sid) {
        return Err(crate::routes::denied("该目录为只读"));
    }
    let (_root, p) = target(&app, &q.sid, &q.rel)?;
    if q.rel.trim_matches('/').is_empty() {
        return Err(crate::routes::bad("不能删除目录本身"));
    }
    if !p.exists() {
        return Err(crate::routes::gone("文件或目录不存在"));
    }
    if p.is_dir() {
        tokio::fs::remove_dir_all(&p).await?;
    } else {
        tokio::fs::remove_file(&p).await?;
    }
    app.emit("files", serde_json::json!({}));
    Ok(Json(serde_json::json!({"ok": true})).into_response())
}

/// 共享目录数与文件数，用于页面副标题。
pub fn counts(app: &App) -> (usize, usize) {
    let shares = app.cfg.read().shares.clone();
    let mut files = 0;
    for s in &shares {
        if let Ok(rd) = std::fs::read_dir(Path::new(&s.path)) {
            files += rd.filter_map(|e| e.ok()).filter(|e| e.path().is_file()).count();
        }
    }
    (shares.len(), files)
}

fn mtime_of(meta: &std::fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
