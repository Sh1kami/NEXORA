ALTER TABLE entries ADD COLUMN voided INTEGER NOT NULL DEFAULT 0 CHECK (voided IN (0,1));

CREATE TABLE entry_revisions (
    entry TEXT NOT NULL REFERENCES entries(id),
    version INTEGER NOT NULL,
    amount INTEGER NOT NULL,
    debit TEXT,
    credit TEXT,
    date INTEGER NOT NULL,
    category TEXT NOT NULL,
    comment TEXT NOT NULL,
    voided INTEGER NOT NULL,
    superseded INTEGER NOT NULL DEFAULT (unixepoch()),
    PRIMARY KEY(entry,version)
) STRICT;

PRAGMA user_version = 6;
