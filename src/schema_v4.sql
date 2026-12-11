CREATE TABLE trades (
    id TEXT PRIMARY KEY,
    server TEXT NOT NULL,
    title TEXT NOT NULL,
    purchase TEXT NOT NULL UNIQUE REFERENCES entries(id),
    sale TEXT UNIQUE REFERENCES entries(id)
) STRICT;
CREATE INDEX trades_server ON trades(server);

CREATE TABLE trade_costs (
    trade TEXT NOT NULL REFERENCES trades(id),
    entry TEXT NOT NULL UNIQUE REFERENCES entries(id),
    PRIMARY KEY(trade,entry)
) STRICT;
PRAGMA user_version = 4;
