//! Pacemaker Dashboard TUI - Terminal-based cluster monitoring
//!
//! This is the main entry point for the Pacemaker cluster monitoring dashboard.
//! It provides a real-time terminal UI for visualizing cluster state.

use anyhow::Result;
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use pacemaker_data::CrmMonDataSource;
use pacemaker_core::ClusterDataSource;
use pacemaker_data::MockDataSource;
use ratatui::{
    backend::CrosstermBackend,
    Terminal,
};
use std::{io, time::Duration};
use tracing::info;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

mod app;
mod ui;

use app::App;

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logging
    init_logging()?;

    info!("Starting Pacemaker Dashboard TUI");

    // Setup terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Create app with mock data source for now
    let data_source = MockDataSource::sample_cluster().with_simulated_changes();
    let app = App::new(data_source);

    // Run the app
    let res = run_app(&mut terminal, app).await;

    // Restore terminal
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    if let Err(err) = res {
        eprintln!("Error: {:?}", err);
        return Err(err);
    }

    info!("Pacemaker Dashboard TUI exited normally");
    Ok(())
}

/// Initialize the tracing subscriber for logging.
fn init_logging() -> Result<()> {
    // Log to a file in production, or use env filter for development
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));

    tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer().with_target(false))
        .try_init()
        .ok(); // Ignore if already initialized

    Ok(())
}

/// Main application loop.
async fn run_app<B: ratatui::backend::Backend, D: ClusterDataSource>(
    terminal: &mut Terminal<B>,
    mut app: App<D>,
) -> Result<()> {
    let tick_rate = Duration::from_millis(250);
    let refresh_rate = Duration::from_secs(2);
    let mut last_refresh = std::time::Instant::now();

    // Initial fetch
    app.refresh().await?;

    loop {
        // Draw the UI
        terminal.draw(|f| ui::draw(f, &app))?;

        // Auto-refresh if enough time has passed
        if last_refresh.elapsed() >= refresh_rate {
            app.refresh().await?;
            last_refresh = std::time::Instant::now();
        }

        // Handle input with timeout
        if event::poll(tick_rate)? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    match key.code {
                        KeyCode::Char('q') | KeyCode::Esc => {
                            return Ok(());
                        }
                        KeyCode::Char('r') => {
                            app.refresh().await?;
                            last_refresh = std::time::Instant::now();
                        }
                        KeyCode::Tab => {
                            app.next_tab();
                        }
                        KeyCode::BackTab => {
                            app.previous_tab();
                        }
                        KeyCode::Down | KeyCode::Char('j') => {
                            app.next_item();
                        }
                        KeyCode::Up | KeyCode::Char('k') => {
                            app.previous_item();
                        }
                        KeyCode::Char('?') => {
                            app.toggle_help();
                        }
                        _ => {}
                    }
                }
            }
        }
    }
}