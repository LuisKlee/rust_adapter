use std::{collections::VecDeque, net::SocketAddr, sync::Arc, time::Duration};

use axum::{
    extract::{Query, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlatformEvent {
    #[serde(default)]
    message_id: String,
    #[serde(default)]
    user_id: String,
    #[serde(default)]
    group_id: String,
    #[serde(default)]
    nickname: String,
    #[serde(default)]
    group_name: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    timestamp: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TargetPayload {
    #[serde(default)]
    group_id: String,
    #[serde(default)]
    user_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ContentPayload {
    #[serde(default)]
    r#type: String,
    #[serde(default)]
    text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SourcePayload {
    #[serde(default)]
    message_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SendRequest {
    #[serde(default)]
    platform: String,
    #[serde(default)]
    target: Option<TargetPayload>,
    #[serde(default)]
    content: Option<ContentPayload>,
    #[serde(default)]
    source: Option<SourcePayload>,
}

#[derive(Debug, Clone, Serialize)]
struct ApiResponse<T> {
    ok: bool,
    #[serde(flatten)]
    data: T,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct BotInfo {
    bot_id: String,
    bot_name: String,
    platform: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PollQuery {
    #[serde(default = "default_timeout")]
    timeout_ms: u64,
    #[serde(default = "default_max")]
    max: usize,
}

fn default_timeout() -> u64 {
    1000
}

fn default_max() -> usize {
    20
}

#[derive(Clone)]
struct AppState {
    queue: Arc<Mutex<VecDeque<PlatformEvent>>>,
}

#[tokio::main]
async fn main() {
    let state = AppState {
        queue: Arc::new(Mutex::new(VecDeque::new())),
    };

    let app = Router::new()
        .route("/health", get(health))
        .route("/bot-info", get(bot_info))
        .route("/ingest", post(ingest))
        .route("/poll", get(poll))
        .route("/send", post(send))
        .with_state(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], 18083));
    println!("rust_bridge listening on {}", addr);

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("failed to bind address");
    axum::serve(listener, app).await.expect("server error");
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({"status": "ok"}))
}

async fn bot_info() -> Json<BotInfo> {
    Json(BotInfo {
        bot_id: "rust-bot".to_string(),
        bot_name: "Rust Bridge Bot".to_string(),
        platform: "rust".to_string(),
    })
}

async fn ingest(
    State(state): State<AppState>,
    Json(event): Json<PlatformEvent>,
) -> Json<serde_json::Value> {
    let mut queue = state.queue.lock().await;
    queue.push_back(event);
    Json(serde_json::json!({"ok": true, "queued": queue.len()}))
}

async fn poll(
    State(state): State<AppState>,
    Query(query): Query<PollQuery>,
) -> Json<serde_json::Value> {
    let timeout_ms = query.timeout_ms.max(100);
    let max_items = query.max.clamp(1, 200);

    let mut waited = 0_u64;
    loop {
        {
            let mut queue = state.queue.lock().await;
            if !queue.is_empty() {
                let mut events = Vec::new();
                for _ in 0..max_items {
                    if let Some(item) = queue.pop_front() {
                        events.push(item);
                    } else {
                        break;
                    }
                }
                return Json(serde_json::json!({"events": events}));
            }
        }

        if waited >= timeout_ms {
            return Json(serde_json::json!({"events": []}));
        }

        let step = 100_u64.min(timeout_ms - waited);
        tokio::time::sleep(Duration::from_millis(step)).await;
        waited += step;
    }
}

async fn send(Json(request): Json<SendRequest>) -> (StatusCode, Json<ApiResponse<serde_json::Value>>) {
    println!("Outbound message => {:?}", request);
    (
        StatusCode::OK,
        Json(ApiResponse {
            ok: true,
            data: serde_json::json!({}),
        }),
    )
}
