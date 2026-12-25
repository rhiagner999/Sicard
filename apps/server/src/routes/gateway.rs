//! WebSocket gateway for real-time message delivery and ping/pong.

use axum::{
    extract::{
        ws::{Message as WsMessage, WebSocket, WebSocketUpgrade},
        State,
    },
    response::Response,
};
use tokio::sync::broadcast::error::RecvError;

use crate::state::AppState;

/// Upgrades a GET request to the `/api/v1/gateway` WebSocket.
pub async fn gateway(ws: WebSocketUpgrade, State(state): State<AppState>) -> Response {
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

/// Sends `hello`, handles `ping` frames, and forwards broadcast messages.
async fn handle_socket(mut socket: WebSocket, state: AppState) {
    if socket
        .send(WsMessage::text(r#"{"op":"hello"}"#))
        .await
        .is_err()
    {
        return;
    }

    let mut events = state.events.subscribe();
    loop {
        tokio::select! {
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(WsMessage::Text(text))) => {
                        if let Ok(frame) = serde_json::from_str::<serde_json::Value>(&text) {
                            if frame.get("op").and_then(|op| op.as_str()) == Some("ping") {
                                if socket.send(WsMessage::text(r#"{"op":"pong"}"#)).await.is_err() {
                                    break;
                                }
                            }
                        }
                    }
                    Some(Ok(WsMessage::Close(_))) | None => break,
                    Some(Err(_)) => break,
                    _ => {}
                }
            }
            event = events.recv() => {
                match event {
                    Ok(message) => {
                        let Ok(data) = serde_json::to_value(&message) else {
                            continue;
                        };
                        let frame = serde_json::json!({ "op": "message", "data": data });
                        let Ok(text) = serde_json::to_string(&frame) else {
                            continue;
                        };
                        if socket.send(WsMessage::text(text)).await.is_err() {
                            break;
                        }
                    }
                    Err(RecvError::Lagged(skipped)) => {
                        tracing::warn!(skipped, "gateway client lagged behind event bus");
                    }
                    Err(RecvError::Closed) => break,
                }
            }
        }
    }
}
