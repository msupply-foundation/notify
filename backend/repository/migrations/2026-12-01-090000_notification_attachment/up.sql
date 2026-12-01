-- Files sent with notifications, e.g. a scheduled report's Excel file.
-- One file is shared by all the events of a run.
CREATE TABLE notification_attachment (
    id TEXT NOT NULL PRIMARY KEY,
    file_name TEXT NOT NULL,
    content_type TEXT NOT NULL,
    data BLOB NOT NULL,
    created_at TIMESTAMP NOT NULL
);

ALTER TABLE notification_event ADD COLUMN attachment_id TEXT NULL REFERENCES notification_attachment(id);
