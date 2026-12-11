CREATE TABLE sync_photo_refs (
    card TEXT PRIMARY KEY,
    entity TEXT NOT NULL CHECK(entity IN ('goal','trade')),
    server TEXT NOT NULL,
    media_id TEXT
) STRICT;

INSERT INTO sync_photo_refs(card,entity,server,media_id) SELECT card,entity,server,media_id FROM local_images;
INSERT INTO sync_queue(entity,id,generation) SELECT 'images',card,1 FROM sync_photo_refs;

CREATE TRIGGER sync_photo_add AFTER INSERT ON local_images BEGIN
    INSERT INTO sync_photo_refs(card,entity,server,media_id) VALUES (NEW.card,NEW.entity,NEW.server,NEW.media_id)
    ON CONFLICT(card) DO UPDATE SET media_id=excluded.media_id;
    INSERT INTO sync_queue(entity,id,generation) VALUES ('images',NEW.card,1)
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
END;

CREATE TRIGGER sync_photo_change AFTER UPDATE OF media_id ON local_images WHEN NEW.media_id<>OLD.media_id BEGIN
    INSERT INTO sync_photo_refs(card,entity,server,media_id) VALUES (NEW.card,NEW.entity,NEW.server,NEW.media_id)
    ON CONFLICT(card) DO UPDATE SET media_id=excluded.media_id;
    INSERT INTO sync_queue(entity,id,generation) VALUES ('images',NEW.card,1)
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
END;

CREATE TRIGGER sync_photo_remove AFTER DELETE ON local_images BEGIN
    UPDATE sync_photo_refs SET media_id=NULL WHERE card=OLD.card;
    INSERT INTO sync_queue(entity,id,generation) VALUES ('images',OLD.card,1)
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
END;

PRAGMA user_version = 11;
