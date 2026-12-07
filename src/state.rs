use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Mutex;

use crate::config::Config;
use crate::db::Db;
use crate::rate_limit::RateLimiter;

/// 起動時に復元するプローブ記録の上限。
const MAX_RESTORED_PROBES: usize = 1_000;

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
        let state = Self {
            config,
            limiter: Arc::new(limiter),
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
}
