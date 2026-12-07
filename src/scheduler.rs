use std::time::Duration;

use crate::github::GithubPublisher;
use crate::state::{AppState, Submission};

/// 公開バッチをバックグラウンドで定期実行する。
pub fn spawn(state: AppState, publisher: Option<GithubPublisher>, interval: Duration) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(interval);
        loop {
            ticker.tick().await;
            publish_pending(&state, &publisher).await;
        }
    });
}

async fn publish_pending(state: &AppState, publisher: &Option<GithubPublisher>) {
    let submissions: Vec<Submission> = {
        let mut guard = state.submissions.lock().await;
        std::mem::take(&mut *guard)
    };

    if submissions.is_empty() {
        return;
    }

    let markdown = format_submissions(&submissions);

    match publisher {
        Some(p) => {
            let date = chrono::Utc::now().format("%Y-%m-%d").to_string();
            let path = format!("docs/{date}.md");
            match p
                .append_file(&path, &markdown, "honeypot: add chronicle excerpt")
                .await
            {
                Ok(()) => {
                    tracing::info!("published {} submission(s) to {path}", submissions.len());
                    let ids: Vec<i64> = submissions.iter().filter_map(|s| s.db_id).collect();
                    if let Some(db) = state.db.clone() {
                        tokio::task::spawn_blocking(move || {
                            if let Err(e) = db.mark_published(&ids) {
                                tracing::warn!("mark_published failed: {e}");
                            }
                        })
                        .await
                        .ok();
                    }
                }
                Err(e) => {
                    tracing::warn!("GitHub publish failed: {e}");
                    // 送信失敗時はメモリへ戻す
                    state.submissions.lock().await.extend(submissions);
                }
            }
        }
        None => {
            tracing::info!(
                "publisher not configured; {} submission(s) retained in memory",
                submissions.len()
            );
            state.submissions.lock().await.extend(submissions);
        }
    }
}

fn format_submissions(submissions: &[Submission]) -> String {
    let mut out = String::new();
    for s in submissions {
        let excerpt: String = s.content.chars().take(200).collect();
        out.push_str(&format!(
            "## Stage {} ({} year(s))\n\n- IP: `{}`\n- UA: `{}`\n- Chars: {}\n- At: {}\n\n> {}\n\n",
            s.stage, s.years_requested, s.ip_hash, s.user_agent, s.char_count, s.timestamp, excerpt
        ));
    }
    out
}
