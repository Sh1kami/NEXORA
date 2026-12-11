CREATE TABLE cloud_identity (
    singleton INTEGER PRIMARY KEY CHECK (singleton=1),
    endpoint TEXT NOT NULL,
    nickname TEXT NOT NULL,
    server TEXT NOT NULL,
    secret BLOB NOT NULL,
    owner TEXT,
    cursor INTEGER NOT NULL DEFAULT 0 CHECK (cursor>=0)
) STRICT;

CREATE TABLE sync_queue (
    entity TEXT NOT NULL,
    id TEXT NOT NULL,
    generation INTEGER NOT NULL CHECK (generation>0),
    PRIMARY KEY(entity,id)
) STRICT;

CREATE TABLE sync_heads (
    entity TEXT NOT NULL,
    id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    PRIMARY KEY(entity,id)
) STRICT;

CREATE TABLE sync_pending (
    singleton INTEGER PRIMARY KEY CHECK (singleton=1),
    id TEXT NOT NULL,
    payload TEXT NOT NULL
) STRICT;

CREATE TABLE sync_conflicts (
    entity TEXT NOT NULL,
    id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    remote TEXT NOT NULL,
    PRIMARY KEY(entity,id)
) STRICT;

INSERT INTO sync_queue(entity,id,generation) SELECT 'accounts',id,1 FROM accounts;
INSERT INTO sync_queue(entity,id,generation) SELECT 'transactions',id,version FROM entries;

CREATE TRIGGER sync_account_add AFTER INSERT ON accounts BEGIN
    INSERT INTO sync_queue(entity,id,generation) VALUES ('accounts',NEW.id,1)
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
END;

CREATE TRIGGER sync_account_change AFTER UPDATE ON accounts
WHEN NEW.name<>OLD.name OR NEW.available<>OLD.available OR NEW.archived<>OLD.archived
BEGIN
    INSERT INTO sync_queue(entity,id,generation) VALUES ('accounts',NEW.id,1)
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
END;

CREATE TRIGGER sync_transaction_add AFTER INSERT ON entries BEGIN
    INSERT INTO sync_queue(entity,id,generation) VALUES ('transactions',NEW.id,NEW.version)
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
END;

CREATE TRIGGER sync_transaction_change AFTER UPDATE ON entries WHEN NEW.version<>OLD.version
BEGIN
    INSERT INTO sync_queue(entity,id,generation) VALUES ('transactions',NEW.id,NEW.version)
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
END;

PRAGMA user_version = 8;
