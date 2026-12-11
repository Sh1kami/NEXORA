CREATE TABLE deposit_terms (
    account TEXT PRIMARY KEY REFERENCES accounts(id),
    rate_bps INTEGER NOT NULL CHECK (rate_bps BETWEEN 0 AND 1000000),
    period_days INTEGER NOT NULL CHECK (period_days BETWEEN 1 AND 3650),
    compound INTEGER NOT NULL CHECK (compound IN (0,1)),
    opened INTEGER NOT NULL
) STRICT;
PRAGMA user_version = 7;
