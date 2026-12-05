//! 运行时状态。

use crate::config::{self, Config, Share};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::broadcast;

#[derive(Clone, Debug, Serialize)]
pub struct Session {
    pub id: String,
    pub name: String,
    pub ip: String,
    pub ua: String,
    pub method: String,
    pub created: u64,
    pub last_seen: u64,
    #[serde(skip)]
    pub local: bool,
}

#[derive(Clone, Debug)]
pub struct Pair {
    pub code: String,
    pub expires: Instant,
    pub tries: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Text {
    pub id: String,
    pub body: String,
    pub from: String,
    pub at: u64,
    /// `pc` 表示电脑端发出，`web` 表示浏览器端发出
    pub side: String,
}

#[derive(Clone, Debug)]
pub struct Upload {
    pub id: String,
    pub tmp: PathBuf,
    pub target: PathBuf,
    pub size: u64,
    pub written: u64,
    pub sid: String,
    pub rel: String,
    /// 开始接收的时刻，用于记录传输耗时。
    pub started: std::time::Instant,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TxRecord {
    pub id: String,
    pub name: String,
    pub dir: String, // up | down | send
    pub device: String,
    pub size: u64,
    pub at: u64,
    pub ok: bool,
    pub ms: u64,
    /// 本机绝对路径。「传输」页的「打开位置」直接用它定位，
    /// 不再靠目录配置加文件名反推（共享目录、子目录上传会推错）。
    /// 旧版历史记录没有该字段，读出来是空串。
    #[serde(default)]
    pub path: String,
}

/// 实际监听端口（可能因占用顺延）。
pub static PORT: AtomicU16 = AtomicU16::new(55855);

pub struct App {
    pub started: Instant,
    pub cfg: RwLock<Config>,
    pub sessions: RwLock<HashMap<String, Session>>,
    pub pair: RwLock<Option<Pair>>,
    pub texts: RwLock<Vec<Text>>,
    pub uploads: RwLock<HashMap<String, Upload>>,
    pub history: RwLock<Vec<TxRecord>>,
    pub tx: broadcast::Sender<String>,
    /// 服务开关：关闭后只允许本机访问，其他设备一律拒绝。
    pub online: AtomicBool,
    pub sent: AtomicU64,
    pub recv: AtomicU64,
}

impl App {
    pub fn new(cfg: Config) -> Self {
        let (tx, _) = broadcast::channel(256);
        let online = cfg.autostart;
        let texts = load_json::<Vec<Text>>(&config::data_dir().join("text.json")).unwrap_or_default();
        let history =
            load_json::<Vec<TxRecord>>(&config::data_dir().join("history.json")).unwrap_or_default();
        App {
            started: Instant::now(),
            cfg: RwLock::new(cfg),
            sessions: RwLock::new(HashMap::new()),
            pair: RwLock::new(None),
            texts: RwLock::new(texts),
            uploads: RwLock::new(HashMap::new()),
            history: RwLock::new(history),
            tx,
            online: AtomicBool::new(online),
            sent: AtomicU64::new(0),
            recv: AtomicU64::new(0),
        }
    }

    pub fn outbox(&self) -> PathBuf {
        config::outbox_path(&self.cfg.read())
    }

    /// 浏览器上传的落点。未设置时用程序目录下的 Download。
    pub fn inbox(&self) -> PathBuf {
        let raw = self.cfg.read().recv_dir.trim().to_string();
        let p = if raw.is_empty() {
            config::default_recv()
        } else {
            PathBuf::from(raw)
        };
        let _ = std::fs::create_dir_all(&p);
        p
    }

    pub fn is_online(&self) -> bool {
        self.online.load(Ordering::Relaxed)
    }

    /// 广播一条 SSE 事件；接收端不存在时忽略。
    pub fn emit(&self, kind: &str, data: serde_json::Value) {
        let payload = serde_json::json!({ "type": kind, "data": data }).to_string();
        let _ = self.tx.send(payload);
    }

    pub fn find_share(&self, id: &str) -> Option<Share> {
        self.cfg.read().shares.iter().find(|s| s.id == id).cloned()
    }

    pub fn persist_texts(&self) {
        let list = self.texts.read().clone();
        let mut list = list;
        if list.len() > 200 {
            list.truncate(200);
        }
        save_json(&config::data_dir().join("text.json"), &list);
    }

    pub fn persist_history(&self) {
        let mut list = self.history.read().clone();
        if list.len() > 400 {
            list.truncate(400);
        }
        save_json(&config::data_dir().join("history.json"), &list);
    }

    pub fn record(&self, r: TxRecord) {
        if r.ok && self.cfg.read().notify {
            crate::notify::transfer(&r.dir, &r.name, r.size, &r.device);
        }
        {
            let mut h = self.history.write();
            h.insert(0, r);
            if h.len() > 400 {
                h.truncate(400);
            }
        }
        self.persist_history();
    }

    /// 清理过期会话。
    pub fn sweep_sessions(&self) {
        let idle = self.cfg.read().idle_timeout_min;
        if idle == 0 {
            return;
        }
        let now = now();
        let mut s = self.sessions.write();
        s.retain(|_, v| now.saturating_sub(v.last_seen) < idle * 60);
    }

    pub fn uptime(&self) -> Duration {
        self.started.elapsed()
    }
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn load_json<T: for<'a> Deserialize<'a>>(p: &PathBuf) -> Option<T> {
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok())
}

pub fn save_json<T: Serialize>(p: &PathBuf, v: &T) {
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(s) = serde_json::to_string(v) {
        let _ = std::fs::write(p, s);
    }
}

/// 让计数器随事件推进，供前端显示累计流量。
pub fn bump(counter: &AtomicU64, n: u64) {
    counter.fetch_add(n, Ordering::Relaxed);
}
