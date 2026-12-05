//! 文字消息。

use crate::server::{Auth, Shared};
use crate::state::{now, Text};
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;

pub async fn list(State(app): State<Shared>, a: Auth) -> Result<Response, crate::routes::Fail> {
    a.require()?;
    let items: Vec<Text> = app.texts.read().clone();
    Ok(Json(serde_json::json!({"items": items})).into_response())
}

#[derive(Deserialize)]
pub struct SendReq {
    pub body: String,
    #[serde(default)]
    pub from: String,
}

pub async fn send(
    State(app): State<Shared>,
    a: Auth,
    Json(req): Json<SendReq>,
) -> Result<Response, crate::routes::Fail> {
    a.require()?;
    let body = req.body.trim().to_string();
    if body.is_empty() {
        return Err(crate::routes::bad("内容为空"));
    }
    if body.len() > 64 * 1024 {
        return Err(crate::routes::bad("文字过长"));
    }
    let t = Text {
        id: uuid::Uuid::new_v4().to_string(),
        body,
        from: if req.from.is_empty() {
            a.device()
        } else {
            req.from
        },
        at: now(),
        side: if a.local { "pc".into() } else { "web".into() },
    };
    {
        let mut list = app.texts.write();
        list.insert(0, t.clone());
        if list.len() > 200 {
            list.truncate(200);
        }
    }
    app.persist_texts();
    app.emit("text", crate::routes::upload::text_event(&t));
    Ok(Json(serde_json::json!({"ok": true, "item": t})).into_response())
}

pub async fn remove(
    State(app): State<Shared>,
    a: Auth,
    Path(id): Path<String>,
) -> Result<Response, crate::routes::Fail> {
    a.require()?;
    app.texts.write().retain(|t| t.id != id);
    app.persist_texts();
    app.emit("text-remove", serde_json::json!({"id": id}));
    Ok(Json(serde_json::json!({"ok": true})).into_response())
}
