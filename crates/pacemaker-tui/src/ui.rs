//! UI rendering module for the Pacemaker Dashboard TUI.

use crate::app::{App, Tab};
use pacemaker_core::{ClusterDataSource, EventSeverity, NodeStatus, ResourceStatus};
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{
        Block, Borders, Cell, Clear, List, ListItem, Paragraph, Row, Table, Tabs, Wrap,
    },
    Frame,
};

/// Main draw function that renders the entire UI.
pub fn draw<D: ClusterDataSource>(frame: &mut Frame, app: &App<D>) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([
            Constraint::Length(3), // Header with tabs
            Constraint::Min(0),    // Main content
            Constraint::Length(3), // Footer with status
        ])
        .split(frame.size());

    draw_header(frame, app, chunks[0]);
    draw_content(frame, app, chunks[1]);
    draw_footer(frame, app, chunks[2]);

    // Draw help overlay if active
    if app.show_help {
        draw_help_overlay(frame);
    }
}

/// Draw the header with tabs.
fn draw_header<D: ClusterDataSource>(frame: &mut Frame, app: &App<D>, area: Rect) {
    let titles: Vec<Line> = Tab::all()
        .iter()
        .map(|t| {
            let style = if *t == app.current_tab {
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::Gray)
            };
            Line::from(Span::styled(t.title(), style))
        })
        .collect();

    let tabs = Tabs::new(titles)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Pacemaker Cluster Dashboard ")
                .title_style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
        )
        .highlight_style(Style::default().fg(Color::Yellow))
        .divider(Span::raw(" | "));

    frame.render_widget(tabs, area);
}

/// Draw the main content based on the current tab.
fn draw_content<D: ClusterDataSource>(frame: &mut Frame, app: &App<D>, area: Rect) {
    match app.current_tab {
        Tab::Overview => draw_overview(frame, app, area),
        Tab::Nodes => draw_nodes(frame, app, area),
        Tab::Resources => draw_resources(frame, app, area),
        Tab::Events => draw_events(frame, app, area),
    }
}

/// Draw the overview tab.
fn draw_overview<D: ClusterDataSource>(frame: &mut Frame, app: &App<D>, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(8),  // Cluster info
            Constraint::Length(10), // Node summary
            Constraint::Min(0),     // Resource summary
        ])
        .split(area);

    // Cluster info panel
    draw_cluster_info(frame, app, chunks[0]);

    // Node summary panel
    draw_node_summary(frame, app, chunks[1]);

    // Resource summary panel
    draw_resource_summary(frame, app, chunks[2]);
}

/// Draw the cluster info panel.
fn draw_cluster_info<D: ClusterDataSource>(frame: &mut Frame, app: &App<D>, area: Rect) {
    let state = &app.state;

    let quorum_status = if state.quorum {
        Span::styled("✓ Yes", Style::default().fg(Color::Green))
    } else {
        Span::styled("✗ No", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD))
    };

    let dc_status = match &state.dc_node {
        Some(dc) => Span::styled(dc.as_str(), Style::default().fg(Color::Cyan)),
        None => Span::styled("None", Style::default().fg(Color::Red)),
    };

    let health_status = if app.is_cluster_healthy() {
        Span::styled("● Healthy", Style::default().fg(Color::Green))
    } else {
        Span::styled("● Degraded", Style::default().fg(Color::Yellow))
    };

    let info_text = vec![
        Line::from(vec![
            Span::raw("Cluster Name: "),
            Span::styled(&state.name, Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
            Span::raw("    "),
            health_status,
        ]),
        Line::from(vec![
            Span::raw("Stack: "),
            Span::styled(&state.stack, Style::default().fg(Color::White)),
            Span::raw("    Version: "),
            Span::styled(&state.version, Style::default().fg(Color::White)),
        ]),
        Line::from(vec![
            Span::raw("Quorum: "),
            quorum_status,
            Span::raw("    DC (Leader): "),
            dc_status,
        ]),
        Line::from(vec![
            Span::raw("Last Updated: "),
            Span::styled(
                state.last_updated.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
                Style::default().fg(Color::Gray),
            ),
        ]),
    ];

    let paragraph = Paragraph::new(info_text)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Cluster Information ")
                .title_style(Style::default().fg(Color::White)),
        )
        .wrap(Wrap { trim: true });

    frame.render_widget(paragraph, area);
}

