pub mod admin;
pub mod auth;
pub mod events;
pub mod files;
pub mod text;
pub mod upload;

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

/// 统一错误：状态码 + 一句能直接显示给用户的话。
pub struct Fail(pub StatusCode, pub String);

impl IntoResponse for Fail {
    fn into_response(self) -> Response {
        (self.0, axum::Json(serde_json::json!({ "error": self.1 }))).into_response()
    }
}

pub fn bad(msg: &str) -> Fail {
    Fail(StatusCode::BAD_REQUEST, msg.to_string())
}

pub fn denied(msg: &str) -> Fail {
    Fail(StatusCode::FORBIDDEN, msg.to_string())
}

pub fn gone(msg: &str) -> Fail {
    Fail(StatusCode::NOT_FOUND, msg.to_string())
}

impl From<std::io::Error> for Fail {
    fn from(e: std::io::Error) -> Self {
        use std::io::ErrorKind;
        // 常见失败给中文文案与准确状态码，避免把英文系统错误直接抛给界面。
        match e.kind() {
            ErrorKind::NotFound => Fail(StatusCode::NOT_FOUND, "文件或目录不存在".into()),
            ErrorKind::PermissionDenied => Fail(StatusCode::FORBIDDEN, "没有访问权限".into()),
            ErrorKind::AlreadyExists => Fail(StatusCode::CONFLICT, "同名文件或目录已存在".into()),
            _ => Fail(StatusCode::INTERNAL_SERVER_ERROR, format!("操作失败：{e}")),
        }
    }
}
