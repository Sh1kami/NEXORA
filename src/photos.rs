use image::{DynamicImage, ImageFormat, ImageReader, Limits, RgbaImage};
use rusqlite::{params, OptionalExtension, TransactionBehavior};
use std::{
    fs::{self, OpenOptions},
    io::{Cursor, Read},
    path::Path,
};
use uuid::Uuid;

use crate::{Error, Ledger, Result};

const TRADE_CARD_EXISTS: &str = "SELECT EXISTS(SELECT 1 FROM trades WHERE server=?1 AND id=?2)
    OR EXISTS(SELECT 1 FROM entries WHERE server=?1 AND kind=4 AND voided=0 AND category='Товарная партия'
    AND CASE WHEN json_valid(comment) THEN json_extract(comment,'$.product') END=?2)";

const MAX_FILE: u64 = 16 * 1024 * 1024;
const MAX_SIDE: u32 = 4096;

impl Ledger {
    pub fn photo_id(&self, server: &str, entity: &str, card: &str) -> Result<Option<Uuid>> {
        let photo: Option<String> =
            if entity == "rental" {
                self.db.query_row(
                "SELECT p.media_id FROM rental_photos p JOIN rental_assets a ON a.id=p.asset
                 WHERE a.server=?1 AND p.asset=?2",
                params![server, card], |row| row.get(0),
            ).optional()?
            } else {
                self.db.query_row(
                "SELECT media_id FROM local_images WHERE server=?1 AND entity=?2 AND card=?3",
                params![server, entity, card], |row| row.get(0),
            ).optional()?
            };
        photo
            .as_deref()
            .map(Uuid::parse_str)
            .transpose()
            .map_err(|_| Error::InvalidEntry)
    }

    pub fn card_photo(
        &self,
        server: &str,
        entity: &str,
        card: &str,
    ) -> Result<Option<DynamicImage>> {
        let Some(id) = self.photo_id(server, entity, card)? else {
            return Ok(None);
        };
        let root = self.root.as_deref().ok_or(Error::InvalidImage)?;
        read_photo(root, id).map(Some)
    }

    pub fn replace_photo(
        &mut self,
        root: &Path,
        server: &str,
        entity: &str,
        card: &str,
        image: DynamicImage,
    ) -> Result<Uuid> {
        let id = Uuid::new_v4();
        let path = write_image(root, id, image)?;
        let result = (|| -> Result<Option<Uuid>> {
            let old = self.photo_id(server, entity, card)?;
            let tx = self
                .db
                .transaction_with_behavior(TransactionBehavior::Immediate)?;
            let sql = match entity {
                "goal" => "SELECT EXISTS(SELECT 1 FROM goals WHERE server=?1 AND id=?2)",
                "trade" => TRADE_CARD_EXISTS,
                "rental" => "SELECT EXISTS(SELECT 1 FROM rental_assets WHERE server=?1 AND id=?2)",
                _ => return Err(Error::InvalidEntry),
            };
            let valid: bool = tx.query_row(sql, params![server, card], |row| row.get(0))?;
            if !valid {
                return Err(Error::InvalidEntry);
            }
            if entity == "goal" {
                tx.execute(
                    "UPDATE goals SET public_photo=0 WHERE id=?1 AND public_photo=1",
                    [card],
                )?;
            }
            if entity == "rental" {
                tx.execute(
                    "INSERT INTO rental_photos(asset,media_id) VALUES (?1,?2)
                     ON CONFLICT(asset) DO UPDATE SET media_id=excluded.media_id",
                    params![card, id.to_string()],
                )?;
            } else {
                tx.execute(
                    "INSERT INTO local_images(server,entity,card,media_id) VALUES (?1,?2,?3,?4)
                 ON CONFLICT(entity,card) DO UPDATE SET media_id=excluded.media_id
                 WHERE local_images.server=excluded.server",
                    params![server, entity, card, id.to_string()],
                )?;
            }
            tx.commit()?;
            Ok(old)
        })();
        match result {
            Ok(previous) => {
                if let Some(previous) = previous {
                    let _ = fs::remove_file(filename(root, previous));
                }
                Ok(id)
            }
            Err(error) => {
                let _ = fs::remove_file(path);
                Err(error)
            }
        }
    }

