use std::{net::SocketAddr, path::PathBuf};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, patch},
};
use clap::Parser;
use serde::{Deserialize, Serialize};
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
};
use tower_http::{
    cors::{Any, CorsLayer},
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};
use tracing::{info, warn};
use uuid::Uuid;

const DEFAULT_DATABASE_URL: &str = "sqlite://messages.db?mode=rwc";

#[derive(Debug, Parser)]
#[command(about = "Rust fullstack PoC backend — Axum API + SQLite + static UI")]
struct Config {
    /// Address and port to listen on, e.g. 127.0.0.1:3001.
    #[arg(long, env = "BACKEND_ADDR", default_value = "127.0.0.1:3001")]
    addr: SocketAddr,

    /// Path (relative or absolute) to the built UI assets. When the
    /// directory exists it is served at `/` (with SPA fallback to
    /// `index.html`); when it doesn't, only the API is served.
    #[arg(long, env = "UI_DIR", default_value = "frontend/dist")]
    ui_dir: PathBuf,

    /// SQLite connection URL. `?mode=rwc` creates the file if missing.
    #[arg(long, env = "DATABASE_URL", default_value = DEFAULT_DATABASE_URL)]
    database_url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
struct Message {
    id: String,
    content: String,
    created_at: i64,
}

#[derive(Debug, Deserialize)]
struct NewMessage {
    content: String,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _ = dotenvy::dotenv();

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "backend=info,tower_http=info,sqlx=warn".into()),
        )
        .init();

    let cfg = Config::parse();

    let pool = open_pool(&cfg.database_url).await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    seed_if_empty(&pool).await?;

    let api = Router::new()
        .route("/health", get(health))
        .route("/messages", get(list_messages).post(create_message))
        .route(
            "/messages/{id}",
            patch(update_message).delete(delete_message),
        )
        .with_state(pool);

    let mut app = Router::new().merge(api);

    if cfg.ui_dir.is_dir() {
        let index = cfg.ui_dir.join("index.html");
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

    let listener = tokio::net::TcpListener::bind(cfg.addr).await?;
    info!("backend listening on http://{}", cfg.addr);
    axum::serve(listener, app).await?;
    Ok(())
}

async fn open_pool(url: &str) -> anyhow::Result<SqlitePool> {
    // SqliteConnectOptions::from_str understands the sqlite:// URL and
    // the ?mode=rwc query flag. Pool is small on purpose — this is a PoC.
    let opts: SqliteConnectOptions = url.parse()?;
    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(opts)
        .await?;
    info!("connected to {url}");
    Ok(pool)
}

async fn seed_if_empty(pool: &SqlitePool) -> anyhow::Result<()> {
    let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM messages")
        .fetch_one(pool)
        .await?;
    if count.0 > 0 {
        return Ok(());
    }
    for content in [
        "Welcome to the Rust fullstack PoC",
        "Axum serves this list; iced renders it",
    ] {
        sqlx::query("INSERT INTO messages (id, content) VALUES (?, ?)")
            .bind(Uuid::new_v4().to_string())
            .bind(content)
            .execute(pool)
            .await?;
    }
    Ok(())
}

async fn health() -> &'static str {
    "ok"
}

async fn list_messages(
    State(pool): State<SqlitePool>,
) -> Result<Json<Vec<Message>>, AppError> {
    let rows = sqlx::query_as::<_, Message>(
        "SELECT id, content, created_at FROM messages ORDER BY created_at ASC, id ASC",
    )
    .fetch_all(&pool)
    .await?;
    Ok(Json(rows))
}

async fn create_message(
    State(pool): State<SqlitePool>,
    Json(payload): Json<NewMessage>,
) -> Result<(StatusCode, Json<Message>), AppError> {
    let content = payload.content.trim().to_string();
    if content.is_empty() {
        return Err(AppError::Status(StatusCode::BAD_REQUEST));
    }
    let id = Uuid::new_v4().to_string();
    let row: Message = sqlx::query_as(
        "INSERT INTO messages (id, content) VALUES (?, ?) \
         RETURNING id, content, created_at",
    )
    .bind(&id)
    .bind(&content)
    .fetch_one(&pool)
    .await?;
    Ok((StatusCode::CREATED, Json(row)))
}

async fn update_message(
    State(pool): State<SqlitePool>,
    Path(id): Path<String>,
    Json(payload): Json<NewMessage>,
) -> Result<Json<Message>, AppError> {
    let content = payload.content.trim().to_string();
    if content.is_empty() {
        return Err(AppError::Status(StatusCode::BAD_REQUEST));
    }
    let row = sqlx::query_as::<_, Message>(
        "UPDATE messages SET content = ? WHERE id = ? \
         RETURNING id, content, created_at",
    )
    .bind(&content)
    .bind(&id)
    .fetch_optional(&pool)
    .await?;
    row.map(Json).ok_or(AppError::Status(StatusCode::NOT_FOUND))
}

async fn delete_message(
    State(pool): State<SqlitePool>,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    let res = sqlx::query("DELETE FROM messages WHERE id = ?")
        .bind(&id)
        .execute(&pool)
        .await?;
    if res.rows_affected() == 0 {
        Ok(StatusCode::NOT_FOUND)
    } else {
        Ok(StatusCode::NO_CONTENT)
    }
}

enum AppError {
    Sqlx(sqlx::Error),
    Status(StatusCode),
}

impl From<sqlx::Error> for AppError {
    fn from(e: sqlx::Error) -> Self {
        AppError::Sqlx(e)
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {
            AppError::Status(code) => code.into_response(),
            AppError::Sqlx(e) => {
                tracing::error!("db error: {e}");
                StatusCode::INTERNAL_SERVER_ERROR.into_response()
            }
        }
    }
}
