CREATE TABLE workstreams_new (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    workspace_path TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'archived')),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

INSERT INTO workstreams_new (id, name, workspace_path, status, created_at, updated_at)
SELECT id, name, workspace_path, status, created_at, updated_at
FROM workstreams;

DROP TABLE workstreams;

ALTER TABLE workstreams_new RENAME TO workstreams;
