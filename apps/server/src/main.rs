//! Sicard API server entry point.

mod auth;
mod config;
mod error;
mod permissions;
mod repo;
mod routes;
mod state;

use std::{net::SocketAddr, sync::Arc};

use anyhow::Context;
use tokio::sync::broadcast;
use tracing_subscriber::EnvFilter;

use crate::{
    config::Config,
    repo::{memory::MemoryRepo, pg::PgRepo, Repo},
    routes::router,
    state::AppState,
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,sicard_server=debug")),
        )
        .init();

    let config = Config::from_env();
    let addr: SocketAddr = config
        .bind_addr
        .parse()
        .with_context(|| format!("invalid BIND_ADDR: {}", config.bind_addr))?;

    let repo: Arc<dyn Repo> = match &config.database_url {
        Some(url) => {
            tracing::info!("connecting to Postgres backend");
            let pg = PgRepo::connect(url)
                .await
                .context("DATABASE_URL is set but Postgres initialization failed")?;
            tracing::info!("using Postgres backend");
            Arc::new(pg)
        }
        None => {
            tracing::warn!(
                "DATABASE_URL is not set; using in-memory backend (all data will be lost on restart)"
            );
            Arc::new(MemoryRepo::new())
        }
    };

    let (events, _) = broadcast::channel(256);
    let state = AppState {
        repo,
        config: Arc::new(config),
        events,
    };
    let app = router(state);

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("failed to bind {addr}"))?;
    tracing::info!(%addr, "sicard-server listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("server failed")?;
    Ok(())
}

/// Waits for Ctrl-C so in-flight requests can finish before shutdown.
async fn shutdown_signal() {
    if tokio::signal::ctrl_c().await.is_err() {
        tracing::warn!("failed to install Ctrl-C handler");
    }
}
