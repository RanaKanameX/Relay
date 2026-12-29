//! 应用状态与数据加载：GPUI 只做视图，数据全部复用本机 axum 接口。

use std::io::BufRead as _;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::AppContext as _;
use gpui::{px, ClipboardItem, Context, Entity, ScrollHandle, Window};
use serde::Deserialize;
use serde_json::{json, Value};

use super::api::Api;
use super::i18n::{tf, tm, Lang};
use super::kit::{input_style, Ui};
use super::text_input::TextInput;
use super::theme::{self, ThemeMode};
use super::TrayAction;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    Connect,
    Transfers,
    Text,
    Shared,
    Settings,
    About,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    Run,
    Ok,
    Fail,
}

#[derive(Clone, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Cfg {
    pub theme: String,
    pub language: String,
    pub device_name: String,
    pub port: u16,
    pub auto_free_port: bool,
    pub autostart: bool,
    pub online: bool,
    pub tray: bool,
    pub notify: bool,
    pub idle_timeout: u64,
    pub pair_ttl: u64,
    pub pair_tries: u64,
    pub allow_upload: bool,
    pub allow_delete: bool,
    pub allow_mkdir: bool,
    pub max_file_gb: u64,
    pub recv_dir: String,
    pub overwrite: String,
    pub verify: bool,
    pub outbox_dir: String,
    pub keep_days: u32,
    pub cap_gb: u32,
    pub data_dir: String,
    pub exe_dir: String,
    pub key: String,
    pub lan_ip: String,
    pub lan_ok: bool,
    pub share_count: u64,
    pub file_count: u64,
    pub outbox_bytes: u64,
    pub free_space: String,
    pub version: String,
    pub started: u64,
}

#[derive(Clone, Deserialize, Default)]
#[serde(default)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub ip: String,
    #[serde(default)]
    pub ua: String,
    pub method: String,
    pub created: u64,
    pub last_seen: u64,
    pub local: bool,
}

#[derive(Clone, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct TextItem {
    pub id: String,
    pub body: String,
    pub from: String,
    pub at: u64,
    pub side: String,
}

#[derive(Clone, Deserialize, Default)]
#[serde(default)]
pub struct TxRecord {
    pub id: String,
    pub name: String,
    pub dir: String,
    pub device: String,
    pub size: u64,
    pub at: u64,
    pub ok: bool,
    pub ms: u64,
    pub path: String,
}

#[derive(Clone, Deserialize, Default)]
#[serde(default)]
pub struct ShareRow {
    pub id: String,
    pub path: String,
    pub writable: bool,
    pub count: u64,
    pub size: u64,
    pub mtime: u64,
}

#[derive(Clone, Deserialize, Default)]
#[serde(default)]
pub struct Stats {
    pub uptime: u64,
    pub sent: u64,
    pub recv: u64,
    pub sessions: u64,
    pub history: Vec<TxRecord>,
}

#[derive(Clone, Deserialize, Default)]
#[serde(default)]
pub struct PairInfo {
    pub code: String,
    pub raw: String,
    pub left: u64,
}

#[derive(Clone)]
pub struct SendTask {
    pub id: u64,
    pub name: String,
    pub size: u64,
    pub sent: u64,
    pub speed: f64,
    pub done: bool,
    pub failed: bool,
    pub cancel: Arc<AtomicBool>,
}

pub struct UpMsg {
    pub id: u64,
    pub sent: u64,
    pub speed: f64,
    pub done: bool,
    pub failed: bool,
    pub err: Option<String>,
}

pub struct RelayApp {
    pub port: u16,
    pub api: Api,
    pub view: View,
    pub scroll_handle: ScrollHandle,
    pub cfg: Cfg,
    pub devices: Vec<Device>,
    pub texts: Vec<TextItem>,
    pub hist: Vec<TxRecord>,
    pub shares: Vec<ShareRow>,
    pub stats: Stats,
    pub sends: Vec<SendTask>,
    pub samples: Vec<f32>,
    pub last_net: u64,
    pub filter: Filter,
    pub pair: PairInfo,
    pub grid: Option<Arc<super::qr::Grid>>,
    pub mode: ThemeMode,
    pub lang: Lang,
    pub toast: Option<(String, Instant)>,
    pub device_input: Entity<TextInput>,
    pub port_input: Entity<TextInput>,
    pub outbox_input: Entity<TextInput>,
    pub composer: Entity<TextInput>,
    pub up_tx: async_channel::Sender<UpMsg>,
    pub next_send: u64,
    pub batch: usize,
    pub batch_done: usize,
    pub loaded: bool,
}

