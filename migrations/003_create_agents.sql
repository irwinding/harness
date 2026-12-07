CREATE TABLE agents (
    id TEXT PRIMARY KEY,
    workstream_id TEXT NOT NULL REFERENCES workstreams(id),
    parent_agent_id TEXT REFERENCES agents(id),
    name TEXT NOT NULL,
    role_name TEXT NOT NULL REFERENCES roles(name),
    thread_id TEXT,
    status TEXT NOT NULL DEFAULT 'idle' CHECK (status IN ('idle', 'running', 'done', 'error')),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE INDEX idx_agents_workstream_id ON agents(workstream_id);

CREATE UNIQUE INDEX idx_one_orchestrator_per_workstream
ON agents(workstream_id)
WHERE role_name = 'orchestrator';