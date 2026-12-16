//! 本机 HTTP 客户端：复用既有 axum 后端（仅监听 127.0.0.1）。

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const CHUNK: usize = 8 * 1024 * 1024;

#[derive(Clone)]
pub struct Api {
    base: String,
    agent: ureq::Agent,
}

impl Api {
    pub fn new(port: u16) -> Api {
        let cfg = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(120)))
            .build();
        Api {
            base: format!("http://127.0.0.1:{port}"),
            agent: ureq::Agent::new_with_config(cfg),
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base, path)
    }

    fn finish(resp: ureq::http::Response<ureq::Body>) -> Result<Value, String> {
        let status = resp.status().as_u16();
        let mut resp = resp;
        let text = resp
            .body_mut()
            .read_to_string()
            .map_err(|e| e.to_string())?;
        let data: Value = if text.trim().is_empty() {
            Value::Null
        } else {
            serde_json::from_str(&text).unwrap_or_else(|_| json!({ "error": text }))
        };
        if status >= 400 {
            let msg = data
                .get("error")
                .and_then(|v| v.as_str())
                .unwrap_or("请求失败")
                .to_string();
            return Err(msg);
        }
        Ok(data)
    }

    pub fn get(&self, path: &str) -> Result<Value, String> {
        let resp = self.agent.get(self.url(path)).call().map_err(|e| e.to_string())?;
        Self::finish(resp)
    }

    pub fn post(&self, path: &str, body: Value) -> Result<Value, String> {
        let resp = self
            .agent
            .post(self.url(path))
            .send_json(body)
            .map_err(|e| e.to_string())?;
        Self::finish(resp)
    }

    pub fn put(&self, path: &str, body: Value) -> Result<Value, String> {
        let resp = self
            .agent
            .put(self.url(path))
            .send_json(body)
            .map_err(|e| e.to_string())?;
        Self::finish(resp)
    }

    pub fn delete(&self, path: &str) -> Result<Value, String> {
        let resp = self
            .agent
            .delete(self.url(path))
            .call()
            .map_err(|e| e.to_string())?;
        Self::finish(resp)
    }

    /// 打开 SSE 事件流，返回逐行读取器。
    pub fn events(&self) -> Result<Box<dyn std::io::Read + Send>, String> {
        let resp = self
            .agent
            .get(self.url("/api/events"))
            .call()
            .map_err(|e| e.to_string())?;
        if resp.status().as_u16() >= 400 {
            return Err("事件流连接失败".into());
        }
        let reader = resp.into_body().into_reader();
        Ok(Box::new(reader))
    }

    fn put_chunk(&self, id: &str, off: u64, bytes: &[u8]) -> Result<Value, String> {
        let resp = self
            .agent
            .put(self.url(&format!("/api/upload/{id}?off={off}")))
            .header("content-type", "application/octet-stream")
            .send(bytes)
            .map_err(|e| e.to_string())?;
        Self::finish(resp)
    }

    /// 把文件上传到「发送暂存」。整个流程在调用线程内同步完成。
    pub fn upload_outbox(
        &self,
        path: &Path,
        name: &str,
        size: u64,
        cancel: &AtomicBool,
        mut progress: impl FnMut(u64),
    ) -> Result<(), String> {
        let init = self.post(
            "/api/upload/init",
            json!({ "sid": "__outbox", "rel": "", "name": name, "size": size }),
        )?;
        let id = init
            .get("id")
            .and_then(|v| v.as_str())
            .ok_or("上传任务创建失败")?
            .to_string();
        let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
        let mut off = 0u64;
        let started = Instant::now();
        progress(0);
        while off < size {
            if cancel.load(Ordering::Relaxed) {
                return Err("已取消".into());
            }
            let want = (size - off).min(CHUNK as u64) as usize;
            let mut buf = vec![0u8; want];
            file.read_exact(&mut buf).map_err(|e| e.to_string())?;
            self.put_chunk(&id, off, &buf)?;
            off += want as u64;
            progress(off);
        }
        let _ = started;
        let sha = sha256_file(path)?;
        self.post(&format!("/api/upload/{id}/done"), json!({ "sha256": sha }))?;
        Ok(())
    }
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 512 * 1024];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}
