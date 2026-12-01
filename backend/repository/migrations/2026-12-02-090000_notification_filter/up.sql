-- Reusable report filters (Store, District, Master list, Lookback...).
-- Queries use a filter by its key, e.g. WHERE store_id IN ({{ store_ids }})
CREATE TABLE notification_filter (
    id TEXT NOT NULL PRIMARY KEY,
    name TEXT NOT NULL,
    key TEXT NOT NULL UNIQUE,
    filter_type TEXT NOT NULL,          -- LIST, LOOKBACK or TEXT
    options_query TEXT NOT NULL DEFAULT '', -- LIST only: SQL returning value, label
    multi_select BOOLEAN NOT NULL DEFAULT 1,
    parent_filter_id TEXT NULL REFERENCES notification_filter(id),
    created_at TIMESTAMP NOT NULL,
    updated_at TIMESTAMP NOT NULL
);
