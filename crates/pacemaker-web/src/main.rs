mod routes;
mod state;
mod websocket;

use std::sync::Arc;

use axum::{routing::get, Router};
use pacemaker_core::{ClusterDataSource, EventDetector};
use pacemaker_data::CrmMonDataSource;
use pacemaker_data::MockDataSource;
use tower_http::services::ServeDir;
use tracing::info;

use crate::state::AppState;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "pacemaker_web=info".into()),
        )
        .init();

    let app_state = Arc::new(AppState::new());

    let data_source = MockDataSource::sample_cluster().with_simulated_changes();
    info!("Using mock data source with simulated changes");
    // let data_source = CrmMonDataSource::with_defaults();

    // Spawn background polling task
    let poll_state = app_state.clone();
    tokio::spawn(async move {
        poll_cluster_state(poll_state, data_source).await;
    });

    // Resolve the static files directory relative to the binary's manifest dir,
    // falling back to a path relative to CWD for development.
    let static_dir = if std::path::Path::new("crates/pacemaker-web/static").exists() {
        "crates/pacemaker-web/static"
    } else {
        "static"
    };

    let app = Router::new()
        .route("/api/state", get(routes::get_state))
        .route("/api/events", get(routes::get_events))
        .route("/ws", get(websocket::handler))
        .nest_service("/", ServeDir::new(static_dir))
        .with_state(app_state);

    let addr = "0.0.0.0:3000";
    info!("Starting server on http://{}", addr);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

async fn poll_cluster_state(state: Arc<AppState>, source: MockDataSource) {
    let mut event_detector = EventDetector::new();
    let mut interval = tokio::time::interval(std::time::Duration::from_secs(2));

    loop {
        interval.tick().await;

        match source.fetch().await {
            Ok(new_state) => {
                // Detect events by comparing with previous state
                let old_state = state.current_state.read().await.clone();
                let events = event_detector.detect_changes(&old_state, &new_state);
                state.add_events(events).await;
                state.update(new_state).await;
            }
            Err(e) => {
                tracing::error!("Failed to fetch cluster state: {}", e);
            }
        }
    }
}
