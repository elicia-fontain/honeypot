use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use tokio::sync::Mutex;

/// 追跡するキー数の上限。超えた場合は新規キーを拒否してメモリ肥大を防ぐ。
const MAX_TRACKED_KEYS: usize = 50_000;
/// 期限切れエントリの掃除を行う間隔（リクエスト数）。
const PURGE_INTERVAL: u64 = 1_024;
/// 掃除を開始するマップサイズの目安。
const PURGE_THRESHOLD: usize = 1_024;

/// 固定ウィンドウの簡易レートリミッタ。
pub struct RateLimiter {
    hits: Mutex<HashMap<String, Vec<Instant>>>,
    max: usize,
    window: Duration,
    calls: AtomicU64,
}

impl RateLimiter {
    pub fn new(max: usize, window: Duration) -> Self {
        Self {
            hits: Mutex::new(HashMap::new()),
            max,
            window,
            calls: AtomicU64::new(0),
        }
    }

    /// キーごとのウィンドウ内リクエスト数が上限未満なら許可して true を返す。
    pub async fn allow(&self, key: &str) -> bool {
        let now = Instant::now();
        let mut hits = self.hits.lock().await;

        let calls = self.calls.fetch_add(1, Ordering::Relaxed);
        if calls % PURGE_INTERVAL == 0 && hits.len() > PURGE_THRESHOLD {
            let window = self.window;
            hits.retain(|_, times| {
                times.retain(|t| now.duration_since(*t) < window);
                !times.is_empty()
            });
        }

        // 新規キーで上限に達している場合は、メモリ保護を優先して拒否する。
        if !hits.contains_key(key) && hits.len() >= MAX_TRACKED_KEYS {
            return false;
        }

        let entry = hits.entry(key.to_string()).or_default();
        entry.retain(|t| now.duration_since(*t) < self.window);
        if entry.len() >= self.max {
            return false;
        }
        entry.push(now);
        true
    }

    /// 現在追跡しているキー数（観察・テスト用）。
    pub async fn tracked_keys(&self) -> usize {
        self.hits.lock().await.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn allows_up_to_max_per_key() {
        let limiter = RateLimiter::new(3, Duration::from_secs(60));
        for _ in 0..3 {
            assert!(limiter.allow("a").await);
        }
        assert!(!limiter.allow("a").await);
        // 別キーは独立して許可される
        assert!(limiter.allow("b").await);
    }

    #[tokio::test]
    async fn window_expires() {
        let limiter = RateLimiter::new(1, Duration::from_millis(50));
        assert!(limiter.allow("a").await);
        assert!(!limiter.allow("a").await);
        tokio::time::sleep(Duration::from_millis(80)).await;
        assert!(limiter.allow("a").await);
    }

    #[tokio::test]
    async fn tracked_keys_are_bounded() {
        let limiter = RateLimiter::new(1, Duration::from_secs(60));
        for i in 0..MAX_TRACKED_KEYS {
            assert!(limiter.allow(&i.to_string()).await);
        }
        assert_eq!(limiter.tracked_keys().await, MAX_TRACKED_KEYS);
        assert!(!limiter.allow("overflow").await);
    }
}