/// Draw the node summary panel.
fn draw_node_summary<D: ClusterDataSource>(frame: &mut Frame, app: &App<D>, area: Rect) {
    let summary = &app.state.summary;

    let rows = vec![
        Row::new(vec![
            Cell::from("Total Nodes"),
            Cell::from(summary.nodes_total.to_string()),
        ]),
        Row::new(vec![
            Cell::from(Span::styled("Online", Style::default().fg(Color::Green))),
            Cell::from(summary.nodes_online.to_string()),
        ]),
        Row::new(vec![
            Cell::from(Span::styled("Offline", Style::default().fg(Color::Red))),
            Cell::from(summary.nodes_offline.to_string()),
        ]),
        Row::new(vec![
            Cell::from(Span::styled("Standby", Style::default().fg(Color::Yellow))),
            Cell::from(summary.nodes_standby.to_string()),
        ]),
        Row::new(vec![
            Cell::from(Span::styled("Maintenance", Style::default().fg(Color::Blue))),
            Cell::from(summary.nodes_maintenance.to_string()),
        ]),
    ];

    let table = Table::new(rows, [Constraint::Percentage(60), Constraint::Percentage(40)])
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Node Summary "),
        );

    frame.render_widget(table, area);
}

/// Draw the resource summary panel.
fn draw_resource_summary<D: ClusterDataSource>(frame: &mut Frame, app: &App<D>, area: Rect) {
    let summary = &app.state.summary;

    let rows = vec![
        Row::new(vec![
            Cell::from("Total Resources"),
            Cell::from(summary.resources_total.to_string()),
        ]),
        Row::new(vec![
            Cell::from(Span::styled("Running", Style::default().fg(Color::Green))),
            Cell::from(summary.resources_running.to_string()),
        ]),
        Row::new(vec![
            Cell::from(Span::styled("Stopped", Style::default().fg(Color::Gray))),
            Cell::from(summary.resources_stopped.to_string()),
        ]),
        Row::new(vec![
            Cell::from(Span::styled("Failed", Style::default().fg(Color::Red))),
            Cell::from(summary.resources_failed.to_string()),
        ]),
        Row::new(vec![
            Cell::from(Span::styled("Disabled", Style::default().fg(Color::DarkGray))),
            Cell::from(summary.resources_disabled.to_string()),
        ]),
    ];

    let table = Table::new(rows, [Constraint::Percentage(60), Constraint::Percentage(40)])
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Resource Summary "),
        );

    frame.render_widget(table, area);
}

