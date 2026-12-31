mod app;
mod auth;
mod db;

use app::{AppState, build_router};
use db::PostgresStore;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,tower_http=info")),
        )
        .json()
        .init();

    let port: u16 = std::env::var("SYNC_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(18420);
    let database_url = std::env::var("DATABASE_URL")
        .expect("DATABASE_URL must be set (e.g. postgres://zynkn:pass@db:5432/zynkn)");
    let updates_dir = PathBuf::from(
        std::env::var("UPDATES_DIR").unwrap_or_else(|_| "/updates".to_string()),
    );
    let allowed_origin = std::env::var("ALLOWED_ORIGIN").ok();

    tracing::info!("connecting to PostgreSQL and running migrations");
    let store = Arc::new(PostgresStore::connect_and_migrate(&database_url).await?);

    let router = build_router(
        AppState::new(store, updates_dir),
        allowed_origin.as_deref(),
    );
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    tracing::info!(%addr, "zynkn-server listening");

    let listener = TcpListener::bind(addr).await?;
    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("shutdown signal received");
}