impl RelayApp {
    pub fn new(port: u16, window: &mut Window, cx: &mut Context<Self>) -> RelayApp {
        let api = Api::new(port);
        let (dev_tx, dev_rx) = async_channel::unbounded();
        let (port_tx, port_rx) = async_channel::unbounded();
        let (out_tx, out_rx) = async_channel::unbounded();
        let (com_tx, com_rx) = async_channel::unbounded();
        let device_input = cx.new(|cx| {
            TextInput::new(
                input_style(&Ui::new(theme::theme(false), Lang::Zh), false, 12.5),
                "",
                Some(dev_tx),
                cx,
            )
        });
        let port_input = cx.new(|cx| {
            let mut style = input_style(&Ui::new(theme::theme(false), Lang::Zh), false, 12.5);
            style.font = theme::mono(gpui::FontWeight::NORMAL);
            TextInput::new(style, "", Some(port_tx), cx)
        });
        let outbox_input = cx.new(|cx| {
            let mut style = input_style(&Ui::new(theme::theme(false), Lang::Zh), false, 12.5);
            style.font = theme::mono(gpui::FontWeight::NORMAL);
            TextInput::new(style, "", Some(out_tx), cx)
        });
        let composer = cx.new(|cx| {
            TextInput::new(
                input_style(&Ui::new(theme::theme(false), Lang::Zh), true, 13.5),
                "输入文字",
                Some(com_tx),
                cx,
            )
        });
        let (up_tx, up_rx) = async_channel::unbounded::<UpMsg>();
        let (ev_tx, ev_rx) = async_channel::unbounded::<Value>();

        let app = RelayApp {
            port,
            api: api.clone(),
            view: View::Connect,
            scroll_handle: ScrollHandle::new(),
            cfg: Cfg {
                port,
                data_dir: String::new(),
                recv_dir: String::new(),
                outbox_dir: String::new(),
                overwrite: "suffix".into(),
                verify: true,
                keep_days: 7,
                cap_gb: 20,
                version: "0.10.3".into(),
                pair_ttl: 5,
                pair_tries: 5,
                idle_timeout: 30,
                max_file_gb: 4,
                ..Default::default()
            },
            devices: vec![],
            texts: vec![],
            hist: vec![],
            shares: vec![],
            stats: Stats::default(),
            sends: vec![],
            samples: vec![],
            last_net: 0,
            filter: Filter::All,
            pair: PairInfo::default(),
            grid: None,
            mode: ThemeMode::System,
            lang: Lang::Zh,
            toast: None,
            device_input,
            port_input,
            outbox_input,
            composer,
            up_tx,
            next_send: 1,
            batch: 0,
            batch_done: 0,
            loaded: false,
        };

        // 回车确认的三个设置输入。
        let weak = cx.entity().downgrade();
        // 事件流。
        let stream_api = api.clone();
        std::thread::spawn(move || {
            let api = stream_api;
            loop {
                match api.events() {
                    Ok(reader) => {
                        let mut data = String::new();
                        for line in std::io::BufReader::new(reader).lines() {
                            let Ok(line) = line else { break };
                            if line.is_empty() {
                                if !data.is_empty() {
                                    if let Ok(v) = serde_json::from_str::<Value>(&data) {
                                        let _ = ev_tx.try_send(v);
                                    }
                                    data.clear();
                                }
                                continue;
                            }
                            if let Some(rest) = line.strip_prefix("data:") {
                                if !data.is_empty() {
                                    data.push('\n');
                                }
                                data.push_str(rest.trim_start());
                            }
                        }
                    }
                    Err(_) => std::thread::sleep(Duration::from_secs(2)),
                }
                std::thread::sleep(Duration::from_millis(400));
            }
        });
        let ev_weak = weak.clone();
        cx.spawn(async move |_this, cx| {
            while let Ok(v) = ev_rx.recv().await {
                let _ = ev_weak.update(cx, |this, cx| this.on_event(v, cx));
            }
        })
        .detach();
        let up_weak = weak.clone();
        cx.spawn(async move |_this, cx| {
            while let Ok(msg) = up_rx.recv().await {
                let _ = up_weak.update(cx, |this, cx| this.on_upload(msg, cx));
            }
        })
        .detach();

        for (rx, kind) in [
            (dev_rx, 0u8),
            (port_rx, 1),
            (out_rx, 2),
            (com_rx, 3),
        ] {
            let weak = weak.clone();
            cx.spawn(async move |_this, cx| {
                while rx.recv().await.is_ok() {
                    let _ = weak.update(cx, |this, cx| match kind {
                        0 => this.submit_device(cx),
                        1 => this.submit_port(cx),
                        2 => this.submit_outbox(cx),
                        _ => this.submit_text(cx),
                    });
                }
            })
            .detach();
        }

        // 时钟：配对码倒计时 + 提示消失。
        let tick_weak = weak.clone();
        cx.spawn(async move |_this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_secs(1))
                .await;
            let _ = tick_weak.update(cx, |this, cx| this.tick(cx));
        })
        .detach();

        // 采样与统计。
        let stat_weak = weak.clone();
        cx.spawn(async move |_this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_secs(2))
                .await;
            let _ = stat_weak.update(cx, |this, cx| this.load_stats(cx));
        })
        .detach();

        // 设备列表。
        let dev_weak = weak.clone();
        cx.spawn(async move |_this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_secs(20))
                .await;
            let _ = dev_weak.update(cx, |this, cx| this.load_devices(cx));
        })
        .detach();

        // 地址可能随网卡变化。
        let addr_weak = weak.clone();
        cx.spawn(async move |_this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_secs(10))
                .await;
            let _ = addr_weak.update(cx, |this, cx| this.load_settings(cx));
        })
        .detach();

        let _ = window;
        app
    }

    pub fn attach_tray(
        &mut self,
        rx: async_channel::Receiver<TrayAction>,
        url: String,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |_this, cx| {
            while let Ok(action) = rx.recv().await {
                match action {
                    TrayAction::Show => super::show_window(),
                    TrayAction::Browser => super::open_in_browser(&url),
                    TrayAction::Quit => {
                        super::TRAY_ENABLED.store(false, Ordering::Relaxed);
                        let _ = cx.update(|cx| cx.quit());
                    }
                }
            }
        })
        .detach();
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        if self.loaded && self.pair.left > 0 {
            self.pair.left -= 1;
        }
        if self.loaded && self.pair.left == 0 && self.cfg.online {
            self.load_pair(cx);
        }
        if let Some((_, until)) = self.toast.as_ref() {
            if Instant::now() >= *until {
                self.toast = None;
            }
        }
        cx.notify();
    }

    pub fn theme(&self, dark: bool) -> super::theme::Theme {
        theme::theme(dark)
    }

    pub fn is_dark(&self) -> bool {
        // 系统外观在渲染时由窗口决定，见 render。
        matches!(self.mode, ThemeMode::Dark)
    }

    pub fn accent_url(&self) -> String {
        let c = &self.cfg;
        if c.lan_ok && !c.lan_ip.is_empty() && c.lan_ip != "127.0.0.1" && c.lan_ip != "0.0.0.0" {
            format!("http://{}:{}", c.lan_ip, c.port)
        } else {
            String::new()
        }
    }

    pub fn modal_dark(&self, window: &Window) -> bool {
        match self.mode {
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
            ThemeMode::System => super::is_dark(window),
        }
    }

    pub fn ui(&self, window: &Window) -> Ui {
        Ui::new(theme::theme(self.modal_dark(window)), self.lang)
    }

    pub fn show_toast(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        self.toast = Some((msg.into(), Instant::now() + Duration::from_millis(2200)));
        cx.notify();
    }

    fn on_event(&mut self, v: Value, cx: &mut Context<Self>) {
        let kind = v.get("type").and_then(|x| x.as_str()).unwrap_or("");
        match kind {
            "devices" => self.load_devices(cx),
            "service" => self.load_settings(cx),
            "files" => {
                self.load_settings(cx);
                self.load_shares(cx);
            }
            "shares" => {
                self.load_shares(cx);
                self.load_settings(cx);
            }
            "text" | "text-remove" => self.load_texts(cx),
            "transfer" => {
                self.load_stats(cx);
                self.load_settings(cx);
            }
            "settings" => self.load_settings(cx),
            // 密钥变化后由 load_settings -> apply_cfg 在拿到新配置后重建二维码；
            // 这里不能立刻 refresh_qr，否则用的还是旧 cfg.key。
            "key" => self.load_settings(cx),
            _ => {}
        }
    }

    fn on_upload(&mut self, msg: UpMsg, cx: &mut Context<Self>) {
        if let Some(t) = self.sends.iter_mut().find(|t| t.id == msg.id) {
            t.sent = msg.sent;
            t.speed = msg.speed;
            if msg.done {
                t.done = true;
                t.failed = msg.failed;
                t.sent = t.size;
                self.batch_done += 1;
                if let Some(err) = msg.err {
                    let text = tf(self.lang, "{v}：{msg}", &[("v", &t.name), ("msg", &err)]);
                    self.show_toast(text, cx);
                } else if self.batch_done >= self.batch && self.batch > 0 {
                    let text = tf(
                        self.lang,
                        "已共享 {n} 个文件，浏览器端「刚共享」可见",
                        &[("n", &self.batch.to_string())],
                    );
                    self.show_toast(text, cx);
                    self.batch = 0;
                    self.batch_done = 0;
                }
                self.load_stats(cx);
                self.load_settings(cx);
            }
        }
        cx.notify();
    }

    // ---------------- 数据加载 ----------------

    pub fn load_all(&mut self, cx: &mut Context<Self>) {
        self.load_settings(cx);
        self.load_devices(cx);
        self.load_stats(cx);
        self.load_texts(cx);
        self.load_shares(cx);
        self.load_pair(cx);
        self.loaded = true;
    }

    pub fn load_settings(&mut self, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { api.get("/api/admin/settings") })
                .await;
            let _ = weak.update(cx, |this, cx| match res {
                Ok(v) => {
                    if let Ok(cfg) = serde_json::from_value::<Cfg>(v) {
                        this.apply_cfg(cfg, cx);
                    }
                }
                Err(e) => {
                    if !this.loaded {
                        this.show_toast(tm(this.lang, &e), cx);
                    }
                }
            });
        })
        .detach();
    }

    pub fn apply_cfg(&mut self, cfg: Cfg, cx: &mut Context<Self>) {
        let first = !self.loaded;
        // 二维码内容由地址、端口与密钥拼成，任一变化都必须重新生成，
        // 否则界面会继续展示已失效的旧密钥。
        let old_key = self.cfg.key.clone();
        let old_ip = self.cfg.lan_ip.clone();
        let old_port = self.cfg.port;
        let old_ok = self.cfg.lan_ok;
        self.cfg = cfg;
        let qr_changed = self.cfg.key != old_key
            || self.cfg.lan_ip != old_ip
            || self.cfg.port != old_port
            || self.cfg.lan_ok != old_ok;
        self.mode = ThemeMode::parse(&self.cfg.theme);
        self.lang = Lang::parse(&self.cfg.language);
        super::TRAY_ENABLED.store(self.cfg.tray, Ordering::Relaxed);
        let dev = self.cfg.device_name.clone();
        let port = self.cfg.port.to_string();
        let out = self.cfg.outbox_dir.clone();
        let _ = self.device_input.update(cx, |i, cx| {
            if !i.is_dirty() {
                i.set_text(&dev, cx);
            }
        });
        let _ = self.port_input.update(cx, |i, cx| {
            if !i.is_dirty() {
                i.set_text(&port, cx);
            }
        });
        let _ = self.outbox_input.update(cx, |i, cx| {
            if !i.is_dirty() {
                i.set_text(&out, cx);
            }
        });
        if first || self.grid.is_none() || qr_changed {
            self.refresh_qr();
        }
        cx.notify();
    }

    pub fn load_devices(&mut self, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { api.get("/api/admin/devices") })
                .await;
            let _ = weak.update(cx, |this, cx| {
                if let Ok(v) = res {
                    if let Ok(items) = serde_json::from_value::<DevicesRes>(v) {
                        this.devices = items.items;
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub fn load_stats(&mut self, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { api.get("/api/admin/stats") })
                .await;
            let _ = weak.update(cx, |this, cx| {
                if let Ok(v) = res {
                    if let Ok(s) = serde_json::from_value::<Stats>(v) {
                        let net = s.sent + s.recv;
                        let delta = net.saturating_sub(this.last_net);
                        this.last_net = net;
                        this.samples.push(delta as f32 / 2.0 / 1048576.0);
                        if this.samples.len() > 30 {
                            this.samples.remove(0);
                        }
                        this.hist = s.history.clone();
                        this.stats = s;
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub fn load_texts(&mut self, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { api.get("/api/text") })
                .await;
            let _ = weak.update(cx, |this, cx| {
                if let Ok(v) = res {
                    if let Ok(items) = serde_json::from_value::<TextsRes>(v) {
                        this.texts = items.items;
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub fn load_shares(&mut self, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { api.get("/api/admin/shares") })
                .await;
            let _ = weak.update(cx, |this, cx| {
                if let Ok(v) = res {
                    if let Ok(items) = serde_json::from_value::<SharesRes>(v) {
                        this.shares = items.items;
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub fn load_pair(&mut self, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { api.get("/api/pair") })
                .await;
            let _ = weak.update(cx, |this, cx| {
                if let Ok(v) = res {
                    if let Ok(p) = serde_json::from_value::<PairInfo>(v) {
                        this.pair = p;
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub fn refresh_qr(&mut self) {
        let c = &self.cfg;
        if c.lan_ok && !c.lan_ip.is_empty() {
            let url = format!("http://{}:{}/p#{}", c.lan_ip, c.port, c.key);
            self.grid = super::qr::make(&url);
        } else {
            self.grid = None;
        }
    }

    // ---------------- 设置保存 ----------------

    pub fn save(&mut self, patch: Value, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { api.put("/api/admin/settings", patch) })
                .await;
            let _ = weak.update(cx, |this, cx| match res {
                Ok(v) => {
                    if let Ok(cfg) = serde_json::from_value::<Cfg>(v) {
                        this.apply_cfg(cfg, cx);
                    }
                }
                Err(e) => this.show_toast(tm(this.lang, &e), cx),
            });
        })
        .detach();
    }

    fn submit_device(&mut self, cx: &mut Context<Self>) {
        let value = self.device_input.read(cx).content().trim().to_string();
        let _ = self.device_input.update(cx, |i, cx| i.clear_dirty());
        if value.is_empty() || value == self.cfg.device_name {
            return;
        }
        self.save(json!({ "deviceName": value }), cx);
    }

    fn submit_port(&mut self, cx: &mut Context<Self>) {
        let raw = self.port_input.read(cx).content().trim().to_string();
        let _ = self.port_input.update(cx, |i, cx| i.clear_dirty());
        let Ok(n) = raw.parse::<u16>() else {
            self.show_toast(self.ui_str("端口需在 1024–65535 之间"), cx);
            return;
        };
        if n < 1024 {
            self.show_toast(self.ui_str("端口需在 1024–65535 之间"), cx);
            return;
        }
        self.save(json!({ "port": n }), cx);
        let msg = tf(self.lang, "端口改为 {n}，重启后生效", &[("n", &n.to_string())]);
        self.show_toast(msg, cx);
    }

    fn submit_outbox(&mut self, cx: &mut Context<Self>) {
        let value = self.outbox_input.read(cx).content().trim().to_string();
        let _ = self.outbox_input.update(cx, |i, cx| i.clear_dirty());
        if value.is_empty() || value == self.cfg.outbox_dir {
            return;
        }
        self.save(json!({ "outboxDir": value }), cx);
        self.show_toast(self.ui_str("暂存位置已更新"), cx);
    }

    pub fn submit_text(&mut self, cx: &mut Context<Self>) {
        let body = self.composer.read(cx).content().trim().to_string();
        if body.is_empty() {
            return;
        }
        let api = self.api.clone();
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { api.post("/api/text", json!({ "body": body })) })
                .await;
            let _ = weak.update(cx, |this, cx| match res {
                Ok(_) => {
                    let _ = this.composer.update(cx, |i, cx| i.set_text("", cx));
                    this.load_texts(cx);
                }
                Err(e) => this.show_toast(tm(this.lang, &e), cx),
            });
        })
        .detach();
    }

    pub fn ui_str(&self, zh: &str) -> String {
        super::i18n::t(self.lang, zh)
    }

    // ---------------- 交互 ----------------

    pub fn set_view(&mut self, view: View, cx: &mut Context<Self>) {
        self.view = view;
        self.scroll_handle.set_offset(gpui::point(px(0.), px(0.)));
        cx.notify();
    }

    pub fn toggle_service(&mut self, on: bool, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { api.post("/api/admin/service", json!({ "on": on })) })
                .await;
            let _ = weak.update(cx, |this, cx| match res {
                Ok(v) => {
                    if let Ok(cfg) = serde_json::from_value::<Cfg>(v) {
                        this.apply_cfg(cfg, cx);
                    }
                    if on {
                        this.load_pair(cx);
                        this.refresh_qr();
                        this.load_devices(cx);
                        this.show_toast(this.ui_str("服务已开启"), cx);
                    } else {
                        this.show_toast(this.ui_str("服务已停止"), cx);
                    }
                }
                Err(e) => this.show_toast(tm(this.lang, &e), cx),
            });
        })
        .detach();
    }

    pub fn rotate_pair(&mut self, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { api.post("/api/admin/pair", json!({})) })
                .await;
            let _ = weak.update(cx, |this, cx| match res {
                Ok(v) => {
                    if let Ok(p) = serde_json::from_value::<PairInfo>(v) {
                        this.pair = p;
                    }
                    this.show_toast(this.ui_str("配对码已刷新"), cx);
                }
                Err(e) => this.show_toast(tm(this.lang, &e), cx),
            });
        })
        .detach();
    }

    pub fn rotate_key(&mut self, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { api.post("/api/admin/key", json!({})) })
                .await;
            let _ = weak.update(cx, |this, cx| match res {
                Ok(v) => {
                    if let Some(key) = v.get("key").and_then(|x| x.as_str()) {
                        this.cfg.key = key.to_string();
                    }
                    this.load_pair(cx);
                    this.refresh_qr();
                    this.show_toast(this.ui_str("二维码已刷新，旧链接失效"), cx);
                }
                Err(e) => this.show_toast(tm(this.lang, &e), cx),
            });
        })
        .detach();
    }

    pub fn refresh_addr(&mut self, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { api.get("/api/admin/settings") })
                .await;
            let _ = weak.update(cx, |this, cx| {
                if let Ok(v) = res {
                    if let Ok(cfg) = serde_json::from_value::<Cfg>(v) {
                        let moved = cfg.lan_ip != this.cfg.lan_ip || cfg.port != this.cfg.port;
                        this.apply_cfg(cfg, cx);
                        if moved {
                            this.refresh_qr();
                        }
                    }
                    let msg = if this.accent_url().is_empty() {
                        this.ui_str("仍未检测到局域网地址")
                    } else {
                        this.ui_str("访问地址已刷新")
                    };
                    this.show_toast(msg, cx);
                }
            });
        })
        .detach();
    }

    pub fn copy_addr(&mut self, cx: &mut Context<Self>) {
        let url = self.accent_url();
        if url.is_empty() {
            self.show_toast(self.ui_str("还没有可用的访问地址"), cx);
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(url));
        self.show_toast(self.ui_str("地址已复制"), cx);
    }

    pub fn kick(&mut self, id: String, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            let path = format!("/api/admin/devices/{id}");
            let res = cx
                .background_executor()
                .spawn(async move { api.delete(&path) })
                .await;
            let _ = weak.update(cx, |this, cx| match res {
                Ok(_) => {
                    this.load_devices(cx);
                    this.show_toast(this.ui_str("已断开"), cx);
                }
                Err(e) => this.show_toast(tm(this.lang, &e), cx),
            });
        })
        .detach();
    }

    pub fn kick_all(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<String> = self.devices.iter().map(|d| d.id.clone()).collect();
        let api = self.api.clone();
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            for id in ids {
                let api = api.clone();
                let path = format!("/api/admin/devices/{id}");
                let _ = cx
                    .background_executor()
                    .spawn(async move { api.delete(&path) })
                    .await;
            }
            let _ = weak.update(cx, |this, cx| {
                this.load_devices(cx);
                this.show_toast(this.ui_str("已断开全部会话"), cx);
            });
        })
        .detach();
    }

    pub fn reveal(&mut self, path: String, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { api.post("/api/admin/reveal", json!({ "path": path })) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                if let Err(e) = res {
                    this.show_toast(tm(this.lang, &e), cx);
                }
            });
        })
        .detach();
    }

    pub fn browse_add_share(&mut self, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            let api2 = api.clone();
            let res = cx
                .background_executor()
                .spawn(async move { api2.post("/api/admin/browse", json!({})) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        let path = v.get("path").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        if path.is_empty() {
                            return;
                        }
                        let api = this.api.clone();
                        let weak = cx.entity().downgrade();
                        let shown = path.clone();
                        cx.spawn(async move |_this, cx| {
                            let body = json!({ "path": path, "writable": true });
                            let res = cx
                                .background_executor()
                                .spawn(async move { api.post("/api/admin/shares", body) })
                                .await;
                            let _ = weak.update(cx, |this, cx| match res {
                                Ok(_) => {
                                    this.load_shares(cx);
                                    this.load_settings(cx);
                                    let msg = tf(this.lang, "已添加 {v}", &[("v", &shown)]);
                                    this.show_toast(msg, cx);
                                }
                                Err(e) => this.show_toast(tm(this.lang, &e), cx),
                            });
                        })
                        .detach();
                    }
                    Err(e) => {
                        let msg = tm(this.lang, &e);
                        if !msg.contains("未选择") {
                            this.show_toast(msg, cx);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn pick_recv(&mut self, cx: &mut Context<Self>) {
        self.pick_dir_then("recvDir", cx);
    }

    pub fn pick_outbox(&mut self, cx: &mut Context<Self>) {
        self.pick_dir_then("outboxDir", cx);
    }

    fn pick_dir_then(&mut self, key: &'static str, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { api.post("/api/admin/browse", json!({})) })
                .await;
            let _ = weak.update(cx, |this, cx| match res {
                Ok(v) => {
                    let path = v.get("path").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    if path.is_empty() {
                        return;
                    }
                    let msg_key = if key == "recvDir" {
                        "接收位置改为 {v}"
                    } else {
                        "发送暂存改为 {v}"
                    };
                    this.save(json!({ key: path.clone() }), cx);
                    let msg = tf(this.lang, msg_key, &[("v", &path)]);
                    this.show_toast(msg, cx);
                }
                Err(e) => {
                    let msg = tm(this.lang, &e);
                    if !msg.contains("未选择") {
                        this.show_toast(msg, cx);
                    }
                }
            });
        })
        .detach();
    }

    pub fn remove_share(&mut self, id: String, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            let path = format!("/api/admin/shares/{id}");
            let res = cx
                .background_executor()
                .spawn(async move { api.delete(&path) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                if let Err(e) = res {
                    this.show_toast(tm(this.lang, &e), cx);
                    return;
                }
                this.load_shares(cx);
                this.load_settings(cx);
                this.show_toast(this.ui_str("已移除"), cx);
            });
        })
        .detach();
    }

    pub fn clear_outbox(&mut self, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { api.post("/api/admin/outbox/clear", json!({})) })
                .await;
            let _ = weak.update(cx, |this, cx| match res {
                Ok(_) => {
                    this.load_settings(cx);
                    this.show_toast(this.ui_str("已清空发送暂存"), cx);
                }
                Err(e) => this.show_toast(tm(this.lang, &e), cx),
            });
        })
        .detach();
    }

    pub fn clear_history(&mut self, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            let _ = cx
                .background_executor()
                .spawn(async move { api.post("/api/admin/history/clear", json!({})) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.load_stats(cx);
                this.show_toast(this.ui_str("已清除记录"), cx);
            });
        })
        .detach();
    }

    pub fn delete_text(&mut self, id: String, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            let path = format!("/api/text/{id}");
            let _ = cx
                .background_executor()
                .spawn(async move { api.delete(&path) })
                .await;
            let _ = weak.update(cx, |this, cx| this.load_texts(cx));
        })
        .detach();
    }

    pub fn copy_text(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(t) = self.texts.iter().find(|t| t.id == id) {
            cx.write_to_clipboard(ClipboardItem::new_string(t.body.clone()));
            self.show_toast(self.ui_str("已复制"), cx);
        }
    }

    pub fn clear_texts(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<String> = self.texts.iter().map(|t| t.id.clone()).collect();
        let api = self.api.clone();
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            for id in ids {
                let api = api.clone();
                let path = format!("/api/text/{id}");
                let _ = cx
                    .background_executor()
                    .spawn(async move { api.delete(&path) })
                    .await;
            }
            let _ = weak.update(cx, |this, cx| {
                this.load_texts(cx);
                this.show_toast(this.ui_str("已清空文字记录"), cx);
            });
        })
        .detach();
    }

    pub fn pick_files(&mut self, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let tx = self.up_tx.clone();
        let cx_handle = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            let paths = cx
                .background_executor()
                .spawn(async { crate::dialog::pick_files() })
                .await;
            if paths.is_empty() {
                return;
            }
            let _ = cx_handle.update(cx, |this, cx| {
                this.batch = paths.len();
                this.batch_done = 0;
                for path in paths {
                    let path = std::path::PathBuf::from(path);
                    let Ok(meta) = std::fs::metadata(&path) else { continue };
                    let name = path
                        .file_name()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_default();
                    let id = this.next_send;
                    this.next_send += 1;
                    let cancel = Arc::new(AtomicBool::new(false));
                    this.sends.push(SendTask {
                        id,
                        name: name.clone(),
                        size: meta.len(),
                        sent: 0,
                        speed: 0.,
                        done: false,
                        failed: false,
                        cancel: cancel.clone(),
                    });
                    let api = api.clone();
                    let tx = tx.clone();
                    std::thread::spawn(move || {
                        let started = Instant::now();
                        let size = meta.len();
                        let name2 = name.clone();
                        let result = api.upload_outbox(&path, &name2, size, &cancel, |sent| {
                            let el = started.elapsed().as_secs_f64().max(0.001);
                            let _ = tx.try_send(UpMsg {
                                id,
                                sent,
                                speed: sent as f64 / el,
                                done: false,
                                failed: false,
                                err: None,
                            });
                        });
                        match result {
                            Ok(_) => {
                                let _ = tx.try_send(UpMsg {
                                    id,
                                    sent: size,
                                    speed: 0.,
                                    done: true,
                                    failed: false,
                                    err: None,
                                });
                            }
                            Err(e) => {
                                let _ = tx.try_send(UpMsg {
                                    id,
                                    sent: size,
                                    speed: 0.,
                                    done: true,
                                    failed: true,
                                    err: Some(e),
                                });
                            }
                        }
                    });
                }
                let _ = cx;
            });
        })
        .detach();
    }

    pub fn cancel_send(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(t) = self.sends.iter().find(|t| t.id == id) {
            t.cancel.store(true, Ordering::Relaxed);
        }
        self.sends.retain(|t| t.id != id);
        cx.notify();
    }
}

