use image::{DynamicImage, Rgb, RgbImage};
use nexora::{cloud::CloudError, Entry, Kind, Ledger, StockOperation};
use serde_json::{json, Value};
use std::{
    env,
    error::Error,
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

struct Fixture {
    base: PathBuf,
    root: PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if let Ok(path) = self.root.canonicalize() {
            if path.parent() == Some(self.base.as_path()) && path == self.root {
                let _ = fs::remove_dir_all(path);
            }
        }
    }
}

fn photo(color: [u8; 3]) -> DynamicImage {
    DynamicImage::ImageRgb8(RgbImage::from_pixel(48, 32, Rgb(color)))
}

fn check_photo(
    ledger: &Ledger,
    server: &str,
    entity: &str,
    card: &str,
    id: Uuid,
    expected: [u8; 3],
) -> Result<(), Box<dyn Error>> {
    assert_eq!(ledger.photo_id(server, entity, card)?, Some(id));
    let downloaded = ledger.card_photo(server, entity, card)?.expect("photo");
    let image = downloaded.into_rgb8();
    assert_eq!(image.dimensions(), (48, 32));
    for (actual, expected) in image.get_pixel(24, 16).0.into_iter().zip(expected) {
        assert!(actual.abs_diff(expected) < 8, "{entity}: {actual} vs {expected}");
    }
    Ok(())
}

fn sync(ledger: &mut Ledger) -> Result<(), Box<dyn Error>> {
    for _ in 0..8 {
        let status = ledger.sync_once()?;
        assert_eq!(status.conflicts, 0);
        if status.pending == 0 {
            return Ok(());
        }
    }
    Err("Photo queue did not drain".into())
}

