/// 現在時刻を RFC 3339 形式で返す。
pub fn now() -> String {
    chrono::Utc::now().to_rfc3339()
}

/// HTML 特殊文字をエスケープする。
pub fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