#[derive(Deserialize)]
struct DevicesRes {
    #[serde(default)]
    items: Vec<Device>,
}

#[derive(Deserialize)]
struct TextsRes {
    #[serde(default)]
    items: Vec<TextItem>,
}

#[derive(Deserialize)]
struct SharesRes {
    #[serde(default)]
    items: Vec<ShareRow>,
}

impl RelayApp {
    pub fn apply_theme(&mut self, mode: ThemeMode, cx: &mut Context<Self>) {
        self.mode = mode;
        self.cfg.theme = mode.as_str().to_string();
        self.save(json!({ "theme": mode.as_str() }), cx);
    }

    pub fn apply_lang(&mut self, lang: Lang, cx: &mut Context<Self>) {
        self.lang = lang;
        self.cfg.language = lang.as_str().to_string();
        self.save(json!({ "language": lang.as_str() }), cx);
    }
}

/// 时间与容量格式化。
pub fn fmt_bytes(n: u64) -> String {
    if n == 0 {
        return "0 B".into();
    }
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < units.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{} B", v as u64)
    } else if v >= 100.0 {
        format!("{:.0} {}", v, units[i])
    } else {
        format!("{:.1} {}", v, units[i])
    }
}

pub fn fmt_ms(lang: Lang, ms: u64) -> String {
    if ms == 0 {
        return super::i18n::t(lang, "<1 毫秒");
    }
    if ms < 1000 {
        return tf(lang, "{n} 毫秒", &[("n", &ms.to_string())]);
    }
    let secs = ms as f64 / 1000.0;
    let n = if ms < 10000 {
        format!("{:.1}", secs)
    } else {
        format!("{}", secs.round() as u64)
    };
    tf(lang, "{n} 秒", &[("n", &n)])
}

