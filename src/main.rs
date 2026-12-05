//! Relay。

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod auth;
mod config;
mod dialog;
mod guard;
mod notify;
mod routes;
mod server;
mod state;

#[cfg(windows)]
mod gui;

use std::sync::atomic::Ordering;
use std::sync::Arc;

fn main() {
    let cfg = config::load();
    if !claim_single() {
        // 已有实例在运行：把它叫到前台，本次直接退出。
        #[cfg(windows)]
        gui::focus_existing();
        return;
    }
    state::PORT.store(cfg.port, Ordering::Relaxed);
    let app = Arc::new(state::App::new(cfg));

    let svc = app.clone();
    let (tx, rx) = std::sync::mpsc::channel::<u16>();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("runtime");
        rt.block_on(async move {
            let cfg = svc.cfg.read().clone();
            let (listener, port) = match server::bind(&cfg).await {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("[relay] 端口绑定失败: {e}");
                    return;
                }
            };
            state::PORT.store(port, Ordering::Relaxed);
            let _ = tx.send(port);

            let sweep = svc.clone();
            tokio::spawn(async move {
                loop {
                    routes::admin::sweep_outbox(&sweep).await;
                    sweep.sweep_sessions();
                    tokio::time::sleep(std::time::Duration::from_secs(600)).await;
                }
            });

            if let Err(e) = server::run(svc, listener).await {
                eprintln!("[relay] 服务退出: {e}");
            }
        });
    });

    let port = rx.recv().unwrap_or(55855);
    println!("Relay 已启动 · http://127.0.0.1:{port}");

    #[cfg(windows)]
    {
        gui::run(port, app.clone());
    }

    #[cfg(not(windows))]
    {
        let _ = (port, &app);
        loop {
            std::thread::sleep(std::time::Duration::from_secs(3600));
        }
    }
}

/// 独占 data 目录下的锁文件。成功则本次运行是唯一实例。
/// 锁随进程退出释放，崩溃后也能自动回收。
fn claim_single() -> bool {
    use fs2::FileExt;
    let dir = config::data_dir();
    let path = dir.join("relay.lock");
    let file = match std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(&path)
    {
        Ok(f) => f,
        // 拿不到锁文件时不阻止启动，宁可多开也不要打不开。
        Err(_) => return true,
    };
    match file.try_lock_exclusive() {
        Ok(_) => {
            std::mem::forget(file);
            true
        }
        Err(_) => false,
    }
}
