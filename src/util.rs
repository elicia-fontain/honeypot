/// 現在時刻を RFC 3339 形式で返す。
pub fn now() -> String {
    chrono::Utc::now().to_rfc3339()
}
