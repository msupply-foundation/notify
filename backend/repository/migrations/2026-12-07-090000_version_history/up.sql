-- Saved copies of reports and queries, for history and restore
CREATE TABLE version_history (
    id TEXT NOT NULL PRIMARY KEY,
    kind TEXT NOT NULL,         -- REPORT or QUERY
    entity_id TEXT NOT NULL,
    version INTEGER NOT NULL,
    data TEXT NOT NULL,         -- JSON copy of what can be restored
    user_id TEXT NULL,
    note TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMP NOT NULL
);
CREATE INDEX index_version_history_entity ON version_history (kind, entity_id, version);
