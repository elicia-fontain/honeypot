pub mod admin;
pub mod auth;
pub mod decoys;
pub mod site;

use axum::{
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderMap, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};

use crate::anonymize::hash;
use crate::state::AppState;

const MAX_BODY_BYTES: usize = 64 * 1024;

pub fn build(state: AppState) -> Router {
    Router::new()
        .route("/", get(site::index))
        .route("/style.css", get(site::style))
        .route("/robots.txt", get(decoys::robots))
        .route("/.env", get(decoys::env))
        .route("/.git/config", get(decoys::git_config))
        .route("/config.php", get(decoys::config_php))
        .route("/backup.sql", get(decoys::backup_sql))
        .route("/admin", get(admin::login_page))
        .route("/admin/login.php", get(decoys::login_php))
        .route("/admin/panel", get(admin::panel))
        .route("/admin/auth", get(auth::challenge))
        .route("/admin/auth/submit", post(auth::submit))
        .route("/stats", get(stats))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            rate_limit,
        ))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .with_state(state)
}

/// 観察用：メモリ内の記録を返す。
pub async fn stats(State(state): State<AppState>) -> Json<serde_json::Value> {
    let probes = state.probes.lock().await.clone();
    let submissions = state.submissions.lock().await.clone();
    let sessions = state.sessions.lock().await.clone();
    Json(serde_json::json!({
        "probe_count": probes.len(),
        "submission_count": submissions.len(),
        "session_count": sessions.len(),
        "probes": probes,
        "submissions": submissions,
        "sessions": sessions.values().collect::<Vec<_>>(),
    }))
}

async fn rate_limit(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let key = format!("{}:{}", client_ip(req.headers()), user_agent(req.headers()));
    let key_hash = hash(&state.config.salt, &key);
    if !state.limiter.allow(&key_hash).await {
        return (StatusCode::TOO_MANY_REQUESTS, "too many requests").into_response();
    }
    next.run(req).await
}

/// X-Forwarded-For からクライアント IP を取り出す。
pub fn client_ip(headers: &HeaderMap) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

/// User-Agent を取り出す。
pub fn user_agent(headers: &HeaderMap) -> String {
    headers
        .get(axum::http::header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string()
}