    pub fn remove_photo(&self, root: &Path, server: &str, entity: &str, card: &str) -> Result<()> {
        let id = self.photo_id(server, entity, card)?;
        if let Some(id) = id {
            let removed = if entity == "rental" {
                self.db.execute(
                    "DELETE FROM rental_photos WHERE asset=?1 AND media_id=?2
                     AND asset IN (SELECT id FROM rental_assets WHERE server=?3)",
                    params![card, id.to_string(), server],
                )?
            } else {
                self.db.execute(
                "DELETE FROM local_images WHERE server=?1 AND entity=?2 AND card=?3 AND media_id=?4",
                params![server,entity,card,id.to_string()],
                )?
            };
            if removed == 1 {
                let _ = fs::remove_file(filename(root, id));
            }
        }
        Ok(())
    }
}

pub fn read_photo(root: &Path, id: Uuid) -> Result<DynamicImage> {
    load_file(&filename(root, id))
}

pub fn load_file(path: &Path) -> Result<DynamicImage> {
    let file = fs::File::open(path)?;
    let mut bytes = Vec::new();
    file.take(MAX_FILE + 1).read_to_end(&mut bytes)?;
    decode(&bytes)
}

pub fn decode(bytes: &[u8]) -> Result<DynamicImage> {
    if bytes.len() as u64 > MAX_FILE {
        return Err(Error::InvalidImage);
    }
    let format = image::guess_format(bytes).map_err(|_| Error::InvalidImage)?;
    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
    ) {
        return Err(Error::InvalidImage);
    }
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(80 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().map_err(|_| Error::InvalidImage)?;
    if image.width() == 0
        || image.height() == 0
        || image.width() > MAX_SIDE
        || image.height() > MAX_SIDE
    {
        return Err(Error::InvalidImage);
    }
    Ok(image)
}

pub fn paste() -> Result<DynamicImage> {
    let mut clipboard = arboard::Clipboard::new().map_err(|_| Error::InvalidImage)?;
    let pixels = clipboard.get_image().map_err(|_| Error::InvalidImage)?;
    let w = u32::try_from(pixels.width).map_err(|_| Error::InvalidImage)?;
    let h = u32::try_from(pixels.height).map_err(|_| Error::InvalidImage)?;
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE {
        return Err(Error::InvalidImage);
    }
    RgbaImage::from_raw(w, h, pixels.bytes.into_owned())
        .map(DynamicImage::ImageRgba8)
        .ok_or(Error::InvalidImage)
}

fn filename(root: &Path, id: Uuid) -> std::path::PathBuf {
    root.join("images").join(format!("{id}.png"))
}

