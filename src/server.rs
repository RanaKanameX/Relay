//! HTTP 服务与路由装配。

use crate::auth;
use crate::config::Config;
use crate::state::{App, Session};
use axum::extract::{ConnectInfo, FromRequestParts, Request, State};
use axum::http::header;
use axum::http::request::Parts;
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::Router;
use rust_embed::RustEmbed;
use std::net::SocketAddr;
use std::sync::Arc;

#[derive(RustEmbed)]
#[folder = "ui/"]
pub struct Ui;

pub type Shared = Arc<App>;

/// 请求上下文：来源地址、是否本机、当前会话。
pub struct Auth {
    pub ip: String,
    pub ua: String,
    pub local: bool,
    pub sid: Option<String>,
    pub sess: Option<Session>,
}

impl Auth {
    pub fn device(&self) -> String {
        self.sess
            .as_ref()
            .map(|s| s.name.clone())
            .unwrap_or_else(|| if self.local { "这台电脑".into() } else { "浏览器".into() })
    }
}

impl FromRequestParts<Shared> for Auth {
    type Rejection = (axum::http::StatusCode, &'static str);

    async fn from_request_parts(parts: &mut Parts, app: &Shared) -> Result<Self, Self::Rejection> {
        let ip = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|c| c.0.ip().to_string())
            .unwrap_or_else(|| "127.0.0.1".into());
        let local = is_local(&ip);
        let ua = parts
            .headers
            .get(header::USER_AGENT)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let sid = auth::cookie_value(&parts.headers);
        let sess = sid.as_deref().and_then(|s| auth::session_of(app, s));
        Ok(Auth { ip, ua, local, sid, sess })
    }
}

fn is_local(ip: &str) -> bool {
    ip == "127.0.0.1" || ip == "::1" || ip.starts_with("127.")
}

/// 需要登录：本机直通，远程要求有效会话。
impl Auth {
    pub fn require(&self) -> Result<(), crate::routes::Fail> {
        if self.local || self.sess.is_some() {
            Ok(())
        } else {
            Err(crate::routes::Fail(
                axum::http::StatusCode::UNAUTHORIZED,
                "需要先连接".into(),
            ))
        }
    }

    pub fn require_admin(&self) -> Result<(), crate::routes::Fail> {
        if self.local {
            Ok(())
        } else {
            Err(crate::routes::Fail(
                axum::http::StatusCode::FORBIDDEN,
                "仅本机可操作".into(),
            ))
        }
    }
}

pub fn build(app: Shared) -> Router {
    let api = Router::new()
        .route("/session", get(crate::routes::auth::session))
        .route("/auth", post(crate::routes::auth::login_key))
        .route("/auth/pair", post(crate::routes::auth::login_pair))
        .route("/logout", post(crate::routes::auth::logout))
        .route("/pair", get(crate::routes::auth::pair_info))
        .route("/shares", get(crate::routes::files::shares))
        .route("/files", get(crate::routes::files::list))
        .route("/outbox", get(crate::routes::files::outbox))
        .route("/download", get(crate::routes::files::download))
        .route("/preview", get(crate::routes::files::preview))
        .route("/entry", delete(crate::routes::files::remove))
        .route("/mkdir", post(crate::routes::files::mkdir))
        .route("/upload/init", post(crate::routes::upload::init))
        .route("/upload/simple", post(crate::routes::upload::simple))
        .route("/upload/{id}", put(crate::routes::upload::chunk))
        .route("/upload/{id}/done", post(crate::routes::upload::done))
        .route("/text", get(crate::routes::text::list).post(crate::routes::text::send))
        .route("/text/{id}", delete(crate::routes::text::remove))
        .route("/events", get(crate::routes::events::stream))
        .route("/qr", get(crate::routes::auth::qr))
        .route("/admin/settings", get(crate::routes::admin::get_settings).put(crate::routes::admin::put_settings))
        .route("/admin/stats", get(crate::routes::admin::stats))
        .route("/admin/shares", get(crate::routes::admin::list_shares).post(crate::routes::admin::add_share))
        .route("/admin/shares/{id}", delete(crate::routes::admin::del_share))
        .route("/admin/key", post(crate::routes::admin::rotate_key))
        .route("/admin/outbox/clear", post(crate::routes::admin::clear_outbox))
        .route("/admin/history/clear", post(crate::routes::admin::clear_history))
        .route("/admin/devices", get(crate::routes::admin::devices))
        .route("/admin/devices/{id}", delete(crate::routes::admin::kick))
        .route("/admin/browse", post(crate::routes::admin::pick_folder))
        .route("/admin/reveal", post(crate::routes::admin::reveal))
        .route("/admin/service", post(crate::routes::admin::set_service))
        .route("/admin/pair", post(crate::routes::auth::rotate_pair));

    let static_files = get(serve_static);

    Router::new()
        .nest("/api", api)
        .route("/", static_files.clone())
        .route("/p", static_files.clone())
        .route("/assets/{*path}", static_files)
        .fallback(serve_static)
        .layer(middleware::from_fn_with_state(app.clone(), service_gate))
        .layer(middleware::from_fn(log_req))
        .with_state(app)
}

