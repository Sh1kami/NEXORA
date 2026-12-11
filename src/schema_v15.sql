ALTER TABLE goals ADD COLUMN is_public INTEGER NOT NULL DEFAULT 0 CHECK(is_public IN (0,1));
ALTER TABLE goals ADD COLUMN public_photo INTEGER NOT NULL DEFAULT 0 CHECK(public_photo IN (0,1) AND public_photo<=is_public);
INSERT INTO local_settings(key,value)
SELECT 'cloud_server_pending',a.value FROM local_settings a JOIN cloud_identity c
WHERE a.key='active_server' AND a.value<>c.server;
PRAGMA user_version = 15;
