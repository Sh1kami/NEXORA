CREATE TABLE IF NOT EXISTS quota (
    day TEXT PRIMARY KEY,
    reserved INTEGER NOT NULL CHECK (reserved BETWEEN 0 AND 10000)
);
CREATE TABLE IF NOT EXISTS throttle (
    bucket TEXT PRIMARY KEY,
    spent INTEGER NOT NULL CHECK (spent BETWEEN 1 AND 8)
);
CREATE TABLE IF NOT EXISTS ask_requests (
    id TEXT PRIMARY KEY,
    day TEXT NOT NULL,
    owner TEXT NOT NULL,
    charge INTEGER NOT NULL CHECK (charge BETWEEN 1 AND 300),
    measured INTEGER NOT NULL DEFAULT 0 CHECK (measured IN (0, 1))
);
CREATE INDEX IF NOT EXISTS ask_requests_day_owner ON ask_requests(day, owner);
