mod anonymize;
mod config;
mod db;
mod github;
mod protocols;
mod rate_limit;
mod routes;
mod scheduler;
mod state;
mod util;

use std::sync::Arc;
use std::time::Duration;

use axum::extract::ConnectInfo;
use axum::Router;
use hyper_util::rt::{TokioExecutor, TokioIo, TokioTimer};
use hyper_util::server::conn::auto;
use tokio::net::TcpListener;
use tower::ServiceExt;

use crate::config::Config;
use crate::state::AppState;

/// ヘッダー受信の最大待ち時間（Slowloris 対策）。
const HEADER_READ_TIMEOUT: Duration = Duration::from_secs(10);

#[tokio::main]
async fn main() {
    dotenv::dotenv().ok();

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .init();

    let config = match Config::from_env() {
        Ok(c) => Arc::new(c),
        Err(e) => {
            eprintln!("設定エラー: {e}");
            std::process::exit(1);
        }
    };

    let db = match config.db_path.as_deref() {
        Some(path) => match db::Db::open(path) {
            Ok(db) => {
                tracing::info!("SQLite persistence enabled: {path}");
                Some(db)
            }
            Err(e) => {
                tracing::warn!("SQLite open failed ({path}): {e}; continuing without persistence");
                None
            }
        },
        None => {
            tracing::info!("SQLite persistence disabled");
            None
        }
    };

    let state = AppState::new(config.clone(), db).await;

    // SSH 擬似サービスを起動
    protocols::ssh::spawn(state.clone());

    // GitHub 公開バッチを起動
    let publisher = github::publisher_from_config(&config);
    scheduler::spawn(
        state.clone(),
        publisher,
        Duration::from_secs(config.publish_interval_secs),
    );

    let app = routes::build(state.clone());

    // 本編 (main_port) と HTTP 擬似 (http_probe_port) で同じ内容を配信する
    let main_addr = format!("0.0.0.0:{}", config.main_port);
    let probe_addr = format!("0.0.0.0:{}", config.http_probe_port);
    spawn_http(app.clone(), main_addr);
    spawn_http(app, probe_addr);

    if let Err(e) = tokio::signal::ctrl_c().await {
        eprintln!("シグナル待機エラー: {e}");
    }
}

fn spawn_http(app: Router, addr: String) {
    tokio::spawn(async move {
        let listener = match TcpListener::bind(&addr).await {
            Ok(l) => l,
            Err(e) => {
                tracing::error!("HTTP bind failed on {addr}: {e}");
                return;
            }
        };
        tracing::info!("HTTP listening on {addr}");
        loop {
            let (stream, peer) = match listener.accept().await {
                Ok(v) => v,
                Err(e) => {
                    tracing::error!("accept error on {addr}: {e}");
                    continue;
                }
            };
            let app = app.clone();
            let addr_task = addr.clone();
            tokio::spawn(async move {
                let io = TokioIo::new(stream);
                let service = hyper::service::service_fn(move |mut req| {
                    // 接続元 IP を注入し、レート制限で実 IP を利用できるようにする
                    req.extensions_mut().insert(ConnectInfo(peer));
                    app.clone().oneshot(req)
                });
                let mut builder = auto::Builder::new(TokioExecutor::new());
                builder
                    .http1()
                    .timer(TokioTimer::new())
                    .header_read_timeout(Some(HEADER_READ_TIMEOUT));
                if let Err(e) = builder.serve_connection(io, service).await {
                    tracing::debug!("connection error on {addr_task}: {e}");
                }
            });
        }
    });
}
