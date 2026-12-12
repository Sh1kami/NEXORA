CREATE TABLE rental_assets (
    id TEXT PRIMARY KEY,
    server TEXT NOT NULL,
    title TEXT NOT NULL,
    category TEXT NOT NULL,
    value INTEGER NOT NULL CHECK (value >= 0)
) STRICT;
CREATE INDEX rental_assets_server ON rental_assets(server, title);

CREATE TABLE rentals (
    id TEXT PRIMARY KEY,
    asset TEXT NOT NULL REFERENCES rental_assets(id),
    renter TEXT NOT NULL,
    static_id TEXT NOT NULL,
    rate INTEGER NOT NULL CHECK (rate > 0),
    period_days INTEGER NOT NULL CHECK (period_days > 0),
    started INTEGER NOT NULL,
    due INTEGER NOT NULL CHECK (due > started),
    ended INTEGER CHECK (ended >= started)
) STRICT;
CREATE UNIQUE INDEX rental_asset_active ON rentals(asset) WHERE ended IS NULL;
CREATE INDEX rental_asset_history ON rentals(asset, started DESC);

CREATE TABLE rental_entries (
    entry TEXT PRIMARY KEY REFERENCES entries(id),
    rental TEXT NOT NULL REFERENCES rentals(id)
) STRICT;
CREATE INDEX rental_entries_contract ON rental_entries(rental);

CREATE TABLE rental_photos (
    asset TEXT PRIMARY KEY REFERENCES rental_assets(id),
    media_id TEXT NOT NULL UNIQUE
) STRICT;

PRAGMA user_version = 18;
