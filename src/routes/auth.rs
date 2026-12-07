use axum::{
    extract::{Form, Query, State},
    http::HeaderMap,
    response::Html,
};
use serde::Deserialize;

use crate::anonymize::hash;
use crate::routes::{client_ip, user_agent};
use crate::state::{AppState, Session, Submission};
use crate::util::now;

const MAX_STAGE: u32 = 10;
const AUTH_HTML: &str = include_str!("../../web/admin/auth.html");
const SUCCESS_HTML: &str = include_str!("../../web/admin/success.html");

#[derive(Debug, Deserialize)]
pub struct ChallengeQuery {
    pub sid: String,
    #[serde(default)]
    pub stage: Option<u32>,
}

pub async fn challenge(
    State(_state): State<AppState>,
    Query(q): Query<ChallengeQuery>,
) -> Html<String> {
    let stage = q.stage.unwrap_or(1).clamp(1, MAX_STAGE);
    Html(render_challenge(&q.sid, stage))
}

#[derive(Debug, Deserialize)]
pub struct SubmitForm {
    pub sid: String,
    pub stage: u32,
    pub history: String,
}

pub async fn submit(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<SubmitForm>,
) -> Html<String> {
    let ua = user_agent(&headers);
    let ip = client_ip(&headers);
    let timestamp = now();
    let stage = form.stage.clamp(1, MAX_STAGE);

    let mut submission = Submission {
        db_id: None,
        session_id: form.sid.clone(),
        ip_hash: hash(&state.config.salt, &ip),
        user_agent: ua.clone(),
        stage,
        years_requested: stage,
        content: form.history.clone(),
        char_count: form.history.chars().count(),
        timestamp: timestamp.clone(),
    };
    if let Some(db) = state.db.clone() {
        let snapshot = submission.clone();
        match tokio::task::spawn_blocking(move || db.insert_submission(&snapshot)).await {
            Ok(Ok(id)) => submission.db_id = Some(id),
            Ok(Err(e)) => tracing::warn!("submission persist failed: {e}"),
            Err(e) => tracing::warn!("submission persist task failed: {e}"),
        }
    }
    state.submissions.lock().await.push(submission);

    let session = {
        let mut sessions = state.sessions.lock().await;
        let entry = sessions.entry(form.sid.clone()).or_insert_with(|| Session {
            id: form.sid.clone(),
            ip_hash: hash(&state.config.salt, &ip),
            user_agent: ua,
            stage: 0,
            created_at: timestamp.clone(),
            updated_at: timestamp.clone(),
        });
        entry.stage = stage;
        entry.updated_at = timestamp;
        entry.clone()
    };
    if let Some(db) = state.db.clone() {
        tokio::task::spawn_blocking(move || {
            if let Err(e) = db.upsert_session(&session) {
                tracing::warn!("session persist failed: {e}");
            }
        })
        .await
        .ok();
    }

    if stage >= MAX_STAGE {
        return Html(SUCCESS_HTML.to_string());
    }

    Html(render_challenge(&form.sid, stage + 1))
}

fn render_challenge(sid: &str, stage: u32) -> String {
    let cumulative: u32 = (1..=stage).sum();
    AUTH_HTML
        .replace("{{sid}}", &crate::util::escape_html(sid))
        .replace("{{stage}}", &stage.to_string())
        .replace("{{cumulative}}", &cumulative.to_string())
}
