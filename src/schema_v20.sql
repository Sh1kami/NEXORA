INSERT INTO sync_queue(entity,id,generation) SELECT 'rentalAssets',id,1 FROM rental_assets;
INSERT INTO sync_queue(entity,id,generation) SELECT 'rentalPhotos',asset,1 FROM rental_photos;

CREATE TRIGGER sync_rental_asset_add AFTER INSERT ON rental_assets BEGIN
    INSERT INTO sync_queue(entity,id,generation) VALUES ('rentalAssets',NEW.id,1)
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
END;

CREATE TRIGGER sync_rental_asset_change AFTER UPDATE ON rental_assets
WHEN NEW.title<>OLD.title OR NEW.category<>OLD.category OR NEW.value<>OLD.value BEGIN
    INSERT INTO sync_queue(entity,id,generation) VALUES ('rentalAssets',NEW.id,1)
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
END;

CREATE TRIGGER sync_rental_photo_add AFTER INSERT ON rental_photos BEGIN
    INSERT INTO sync_queue(entity,id,generation) VALUES ('rentalPhotos',NEW.asset,1)
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
END;

CREATE TRIGGER sync_rental_photo_change AFTER UPDATE OF media_id ON rental_photos
WHEN NEW.media_id<>OLD.media_id BEGIN
    INSERT INTO sync_queue(entity,id,generation) VALUES ('rentalPhotos',NEW.asset,1)
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
END;

CREATE TRIGGER sync_rental_photo_remove AFTER DELETE ON rental_photos BEGIN
    INSERT INTO sync_queue(entity,id,generation) VALUES ('rentalPhotos',OLD.asset,1)
    ON CONFLICT(entity,id) DO UPDATE SET generation=generation+1;
END;

PRAGMA user_version = 20;