struct Offline(Vec<(&'static str, Option<std::ffi::OsString>)>);

impl Offline {
    fn start() -> Self {
        let mut saved = Vec::new();
        for (name, value) in [
            ("HTTPS_PROXY", "http://127.0.0.1:1"),
            ("ALL_PROXY", "http://127.0.0.1:1"),
            ("NO_PROXY", "localhost,127.0.0.1"),
        ] {
            saved.push((name, env::var_os(name)));
            env::set_var(name, value);
        }
        Self(saved)
    }
}

impl Drop for Offline {
    fn drop(&mut self) {
        for (name, value) in &self.0 {
            match value {
                Some(value) => env::set_var(name, value),
                None => env::remove_var(name),
            }
        }
    }
}

fn files(root: &Path) -> Result<usize, std::io::Error> {
    fs::read_dir(root.join("images"))?.try_fold(0, |total, entry| {
        Ok(total + usize::from(entry?.file_type()?.is_file()))
    })
}

#[test]
#[ignore = "writes only to an authorized Apps Script deployment with hidden QA profiles"]
fn synchronizes_photos_between_independent_ledgers() -> Result<(), Box<dyn Error>> {
    let endpoint = env::var("NEXORA_QA_ENDPOINT")?;
    let url = nexora::cloud::parse_endpoint(&endpoint)?;
    let features: Value = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()?
        .get(url)
        .send()?
        .error_for_status()?
        .json()?;
    if features["hidden_qa_profiles"] != true || features["rental_sync"] != true {
        return Err("Update the Apps Script deployment before creating QA profiles".into());
    }
    let report_path = env::var_os("NEXORA_QA_REPORT").ok_or("Set NEXORA_QA_REPORT to a new file")?;
    let mut report = OpenOptions::new().write(true).create_new(true).open(report_path)?;
    let token = Uuid::new_v4().simple().to_string();
    let base = env::temp_dir().canonicalize()?;
    let root = base.join(format!("nexora-photo-qa-{token}"));
    fs::create_dir(&root)?;
    let fixture = Fixture { base, root };
    let original_dir = fixture.root.join("original");
    let receiver_dir = fixture.root.join("receiver");
    fs::create_dir(&original_dir)?;
    fs::create_dir(&receiver_dir)?;
    let mut original = Ledger::open(original_dir.join("ledger.sqlite3"))?;
    let mut receiver = Ledger::open(receiver_dir.join("ledger.sqlite3"))?;
    let suffix = &token[..10];
    let nickname = format!("NEXORA_QA_M_{suffix}");
    let server = format!("NEXORA_QA_{suffix}");
    original.select_server(&server)?;
    original.stage_cloud_profile(&endpoint, &nickname, &server)?;
    let account = original.create_account(&server, "Photo QA", true)?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;
    let income = Uuid::new_v4();
    original.post(&Entry {
        id: income, server: &server, kind: Kind::Income, amount: 10_000,
        debit: None, credit: Some(&account), date: now, category: "QA", comment: "",
    })?;
    let goal = original.create_goal(&server, "Photo QA", 100)?;
    let product = Uuid::new_v4();
    let purchase = Uuid::new_v4();
    original.purchase_stock(&StockOperation {
        id: purchase, server: &server, product, account: &account, units: 2, date: now,
    }, "Photo QA", 200)?;
    let asset = original.add_rental_asset(&server, "Photo QA", "QA", 200)?;
    let product = product.to_string();
    let cards = [("goal", goal.as_str()), ("trade", product.as_str()), ("rental", asset.as_str())];
    writeln!(report, "{}", json!({"nickname":nickname,"server":server,"account_id":account,
        "income_id":income,"purchase_id":purchase,"goal_id":goal,"product_id":product,"asset_id":asset}))?;
    let first_color = [200, 32, 64];
    let next_color = [16, 80, 230];
    let mut first = Vec::new();
    for (entity, card) in cards {
        let id = original.replace_photo(&original_dir, &server, entity, card, photo(first_color))?;
        writeln!(report, "{}", json!({"entity":entity,"card":card,"media_id":id}))?;
        first.push(id);
    }
    sync(&mut original)?;
    let owner = original.cloud_profile()?.and_then(|profile| profile.owner).expect("owner");
    writeln!(report, "{}", json!({"owner":owner,"nickname":nickname}))?;
    let recovery = fixture.root.join("qa.nexora-profile");
    let code = original.save_cloud_recovery(&recovery)?;
    receiver.restore_cloud_profile(&recovery, &code)?;
    sync(&mut receiver)?;
    for ((entity, card), id) in cards.into_iter().zip(first) {
        check_photo(&receiver, &server, entity, card, id, first_color)?;
    }
    println!("PASS goal, FIFO product and property photos reached an independent ledger");

    let mut replacement = Vec::new();
    {
        let _offline = Offline::start();
        assert!(matches!(original.sync_once(), Err(CloudError::Network)));
        for (entity, card) in cards {
            let id = original.replace_photo(&original_dir, &server, entity, card, photo(next_color))?;
            writeln!(report, "{}", json!({"entity":entity,"card":card,"replacement_media_id":id}))?;
            check_photo(&original, &server, entity, card, id, next_color)?;
            assert!(receiver.photo_id(&server, entity, card)?.is_some());
            replacement.push(id);
        }
        assert!(original.sync_status()?.pending >= 3);
        assert!(matches!(original.sync_once(), Err(CloudError::Network)));
    }
    sync(&mut original)?;
    sync(&mut receiver)?;
    for ((entity, card), id) in cards.into_iter().zip(replacement) {
        check_photo(&receiver, &server, entity, card, id, next_color)?;
    }
    let before = files(&receiver_dir)?;
    sync(&mut receiver)?;
    assert_eq!(before, files(&receiver_dir)?);
    println!("PASS offline replacements queued, reached the other ledger on reconnect and did not duplicate on retry");

    for (entity, card) in cards {
        original.remove_photo(&original_dir, &server, entity, card)?;
    }
    sync(&mut original)?;
    sync(&mut receiver)?;
    for (entity, card) in cards {
        assert!(receiver.card_photo(&server, entity, card)?.is_none());
    }
    writeln!(report, "{}", json!({"owner":owner,"phase":"all_photo_links_removed"}))?;
    println!("PASS deletion removed all three photos from cards in both ledgers");
    Ok(())
}
