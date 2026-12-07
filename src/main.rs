mod anonymize;
mod config;
mod github;
mod protocols;
mod rate_limit;
mod routes;
mod scheduler;
mod state;
mod util;

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use tokio::net::TcpListener;

use crate::config::Config;
use crate::state::AppState;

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

    let state = AppState::new(config.clone());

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
        if let Err(e) = axum::serve(listener, app).await {
            tracing::error!("HTTP serve error on {addr}: {e}");
        }
    });
}
