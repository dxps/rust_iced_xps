use std::{
    net::SocketAddr,
    sync::{Arc, RwLock},
};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get},
};
use serde::{Deserialize, Serialize};
use tower_http::{
    cors::{Any, CorsLayer},
    trace::TraceLayer,
};
use tracing::info;
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Message {
    id: Uuid,
    content: String,
}

#[derive(Debug, Deserialize)]
struct NewMessage {
    content: String,
}

type Store = Arc<RwLock<Vec<Message>>>;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "backend=info,tower_http=info".into()),
        )
        .init();

    let store: Store = Arc::new(RwLock::new(seed_messages()));

    let app = Router::new()
        .route("/health", get(health))
        .route("/messages", get(list_messages).post(create_message))
        .route("/messages/{id}", delete(delete_message))
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        )
        .layer(TraceLayer::new_for_http())
        .with_state(store);

    let addr: SocketAddr = "127.0.0.1:3001".parse().unwrap();
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    info!("backend listening on http://{addr}");
    axum::serve(listener, app).await.unwrap();
}

fn seed_messages() -> Vec<Message> {
    vec![
        Message {
            id: Uuid::new_v4(),
            content: "Welcome to the Rust fullstack PoC".into(),
        },
        Message {
            id: Uuid::new_v4(),
            content: "Axum serves this list; iced renders it".into(),
        },
    ]
}

async fn health() -> &'static str {
    "ok"
}

async fn list_messages(State(store): State<Store>) -> Json<Vec<Message>> {
    Json(store.read().unwrap().clone())
}

async fn create_message(
    State(store): State<Store>,
    Json(payload): Json<NewMessage>,
) -> Result<(StatusCode, Json<Message>), StatusCode> {
    let content = payload.content.trim().to_string();
    if content.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let msg = Message {
        id: Uuid::new_v4(),
        content,
    };
    store.write().unwrap().push(msg.clone());
    Ok((StatusCode::CREATED, Json(msg)))
}

async fn delete_message(
    State(store): State<Store>,
    Path(id): Path<Uuid>,
) -> StatusCode {
    let mut guard = store.write().unwrap();
    let before = guard.len();
    guard.retain(|m| m.id != id);
    if guard.len() == before {
        StatusCode::NOT_FOUND
    } else {
        StatusCode::NO_CONTENT
    }
}
