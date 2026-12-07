//! 記録の SQLite 永続化。
//!
//! サービス再起動でメモリ上の記録が失われないよう、プローブ・セッション・
//! 提出内容を保存する。公開済みの提出は `published = 1` として再投稿を防ぐ。

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rusqlite::{params, Connection};

use crate::state::{ProbeEvent, Session, Submission};

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS probes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    port INTEGER NOT NULL,
    ip_hash TEXT NOT NULL,
    payload TEXT NOT NULL,
    timestamp TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS sessions (
    id TEXT PRIMARY KEY,
    ip_hash TEXT NOT NULL,
    user_agent TEXT NOT NULL,
    stage INTEGER NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS submissions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    session_id TEXT NOT NULL,
    ip_hash TEXT NOT NULL,
    user_agent TEXT NOT NULL,
    stage INTEGER NOT NULL,
    years_requested INTEGER NOT NULL,
    content TEXT NOT NULL,
    char_count INTEGER NOT NULL,
    timestamp TEXT NOT NULL,
    published INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_submissions_published ON submissions (published);
"#;

/// SQLite 接続の薄いラッパー。複数タスクから共有できる。
#[derive(Clone)]
pub struct Db {
    conn: Arc<Mutex<Connection>>,
}

impl Db {
    /// 指定パスで DB を開き、スキーマを初期化する。
    /// 親ディレクトリが無ければ作成する。
    pub fn open(path: &str) -> rusqlite::Result<Self> {
        let mut created_dir = false;
        if let Some(parent) = Path::new(path).parent() {
            if !parent.as_os_str().is_empty() && !parent.exists() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
                created_dir = true;
            }
        }
        let conn = Connection::open(path)?;
        // 提出内容を含むため、DB は所有者のみ読み書きできるようにする。
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for suffix in ["", "-wal", "-shm"] {
                let mut file = path.to_string();
                file.push_str(suffix);
                std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).ok();
            }
            if created_dir {
                if let Some(parent) = Path::new(path).parent() {
                    std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700)).ok();
                }
            }
        }
        // 書き込みと読み取りが並行しても待たされにくい設定にする。
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.execute_batch(SCHEMA)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    fn with_conn<T>(
        &self,
        f: impl FnOnce(&Connection) -> rusqlite::Result<T>,
    ) -> rusqlite::Result<T> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        f(&conn)
    }

    /// プローブ記録を追加する。
    pub fn insert_probe(&self, p: &ProbeEvent) -> rusqlite::Result<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO probes (port, ip_hash, payload, timestamp) VALUES (?1, ?2, ?3, ?4)",
                params![p.port, p.ip_hash, p.payload, p.timestamp],
            )
            .map(|_| ())
        })
    }

    /// セッションを追加または更新する。stage は後退させない。
    pub fn upsert_session(&self, s: &Session) -> rusqlite::Result<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO sessions (id, ip_hash, user_agent, stage, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(id) DO UPDATE SET
                     ip_hash = excluded.ip_hash,
                     user_agent = excluded.user_agent,
                     stage = MAX(sessions.stage, excluded.stage),
                     updated_at = excluded.updated_at",
                params![
                    s.id,
                    s.ip_hash,
                    s.user_agent,
                    s.stage,
                    s.created_at,
                    s.updated_at
                ],
            )
            .map(|_| ())
        })
    }

    /// 提出内容を保存し、行 ID を返す。
    pub fn insert_submission(&self, s: &Submission) -> rusqlite::Result<i64> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO submissions
                     (session_id, ip_hash, user_agent, stage, years_requested, content, char_count, timestamp, published)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0)",
                params![
                    s.session_id,
                    s.ip_hash,
                    s.user_agent,
                    s.stage,
                    s.years_requested,
                    s.content,
                    s.char_count as i64,
                    s.timestamp
                ],
            )?;
            Ok(conn.last_insert_rowid())
        })
    }

    /// 公開に成功した提出を公開済みとして記録する。
    pub fn mark_published(&self, ids: &[i64]) -> rusqlite::Result<()> {
        if ids.is_empty() {
            return Ok(());
        }
        self.with_conn(|conn| {
            let tx = conn.unchecked_transaction()?;
            for id in ids {
                tx.execute(
                    "UPDATE submissions SET published = 1 WHERE id = ?1",
                    params![id],
                )?;
            }
            tx.commit()
        })
    }

    /// 直近 `limit` 件のプローブを古い順で読み出す。
    pub fn load_probes(&self, limit: usize) -> rusqlite::Result<Vec<ProbeEvent>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT port, ip_hash, payload, timestamp FROM
                     (SELECT * FROM probes ORDER BY id DESC LIMIT ?1)
                 ORDER BY id ASC",
            )?;
            let rows = stmt.query_map(params![limit as i64], |row| {
                Ok(ProbeEvent {
                    port: row.get(0)?,
                    ip_hash: row.get(1)?,
                    payload: row.get(2)?,
                    timestamp: row.get(3)?,
                })
            })?;
            rows.collect()
        })
    }

    /// 保存済みセッションをすべて読み出す。
    pub fn load_sessions(&self) -> rusqlite::Result<Vec<Session>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, ip_hash, user_agent, stage, created_at, updated_at FROM sessions",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(Session {
                    id: row.get(0)?,
                    ip_hash: row.get(1)?,
                    user_agent: row.get(2)?,
                    stage: row.get(3)?,
                    created_at: row.get(4)?,
                    updated_at: row.get(5)?,
                })
            })?;
            rows.collect()
        })
    }

    /// 未公開の提出内容を古い順で読み出す。
    pub fn load_unpublished_submissions(&self) -> rusqlite::Result<Vec<Submission>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, session_id, ip_hash, user_agent, stage, years_requested, content, char_count, timestamp
                 FROM submissions WHERE published = 0 ORDER BY id ASC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(Submission {
                    db_id: Some(row.get(0)?),
                    session_id: row.get(1)?,
                    ip_hash: row.get(2)?,
                    user_agent: row.get(3)?,
                    stage: row.get(4)?,
                    years_requested: row.get(5)?,
                    content: row.get(6)?,
                    char_count: row.get::<_, i64>(7)? as usize,
                    timestamp: row.get(8)?,
                })
            })?;
            rows.collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> std::path::PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("honeypot-db-{name}-{}.db", uuid::Uuid::new_v4()));
        p
    }

    fn cleanup(path: &std::path::Path) {
        for suffix in ["", "-wal", "-shm"] {
            let mut p = path.as_os_str().to_owned();
            p.push(suffix);
            std::fs::remove_file(std::path::PathBuf::from(p)).ok();
        }
    }

    fn sample_submission(session_id: &str) -> Submission {
        Submission {
            db_id: None,
            session_id: session_id.to_string(),
            ip_hash: "hash".to_string(),
            user_agent: "ua".to_string(),
            stage: 2,
            years_requested: 2,
            content: "hello".to_string(),
            char_count: 5,
            timestamp: "2026-01-01T00:00:00Z".to_string(),
        }
    }

    #[test]
    fn roundtrip_probe_session_submission() {
        let path = temp_path("roundtrip");
        let db = Db::open(path.to_str().unwrap()).unwrap();

        db.insert_probe(&ProbeEvent {
            port: 2222,
            ip_hash: "iph".to_string(),
            payload: "SSH-2.0-libssh".to_string(),
            timestamp: "2026-01-01T00:00:00Z".to_string(),
        })
        .unwrap();
        let probes = db.load_probes(10).unwrap();
        assert_eq!(probes.len(), 1);
        assert_eq!(probes[0].port, 2222);

        let session = Session {
            id: "sid-1".to_string(),
            ip_hash: "iph".to_string(),
            user_agent: "ua".to_string(),
            stage: 1,
            created_at: "2026-01-01T00:00:00Z".to_string(),
            updated_at: "2026-01-01T00:00:00Z".to_string(),
        };
        db.upsert_session(&session).unwrap();
        // stage は後退しない
        db.upsert_session(&Session {
            stage: 0,
            ..session.clone()
        })
        .unwrap();
        let sessions = db.load_sessions().unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].stage, 1);

        let id = db.insert_submission(&sample_submission("sid-1")).unwrap();
        let pending = db.load_unpublished_submissions().unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].db_id, Some(id));

        db.mark_published(&[id]).unwrap();
        assert!(db.load_unpublished_submissions().unwrap().is_empty());

        drop(db);
        cleanup(&path);
    }
}
