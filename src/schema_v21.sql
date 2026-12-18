CREATE TABLE farm_trips(
    id TEXT PRIMARY KEY,
    session TEXT NOT NULL REFERENCES farm_sessions(id) ON DELETE CASCADE,
    observed_at INTEGER NOT NULL CHECK(observed_at>=0),
    distance_m INTEGER NOT NULL CHECK(distance_m BETWEEN 1 AND 10000000),
    duration_s INTEGER NOT NULL CHECK(duration_s BETWEEN 1 AND 86400),
    fuel_ml INTEGER CHECK(fuel_ml BETWEEN 0 AND 10000000),
    payout INTEGER NOT NULL CHECK(payout>=0),
    cargo TEXT NOT NULL DEFAULT '' CHECK(length(cargo)<=128)
);
CREATE INDEX farm_trips_session ON farm_trips(session,observed_at);
CREATE TRIGGER sync_farm_trip_add AFTER INSERT ON farm_trips BEGIN
    INSERT INTO sync_queue(entity,id,generation) VALUES('farmTrips',NEW.id,1)
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
END;
CREATE TRIGGER sync_farm_trip_change AFTER UPDATE ON farm_trips BEGIN
    INSERT INTO sync_queue(entity,id,generation) VALUES('farmTrips',NEW.id,1)
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
END;
PRAGMA user_version = 21;
