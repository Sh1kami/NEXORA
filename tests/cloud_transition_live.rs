use nexora::{
    cloud::{Api, CloudError, Secret},
    Entry, Kind, Ledger, StockOperation,
};
use serde_json::{json, Value};
use std::{
    env,
    error::Error,
    fs::OpenOptions,
    io::Write,
    sync::Barrier,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;
use zeroize::Zeroizing;

#[test]
#[ignore = "requires an independent Apps Script deployment and creates hidden QA profiles"]
fn two_clients_converge_after_rename_and_concurrent_fifo_sales() -> Result<(), Box<dyn Error>> {
    let endpoint = env::var("NEXORA_QA_ENDPOINT")?;
    let url = nexora::cloud::parse_endpoint(&endpoint)?;
    if option_env!("NEXORA_CLOUD_ENDPOINT")
        .is_some_and(|production| production.trim() == endpoint.trim())
    {
        return Err("Use an independent QA deployment".into());
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() <= 2
                && attempt.url().scheme() == "https"
                && attempt.url().host_str() == Some("script.googleusercontent.com")
            {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()?;
    let health: Value = client.get(url.clone()).send()?.error_for_status()?.json()?;
    assert_eq!(health["hidden_qa_profiles"], true);
    assert_eq!(health["rental_sync"], true);

    let suffix = Uuid::new_v4().simple().to_string();
    let short = &suffix[..10];
    let original = format!("NEXORA_QA_T_{short}");
    let renamed = format!("NEXORA_QA_R_{short}");
    let observer = format!("NEXORA_QA_O_{short}");
    let server = format!("NEXORA_QA_{short}");
    let mut report = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(env::var_os("NEXORA_QA_REPORT").ok_or("Missing NEXORA_QA_REPORT")?)?;
    writeln!(
        report,
        "{}",
        json!({"phase":"attempt","nicknames":[original, renamed, observer],"server":server})
    )?;

    let address = Api::new(&endpoint)?;
    let observer_secret = Secret::generate()?;
    let other = address.register(&observer, &server, &observer_secret)?;
    writeln!(
        report,
        "{}",
        json!({"phase":"observer","owner":other.owner,"nickname":observer})
    )?;

    let mut one = Ledger::open(":memory:")?;
    let mut two = Ledger::open(":memory:")?;
    one.select_server(&server)?;
    one.stage_cloud_profile(&endpoint, &original, &server)?;
    let bank = one.create_account(&server, "QA test account", true)?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;
    let income = Uuid::new_v4();
    one.post(&Entry {
        id: income,
        server: &server,
        kind: Kind::Income,
        amount: 400_000,
        debit: None,
        credit: Some(&bank),
        date: now - 60,
        category: "QA",
        comment: "",
    })?;
    let product = Uuid::new_v4();
    let lot = Uuid::new_v4();
    one.purchase_stock(
        &StockOperation {
            id: lot,
            server: &server,
            product,
            account: &bank,
            units: 1,
            date: now - 30,
        },
        "QA FIFO",
        120_000,
    )?;
    one.sync_once()?;
    let owner = one
        .cloud_profile()?
        .and_then(|profile| profile.owner)
        .ok_or("QA registration did not finish")?;
    writeln!(
        report,
        "{}",
        json!({"phase":"registered","owner":owner,"nickname":original,"account":bank,"income":income,"product":product,"lot":lot})
    )?;

    assert!(matches!(
        address.register(&original.to_lowercase(), &server, &observer_secret),
        Err(CloudError::NicknameUnavailable)
    ));
    assert!(matches!(
        one.rename_profile(&observer),
        Err(CloudError::NicknameUnavailable)
    ));
    let (recovery, code) = one.cloud_recovery_bytes()?;
    two.restore_cloud_recovery_bytes(&recovery, &code)?;
    two.sync_once()?;
    assert_eq!(two.balance(&server, &bank)?, 280_000);

    one.rename_profile(&renamed)?;
    assert_eq!(
        one.cloud_profile()?.and_then(|profile| profile.owner),
        Some(owner)
    );
    two.sync_once()?;
    let synced = two.cloud_profile()?.ok_or("Missing restored profile")?;
    assert_eq!(synced.owner, Some(owner));
    assert_eq!(synced.nickname, renamed);
    assert_eq!(two.balance(&server, &bank)?, 280_000);
    writeln!(
        report,
        "{}",
        json!({"phase":"renamed","owner":owner,"nickname":renamed})
    )?;

    let observer_wire = Zeroizing::new(nexora::vault::unprotect(&observer_secret.protect()?)?);
    for action in ["players", "rankings"] {
        let directory: Value=client.post(url.clone()).json(&json!({"version":1,"action":action,
            "nickname":observer,"secret":std::str::from_utf8(&observer_wire)?,"server":server,"period":"all","metric":"capital","offset":0}))
            .send()?.error_for_status()?.json()?;
        assert_eq!(directory["ok"], true);
        assert!(directory["players"]
            .as_array()
            .is_some_and(|players| players.is_empty()));
    }

    let first = Uuid::new_v4();
    let second = Uuid::new_v4();
    one.sell_stock(
        &StockOperation {
            id: first,
            server: &server,
            product,
            account: &bank,
            units: 1,
            date: now,
        },
        180_000,
        0,
        120_000,
        "",
    )?;
    two.sell_stock(
        &StockOperation {
            id: second,
            server: &server,
            product,
            account: &bank,
            units: 1,
            date: now,
        },
        200_000,
        0,
        120_000,
        "",
    )?;
    let start = Barrier::new(2);
    let (left, right) = std::thread::scope(|s| {
        let task = s.spawn(|| {
            start.wait();
            one.sync_once()
        });
        start.wait();
        let right = two.sync_once();
        (task.join().expect("QA sync thread"), right)
    });
    for result in [left, right] {
        match result {
            Ok(_) | Err(CloudError::Busy) => (),
            Err(other) => return Err(other.into()),
        }
    }
    for ledger in [&mut one, &mut two] {
        for attempt in 0..5 {
            match ledger.sync_once() {
                Ok(_) => break,
                Err(CloudError::Busy) if attempt < 4 => std::thread::sleep(Duration::from_secs(2)),
                Err(other) => return Err(other.into()),
            }
        }
    }
    let first_rejections = one.stock_sync_rejections()?;
    let second_rejections = two.stock_sync_rejections()?;
    assert_eq!(first_rejections.len() + second_rejections.len(), 1);
    let expected = if first_rejections.is_empty() {
        460_000
    } else {
        480_000
    };
    assert_eq!(one.balance(&server, &bank)?, expected);
    assert_eq!(two.balance(&server, &bank)?, expected);
    one.sync_once()?;
    two.sync_once()?;
    assert_eq!(one.balance(&server, &bank)?, expected);
    assert_eq!(two.balance(&server, &bank)?, expected);
    writeln!(
        report,
        "{}",
        json!({"phase":"fifo_converged","owner":owner,"sales":[first,second],"balance":expected})
    )?;
    println!("PASS unique registration, nickname preservation, server-side QA privacy and concurrent FIFO settlement");
    Ok(())
}
