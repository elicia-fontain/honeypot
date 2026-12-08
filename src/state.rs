use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Mutex;

use crate::config::Config;
use crate::db::Db;
use crate::rate_limit::RateLimiter;

/// 起動時に復元するプローブ記録の上限。
const MAX_RESTORED_PROBES: usize = 1_000;
/// メモリ上に保持するプローブ記録の上限。超えた分は古いものから捨てる。
const MAX_IN_MEMORY_PROBES: usize = 5_000;
/// SSH 認証試行を IP ごとに記録する上限（1 時間あたり）。
const SSH_RECORD_MAX_PER_HOUR: usize = 120;

/// 擬似ポートへの接続記録
#[derive(Debug, Clone, serde::Serialize)]
pub struct ProbeEvent {
    pub port: u16,
    pub ip_hash: String,
    pub payload: String,
    pub timestamp: String,
}

/// 認証チャレンジへの提出内容
#[derive(Debug, Clone, serde::Serialize)]
pub struct Submission {
    /// SQLite の行 ID（永続化していない場合は None）
    #[serde(skip)]
    pub db_id: Option<i64>,
    pub session_id: String,
    pub ip_hash: String,
    pub user_agent: String,
    pub stage: u32,
    pub years_requested: u32,
    pub content: String,
    pub char_count: usize,
    pub timestamp: String,
}

/// 認証チャレンジのセッション
#[derive(Debug, Clone, serde::Serialize)]
pub struct Session {
    pub id: String,
    pub ip_hash: String,
    pub user_agent: String,
    pub stage: u32,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub limiter: Arc<RateLimiter>,
    pub probes: Arc<Mutex<Vec<ProbeEvent>>>,
    /// SSH 認証試行の記録回数を IP 単位で制限する（DB 肥大防止）
    pub ssh_record_limiter: Arc<RateLimiter>,
    pub submissions: Arc<Mutex<Vec<Submission>>>,
    pub sessions: Arc<Mutex<HashMap<String, Session>>>,
    /// SQLite 永続化（無効時は None）
    pub db: Option<Db>,
}

impl AppState {
    pub async fn new(config: Arc<Config>, db: Option<Db>) -> Self {
        let limiter = RateLimiter::new(
            config.rate_limit_max,
            Duration::from_secs(config.rate_limit_window_secs),
        );
        let ssh_record_limiter =
            RateLimiter::new(SSH_RECORD_MAX_PER_HOUR, Duration::from_secs(3600));
        let state = Self {
            config,
            limiter: Arc::new(limiter),
            ssh_record_limiter: Arc::new(ssh_record_limiter),
            probes: Arc::new(Mutex::new(Vec::new())),
            submissions: Arc::new(Mutex::new(Vec::new())),
            sessions: Arc::new(Mutex::new(HashMap::new())),
            db,
        };

        // 再起動後も記録を失わないよう、永続化済みの内容をメモリへ復元する。
        if let Some(db) = &state.db {
            match db.load_probes(MAX_RESTORED_PROBES) {
                Ok(probes) => {
                    tracing::info!("restored {} probe(s) from SQLite", probes.len());
                    state.probes.lock().await.extend(probes);
                }
                Err(e) => tracing::warn!("probe restore failed: {e}"),
            }
            match db.load_sessions() {
                Ok(sessions) => {
                    tracing::info!("restored {} session(s) from SQLite", sessions.len());
                    state
                        .sessions
                        .lock()
                        .await
                        .extend(sessions.into_iter().map(|s| (s.id.clone(), s)));
                }
                Err(e) => tracing::warn!("session restore failed: {e}"),
            }
            match db.load_unpublished_submissions() {
                Ok(submissions) => {
                    tracing::info!(
                        "restored {} pending submission(s) from SQLite",
                        submissions.len()
                    );
                    state.submissions.lock().await.extend(submissions);
                }
                Err(e) => tracing::warn!("submission restore failed: {e}"),
            }
        }

        state
    }

    /// プローブをメモリへ追加し、永続化が有効なら SQLite にも保存する。
    ///
    /// メモリ上の件数は上限で頭切りし、観測用 /stats の応答が肥大しないようにする。
    pub async fn record_probe(&self, event: ProbeEvent) {
        {
            let mut probes = self.probes.lock().await;
            probes.push(event.clone());
            if probes.len() > MAX_IN_MEMORY_PROBES {
                let excess = probes.len() - MAX_IN_MEMORY_PROBES;
                probes.drain(..excess);
            }
        }

        if let Some(db) = self.db.clone() {
            match tokio::task::spawn_blocking(move || db.insert_probe(&event)).await {
                Ok(Ok(())) => {}
                Ok(Err(e)) => tracing::warn!("probe persist failed: {e}"),
                Err(e) => tracing::warn!("probe persist task failed: {e}"),
            }
        }
    }
}
