# Pacemaker Cluster Dashboard

Note: This repository is entirely AI-generated using Claude Opus 4.5 & Claude Opus 4.6

A web-based dashboard for monitoring Pacemaker high-availability clusters, built in Rust.

## Features

- Real-time cluster state monitoring via WebSockets
- Node status and leader (DC) tracking
- Resource status overview
- Event log
- Mock mode for development without a live cluster

## Project Structure

- **pacemaker-core** - Shared domain types (ClusterState, Node, Resource, etc.)
- **pacemaker-data** - Data acquisition and `crm_mon` XML parsing
- **pacemaker-tui** - Terminal UI
- **pacemaker-web** - Web dashboard (Axum + HTML/JS)

## Build & Run

```bash
# Development with mock data
MOCK=1 cargo run -p pacemaker-web

# Production build
cargo build --release -p pacemaker-web
sudo ./target/release/pacemaker-dashboard-web
```

Access the dashboard at http://localhost:3000.

## Requirements

- Rust 1.75+
- For production: a running Pacemaker cluster with `crm_mon` available
