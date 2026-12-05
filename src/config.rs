//! 配置与目录解析。
//!
//! 目录规则：程序目录内 `data\` 存配置、历史、日志；`outbox\` 存发送暂存。
//! 程序目录不可写时（例如装在 Program Files），两者回退到 `%APPDATA%\Relay`。

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Share {
    pub id: String,
    pub path: String,
    pub writable: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    pub port: u16,
    pub device_name: String,
    pub theme: String,
    pub language: String,
    pub key: String,
    pub pair_ttl_secs: u64,
    pub pair_max_tries: u32,
    pub idle_timeout_min: u64,
    pub shares: Vec<Share>,
    pub recv_dir: String,
    pub outbox_dir: String,
    pub keep_days: u32,
    pub cap_gb: u32,
    pub overwrite: String,
    pub verify: bool,
    pub allow_upload: bool,
    pub allow_delete: bool,
    pub allow_mkdir: bool,
    pub max_file_gb: u32,
    pub auto_free_port: bool,
    pub autostart: bool,
    pub tray: bool,
    pub notify: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            port: 55855,
            device_name: hostname(),
            theme: "system".into(),
            language: "zh".into(),
            key: new_key(),
            pair_ttl_secs: 300,
            pair_max_tries: 5,
            idle_timeout_min: 30,
            shares: vec![],
            recv_dir: default_recv().to_string_lossy().to_string(),
            outbox_dir: String::new(), // 空 = 用默认程序目录下的 outbox
            keep_days: 7,
            cap_gb: 20,
            overwrite: "suffix".into(),
            verify: true,
            allow_upload: true,
            allow_delete: false,
            allow_mkdir: true,
            max_file_gb: 4,
            auto_free_port: true,
            autostart: true,
            tray: true,
            notify: true,
        }
    }
}

/// 32 字节随机密钥，十六进制表示。
pub fn new_key() -> String {
    use rand::RngCore;
    let mut b = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut b);
    hex::encode(b)
}

fn hostname() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "RELAY".into())
        .to_uppercase()
}

/// 程序自身所在目录。
pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn writable(dir: &Path) -> bool {
    if fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(".relay-write-test");
    match fs::write(&probe, b"1") {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// 默认接收目录：程序目录内 `Download`；不可写时回退系统「下载」文件夹。
pub fn default_recv() -> PathBuf {
    let local = exe_dir().join("Download");
    if writable(&local) {
        return local;
    }
    if let Some(d) = dirs::download_dir() {
        let _ = fs::create_dir_all(&d);
        return d;
    }
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    let d = home.join("Downloads");
    let _ = fs::create_dir_all(&d);
    d
}

/// 数据目录：优先程序目录内 `data`，不可写则回退 `%APPDATA%\Relay\data`。
pub fn data_dir() -> PathBuf {
    let local = exe_dir().join("data");
    if writable(&local) {
        return local;
    }
    let roaming = dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Relay")
        .join("data");
    let _ = fs::create_dir_all(&roaming);
    roaming
}

/// 默认暂存目录：程序目录内 `outbox`，不可写则回退 `%APPDATA%\Relay\outbox`。
pub fn default_outbox() -> PathBuf {
    let local = exe_dir().join("outbox");
    if writable(&local) {
        return local;
    }
    let roaming = dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Relay")
        .join("outbox");
    let _ = fs::create_dir_all(&roaming);
    roaming
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

pub fn load() -> Config {
    let p = config_path();
    let mut cfg = match fs::read_to_string(&p) {
        Ok(s) => serde_json::from_str::<Config>(&s).unwrap_or_default(),
        Err(_) => {
            let c = Config::default();
            let _ = save(&c);
            return c;
        }
    };
    // 旧版本的默认接收位置是 `%USERPROFILE%\Relay`，统一迁到新的默认目录。
    let legacy = dirs::home_dir()
        .map(|h| h.join("Relay").to_string_lossy().to_string())
        .unwrap_or_default();
    if cfg.recv_dir.trim().is_empty() || cfg.recv_dir.trim() == legacy {
        cfg.recv_dir = default_recv().to_string_lossy().to_string();
        let _ = save(&cfg);
    }
    cfg
}

pub fn save(cfg: &Config) -> std::io::Result<()> {
    let dir = data_dir();
    fs::create_dir_all(&dir)?;
    let s = serde_json::to_string_pretty(cfg).map_err(std::io::Error::other)?;
    fs::write(dir.join("config.json"), s)
}

/// 解析配置里的暂存目录，空值走默认。
pub fn outbox_path(cfg: &Config) -> PathBuf {
    let raw = cfg.outbox_dir.trim();
    if raw.is_empty() {
        default_outbox()
    } else {
        PathBuf::from(raw)
    }
}
