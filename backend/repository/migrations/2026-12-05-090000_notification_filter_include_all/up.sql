-- Whether reports offer "All" for this filter
ALTER TABLE notification_filter ADD COLUMN include_all BOOLEAN NOT NULL DEFAULT 1;