/// Draw the nodes tab.
fn draw_nodes<D: ClusterDataSource>(frame: &mut Frame, app: &App<D>, area: Rect) {
    let header = Row::new(vec![
        Cell::from("Name").style(Style::default().add_modifier(Modifier::BOLD)),
        Cell::from("Status").style(Style::default().add_modifier(Modifier::BOLD)),
        Cell::from("Role").style(Style::default().add_modifier(Modifier::BOLD)),
        Cell::from("Resources").style(Style::default().add_modifier(Modifier::BOLD)),
        Cell::from("Type").style(Style::default().add_modifier(Modifier::BOLD)),
    ])
    .height(1)
    .style(Style::default().fg(Color::Yellow));

    let rows: Vec<Row> = app
        .state
        .nodes
        .iter()
        .enumerate()
        .map(|(i, node)| {
            let status_style = match node.status {
                NodeStatus::Online => Style::default().fg(Color::Green),
                NodeStatus::Offline => Style::default().fg(Color::Red),
                NodeStatus::Standby => Style::default().fg(Color::Yellow),
                NodeStatus::Maintenance => Style::default().fg(Color::Blue),
                NodeStatus::Unclean => Style::default().fg(Color::Magenta),
                _ => Style::default().fg(Color::Gray),
            };

            let role = if node.is_dc { "★ DC" } else { "" };
            let role_style = if node.is_dc {
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };

            let row_style = if i == app.selected_index {
                Style::default().bg(Color::DarkGray)
            } else {
                Style::default()
            };

            Row::new(vec![
                Cell::from(node.name.clone()),
                Cell::from(Span::styled(node.status.as_str(), status_style)),
                Cell::from(Span::styled(role, role_style)),
                Cell::from(node.resources_running.to_string()),
                Cell::from(node.node_type.clone()),
            ])
            .style(row_style)
        })
        .collect();

    let table = Table::new(
        rows,
        [
            Constraint::Percentage(25),
            Constraint::Percentage(20),
            Constraint::Percentage(15),
            Constraint::Percentage(15),
            Constraint::Percentage(25),
        ],
    )
    .header(header)
    .block(
        Block::default()
            .borders(Borders::ALL)
            .title(format!(" Nodes ({}) ", app.state.nodes.len())),
    )
    .highlight_style(Style::default().add_modifier(Modifier::REVERSED));

    frame.render_widget(table, area);
}

/// Draw the resources tab.
fn draw_resources<D: ClusterDataSource>(frame: &mut Frame, app: &App<D>, area: Rect) {
    let header = Row::new(vec![
        Cell::from("ID").style(Style::default().add_modifier(Modifier::BOLD)),
        Cell::from("Status").style(Style::default().add_modifier(Modifier::BOLD)),
        Cell::from("Running On").style(Style::default().add_modifier(Modifier::BOLD)),
        Cell::from("Class").style(Style::default().add_modifier(Modifier::BOLD)),
        Cell::from("Failed").style(Style::default().add_modifier(Modifier::BOLD)),
    ])
    .height(1)
    .style(Style::default().fg(Color::Yellow));

    let rows: Vec<Row> = app
        .state
        .resources
        .iter()
        .enumerate()
        .map(|(i, resource)| {
            let status_style = match resource.status {
                ResourceStatus::Started => Style::default().fg(Color::Green),
                ResourceStatus::Stopped => Style::default().fg(Color::Gray),
                ResourceStatus::Failed => Style::default().fg(Color::Red),
                ResourceStatus::Master => Style::default().fg(Color::Cyan),
                ResourceStatus::Slave => Style::default().fg(Color::Blue),
                _ => Style::default().fg(Color::Gray),
            };

            let failed_text = if resource.failed {
                Span::styled(
                    format!("Yes ({})", resource.failure_count),
                    Style::default().fg(Color::Red),
                )
            } else {
                Span::styled("No", Style::default().fg(Color::Green))
            };

            let row_style = if i == app.selected_index {
                Style::default().bg(Color::DarkGray)
            } else {
                Style::default()
            };

            Row::new(vec![
                Cell::from(resource.id.clone()),
                Cell::from(Span::styled(resource.status.as_str(), status_style)),
                Cell::from(resource.running_on.clone().unwrap_or_else(|| "-".to_string())),
                Cell::from(resource.resource_class.as_str()),
                Cell::from(failed_text),
            ])
            .style(row_style)
        })
        .collect();

    let table = Table::new(
        rows,
        [
            Constraint::Percentage(25),
            Constraint::Percentage(15),
            Constraint::Percentage(20),
            Constraint::Percentage(20),
            Constraint::Percentage(20),
        ],
    )
    .header(header)
    .block(
        Block::default()
            .borders(Borders::ALL)
            .title(format!(" Resources ({}) ", app.state.resources.len())),
    )
    .highlight_style(Style::default().add_modifier(Modifier::REVERSED));

    frame.render_widget(table, area);
}

