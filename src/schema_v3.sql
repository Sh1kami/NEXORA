CREATE TABLE goals (
    id TEXT PRIMARY KEY,
    server TEXT NOT NULL,
    name TEXT NOT NULL,
    price INTEGER NOT NULL CHECK (price > 0),
    created INTEGER NOT NULL DEFAULT (unixepoch()),
    purchase_entry TEXT UNIQUE REFERENCES entries(id)
) STRICT;
CREATE INDEX goals_server ON goals(server);
PRAGMA user_version = 3;
