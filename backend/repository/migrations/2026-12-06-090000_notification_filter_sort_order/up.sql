-- Order filters are shown in on reports
ALTER TABLE notification_filter ADD COLUMN sort_order INTEGER NOT NULL DEFAULT 0;
