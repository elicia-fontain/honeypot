use std::collections::HashMap;
use std::time::{Duration, Instant};

use tokio::sync::Mutex;

/// 固定ウィンドウの簡易レートリミッタ。
pub struct RateLimiter {
    hits: Mutex<HashMap<String, Vec<Instant>>>,
    max: usize,
    window: Duration,
}

impl RateLimiter {
    pub fn new(max: usize, window: Duration) -> Self {
        Self {
            hits: Mutex::new(HashMap::new()),
            max,
            window,
        }
    }

    /// キーごとのウィンドウ内リクエスト数が上限未満なら許可して true を返す。
    pub async fn allow(&self, key: &str) -> bool {
        let now = Instant::now();
        let mut hits = self.hits.lock().await;
        let entry = hits.entry(key.to_string()).or_default();
        entry.retain(|t| now.duration_since(*t) < self.window);
        if entry.len() >= self.max {
            return false;
        }
        entry.push(now);
        true
    }
}
