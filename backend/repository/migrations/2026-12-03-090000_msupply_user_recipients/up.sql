-- mSupply users picked as recipients (JSON array of mSupply user ids).
-- Their email is looked up in mSupply at each send.
ALTER TABLE notification_config ADD COLUMN msupply_user_ids TEXT NOT NULL DEFAULT '[]';
