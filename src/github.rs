use serde::Serialize;

use crate::config::Config;

/// GitHub Contents API を使って Markdown を公開するクライアント。
pub struct GithubPublisher {
    client: reqwest::Client,
    token: String,
    owner: String,
    repo: String,
}

#[derive(Serialize)]
struct ContentRequest {
    message: String,
    content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    sha: Option<String>,
}

/// 設定から GitHub 公開クライアントを生成する。設定不足なら None。
pub fn publisher_from_config(config: &Config) -> Option<GithubPublisher> {
    match (&config.github_token, &config.github_owner, &config.github_repo) {
        (Some(t), Some(o), Some(r)) => Some(GithubPublisher::new(t.clone(), o.clone(), r.clone())),
        _ => {
            tracing::warn!("GitHub publisher not configured; publish will be skipped");
            None
        }
    }
}

impl GithubPublisher {
    pub fn new(token: String, owner: String, repo: String) -> Self {
        Self {
            client: reqwest::Client::new(),
            token,
            owner,
            repo,
        }
    }

    /// 指定パスへ追記する（既存ファイルがあれば取得して結合、なければ新規作成）。
    pub async fn append_file(&self, path: &str, content: &str, message: &str) -> Result<(), String> {
        let url = format!(
            "https://api.github.com/repos/{}/{}/contents/{path}",
            self.owner, self.repo
        );

        let existing = self
            .client
            .get(&url)
            .header("Authorization", format!("Bearer {}", self.token))
            .header("User-Agent", "honeypot")
            .header("Accept", "application/vnd.github+json")
            .send()
            .await
            .map_err(|e| e.to_string())?;

        let (sha, merged) = if existing.status().is_success() {
            let body: serde_json::Value = existing.json().await.map_err(|e| e.to_string())?;
            let sha = body["sha"].as_str().map(|s| s.to_string());
            let old = body["content"]
                .as_str()
                .map(base64_decode)
                .unwrap_or_default();
            (sha, format!("{old}{content}"))
        } else if existing.status().as_u16() == 404 {
            (None, content.to_string())
        } else {
            return Err(format!("GitHub GET failed: {}", existing.status()));
        };

        let payload = ContentRequest {
            message: message.to_string(),
            content: base64_encode(&merged),
            sha,
        };

        let resp = self
            .client
            .put(&url)
            .header("Authorization", format!("Bearer {}", self.token))
            .header("User-Agent", "honeypot")
            .header("Accept", "application/vnd.github+json")
            .json(&payload)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if resp.status().is_success() {
            Ok(())
        } else {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            Err(format!("GitHub PUT failed: {status}: {text}"))
        }
    }
}

fn base64_encode(input: &str) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(input.as_bytes())
}

fn base64_decode(input: &str) -> String {
    use base64::Engine;
    // GitHub Contents API は base64 の content に改行を挟むため、すべての空白を除去する
    let cleaned: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(cleaned)
        .unwrap_or_default();
    String::from_utf8_lossy(&bytes).to_string()
}
