use std::env;

#[derive(Debug, Clone)]
pub struct Config {
    /// 本編 HTTP の待ち受けポート
    pub main_port: u16,
    /// HTTP 擬似サービスの待ち受けポート
    pub http_probe_port: u16,
    /// SSH 擬似サービスの待ち受けポート
    pub ssh_port: u16,
    /// IP などのハッシュ用ソルト（必須）
    pub salt: String,
    /// 外部から見た本編のベース URL
    pub base_url: String,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let main_port = env_u16("HONEYPOT_MAIN_PORT", 3001);
        let http_probe_port = env_u16("HONEYPOT_HTTP_PROBE_PORT", 8080);
        let ssh_port = env_u16("HONEYPOT_SSH_PORT", 2222);
        let salt = env::var("HONEYPOT_SALT")
            .map_err(|_| "HONEYPOT_SALT が未設定です".to_string())?;
        let base_url = env::var("HONEYPOT_BASE_URL")
            .unwrap_or_else(|_| format!("http://localhost:{main_port}"));

        Ok(Self {
            main_port,
            http_probe_port,
            ssh_port,
            salt,
            base_url,
        })
    }
}

fn env_u16(key: &str, default: u16) -> u16 {
    env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}
