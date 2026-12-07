use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Mutex;

use crate::config::Config;
use crate::rate_limit::RateLimiter;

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
}

impl AppState {
    pub fn new(config: Arc<Config>) -> Self {
        Self {
            config,
            limiter: Arc::new(RateLimiter::new(10, Duration::from_secs(60))),
            probes: Arc::new(Mutex::new(Vec::new())),
            submissions: Arc::new(Mutex::new(Vec::new())),
            sessions: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}
