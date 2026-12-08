pub mod admin;
pub mod auth;
pub mod decoys;
pub mod site;

use std::net::SocketAddr;

use axum::{
    extract::{ConnectInfo, DefaultBodyLimit, Request, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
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
        .layer(axum::middleware::from_fn(security_headers))
        .with_state(state)
}

/// 観察用：メモリ内の記録を返す。
/// トークンが一致しない場合は存在を隠すため 404 を返す。
pub async fn stats(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let Some(expected) = state.config.stats_token.as_deref() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let provided = headers
        .get("x-stats-token")
        .and_then(|v| v.to_str().ok())
        .or_else(|| {
            headers
                .get(axum::http::header::AUTHORIZATION)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.strip_prefix("Bearer "))
        });
    if !matches!(provided, Some(token) if token == expected) {
        return StatusCode::NOT_FOUND.into_response();
    }

    let probes = state.probes.lock().await.clone();
    let submissions = state.submissions.lock().await.clone();
    let sessions = state.sessions.lock().await.clone();

    // 生ログは返さず、抜粋のみ公開する
    let submission_view: Vec<serde_json::Value> = submissions
        .iter()
        .map(|s| {
            serde_json::json!({
                "session_id": s.session_id,
                "ip_hash": s.ip_hash,
                "user_agent": s.user_agent,
                "stage": s.stage,
                "years_requested": s.years_requested,
                "char_count": s.char_count,
                "timestamp": s.timestamp,
                "excerpt": s.content.chars().take(200).collect::<String>(),
            })
        })
        .collect();

    let probe_view: Vec<serde_json::Value> = probes.iter().map(probe_view).collect();

    Json(serde_json::json!({
        "probe_count": probes.len(),
        "submission_count": submissions.len(),
        "session_count": sessions.len(),
        "probes": probe_view,
        "submissions": submission_view,
        "sessions": sessions.values().collect::<Vec<_>>(),
    }))
    .into_response()
}

/// /stats 用にプローブを整形する。取り込んだパスワードは伏せ、DB にのみ残す。
fn probe_view(probe: &crate::state::ProbeEvent) -> serde_json::Value {
    let mut payload: serde_json::Value = match serde_json::from_str(&probe.payload) {
        Ok(value) => value,
        Err(_) => serde_json::Value::String(probe.payload.clone()),
    };
    if let Some(object) = payload.as_object_mut() {
        if object.get("kind").and_then(|v| v.as_str()) == Some("auth_password") {
            object.insert(
                "password".to_string(),
                serde_json::Value::String("***".to_string()),
            );
        }
    }
    serde_json::json!({
        "port": probe.port,
        "ip_hash": probe.ip_hash,
        "payload": payload,
        "timestamp": probe.timestamp,
    })
}

async fn rate_limit(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Response {
    // UA を変えるだけで回避できてしまうため、接続元 IP のみで制限する
    let key_hash = hash(&state.config.salt, &addr.ip().to_string());
    if !state.limiter.allow(&key_hash).await {
        return (StatusCode::TOO_MANY_REQUESTS, "too many requests").into_response();
    }
    next.run(req).await
}

/// 実在サイトに近づけるためのセキュリティヘッダーを付与する。
async fn security_headers(req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    let headers = res.headers_mut();
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'self'; style-src 'self' 'unsafe-inline'; script-src 'self' 'unsafe-inline'; frame-ancestors 'none'",
        ),
    );
    res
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_redacts_captured_password() {
        let probe = crate::state::ProbeEvent {
            port: 2222,
            ip_hash: "hash".to_string(),
            payload: r#"{"kind":"auth_password","user":"root","password":"secret"}"#.to_string(),
            timestamp: "2026-01-01T00:00:00Z".to_string(),
        };
        let view = probe_view(&probe);
        assert_eq!(view["payload"]["kind"], "auth_password");
        assert_eq!(view["payload"]["user"], "root");
        assert_eq!(view["payload"]["password"], "***");
    }

    #[test]
    fn stats_keeps_non_json_payload() {
        let probe = crate::state::ProbeEvent {
            port: 2222,
            ip_hash: "hash".to_string(),
            payload: "SSH-2.0-Go".to_string(),
            timestamp: "2026-01-01T00:00:00Z".to_string(),
        };
        let view = probe_view(&probe);
        assert_eq!(view["payload"], "SSH-2.0-Go");
    }
}
