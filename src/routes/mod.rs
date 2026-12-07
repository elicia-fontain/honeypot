pub mod admin;
pub mod auth;
pub mod decoys;
pub mod site;

use axum::{
    http::HeaderMap,
    routing::{get, post},
    Router,
};

use crate::state::AppState;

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
        .with_state(state)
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