pub fn span(lang: Lang, sec: u64) -> String {
    if sec < 60 {
        return super::i18n::t(lang, "不到 1 分钟");
    }
    if sec < 3600 {
        return tf(lang, "{n} 分钟", &[("n", &(sec / 60).to_string())]);
    }
    let h = sec / 3600;
    let m = (sec % 3600) / 60;
    if m > 0 {
        tf(
            lang,
            "{h} 小时 {m} 分",
            &[("h", &h.to_string()), ("m", &m.to_string())],
        )
    } else {
        tf(lang, "{h} 小时", &[("h", &h.to_string())])
    }
}

pub fn ago(lang: Lang, sec: u64) -> String {
    if sec < 60 {
        return super::i18n::t(lang, "刚刚");
    }
    if sec < 3600 {
        return tf(lang, "{n} 分钟前", &[("n", &(sec / 60).to_string())]);
    }
    if sec < 86400 {
        return tf(lang, "{n} 小时前", &[("n", &(sec / 3600).to_string())]);
    }
    tf(lang, "{n} 天前", &[("n", &(sec / 86400).to_string())])
}

pub fn clock(lang: Lang, ts: u64) -> String {
    if ts == 0 {
        return "—".into();
    }
    use chrono::{Datelike, Local, TimeZone, Timelike};
    let Some(dt) = Local.timestamp_opt(ts as i64, 0).single() else {
        return "—".into();
    };
    let now = Local::now();
    let hm = format!("{:02}:{:02}", dt.hour(), dt.minute());
    if dt.date_naive() == now.date_naive() {
        return tf(lang, "今天 {v}", &[("v", &hm)]);
    }
    format!("{}-{:02}", dt.month(), dt.day())
}

pub fn path_exists(p: &str) -> bool {
    !p.is_empty() && Path::new(p).exists()
}

pub fn human_opt(v: u64) -> String {
    if v == 0 {
        "—".into()
    } else {
        v.to_string()
    }
}