fn write_image(root: &Path, id: Uuid, image: DynamicImage) -> Result<std::path::PathBuf> {
    let image = downscale(image, 1280);
    let path = filename(root, id);
    fs::create_dir_all(root.join("images"))?;
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&path)?;
    let result = image
        .write_to(&mut file, ImageFormat::Png)
        .map_err(|_| Error::InvalidImage)
        .and_then(|_| file.sync_all().map_err(Error::from));
    drop(file);
    if let Err(error) = result {
        let _ = fs::remove_file(&path);
        return Err(error);
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_checks_the_format_and_overwrites_only_the_selected_card() -> Result<()> {
        assert!(decode(b"not an image").is_err());
        let mut encoded = Cursor::new(Vec::new());
        let image = DynamicImage::new_rgba8(4, 2);
        image
            .write_to(&mut encoded, ImageFormat::Png)
            .map_err(|_| Error::InvalidImage)?;
        let after = decode(encoded.get_ref())?;
        assert_eq!((after.width(), after.height()), (4, 2));
        let root = std::env::temp_dir().join(format!("nexora-image-{}", Uuid::new_v4()));
        fs::create_dir(&root)?;
        let mut db = Ledger::open(":memory:")?;
        let goal = db.create_goal("QA", "Фото", 100)?;
        let id = db.replace_photo(&root, "QA", "goal", &goal, after)?;
        assert_eq!(db.photo_id("QA", "goal", &goal)?, Some(id));
        assert_eq!(read_photo(&root, id)?.width(), 4);
        db.remove_photo(&root, "QA", "goal", &goal)?;
        assert!(!filename(&root, id).exists());
        fs::remove_dir(root.join("images"))?;
        fs::remove_dir(root)?;
        Ok(())
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct PhotoRef {
    pub entity: String,
    pub server: String,
    pub media_id: Option<Uuid>,
}

pub(crate) fn jpeg_for_cloud(root: &Path, id: Uuid) -> Result<Vec<u8>> {
    let image = downscale(read_photo(root, id)?, 1024).into_rgb8();
    let mut result = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut result, 82)
        .encode_image(&image)
        .map_err(|_| Error::InvalidImage)?;
    if result.len() > 1_048_576 {
        return Err(Error::InvalidImage);
    }
    Ok(result)
}

pub(crate) fn downloaded(root: &Path, id: Uuid) -> bool {
    filename(root, id).is_file()
}

pub(crate) fn save_download(root: &Path, id: Uuid, bytes: &[u8]) -> Result<()> {
    if !downloaded(root, id) {
        write_image(root, id, decode(bytes)?)?;
    }
    Ok(())
}

pub(crate) fn ref_snapshot(db: &rusqlite::Connection, card: &str, rental: bool) -> Result<PhotoRef> {
    let sql = if rental {
        "SELECT 'rental',a.server,p.media_id FROM rental_assets a
         LEFT JOIN rental_photos p ON p.asset=a.id WHERE a.id=?1"
    } else {
        "SELECT entity,server,media_id FROM sync_photo_refs WHERE card=?1"
    };
    let (entity, server, media): (String, String, Option<String>) = db.query_row(
        sql,
        [card],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    let media_id = media
        .as_deref()
        .map(Uuid::parse_str)
        .transpose()
        .map_err(|_| Error::InvalidEntry)?;
    Ok(PhotoRef {
        entity,
        server,
        media_id,
    })
}

pub(crate) fn apply_ref(
    db: &rusqlite::Connection,
    card: &str,
    record: Option<PhotoRef>,
    rental: bool,
) -> Result<()> {
    if rental {
        match record {
            Some(record) if record.entity == "rental" => {
                let media = record.media_id.ok_or(Error::InvalidImage)?;
                let changed = db.execute(
                    "INSERT INTO rental_photos(asset,media_id)
                     SELECT id,?3 FROM rental_assets WHERE server=?1 AND id=?2
                     ON CONFLICT(asset) DO UPDATE SET media_id=excluded.media_id",
                    params![record.server, card, media.to_string()],
                )?;
                if changed != 1 {
                    return Err(Error::InvalidEntry);
                }
            }
            Some(_) => return Err(Error::InvalidEntry),
            None => {
                db.execute("DELETE FROM rental_photos WHERE asset=?1", [card])?;
            }
        }
        return Ok(());
    }
    if let Some(record) = record {
        let Some(media) = record.media_id else {
            return Err(Error::InvalidImage);
        };
        let check = match record.entity.as_str() {
            "goal" => "SELECT EXISTS(SELECT 1 FROM goals WHERE server=?1 AND id=?2)",
            "trade" => TRADE_CARD_EXISTS,
            _ => return Err(Error::InvalidEntry),
        };
        if !db.query_row(check, params![record.server, card], |row| {
            row.get::<_, bool>(0)
        })? {
            return Err(Error::InvalidEntry);
        }
        db.execute(
            "INSERT INTO local_images(card,entity,server,media_id) VALUES (?1,?2,?3,?4)
             ON CONFLICT(entity,card) DO UPDATE SET media_id=excluded.media_id
             WHERE local_images.server=excluded.server",
            params![card, record.entity, record.server, media.to_string()],
        )?;
    } else {
        db.execute("DELETE FROM local_images WHERE card=?1", [card])?;
    }
    Ok(())
}

fn downscale(image: DynamicImage, cap: u32) -> DynamicImage {
    if image.width() > cap || image.height() > cap {
        image.thumbnail(cap, cap)
    } else {
        image
    }
}
