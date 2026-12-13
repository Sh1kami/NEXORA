CREATE TABLE stock_sync_rejections (
    entry TEXT PRIMARY KEY REFERENCES entries(id),
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    rejected_at INTEGER NOT NULL DEFAULT (unixepoch()),
    dismissed INTEGER NOT NULL DEFAULT 0 CHECK (dismissed IN (0, 1))
) STRICT;
PRAGMA user_version = 19;