/// Draw the events tab.
fn draw_events<D: ClusterDataSource>(frame: &mut Frame, app: &App<D>, area: Rect) {
    let items: Vec<ListItem> = app
        .events
        .iter()
        .enumerate()
        .map(|(i, event)| {
            let severity_style = match event.severity {
                EventSeverity::Info => Style::default().fg(Color::Blue),
                EventSeverity::Warning => Style::default().fg(Color::Yellow),
                EventSeverity::Error => Style::default().fg(Color::Red),
                EventSeverity::Critical => Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD),
            };

            let time_str = event.timestamp.format("%H:%M:%S").to_string();

            let content = Line::from(vec![
                Span::styled(
                    format!("[{}] ", time_str),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::styled(
                    format!("{:<8} ", event.severity.as_str()),
                    severity_style,
                ),
                Span::styled(
                    format!("{:<12} ", event.category.as_str()),
                    Style::default().fg(Color::Cyan),
                ),
                Span::raw(&event.message),
            ]);

            let style = if i == app.selected_index {
                Style::default().bg(Color::DarkGray)
            } else {
                Style::default()
            };

            ListItem::new(content).style(style)
        })
        .collect();

    let events_list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(format!(" Events ({}) ", app.events.len())),
        )
        .highlight_style(Style::default().add_modifier(Modifier::REVERSED));

    frame.render_widget(events_list, area);
}

/// Draw the footer with status information.
fn draw_footer<D: ClusterDataSource>(frame: &mut Frame, app: &App<D>, area: Rect) {
    let status_text = if let Some(ref error) = app.last_error {
        Span::styled(
            format!("Error: {}", error),
            Style::default().fg(Color::Red),
        )
    } else if app.is_refreshing {
        Span::styled("Refreshing...", Style::default().fg(Color::Yellow))
    } else {
        Span::styled(
            format!(
                "Source: {} | Refreshes: {} | Press ? for help, q to quit",
                app.data_source_name(),
                app.refresh_count
            ),
            Style::default().fg(Color::Gray),
        )
    };

    let paragraph = Paragraph::new(Line::from(status_text))
        .block(Block::default().borders(Borders::ALL))
        .alignment(Alignment::Center);

    frame.render_widget(paragraph, area);
}

/// Draw the help overlay.
fn draw_help_overlay(frame: &mut Frame) {
    let area = centered_rect(60, 60, frame.size());

    // Clear the area first
    frame.render_widget(Clear, area);

    let help_text = vec![
        Line::from(Span::styled(
            "Keyboard Shortcuts",
            Style::default().add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled("Tab / Shift+Tab  ", Style::default().fg(Color::Cyan)),
            Span::raw("Switch between tabs"),
        ]),
        Line::from(vec![
            Span::styled("j/k or ↓/↑       ", Style::default().fg(Color::Cyan)),
            Span::raw("Navigate items in lists"),
        ]),
        Line::from(vec![
            Span::styled("r                ", Style::default().fg(Color::Cyan)),
            Span::raw("Force refresh cluster state"),
        ]),
        Line::from(vec![
            Span::styled("?                ", Style::default().fg(Color::Cyan)),
            Span::raw("Toggle this help overlay"),
        ]),
        Line::from(vec![
            Span::styled("q / Esc          ", Style::default().fg(Color::Cyan)),
            Span::raw("Quit the application"),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "Press any key to close this help",
            Style::default().fg(Color::DarkGray),
        )),
    ];

    let paragraph = Paragraph::new(help_text)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Help ")
                .title_style(Style::default().fg(Color::Yellow)),
        )
        .alignment(Alignment::Left);

    frame.render_widget(paragraph, area);
}

/// Create a centered rectangle with percentage-based dimensions.
fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}