//! SSE 事件流：传输进度、设备变化、文字消息。

use crate::server::{Auth, Shared};
use axum::extract::State;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use futures_util::Stream;
use std::convert::Infallible;
use std::time::Duration;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::StreamExt;

pub async fn stream(State(app): State<Shared>, a: Auth) -> Result<Response, crate::routes::Fail> {
    a.require()?;
    let rx = app.tx.subscribe();
    let s = BroadcastStream::new(rx).filter_map(|msg| match msg {
        Ok(v) => Some(Ok::<_, Infallible>(Event::default().data(v))),
        Err(_) => None,
    });
    let stream: std::pin::Pin<Box<dyn Stream<Item = Result<Event, Infallible>> + Send>> =
        Box::pin(s);
    Ok(Sse::new(stream)
        .keep_alive(KeepAlive::new().interval(Duration::from_secs(20)))
        .into_response())
}
