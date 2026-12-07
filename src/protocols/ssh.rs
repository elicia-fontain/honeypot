use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::anonymize::{hash, truncate};
use crate::state::{AppState, ProbeEvent};
use crate::util::now;

const SSH_BANNER: &[u8] = b"SSH-2.0-OpenSSH_9.0p1 Ubuntu-22.04\r\n";
const READ_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_BYTES: usize = 8192;

/// SSH 擬似サービスをバックグラウンドで起動する。
pub fn spawn(state: AppState) {
    tokio::spawn(async move {
        run(state).await;
    });
}

async fn run(state: AppState) {
    let addr = format!("0.0.0.0:{}", state.config.ssh_port);
    let listener = match TcpListener::bind(&addr).await {
        Ok(l) => l,
        Err(e) => {
            tracing::error!("SSH honeypot bind failed on {addr}: {e}");
            return;
        }
    };
    tracing::info!("SSH honeypot listening on {addr}");

    loop {
        let (socket, peer) = match listener.accept().await {
            Ok(v) => v,
            Err(e) => {
                tracing::warn!("SSH accept error: {e}");
                continue;
            }
        };
        let state = state.clone();
        tokio::spawn(async move {
            if let Err(e) = handle(state, socket, peer.ip().to_string()).await {
                tracing::debug!("SSH probe error: {e}");
            }
        });
    }
}

async fn handle(state: AppState, mut socket: TcpStream, ip: String) -> std::io::Result<()> {
    socket.write_all(SSH_BANNER).await?;

    let mut buf = vec![0u8; MAX_BYTES];
    let read = tokio::time::timeout(READ_TIMEOUT, socket.read(&mut buf)).await;

    let payload = match read {
        Ok(Ok(n)) if n > 0 => String::from_utf8_lossy(&buf[..n]).to_string(),
        _ => String::new(),
    };

    if !payload.is_empty() {
        let event = ProbeEvent {
            port: state.config.ssh_port,
            ip_hash: hash(&state.config.salt, &ip),
            payload: truncate(&payload, 2048),
            timestamp: now(),
        };
        state.probes.lock().await.push(event.clone());

        if let Some(db) = state.db.clone() {
            tokio::task::spawn_blocking(move || {
                if let Err(e) = db.insert_probe(&event) {
                    tracing::warn!("probe persist failed: {e}");
                }
            })
            .await
            .ok();
        }
    }

    // 相手を長時間拘束しないよう、短時間で切断する
    tokio::time::sleep(Duration::from_millis(500)).await;
    Ok(())
}
