//! Application state management for the TUI.

use anyhow::Result;
use pacemaker_core::{ClusterDataSource, ClusterState, ClusterEvent, EventDetector};
use std::collections::VecDeque;
use tracing::{debug, warn};

/// Maximum number of events to keep in history.
const MAX_EVENTS: usize = 100;

/// Application tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Overview,
    Nodes,
    Resources,
    Events,
}

impl Tab {
    pub fn all() -> &'static [Tab] {
        &[Tab::Overview, Tab::Nodes, Tab::Resources, Tab::Events]
    }

    pub fn title(&self) -> &'static str {
        match self {
            Tab::Overview => "Overview",
            Tab::Nodes => "Nodes",
            Tab::Resources => "Resources",
            Tab::Events => "Events",
        }
    }
}

/// Main application state, generic over the data source type.
pub struct App<D: ClusterDataSource> {
    /// The data source for cluster state.
    data_source: D,

    /// Data source name (cached for display).
    data_source_name: String,
    
    /// Current cluster state.
    pub state: ClusterState,
    
    /// Previous cluster state (for change detection).
    previous_state: Option<ClusterState>,
    
    /// Event detector for generating events from state changes.
    event_detector: EventDetector,
    
    /// Event history.
    pub events: VecDeque<ClusterEvent>,
    
    /// Currently selected tab.
    pub current_tab: Tab,
    
    /// Currently selected item index (context-dependent).
    pub selected_index: usize,
    
    /// Whether the help overlay is shown.
    pub show_help: bool,
    
    /// Last error message (if any).
    pub last_error: Option<String>,
    
    /// Whether we're currently refreshing.
    pub is_refreshing: bool,
    
    /// Number of successful refreshes.
    pub refresh_count: u64,
}

impl<D: ClusterDataSource> App<D> {
    /// Create a new application with the given data source.
    pub fn new(data_source: D) -> Self {
        let data_source_name = data_source.name().to_string();
        Self {
            data_source,
            data_source_name,
            state: ClusterState::empty(),
            previous_state: None,
            event_detector: EventDetector::new(),
            events: VecDeque::with_capacity(MAX_EVENTS),
            current_tab: Tab::Overview,
            selected_index: 0,
            show_help: false,
            last_error: None,
            is_refreshing: false,
            refresh_count: 0,
        }
    }

    /// Refresh the cluster state from the data source.
    pub async fn refresh(&mut self) -> Result<()> {
        self.is_refreshing = true;
        self.last_error = None;

        match self.data_source.fetch().await {
            Ok(new_state) => {
                // Detect events from state changes
                if let Some(ref prev) = self.previous_state {
                    let new_events = self.event_detector.detect_changes(prev, &new_state);
                    for event in new_events {
                        debug!("Detected event: {}", event.message);
                        self.add_event(event);
                    }
                }

                // Update state
                self.previous_state = Some(self.state.clone());
                self.state = new_state;
                self.refresh_count += 1;

                debug!(
                    "Refresh #{}: {} nodes, {} resources",
                    self.refresh_count,
                    self.state.nodes.len(),
                    self.state.resources.len()
                );
            }
            Err(e) => {
                warn!("Failed to refresh cluster state: {}", e);
                self.last_error = Some(e.to_string());
            }
        }

        self.is_refreshing = false;
        Ok(())
    }

    /// Add an event to the history.
    fn add_event(&mut self, event: ClusterEvent) {
        self.events.push_front(event);
        while self.events.len() > MAX_EVENTS {
            self.events.pop_back();
        }
    }

    /// Switch to the next tab.
    pub fn next_tab(&mut self) {
        let tabs = Tab::all();
        let current_index = tabs.iter().position(|&t| t == self.current_tab).unwrap_or(0);
        self.current_tab = tabs[(current_index + 1) % tabs.len()];
        self.selected_index = 0;
    }

    /// Switch to the previous tab.
    pub fn previous_tab(&mut self) {
        let tabs = Tab::all();
        let current_index = tabs.iter().position(|&t| t == self.current_tab).unwrap_or(0);
        self.current_tab = tabs[(current_index + tabs.len() - 1) % tabs.len()];
        self.selected_index = 0;
    }

    /// Select the next item in the current list.
    pub fn next_item(&mut self) {
        let max_index = self.current_list_length().saturating_sub(1);
        if self.selected_index < max_index {
            self.selected_index += 1;
        }
    }

    /// Select the previous item in the current list.
    pub fn previous_item(&mut self) {
        if self.selected_index > 0 {
            self.selected_index -= 1;
        }
    }

    /// Get the length of the current list (based on active tab).
    fn current_list_length(&self) -> usize {
        match self.current_tab {
            Tab::Overview => 0,
            Tab::Nodes => self.state.nodes.len(),
            Tab::Resources => self.state.resources.len(),
            Tab::Events => self.events.len(),
        }
    }

    /// Toggle the help overlay.
    pub fn toggle_help(&mut self) {
        self.show_help = !self.show_help;
    }

    /// Get the data source name.
    pub fn data_source_name(&self) -> &str {
        &self.data_source_name
    }

    /// Check if the cluster is healthy.
    pub fn is_cluster_healthy(&self) -> bool {
        self.state.is_healthy() && self.last_error.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pacemaker_data::MockDataSource;

    #[tokio::test]
    async fn test_app_creation() {
        let data_source = MockDataSource::sample_cluster();
        let app = App::new(data_source);

        assert_eq!(app.current_tab, Tab::Overview);
        assert_eq!(app.selected_index, 0);
        assert!(!app.show_help);
    }

    #[tokio::test]
    async fn test_app_refresh() {
        let data_source = MockDataSource::sample_cluster();
        let mut app = App::new(data_source);

        app.refresh().await.unwrap();

        assert_eq!(app.state.name, "sample-cluster");
        assert!(app.state.quorum);
        assert_eq!(app.refresh_count, 1);
    }

    #[tokio::test]
    async fn test_tab_navigation() {
        let data_source = MockDataSource::sample_cluster();
        let mut app = App::new(data_source);

        assert_eq!(app.current_tab, Tab::Overview);

        app.next_tab();
        assert_eq!(app.current_tab, Tab::Nodes);

        app.next_tab();
        assert_eq!(app.current_tab, Tab::Resources);

        app.previous_tab();
        assert_eq!(app.current_tab, Tab::Nodes);
    }

    #[tokio::test]
    async fn test_item_selection() {
        let data_source = MockDataSource::sample_cluster();
        let mut app = App::new(data_source);

        app.refresh().await.unwrap();
        app.current_tab = Tab::Nodes;

        assert_eq!(app.selected_index, 0);

        app.next_item();
        assert_eq!(app.selected_index, 1);

        app.next_item();
        assert_eq!(app.selected_index, 2);

        app.previous_item();
        assert_eq!(app.selected_index, 1);
    }

    #[test]
    fn test_toggle_help() {
        let data_source = MockDataSource::sample_cluster();
        let mut app = App::new(data_source);

        assert!(!app.show_help);

        app.toggle_help();
        assert!(app.show_help);

        app.toggle_help();
        assert!(!app.show_help);
    }
}