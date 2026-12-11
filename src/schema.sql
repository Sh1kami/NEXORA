CREATE TABLE accounts (
    id TEXT PRIMARY KEY,
    server TEXT NOT NULL,
    name TEXT NOT NULL,
    available INTEGER NOT NULL CHECK (available IN (0,1)),
    archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0,1)),
    balance INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX accounts_server ON accounts(server);

CREATE TABLE entries (
    id TEXT PRIMARY KEY,
    server TEXT NOT NULL,
    kind INTEGER NOT NULL CHECK (kind BETWEEN 1 AND 11),
    amount INTEGER NOT NULL CHECK (amount > 0),
    debit TEXT REFERENCES accounts(id),
    credit TEXT REFERENCES accounts(id),
    date INTEGER NOT NULL,
    category TEXT NOT NULL,
    comment TEXT NOT NULL,
    created INTEGER NOT NULL DEFAULT (unixepoch()),
    modified INTEGER NOT NULL DEFAULT (unixepoch()),
    version INTEGER NOT NULL DEFAULT 1
) STRICT;
CREATE INDEX entries_server_date ON entries(server,date);

CREATE TABLE outbox (
    entry_id TEXT PRIMARY KEY REFERENCES entries(id)
) STRICT;

PRAGMA user_version = 1;
