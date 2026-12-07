use std::{
    net::SocketAddr,
    path::PathBuf,
    sync::{Arc, RwLock},
};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get},
};
use clap::Parser;
use serde::{Deserialize, Serialize};
use tower_http::{
    cors::{Any, CorsLayer},
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};
use tracing::{info, warn};
use uuid::Uuid;

#[derive(Debug, Parser)]
#[command(about = "Rust fullstack PoC backend — Axum API + static UI")]
struct Config {
    /// Address and port to listen on, e.g. 127.0.0.1:3001.
    #[arg(long, env = "BACKEND_ADDR", default_value = "127.0.0.1:3001")]
    addr: SocketAddr,

    /// Path (relative or absolute) to the built UI assets. When the
    /// directory exists it is served at `/` (with SPA fallback to
    /// `index.html`); when it doesn't, only the API is served.
    #[arg(long, env = "UI_DIR", default_value = "frontend/dist")]
    ui_dir: PathBuf,
}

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
    // Load .env (if present) before clap reads env vars; CLI flags still
    // override anything the file provides.
    let _ = dotenvy::dotenv();

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "backend=info,tower_http=info".into()),
        )
        .init();

    let cfg = Config::parse();
    let store: Store = Arc::new(RwLock::new(seed_messages()));

    let api = Router::new()
        .route("/health", get(health))
        .route("/messages", get(list_messages).post(create_message))
        .route("/messages/{id}", delete(delete_message))
        .with_state(store);

    let mut app = Router::new().merge(api);

    if cfg.ui_dir.is_dir() {
        let index = cfg.ui_dir.join("index.html");
        // SPA fallback: anything the static server can't resolve returns
        // index.html so client-side routing keeps working.
        let static_files =
            ServeDir::new(&cfg.ui_dir).fallback(ServeFile::new(&index));
        app = app.fallback_service(static_files);
        info!("serving UI assets from {}", cfg.ui_dir.display());
    } else {
        warn!(
            "UI directory {} not found — serving API only",
            cfg.ui_dir.display()
        );
    }

    let app = app
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        )
        .layer(TraceLayer::new_for_http());

    let listener = tokio::net::TcpListener::bind(cfg.addr).await.unwrap();
    info!("backend listening on http://{}", cfg.addr);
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
