CREATE TABLE reconciliations (
    id TEXT NOT NULL,
    server TEXT NOT NULL,
    account TEXT NOT NULL REFERENCES accounts(id),
    expected INTEGER NOT NULL,
    actual INTEGER NOT NULL,
    difference TEXT NOT NULL,
    date INTEGER NOT NULL,
    reason TEXT NOT NULL,
    PRIMARY KEY (id, account)
);
CREATE INDEX reconciliations_server_date ON reconciliations(server,date);
PRAGMA user_version=17;
