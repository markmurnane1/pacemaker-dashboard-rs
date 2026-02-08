use pacemaker_core::{ClusterEvent, ClusterState};
use tokio::sync::{broadcast, RwLock};

pub struct AppState {
    pub current_state: RwLock<ClusterState>,
    pub events: RwLock<Vec<ClusterEvent>>,
    tx: broadcast::Sender<ClusterState>,
}

impl AppState {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(16);
        Self {
            current_state: RwLock::new(ClusterState::empty()),
            events: RwLock::new(Vec::new()),
            tx,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<ClusterState> {
        self.tx.subscribe()
    }

    pub async fn update(&self, new_state: ClusterState) {
        *self.current_state.write().await = new_state.clone();
        let _ = self.tx.send(new_state);
    }

    pub async fn add_events(&self, new_events: Vec<ClusterEvent>) {
        if new_events.is_empty() {
            return;
        }
        let mut events = self.events.write().await;
        events.extend(new_events);
        // Keep only the last 200 events
        if events.len() > 200 {
            let drain_count = events.len() - 200;
            events.drain(..drain_count);
        }
    }
}
