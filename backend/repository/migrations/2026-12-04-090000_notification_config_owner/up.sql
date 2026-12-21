-- Who created the report. Report admins only see and change their own;
-- existing reports have no owner, so only server admins see them.
ALTER TABLE notification_config ADD COLUMN owner_user_id TEXT NULL;
