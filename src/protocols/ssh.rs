use std::borrow::Cow;
use std::sync::Arc;
use std::time::Duration;

use russh::keys::{HashAlg, PrivateKey};
use russh::server::{Auth, Handler, PublicKeyOffer, Server};
use russh::SshId;

use crate::anonymize::{hash, truncate};
use crate::state::{AppState, ProbeEvent};
use crate::util::now;

/// クライアントに返す偽の SSH バナー。実在の Ubuntu 22.04 の sshd に似せる。
const SSH_BANNER: &str = "SSH-2.0-OpenSSH_9.0p1 Ubuntu-22.04";
/// 接続あたりの認証試行上限。超えると russh が切断する。
const MAX_AUTH_ATTEMPTS: usize = 10;
/// 認証失敗を返すまでの待ち時間。総当たりの速度を落とす。
const AUTH_REJECTION_TIME: Duration = Duration::from_millis(500);
/// 何も送ってこない接続を切るまでの待ち時間。
const INACTIVITY_TIMEOUT: Duration = Duration::from_secs(30);
/// 記録するユーザー名・パスワード・鍵アルゴリズムの最大バイト数。
const MAX_FIELD_BYTES: usize = 128;
/// ペイロード全体の最大バイト数。既存の probes と同じ上限に揃える。
const MAX_PAYLOAD_BYTES: usize = 2048;

/// SSH 擬似サービスをバックグラウンドで起動する。
///
/// 鍵交換を最後まで通すため、辞書攻撃や公開鍵認証の試行まで観測できる。
/// 認証はすべて拒否し、成功させることはない。
pub fn spawn(state: AppState) {
    for port in state.config.ssh_ports.clone() {
        let state = state.clone();
        tokio::spawn(async move {
            if let Err(e) = run(state, port).await {
                tracing::error!("SSH decoy on :{port} stopped: {e}");
            }
        });
    }
}

async fn run(state: AppState, port: u16) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let key_path = state.config.ssh_host_key_path.clone();
    let key_bytes = std::fs::read(&key_path).map_err(|e| {
        format!("SSH ホスト鍵を読めません ({key_path}): {e}。deploy.sh で生成してください")
    })?;
    let host_key = PrivateKey::from_openssh(&key_bytes)?;

    let config = Arc::new(russh::server::Config {
        server_id: SshId::Standard(Cow::Borrowed(SSH_BANNER)),
        auth_rejection_time: AUTH_REJECTION_TIME,
        // 最初の "none" 認証は待たせない（スキャナの足を止めない）。
        auth_rejection_time_initial: Some(Duration::from_millis(100)),
        keys: vec![host_key],
        max_auth_attempts: MAX_AUTH_ATTEMPTS,
        inactivity_timeout: Some(INACTIVITY_TIMEOUT),
        ..Default::default()
    });

    let addr = format!("0.0.0.0:{port}");
    tracing::info!("SSH decoy listening on {addr} (auth attempts are recorded)");

    let mut server = DecoyServer { state, port };
    server.run_on_address(config, addr).await?;
    Ok(())
}

struct DecoyServer {
    state: AppState,
    port: u16,
}

impl Server for DecoyServer {
    type Handler = DecoySession;

    fn new_client(&mut self, peer_addr: Option<std::net::SocketAddr>) -> Self::Handler {
        let ip = peer_addr
            .map(|addr| addr.ip().to_string())
            .unwrap_or_default();
        DecoySession {
            state: self.state.clone(),
            ip_hash: hash(&self.state.config.salt, &ip),
            port: self.port,
            key_recorded: false,
        }
    }

    fn handle_session_error(&mut self, error: <Self::Handler as Handler>::Error) {
        // スキャナの切断でもエラーになるため、デバッグレベルに留める。
        tracing::debug!("SSH decoy session ended: {error}");
    }
}

struct DecoySession {
    state: AppState,
    ip_hash: String,
    /// このハンドラが待ち受けているポート（記録に残す）
    port: u16,
    /// 同一接続で公開鍵の提示を二重記録しないためのフラグ。
    key_recorded: bool,
}

impl DecoySession {
    /// 認証試行を probes として記録する。IP ごとの記録上限を超えた分は捨てる。
    async fn record(&self, kind: &str, fields: serde_json::Value) {
        if !self.state.ssh_record_limiter.allow(&self.ip_hash).await {
            tracing::debug!("SSH record limit reached for {}", self.ip_hash);
            return;
        }
        let event = ProbeEvent {
            port: self.port,
            ip_hash: self.ip_hash.clone(),
            payload: build_payload(kind, fields),
            timestamp: now(),
        };
        self.state.record_probe(event).await;
    }
}

impl Handler for DecoySession {
    type Error = russh::Error;

    async fn auth_none(&mut self, user: &str) -> Result<Auth, Self::Error> {
        // 鍵交換を完了したクライアントが最初に送る認証試行。到達記録も兼ねる。
        self.record(
            "auth_none",
            serde_json::json!({ "user": truncate(user, MAX_FIELD_BYTES) }),
        )
        .await;
        Ok(Auth::reject())
    }

    async fn auth_password(&mut self, user: &str, password: &str) -> Result<Auth, Self::Error> {
        // 研究目的でパスワードも記録する。DB は 0600 で保存し、/stats では伏せる。
        self.record(
            "auth_password",
            serde_json::json!({
                "user": truncate(user, MAX_FIELD_BYTES),
                "password": truncate(password, MAX_FIELD_BYTES),
            }),
        )
        .await;
        Ok(Auth::reject())
    }

    async fn auth_publickey_offered(
        &mut self,
        user: &str,
        offer: PublicKeyOffer<'_>,
    ) -> Result<Auth, Self::Error> {
        // 提案された時点で記録し、署名検証へ進ませる（結果は必ず拒否する）。
        if !self.key_recorded {
            self.key_recorded = true;
            self.record(
                "auth_publickey",
                serde_json::json!({
                    "user": truncate(user, MAX_FIELD_BYTES),
                    "algorithm": offer.algorithm.to_string(),
                    "fingerprint": offer.public_key.fingerprint(HashAlg::Sha256).to_string(),
                }),
            )
            .await;
        }
        Ok(Auth::Accept)
    }
}

/// 認証試行を JSON 文字列にまとめる。長すぎる値は切り詰める。
fn build_payload(kind: &str, fields: serde_json::Value) -> String {
    let mut value = fields;
    if let Some(object) = value.as_object_mut() {
        object.insert(
            "kind".to_string(),
            serde_json::Value::String(kind.to_string()),
        );
    }
    truncate(&value.to_string(), MAX_PAYLOAD_BYTES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_includes_kind_and_fields() {
        let payload = build_payload(
            "auth_password",
            serde_json::json!({ "user": "root", "password": "123456" }),
        );
        let parsed: serde_json::Value = serde_json::from_str(&payload).unwrap();
        assert_eq!(parsed["kind"], "auth_password");
        assert_eq!(parsed["user"], "root");
        assert_eq!(parsed["password"], "123456");
    }

    #[test]
    fn payload_is_truncated() {
        let long_password = "a".repeat(MAX_PAYLOAD_BYTES * 2);
        let payload = build_payload(
            "auth_password",
            serde_json::json!({ "password": long_password }),
        );
        assert!(payload.len() <= MAX_PAYLOAD_BYTES + "…".len());
        assert!(payload.ends_with('…'));
    }
}
