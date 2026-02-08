use std::sync::Arc;

use axum::{extract::State, http::StatusCode, Json};
use pacemaker_core::{ClusterEvent, ClusterState};

use crate::state::AppState;

pub async fn get_state(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ClusterState>, StatusCode> {
    let current = state.current_state.read().await;
    Ok(Json(current.clone()))
}

pub async fn get_events(
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<ClusterEvent>>, StatusCode> {
    let events = state.events.read().await;
    Ok(Json(events.clone()))
}
