class ClusterDashboard {
    constructor() {
        this.ws = null;
        this.reconnectInterval = 2000;
        this.connect();
        this.loadEvents();
    }

    connect() {
        const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
        this.ws = new WebSocket(`${protocol}//${window.location.host}/ws`);

        this.ws.onopen = () => {
            const indicator = document.getElementById('connection-status');
            indicator.classList.add('connected');
            indicator.title = 'WebSocket connected';
        };

        this.ws.onclose = () => {
            const indicator = document.getElementById('connection-status');
            indicator.classList.remove('connected');
            indicator.title = 'WebSocket disconnected - reconnecting...';
            setTimeout(() => this.connect(), this.reconnectInterval);
        };

        this.ws.onerror = () => {
            this.ws.close();
        };

        this.ws.onmessage = (event) => {
            const state = JSON.parse(event.data);
            this.updateDashboard(state);
        };
    }

    async loadEvents() {
        try {
            const res = await fetch('/api/events');
            if (res.ok) {
                const events = await res.json();
                this.updateEvents(events);
            }
        } catch (e) {
            // Will retry on next state update
        }
    }

    updateDashboard(state) {
        this.updateOverview(state);
        this.updateNodes(state.nodes);
        this.updateResources(state.resources);
        // Refresh events periodically with state updates
        this.loadEvents();
    }

    updateOverview(state) {
        document.getElementById('cluster-name').textContent = state.name || '--';

        const quorumEl = document.getElementById('quorum-status');
        if (state.quorum) {
            quorumEl.innerHTML = '<span class="status-ok">Yes</span>';
        } else {
            quorumEl.innerHTML = '<span class="status-error">No Quorum</span>';
        }

        document.getElementById('dc-node').textContent = state.dc_node || 'None';
        document.getElementById('cluster-stack').textContent = state.stack || '--';

        const s = state.summary;
        document.getElementById('nodes-summary').textContent =
            `${s.nodes_online}/${s.nodes_total} online`;
        document.getElementById('resources-summary').textContent =
            `${s.resources_running}/${s.resources_total} running` +
            (s.resources_failed > 0 ? `, ${s.resources_failed} failed` : '');

        document.getElementById('last-updated').textContent =
            new Date(state.last_updated).toLocaleTimeString();
    }

    updateNodes(nodes) {
        const grid = document.getElementById('nodes-grid');
        grid.innerHTML = nodes.map(node => {
            const statusClass = node.status.toLowerCase();
            const dcClass = node.is_dc ? 'is-dc' : '';
            const dcBadge = node.is_dc ? '<span style="color: var(--color-dc)">DC</span> ' : '';
            return `
                <div class="node-card ${statusClass} ${dcClass}">
                    <div class="node-name">${dcBadge}${this.escapeHtml(node.name)}</div>
                    <div class="node-status">${node.status}</div>
                    <div class="node-resources">${node.resources_running} resource${node.resources_running !== 1 ? 's' : ''}</div>
                </div>
            `;
        }).join('');
    }

    updateResources(resources) {
        const tbody = document.querySelector('#resources-table tbody');
        tbody.innerHTML = resources.map(r => {
            const statusClass = r.failed ? 'failed' : r.status.toLowerCase();
            const resourceClass = typeof r.resource_class === 'string'
                ? r.resource_class
                : (r.resource_class.unknown || Object.keys(r.resource_class)[0] || '--');
            return `
                <tr class="${statusClass}">
                    <td>${this.escapeHtml(r.id)}</td>
                    <td>${r.status}</td>
                    <td>${r.running_on || '-'}</td>
                    <td>${resourceClass}</td>
                    <td>${r.failed ? 'Yes (' + r.failure_count + ')' : 'No'}</td>
                </tr>
            `;
        }).join('');
    }

    updateEvents(events) {
        const list = document.getElementById('events-list');
        if (!events || events.length === 0) {
            list.innerHTML = '<li class="no-events">No events yet</li>';
            return;
        }

        // Show newest events first
        const sorted = [...events].reverse();
        list.innerHTML = sorted.map(e => {
            const time = new Date(e.timestamp).toLocaleTimeString();
            const severity = e.severity.toLowerCase();
            return `
                <li>
                    <span class="event-time">${time}</span>
                    <span class="event-severity ${severity}">${e.severity}</span>
                    <span class="event-message">${this.escapeHtml(e.message)}</span>
                </li>
            `;
        }).join('');
    }

    escapeHtml(str) {
        const div = document.createElement('div');
        div.textContent = str;
        return div.innerHTML;
    }
}

document.addEventListener('DOMContentLoaded', () => {
    window.dashboard = new ClusterDashboard();
});
