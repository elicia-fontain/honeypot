use axum::{
    extract::{Query, State},
    http::HeaderMap,
    response::Html,
};
use serde::Deserialize;

use crate::routes::{client_ip, user_agent};
use crate::state::{AppState, Session};
use crate::util::now;

const LOGIN_HTML: &str = include_str!("../../web/admin/login.html");
const PANEL_HTML: &str = include_str!("../../web/admin/panel.html");

#[derive(Debug, Deserialize)]
pub struct PanelQuery {
    #[serde(default)]
    pub sid: Option<String>,
}

pub async fn login_page() -> Html<&'static str> {
    Html(LOGIN_HTML)
}

pub async fn panel(
    State(state): State<AppState>,
    Query(q): Query<PanelQuery>,
    headers: HeaderMap,
) -> Html<String> {
    let ua = user_agent(&headers);
    let ip = client_ip(&headers);
    let sid = q.sid.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let timestamp = now();

    let session = Session {
        id: sid.clone(),
        ip_hash: crate::anonymize::hash(&state.config.salt, &ip),
        user_agent: ua,
        stage: 0,
        created_at: timestamp.clone(),
        updated_at: timestamp,
    };
    {
        let mut sessions = state.sessions.lock().await;
        sessions
            .entry(sid.clone())
            .or_insert_with(|| session.clone());
    }
    if let Some(db) = state.db.clone() {
        tokio::task::spawn_blocking(move || {
            if let Err(e) = db.upsert_session(&session) {
                tracing::warn!("session persist failed: {e}");
            }
        })
        .await
        .ok();
    }

    Html(PANEL_HTML.replace("{{sid}}", &crate::util::escape_html(&sid)))
}
