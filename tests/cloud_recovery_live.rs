use nexora::{cloud::CloudError, Entry, Kind, Ledger};
use serde_json::json;
use std::{
    env,
    error::Error,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

#[test]
#[ignore = "writes an isolated NEXORA_QA_ profile to the explicitly authorized Apps Script deployment"]
fn restores_synced_profile_after_key_rotation() -> Result<(), Box<dyn Error>> {
    let endpoint = env::var("NEXORA_QA_ENDPOINT")?;
    let path = PathBuf::from(env::var_os("NEXORA_QA_REPORT").ok_or_else(|| {
        io::Error::new(io::ErrorKind::NotFound, "Set NEXORA_QA_REPORT to a new audit file")
    })?);
    let mut report = OpenOptions::new().write(true).create_new(true).open(path)?;
    let suffix = Uuid::new_v4().simple().to_string();
    let nickname = format!("NEXORA_QA_C_{}", &suffix[..10]);
    let server = format!("NEXORA_QA_{}", &suffix[..10]);
    let old_file = env::temp_dir().join(format!("nexora-qa-{suffix}-old.nexora-profile"));
    let new_file = env::temp_dir().join(format!("nexora-qa-{suffix}-new.nexora-profile"));
    struct RecoveryFiles<'a>([&'a std::path::Path; 2]);
    impl Drop for RecoveryFiles<'_> {
        fn drop(&mut self) {
            for path in self.0 {
                let _ = fs::remove_file(path);
            }
        }
    }
    let _files = RecoveryFiles([&old_file, &new_file]);
    let mut original = Ledger::open(":memory:")?;
    original.select_server(&server)?;
    original.stage_cloud_profile(&endpoint, &nickname, &server)?;
    let account = original.create_account(&server, "NEXORA QA", true)?;
    let entry = Uuid::new_v4();
    let amount = 725_000;
    original.post(&Entry {
        id: entry,
        server: &server,
        kind: Kind::Income,
        amount,
        debit: None,
        credit: Some(&account),
        date: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64,
        category: "NEXORA QA",
        comment: "",
    })?;
    let goal = original.create_goal(&server, "NEXORA QA", 1_000_000)?;
    writeln!(
        report,
        "{}",
        json!({"phase":"attempt","nickname":nickname,"server":server,
               "account_id":account,"entry_id":entry,"goal_id":goal})
    )?;
    assert_eq!(original.sync_once()?.pending, 0);
    let owner = original.cloud_profile()?.and_then(|value| value.owner).unwrap();
    writeln!(report, "{}", json!({"phase":"synced","nickname":nickname,"owner":owner}))?;

    let old_code = original.save_cloud_recovery(&old_file)?;
    let mut restored = Ledger::open(":memory:")?;
    restored.restore_cloud_profile(&old_file, &old_code)?;
    restored.sync_once()?;
    assert_eq!(restored.balance(&server, &account)?, amount);
    assert_eq!(restored.goals(&server)?[0].id, goal);
    println!("PASS recovery file restores the owner, account, income and goal");

    original.rotate_cloud_key()?;
    let mut fresh = Ledger::open(":memory:")?;
    assert!(matches!(
        fresh.restore_cloud_profile(&old_file, &old_code),
        Err(CloudError::Unauthorized)
    ));
    let new_code = original.save_cloud_recovery(&new_file)?;
    fresh.restore_cloud_profile(&new_file, &new_code)?;
    fresh.sync_once()?;
    assert_eq!(fresh.cloud_profile()?.and_then(|value| value.owner), Some(owner));
    assert_eq!(fresh.balance(&server, &account)?, amount);
    println!("PASS key rotation revokes the old file and preserves the owner and balance");
    writeln!(report, "{}", json!({"phase":"recovered_after_rotation","owner":owner}))?;
    Ok(())
}