/// 服务关闭时，除本机以外的请求一律拒绝：页面给一张提示页，接口返回 503。
async fn service_gate(
    State(app): State<Shared>,
    req: Request,
    next: Next,
) -> Response {
    if app.is_online() {
        return next.run(req).await;
    }
    let local = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| is_local(&c.0.ip().to_string()))
        .unwrap_or(true);
    if local {
        return next.run(req).await;
    }
    if req.uri().path().starts_with("/api/") {
        return (
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
            axum::Json(serde_json::json!({ "error": "服务未开启" })),
        )
            .into_response();
    }
    (
        axum::http::StatusCode::SERVICE_UNAVAILABLE,
        [(
            header::CONTENT_TYPE,
            "text/html; charset=utf-8",
        )],
        OFFLINE_PAGE,
    )
        .into_response()
}

const OFFLINE_PAGE: &str = r#"<!doctype html><html lang="zh-CN"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Relay · 服务未开启</title>
<style>
:root{color-scheme:light dark}
body{margin:0;min-height:100vh;display:flex;align-items:center;justify-content:center;
background:#FAF9F5;color:#1D1B18;font:15px/1.7 -apple-system,"Segoe UI","Noto Sans SC",sans-serif}
.card{max-width:320px;padding:0 24px;text-align:center}
h1{font-size:17px;font-weight:600;margin:0 0 8px}
p{margin:0;color:#6B6558;font-size:13.5px}
@media (prefers-color-scheme:dark){body{background:#161513;color:#EDE9E0}p{color:#9A9386}}
</style></head><body><div class="card"><h1>服务未开启</h1>
<p>这台电脑暂停了接收。请在电脑上打开 Relay，点击「开启服务」后再试。</p></div></body></html>"#;

async fn log_req(req: Request, next: Next) -> Response {
    let path = req.uri().path().to_string();
    let started = std::time::Instant::now();
    let res = next.run(req).await;
    if path.starts_with("/api/") && res.status().is_server_error() {
        eprintln!("[relay] {} {} {:?}", res.status(), path, started.elapsed());
    }
    res
}

async fn serve_static(uri: axum::extract::OriginalUri) -> Response {
    let raw = uri.0.path().trim_start_matches('/');
    let path = if raw == "p" || raw == "join" {
        "mobile.html"
    } else if raw.is_empty() || !raw.contains('.') {
        "index.html"
    } else {
        raw
    };
    match Ui::get(path) {
        Some(f) => {
            let mime = mime_guess::from_path(path).first_or_octet_stream();
            (
                [
                    (header::CONTENT_TYPE, mime.as_ref().to_string()),
                    (header::CACHE_CONTROL, "no-cache".to_string()),
                ],
                f.data.into_owned(),
            )
                .into_response()
        }
        None => (axum::http::StatusCode::NOT_FOUND, "not found").into_response(),
    }
}

/// 绑定端口，端口被占用时按设置自动顺延。
pub async fn bind(cfg: &Config) -> std::io::Result<(tokio::net::TcpListener, u16)> {
    let start = cfg.port;
    let tries = if cfg.auto_free_port { 20 } else { 1 };
    let mut last_err = None;
    for i in 0..tries {
        let port = start.saturating_add(i);
        match tokio::net::TcpListener::bind(("0.0.0.0", port)).await {
            Ok(l) => return Ok((l, port)),
            Err(e) => last_err = Some(e),
        }
    }
    Err(last_err.unwrap_or_else(|| std::io::Error::other("bind failed")))
}

pub async fn run(app: Shared, listener: tokio::net::TcpListener) -> anyhow::Result<()> {
    let router = build(app);
    axum::serve(
        listener,
        router.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}

/// 局域网地址，供界面与二维码使用。
///
/// 只认 IPv4：IPv6 链路本地地址需要 zone id，拼进 URL 必然打不开。
/// 先枚举网卡挑私有网段，再退回路由探测，最后才回退回环。
pub fn lan_ip() -> String {
    use std::net::Ipv4Addr;
    use std::time::{SystemTime, UNIX_EPOCH};

    // 网卡枚举有系统调用开销，缓存 5 秒即可。
    static CACHE: parking_lot::Mutex<(i64, String)> = parking_lot::Mutex::new((0, String::new()));
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    {
        let c = CACHE.lock();
        if !c.1.is_empty() && now_ms - c.0 < 5000 {
            return c.1.clone();
        }
    }

    // 私有网段排序：家用/办公路由 > 大内网 > 172.16/12 > 其他公网地址。
    fn rank(v4: &Ipv4Addr) -> u8 {
        let o = v4.octets();
        match (o[0], o[1]) {
            (192, 168) => 0,
            (10, _) => 1,
            (172, 16..=31) => 2,
            _ => 3,
        }
    }

    // 虚拟网卡（WSL、Hyper-V、VMware、Docker、各类 VPN）常是 172.16/12，
    // 排到真实网卡之后，避免把手机连不上的地址给出去。
    const VIRTUAL: [&str; 10] = [
        "vethernet", "hyper-v", "vmware", "virtualbox", "wsl", "docker", "loopback", "tap",
        "tailscale", "zerotier",
    ];

    let mut best: Option<(u8, Ipv4Addr)> = None;
    if let Ok(list) = local_ip_address::list_afinet_netifas() {
        for (name, ip) in list {
            let v4 = match ip {
                std::net::IpAddr::V4(v) => v,
                std::net::IpAddr::V6(_) => continue,
            };
            if v4.is_loopback() || v4.is_link_local() || v4.is_unspecified() || v4.is_broadcast() {
                continue;
            }
            let lower = name.to_lowercase();
            let virt = VIRTUAL.iter().any(|k| lower.contains(k));
            let r = rank(&v4) + if virt { 4 } else { 0 };
            if best.map_or(true, |(br, _)| r < br) {
                best = Some((r, v4));
            }
        }
    }

    let ip = match best {
        Some((_, v4)) => v4.to_string(),
        None => {
            // 网卡枚举拿不到时，用一次 UDP connect 让系统选出口地址（不会真的发包）。
            let mut found = None;
            for probe in ["223.5.5.5:80", "114.114.114.114:80", "8.8.8.8:80"] {
                if let Ok(s) = std::net::UdpSocket::bind("0.0.0.0:0") {
                    if s.connect(probe).is_ok() {
                        if let Ok(addr) = s.local_addr() {
                            if let std::net::IpAddr::V4(v4) = addr.ip() {
                                if !v4.is_loopback() && !v4.is_unspecified() {
                                    found = Some(v4.to_string());
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            found.unwrap_or_else(|| "127.0.0.1".to_string())
        }
    };

    *CACHE.lock() = (now_ms, ip.clone());
    ip
}

/// 是否取到了可用的局域网地址。
pub fn has_lan_ip() -> bool {
    lan_ip() != "127.0.0.1"
}

#[allow(dead_code)]
pub async fn state_of(app: &State<Shared>) -> &Shared {
    &app.0
}
