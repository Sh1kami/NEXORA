ALTER TABLE trades ADD COLUMN details TEXT NOT NULL DEFAULT '{}' CHECK(json_valid(details));
PRAGMA user_version = 16;
