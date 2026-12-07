CREATE TABLE roles (
    description TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    name TEXT PRIMARY KEY
);

CREATE TABLE permissions (
    name TEXT PRIMARY KEY,
    description TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE role_permissions (
    role_name TEXT NOT NULL REFERENCES roles(name) ON DELETE CASCADE,
    permission_name TEXT NOT NULL REFERENCES permissions(name) ON DELETE CASCADE,
    PRIMARY KEY (role_name, permission_name)
);

-- Seed default roles and permissions
INSERT INTO roles (name, description) VALUES
    ('orchestrator', 'Leads a workstream, can edit workspace files and spawn workers'),
    ('worker', 'Subagent with read-only access to the workstream workspace');

INSERT INTO permissions (name, description) VALUES 
    ('workspace:read', 'Read files in the workstream workspace'),
    ('workspace:write', 'Create, edit, or delete files in the workstream workspace'),
    ('worker:spawn', 'Spawn subagent workers inside the workstream');

INSERT INTO role_permissions (role_name, permission_name) VALUES
    ('orchestrator', 'workspace:read'),
    ('orchestrator', 'workspace:write'),
    ('orchestrator', 'worker:spawn'),
    ('worker', 'workspace:read');
    