CREATE TABLE farm_sessions (
    id TEXT PRIMARY KEY,
    server TEXT NOT NULL,
    title TEXT NOT NULL,
    account TEXT NOT NULL REFERENCES accounts(id),
    started INTEGER NOT NULL,
    transition_at INTEGER NOT NULL,
    active_seconds INTEGER NOT NULL DEFAULT 0 CHECK (active_seconds >= 0),
    initial_balance INTEGER NOT NULL,
    final_balance INTEGER,
    state INTEGER NOT NULL DEFAULT 0 CHECK (state BETWEEN 0 AND 3),
    ended INTEGER,
    comment TEXT NOT NULL DEFAULT ''
) STRICT;
CREATE INDEX farm_sessions_server ON farm_sessions(server,started);

CREATE TABLE farm_entries (
    session TEXT NOT NULL REFERENCES farm_sessions(id),
    entry TEXT NOT NULL UNIQUE REFERENCES entries(id),
    PRIMARY KEY (session,entry)
) STRICT;
PRAGMA user_version = 5;
