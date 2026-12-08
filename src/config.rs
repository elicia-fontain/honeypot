use std::env;

/// SQLite 永続化ファイルの既定パス。systemd の StateDirectory と対応する。
const DEFAULT_DB_PATH: &str = "/var/lib/honeypot/honeypot.db";
/// SSH 擬似サービスのホスト鍵の既定パス。deploy.sh が初回に生成する。
const DEFAULT_SSH_HOST_KEY_PATH: &str = "/var/lib/honeypot/ssh_host_ed25519_key";
/// SSH 擬似サービスの待ち受けポートの既定値。
const DEFAULT_SSH_PORT: u16 = 2222;

#[derive(Debug, Clone)]
pub struct Config {
    /// 本編 HTTP の待ち受けポート
    pub main_port: u16,
    /// HTTP 擬似サービスの待ち受けポート
    pub http_probe_port: u16,
    /// SSH 擬似サービスの待ち受けポート（複数指定できる）
    pub ssh_ports: Vec<u16>,
    /// SSH 擬似サービスのホスト鍵（OpenSSH 形式）のパス
    pub ssh_host_key_path: String,
    /// IP などのハッシュ用ソルト（必須）
    pub salt: String,
    /// 外部から見た本編のベース URL
    pub base_url: String,
    /// GitHub 公開用トークン（任意）
    pub github_token: Option<String>,
    /// GitHub リポジトリ所有者（任意）
    pub github_owner: Option<String>,
    /// GitHub リポジトリ名（任意）
    pub github_repo: Option<String>,
    /// 公開バッチの実行間隔（秒）
    pub publish_interval_secs: u64,
    /// 観察用 /stats のアクセストークン（未設定なら /stats は無効）
    pub stats_token: Option<String>,
    /// レート制限のウィンドウ内で許可する最大リクエスト数
    pub rate_limit_max: usize,
    /// レート制限のウィンドウ長（秒）
    pub rate_limit_window_secs: u64,
    /// SQLite 永続化ファイルのパス（None ならメモリのみ）
    pub db_path: Option<String>,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let main_port = env_u16("HONEYPOT_MAIN_PORT", 3001);
        let http_probe_port = env_u16("HONEYPOT_HTTP_PROBE_PORT", 8080);
        let ssh_ports = ssh_ports_from_env();
        let ssh_host_key_path = env::var("HONEYPOT_SSH_HOST_KEY_PATH")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| DEFAULT_SSH_HOST_KEY_PATH.to_string());
        let salt = env::var("HONEYPOT_SALT")
            .map_err(|_| "HONEYPOT_SALT が未設定です".to_string())?;
        let base_url = env::var("HONEYPOT_BASE_URL")
            .unwrap_or_else(|_| format!("http://localhost:{main_port}"));
        let github_token = env::var("GITHUB_TOKEN").ok();
        let github_owner = env::var("GITHUB_OWNER").ok();
        let github_repo = env::var("GITHUB_REPO").ok();
        let publish_interval_secs = env::var("HONEYPOT_PUBLISH_INTERVAL_SECS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(6 * 3600);
        let stats_token = env::var("HONEYPOT_STATS_TOKEN")
            .ok()
            .filter(|s| !s.is_empty());
        let rate_limit_max = env_usize("HONEYPOT_RATE_LIMIT_MAX", 50);
        let rate_limit_window_secs = env_u64("HONEYPOT_RATE_LIMIT_WINDOW_SECS", 300);
        // 空文字または "off" で永続化を無効化できる。
        let db_path = match env::var("HONEYPOT_DB_PATH") {
            Ok(v) => {
                let v = v.trim().to_string();
                if v.is_empty() || v.eq_ignore_ascii_case("off") {
                    None
                } else {
                    Some(v)
                }
            }
            Err(_) => Some(DEFAULT_DB_PATH.to_string()),
        };

        Ok(Self {
            main_port,
            http_probe_port,
            ssh_ports,
            ssh_host_key_path,
            salt,
            base_url,
            github_token,
            github_owner,
            github_repo,
            publish_interval_secs,
            stats_token,
            rate_limit_max,
            rate_limit_window_secs,
            db_path,
        })
    }
}

fn env_u16(key: &str, default: u16) -> u16 {
    env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn env_u64(key: &str, default: u64) -> u64 {
    env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn env_usize(key: &str, default: usize) -> usize {
    env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// SSH 待ち受けポートを環境変数から解釈する。
///
/// `HONEYPOT_SSH_PORTS`（カンマ区切り）を優先し、未設定なら旧来の
/// `HONEYPOT_SSH_PORT`、どちらも無効なら既定値を使う。
fn ssh_ports_from_env() -> Vec<u16> {
    let raw = env::var("HONEYPOT_SSH_PORTS")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .or_else(|| {
            env::var("HONEYPOT_SSH_PORT")
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        })
        .unwrap_or_else(|| DEFAULT_SSH_PORT.to_string());
    parse_ssh_ports(&raw)
}

/// カンマ区切りのポート一覧を解釈する。無効な値は捨て、重複を除いて昇順に並べる。
fn parse_ssh_ports(raw: &str) -> Vec<u16> {
    let mut ports: Vec<u16> = raw
        .split(',')
        .filter_map(|part| part.trim().parse::<u16>().ok())
        .filter(|port| *port > 0)
        .collect();
    ports.sort_unstable();
    ports.dedup();
    if ports.is_empty() {
        ports.push(DEFAULT_SSH_PORT);
    }
    ports
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_comma_separated_ports() {
        assert_eq!(parse_ssh_ports("22, 2222"), vec![22, 2222]);
    }

    #[test]
    fn sorts_and_deduplicates_ports() {
        assert_eq!(parse_ssh_ports("2222,22,2222"), vec![22, 2222]);
    }

    #[test]
    fn ignores_invalid_ports() {
        assert_eq!(parse_ssh_ports("22,abc,70000,0,2222"), vec![22, 2222]);
    }

    #[test]
    fn falls_back_to_default_port() {
        assert_eq!(parse_ssh_ports(" , "), vec![DEFAULT_SSH_PORT]);
    }
}
