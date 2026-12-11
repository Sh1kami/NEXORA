ALTER TABLE cloud_identity ADD COLUMN pending_secret BLOB;
PRAGMA user_version = 14;
