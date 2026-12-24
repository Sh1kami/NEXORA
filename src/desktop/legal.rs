use super::{blocking, err, now, open, Result, State};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    io::Read,
    collections::{BTreeMap,HashSet},
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};
use tauri::Emitter;

const DAILY: i64 = 86_400;
const MAX_THREAD_BYTES: u64 = 2_500_000;
static REFRESH: Mutex<()> = Mutex::new(());
static LIBRARY_OPEN:Mutex<()>=Mutex::new(());
static CORPUS_IMPORT: Mutex<()> = Mutex::new(());
static CATALOG_REFRESH:Mutex<()>=Mutex::new(());
const CORPUS_LIMIT:u64=64_000_000;
const BUILTIN_CORPUS_GZIP: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/legal-corpus.json.gz"));
const BUILTIN_CORPUS_SHA256: &str = env!("NEXORA_LEGAL_CORPUS_SHA256");
const BUILTIN_CORPUS_ID: &str = concat!("builtin:", env!("NEXORA_LEGAL_CORPUS_SHA256"));

/// Accept only a complete single gzip member, bounded by the existing
/// raw-catalogue cap, verified against the original bytes' build-time SHA-256.
fn decode_builtin_corpus(compressed: &[u8], expected_sha256: &str, limit: u64) -> Result<Vec<u8>> {
    use flate2::bufread::GzDecoder;
    use sha2::{Digest, Sha256};
    if compressed.is_empty() || limit > CORPUS_LIMIT {
        return Err("Некорректный встроенный каталог правил".into());
    }
    let mut decoder = GzDecoder::new(compressed);
    let mut raw = Vec::new();
    decoder.by_ref().take(limit + 1).read_to_end(&mut raw)
        .map_err(|_| "Повреждён встроенный каталог правил".to_owned())?;
    if raw.is_empty() || raw.len() as u64 > limit || !decoder.get_ref().is_empty() {
        return Err("Некорректный размер или формат встроенного каталога правил".into());
    }
    if format!("{:x}", Sha256::digest(&raw)) != expected_sha256 {
        return Err("Контрольная сумма встроенного каталога правил не совпадает".into());
    }
    Ok(raw)
}

const SOURCES: &[(&str, &str, &str)] = &[
    (
        "",
        "Основные правила проекта",
        "https://forum.majestic-rp.ru/threads/osnovnyye-pravila-proyekta.8036/",
    ),
    (
        "",
        "Общие правила серверов",
        "https://forum.majestic-rp.ru/forums/general-server-rules/",
    ),
    (
        "",
        "Список серверов Majestic RP",
        "https://wiki.majestic-rp.ru/ru/posts/servery-gta-5-rp/",
    ),
    (
        "Portland",
        "Форум Portland",
        "https://forum.majestic-rp.ru/forums/portland.1390/",
    ),
    (
        "",
        "Форум Majestic RP · все серверы",
        "https://forum.majestic-rp.ru/",
    ),
];

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    server: String,
    title: String,
    section: String,
    source: String,
    text: String,
}

#[derive(Deserialize)]
struct Corpus {updated:String,packs:Vec<CorpusPack>}
#[derive(Deserialize)]
struct CorpusPack {server:String,date:String,#[serde(default)] sha:String,documents:Vec<Document>}

const CORPUS_SERVERS:&[&str]=&["","Atlanta","Boston","Chicago","Dallas","Denver","Detroit","Houston","Las Vegas","Los Angeles","Memphis","Miami","New York","Orlando","Phoenix","Portland","San Diego","San Francisco","Seattle","Washington"];
const PROTOCOL_BASE:&str="https://raw.githubusercontent.com/Fox-Cod/Protocol-Data/main/";
const FORUM_ROOT:&str="https://forum.majestic-rp.ru/";
#[derive(Deserialize)]
struct ProtocolManifest {servers:BTreeMap<String,ProtocolEntry>}
#[derive(Deserialize)]
struct ProtocolEntry {file:String,sha:String,date:String}

#[derive(Serialize)]
pub struct Match {
    pub id: i64,
    pub server: String,
    pub title: String,
    pub section: String,
    pub source: String,
    pub text: String,
    pub favorite: bool,
}

fn official(input: &str) -> bool {
    reqwest::Url::parse(input).is_ok_and(|url| {
        url.scheme() == "https"
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
            && matches!(
                url.host_str(),
                Some("forum.majestic-rp.ru" | "wiki.majestic-rp.ru")
            )
    })
}

pub fn connect(path: &Path) -> Result<Connection> {
    let _open=LIBRARY_OPEN.lock().map_err(err)?;
    let mut db = Connection::open(path.with_file_name("legal-library.sqlite3")).map_err(err)?;
    db.busy_timeout(std::time::Duration::from_secs(20))
        .map_err(err)?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS documents (
            id INTEGER PRIMARY KEY, server TEXT NOT NULL, title TEXT NOT NULL, section TEXT NOT NULL,
            source TEXT NOT NULL, text TEXT NOT NULL, favorite INTEGER NOT NULL DEFAULT 0,
            UNIQUE(server,source,section));
         CREATE TABLE IF NOT EXISTS revisions (document INTEGER, text TEXT NOT NULL, title TEXT NOT NULL, saved INTEGER NOT NULL);
         CREATE TABLE IF NOT EXISTS history (query TEXT PRIMARY KEY, searched INTEGER NOT NULL);
         CREATE TABLE IF NOT EXISTS catalog_snapshot (server TEXT PRIMARY KEY, date TEXT NOT NULL, articles INTEGER NOT NULL);
         CREATE TABLE IF NOT EXISTS catalog_metadata (key TEXT PRIMARY KEY, value TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS catalog_entries (server TEXT NOT NULL, source TEXT NOT NULL, section TEXT NOT NULL, PRIMARY KEY(server,source,section));
         CREATE TABLE IF NOT EXISTS watched_rules (
            source TEXT PRIMARY KEY, server TEXT NOT NULL, checked INTEGER NOT NULL DEFAULT 0,
            etag TEXT, modified TEXT, available INTEGER
         );
         CREATE VIRTUAL TABLE IF NOT EXISTS legal_fts USING fts5(title, section, text,
            content='documents', content_rowid='id', tokenize='unicode61');
         CREATE TRIGGER IF NOT EXISTS legal_insert AFTER INSERT ON documents BEGIN
           INSERT INTO legal_fts(rowid,title,section,text) VALUES(new.id,new.title,new.section,new.text); END;
         CREATE TRIGGER IF NOT EXISTS legal_update AFTER UPDATE OF title,section,text ON documents BEGIN
           INSERT INTO legal_fts(legal_fts,rowid,title,section,text) VALUES('delete',old.id,old.title,old.section,old.text);
           INSERT INTO legal_fts(rowid,title,section,text) VALUES(new.id,new.title,new.section,new.text); END;"
    ).map_err(err)?;
    let retired:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM pragma_table_info('documents') WHERE name='retired')",[],|r|r.get(0)).map_err(err)?;
    if !retired {db.execute("ALTER TABLE documents ADD COLUMN retired INTEGER NOT NULL DEFAULT 0",[]).map_err(err)?;}
    db.execute(
        "INSERT OR IGNORE INTO watched_rules(source,server) VALUES(?1,'')",
        [SOURCES[0].2],
    )
    .map_err(err)?;
    if let Some(seed)=std::env::current_exe().ok().and_then(|exe|exe.parent().map(|dir|dir.join("legal-corpus.json"))).filter(|p|p.is_file()) {
        import_corpus_file(&mut db,&seed)?;
    } else if path.with_file_name("legal-corpus.json").is_file() {
        import_corpus_file(&mut db,&path.with_file_name("legal-corpus.json"))?;
    } else if !BUILTIN_CORPUS_GZIP.is_empty() && !corpus_loaded(&db, BUILTIN_CORPUS_ID)? {
        // The original digest/stamp is unchanged, so existing imported
        // catalogues need no re-import. LIBRARY_OPEN serializes this path.
        // Release the temporary decompressed bytes after a successful import
        // rather than permanently adding tens of MB to the resident process.
        let raw = decode_builtin_corpus(BUILTIN_CORPUS_GZIP, BUILTIN_CORPUS_SHA256, CORPUS_LIMIT)?;
        import_corpus_bytes(&mut db, &raw, BUILTIN_CORPUS_ID)?;
    }
    Ok(db)
}

fn import_corpus_file(db:&mut Connection,path:&Path)->Result<usize> {
    let metadata=std::fs::metadata(path).map_err(err)?;
    if metadata.len()>CORPUS_LIMIT{return Err("Пакет правил слишком велик".into());}
    let stamp=format!("{}:{:?}",metadata.len(),metadata.modified().map_err(err)?);
    if corpus_loaded(db,&stamp)?{return Ok(0);}
    let mut bytes=Vec::new();
    std::fs::File::open(path).map_err(err)?.take(CORPUS_LIMIT+1).read_to_end(&mut bytes).map_err(err)?;
    if bytes.len() as u64>CORPUS_LIMIT{return Err("Пакет правил слишком велик".into());}
    import_corpus_bytes(db,&bytes,&stamp)
}

fn corpus_loaded(db:&Connection,stamp:&str)->Result<bool>{
    Ok(db.query_row("SELECT value FROM catalog_metadata WHERE key='file'",[],|r|r.get::<_,String>(0)).optional().map_err(err)?.as_deref()==Some(stamp))
}

fn import_corpus_bytes(db:&mut Connection,bytes:&[u8],stamp:&str)->Result<usize>{
    let _guard=CORPUS_IMPORT.lock().map_err(err)?;
    if corpus_loaded(db,stamp)?{return Ok(0);}
    let corpus:Corpus=serde_json::from_slice(bytes).map_err(err)?;
    if corpus.packs.len()>20||corpus.updated.len()>40{return Err("Некорректный каталог правил".into());}
    let mut total=0;
    for pack in corpus.packs {
        total+=import_catalog_pack(db,pack)?;
    }
    db.execute("INSERT INTO catalog_metadata(key,value) VALUES('file',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",[stamp]).map_err(err)?;
    Ok(total)
}

fn import_catalog_pack(db:&mut Connection,pack:CorpusPack)->Result<usize>{
    if !CORPUS_SERVERS.contains(&pack.server.as_str())||pack.date.len()!=10||pack.documents.iter().any(|doc|doc.server!=pack.server){return Err("Некорректный раздел каталога".into());}
    let previous=db.query_row("SELECT date FROM catalog_snapshot WHERE server=?1",[&pack.server],|r|r.get::<_,String>(0)).optional().map_err(err)?;
    if previous.is_some_and(|date|date>pack.date){return Ok(0);}
    let metadata_key=format!("protocol:{}",pack.server);
    if !pack.sha.is_empty()&&db.query_row("SELECT value FROM catalog_metadata WHERE key=?1",[&metadata_key],|r|r.get::<_,String>(0)).optional().map_err(err)?.as_deref()==Some(pack.sha.as_str()){return Ok(0);}
    let tx=db.transaction().map_err(err)?;
    import_documents(&tx,&pack.documents)?;
    tx.execute("UPDATE documents SET retired=1 WHERE EXISTS(SELECT 1 FROM catalog_entries c WHERE c.server=documents.server AND c.source=documents.source AND c.section=documents.section) AND server=?1",[&pack.server]).map_err(err)?;
    tx.execute("DELETE FROM catalog_entries WHERE server=?1",[&pack.server]).map_err(err)?;
    for doc in &pack.documents {
        tx.execute("INSERT OR IGNORE INTO catalog_entries(server,source,section) VALUES(?1,?2,?3)",params![doc.server,doc.source,doc.section]).map_err(err)?;
        tx.execute("UPDATE documents SET retired=0 WHERE server=?1 AND source=?2 AND section=?3",params![doc.server,doc.source,doc.section]).map_err(err)?;
    }
    tx.execute("INSERT INTO catalog_snapshot(server,date,articles) VALUES(?1,?2,?3) ON CONFLICT(server) DO UPDATE SET date=excluded.date,articles=excluded.articles",params![pack.server,pack.date,pack.documents.len()]).map_err(err)?;
    tx.execute("INSERT INTO catalog_metadata(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![metadata_key,pack.sha]).map_err(err)?;
    tx.commit().map_err(err)?;
    Ok(pack.documents.len())
}

fn clean(value:&Value)->String {
    value.as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn convert_protocol(server:&str,date:String,sha:String,raw:&[u8])->Result<CorpusPack>{
    let data:BTreeMap<String,Value>=serde_json::from_slice(raw).map_err(err)?;
    let mut documents=Vec::new();
    let mut seen=HashSet::new();
    let mut sections=HashSet::new();
    for (id,doc) in data {
        let mut title=clean(&doc["title"]);if title.is_empty(){title=id.clone();}
        let mut short=clean(&doc["short"]);if short.is_empty(){short=id.clone();}
        for part in doc["parts"].as_array().into_iter().flatten(){
            for chapter in part["chapters"].as_array().into_iter().flatten(){
                for article in chapter["articles"].as_array().into_iter().flatten(){
                    let number=clean(&article["num"]).trim_end_matches('.').to_owned();
                    let article_title=clean(&article["title"]);
                    let body=article["parts"].as_array().into_iter().flatten().filter_map(|item|{
                        let text=clean(&item["t"]);if text.is_empty(){None}else{Some(format!("{} {text}",clean(&item["n"])).trim().to_owned())}
                    }).collect::<Vec<_>>().join("\n");
                    let text=[article_title.as_str(),body.as_str()].into_iter().filter(|value|!value.is_empty()).collect::<Vec<_>>().join("\n\n");
                    if text.is_empty()||text.len()>96_000||!seen.insert((title.to_lowercase(),number.clone(),text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase())){continue;}
                    let suffix=if number.is_empty(){article_title.chars().take(40).collect::<String>()}else{number.clone()};
                    let mut section=format!("{short} · {suffix}");
                    if sections.contains(&section){
                        let chapter_title:String=clean(&chapter["title"]).chars().take(28).collect();
                        let suffix=if number.is_empty(){article_title.chars().take(25).collect::<String>()}else{number.clone()};
                        section=format!("{short} · {chapter_title} · {suffix}");
                    }
                    let original=section.clone();let mut serial=2;
                    while sections.contains(&section){section=format!("{original} · {serial}");serial+=1;}
                    if section.len()>120{section=format!("{} · {} · {number}",id.chars().take(20).collect::<String>(),documents.len()+1);}
                    sections.insert(section.clone());
                    documents.push(Document{server:server.into(),title:title.chars().take(150).collect(),section,source:FORUM_ROOT.into(),text});
                }
            }
        }
    }
    Ok(CorpusPack{server:server.into(),date,sha,documents})
}

fn catalog_value(db:&Connection,key:&str)->Result<Option<String>>{
    db.query_row("SELECT value FROM catalog_metadata WHERE key=?1",[key],|r|r.get(0)).optional().map_err(err)
}

fn refresh_catalog(db:&mut Connection,manual:bool)->Result<usize>{
    use reqwest::blocking::Client;
    use sha2::{Digest,Sha256};
    let Ok(_guard)=CATALOG_REFRESH.try_lock() else{return Ok(0)};
    if db.query_row("SELECT count(*) FROM catalog_snapshot",[],|r|r.get::<_,i64>(0)).map_err(err)?==0{return Ok(0);}
    let checked=now();
    let last=catalog_value(db,"protocol_checked")?.and_then(|s|s.parse::<i64>().ok()).unwrap_or(0);
    if checked.saturating_sub(last)<if manual{30}else{DAILY}{return Ok(0);}
    db.execute("INSERT INTO catalog_metadata(key,value) VALUES('protocol_checked',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",[checked.to_string()]).map_err(err)?;
    db.execute("INSERT INTO catalog_metadata(key,value) VALUES('protocol_ok','0') ON CONFLICT(key) DO UPDATE SET value='0'",[]).map_err(err)?;
    let client=Client::builder().https_only(true).redirect(reqwest::redirect::Policy::none()).user_agent("NEXORA Rules Library").timeout(Duration::from_secs(25)).build().map_err(err)?;
    let fetch=|file:&str,maximum:u64|->Result<Vec<u8>>{
        let response=client.get(format!("{PROTOCOL_BASE}{file}")).send().and_then(reqwest::blocking::Response::error_for_status).map_err(err)?;
        let mut bytes=Vec::new();response.take(maximum+1).read_to_end(&mut bytes).map_err(err)?;
        if bytes.len() as u64>maximum{return Err("Каталог правил слишком велик".into());}Ok(bytes)
    };
    let manifest:ProtocolManifest=serde_json::from_slice(&fetch("manifest.json",64_000)?).map_err(err)?;
    let mut updated=0;
    for server in CORPUS_SERVERS {
        let slug=if server.is_empty(){"rules".into()}else{server.to_lowercase().replace(' ',"")};
        let entry=manifest.servers.get(&slug).ok_or("В архиве отсутствует сервер")?;
        if entry.file!=format!("data/{slug}.json")||entry.sha.len()!=16||!entry.sha.bytes().all(|c|c.is_ascii_hexdigit())||entry.date.len()!=10{return Err("Некорректный манифест архива правил".into());}
        if catalog_value(db,&format!("protocol:{server}"))?.as_deref()==Some(entry.sha.as_str()){continue;}
        let raw=fetch(&entry.file,5_000_000)?;
        if !format!("{:x}",Sha256::digest(&raw)).starts_with(&entry.sha){return Err("Контрольная сумма архива правил не совпадает".into());}
        let pack=convert_protocol(server,entry.date.clone(),entry.sha.clone(),&raw)?;
        updated+=import_catalog_pack(db,pack)?;
    }
    db.execute("UPDATE catalog_metadata SET value='1' WHERE key='protocol_ok'",[]).map_err(err)?;
    Ok(updated)
}

fn rule_thread(input: &str) -> Option<String> {
    let url = reqwest::Url::parse(input.trim()).ok()?;
    if !official(url.as_str())
        || url.host_str() != Some("forum.majestic-rp.ru")
        || url.query().is_some()
        || url.fragment().is_some()
        || input.len() > 400
    {
        return None;
    }
    let thread = url.path().strip_prefix("/threads/")?.trim_end_matches('/');
    let id = thread.rsplit('.').next()?;
    if thread.contains('/') || id.is_empty() || !id.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some(format!("https://forum.majestic-rp.ru/threads/{thread}/"))
}

fn parse_thread(html: &str, source: &str, server: &str) -> Result<Document> {
    use scraper::{Html, Selector};
    let page = Html::parse_document(html);
    let selector = |name| Selector::parse(name).expect("constant forum selector");
    let title = page
        .select(&selector("h1.p-title-value"))
        .next()
        .map(|title| title.text().collect::<String>());
    let body = page
        .select(&selector("article.message--post .message-body .bbWrapper"))
        .next();
    let (Some(title), Some(body)) = (title, body) else {
        return Err("Форум не вернул текст темы".into());
    };
    let mut lines = String::new();
    for child in body.descendants() {
        if child
            .ancestors()
            .take_while(|node| *node != *body)
            .any(|node| {
                node.value().as_element().is_some_and(|element| {
                    matches!(element.name(), "script" | "style" | "template")
                })
            })
        {
            continue;
        }
        if child.value().as_element().is_some_and(|element| {
            matches!(
                element.name(),
                "br" | "p" | "div" | "li" | "tr" | "h2" | "h3"
            )
        }) {
            lines.push('\n');
        }
        if let Some(text) = child.value().as_text() {
            lines.push_str(text);
        }
    }
    let text = lines
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    if title.trim().is_empty() || text.trim().is_empty() {
        return Err("Тема правил пуста".into());
    }
    Ok(Document {
        server: server.into(),
        title: title.trim().into(),
        section: String::new(),
        source: source.into(),
        text,
    })
}

fn refresh_watched(db: &mut Connection, manual: bool) -> Result<usize> {
    use reqwest::{blocking::Client, header, StatusCode};
    let Ok(_guard) = REFRESH.try_lock() else {
        return Ok(0);
    };
    let client = Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() <= 3 && rule_thread(attempt.url().as_str()).is_some() {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .user_agent("NEXORA Rules Library")
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(err)?;
    let checked = now();
    let rows = {
        let mut query = db.prepare("SELECT source,server,etag,modified FROM watched_rules WHERE checked <= ?1 ORDER BY checked LIMIT 40").map_err(err)?;
        let results = query
            .query_map([checked - if manual { 30 } else { DAILY }], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                ))
            })
            .map_err(err)?;
        results.collect::<rusqlite::Result<Vec<_>>>().map_err(err)?
    };
    let mut updated = 0;
    for (source, server, etag, modified) in rows {
        let Some(url) = rule_thread(&source) else {
            continue;
        };
        let result: Result<bool> = (|| {
            let mut request = client.get(&url);
            if let Some(value) = etag {
                request = request.header(header::IF_NONE_MATCH, value);
            }
            if let Some(value) = modified {
                request = request.header(header::IF_MODIFIED_SINCE, value);
            }
            let response = request.send().map_err(err)?;
            if response.status() == StatusCode::NOT_MODIFIED {
                return Ok(false);
            }
            let response = response.error_for_status().map_err(err)?;
            let validator = |name| {
                response
                    .headers()
                    .get(name)
                    .and_then(|value| value.to_str().ok())
                    .map(str::to_owned)
            };
            let (etag, modified) = (validator(header::ETAG), validator(header::LAST_MODIFIED));
            let mut bytes = Vec::new();
            response
                .take(MAX_THREAD_BYTES + 1)
                .read_to_end(&mut bytes)
                .map_err(err)?;
            if bytes.len() as u64 > MAX_THREAD_BYTES {
                return Err("Тема правил слишком велика".into());
            }
            let text = String::from_utf8(bytes).map_err(err)?;
            let next = parse_thread(&text, &source, &server)?;
            let changed = db.query_row("SELECT text<>?3 OR title<>?4 FROM documents WHERE source=?1 AND server=?2 AND section=''",
                params![source,server,next.text,next.title], |row| row.get::<_,bool>(0)).optional().map_err(err)?.unwrap_or(true);
            if changed {
                import(db, vec![next])?;
            }
            db.execute(
                "UPDATE watched_rules SET etag=?2,modified=?3 WHERE source=?1",
                params![source, etag, modified],
            )
            .map_err(err)?;
            Ok(changed)
        })();
        db.execute(
            "UPDATE watched_rules SET checked=?2,available=?3 WHERE source=?1",
            params![source, checked, result.is_ok()],
        )
        .map_err(err)?;
        if result == Ok(true) {
            updated += 1;
        }
    }
    Ok(updated)
}

pub fn start(app: tauri::AppHandle, path: PathBuf) {
    std::thread::spawn(move || loop {
        if connect(&path)
            .map(|mut db| refresh_watched(&mut db,false).unwrap_or(0)+refresh_catalog(&mut db,false).unwrap_or(0))
            .is_ok_and(|count| count > 0)
        {
            let _ = app.emit("nexora-rules-updated", ());
        }
        std::thread::sleep(Duration::from_secs(3600));
    });
}

fn import(db: &mut Connection, documents: Vec<Document>) -> Result<usize> {
    let tx=db.transaction().map_err(err)?;
    import_documents(&tx,&documents)?;
    tx.commit().map_err(err)?;
    Ok(documents.len())
}

fn import_documents(tx:&Transaction<'_>,documents:&[Document])->Result<()> {
    if documents.is_empty() || documents.len() > 10_000 {
        return Err("Пакет должен содержать от 1 до 10 000 статей".into());
    }
    for d in documents {
        if !official(&d.source)
            || d.source.len() > 2048
            || d.server.len() > 64
            || d.title.trim().is_empty()
            || d.title.len() > 400
            || d.section.len() > 120
            || d.text.trim().is_empty()
            || d.text.len() > 96_000
        {
            return Err(
                "Некорректный документ или ссылка вне официальных источников Majestic".into(),
            );
        }
        tx.execute("INSERT INTO revisions(document,text,title,saved)
          SELECT id,text,title,?1 FROM documents WHERE server=?2 AND source=?3 AND section=?4 AND (text<>?5 OR title<>?6)",
          params![now(),d.server,d.source,d.section,d.text,d.title]).map_err(err)?;
        tx.execute(
            "INSERT INTO documents(server,title,section,source,text) VALUES(?1,?2,?3,?4,?5)
          ON CONFLICT(server,source,section) DO UPDATE SET title=excluded.title,text=excluded.text,retired=0
          WHERE documents.title<>excluded.title OR documents.text<>excluded.text OR documents.retired<>0",
            params![d.server, d.title, d.section, d.source, d.text],
        )
        .map_err(err)?;
    }
    Ok(())
}

fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Match> {
    Ok(Match {
        id: r.get(0)?,
        server: r.get(1)?,
        title: r.get(2)?,
        section: r.get(3)?,
        source: r.get(4)?,
        text: r.get(5)?,
        favorite: r.get(6)?,
    })
}

fn article_number(query: &str) -> Option<&str> {
    let query = query.trim();
    let number = ["§", "№", "ст.", "статья ", "стаття ", "article ", "бап "]
        .iter()
        .find_map(|prefix| query.strip_prefix(prefix))
        .unwrap_or(query)
        .trim()
        .trim_end_matches('.');
    (number.len() <= 32
        && number
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|c| c.is_ascii_digit())))
    .then_some(number)
}

pub(super) fn split_article_tokens(query:&str)->String {
    let mut separated=String::new();
    let mut previous=None::<char>;
    for ch in query.to_lowercase().chars(){
        if previous.is_some_and(|old|old.is_alphabetic()&&ch.is_ascii_digit()||old.is_ascii_digit()&&ch.is_alphabetic()){
            separated.push(' ');
        }
        separated.push(ch);previous=Some(ch);
    }
    separated
}

pub(super) fn article_reference(query: &str) -> Option<(&'static str, String)> {
    let separated=split_article_tokens(query);
    let words: Vec<_> = separated.split(|c: char| !c.is_alphanumeric() && c != '.').filter(|s| !s.is_empty()).collect();
    // Prefer a number next to the named code over incidental numbers in the
    // situation (e.g. "30 минут держат по 2.2 ДК"). Reject ambiguous references.
    let mut candidates = Vec::new();
    for (i, word) in words.iter().enumerate() {
        let next = words.get(i + 1).copied().unwrap_or("");
        let full = next.starts_with("кодекс");
        let (title, anchor) = if *word == "дк" || full && word.starts_with("дорожн") { ("Дорожный кодекс", i) }
            else if *word == "ук" || full && word.starts_with("уголовн") { ("Уголовный кодекс", i) }
            else if *word == "пк" || full && word.starts_with("процессуальн") { ("Процессуальный кодекс", i) }
            else if *word == "гк" || full && word.starts_with("гражданск") { ("Гражданский кодекс", i) }
            else if matches!(*word,"акшs"|"акшс"|"ак") || full && word.starts_with("административн") { ("Административный кодекс штата San Andreas", i) }
            else if matches!(*word,"ткшs"|"ткшс"|"тк") || full && word.starts_with("трудов") { ("Трудовой кодекс Штата San Andreas", i) }
            else if matches!(*word,"скшs"|"скшс") || full && word.starts_with("судебн") { ("Судебный Кодекс Штата San Andreas", i) }
            else if *word == "кэсп" || *word == "кодекс" && next.starts_with("этик") { ("Кодекс этики и служебного поведения Штата San Andreas", i) }
            else { continue; };
        let last = if full || *word == "кодекс" && next.starts_with("этик") { i + 1 } else { i };
        for (j, number) in words.iter().enumerate().filter_map(|(j,word)|article_number(word).map(|number|(j,number))) {
            let (dist,between) = if j<anchor { (anchor-j,&words[j+1..anchor]) }
                else if j>last {(j-last,&words[last+1..j])} else {continue;};
            if dist<=5 && between.iter().all(|word|matches!(*word,"ст"|"ст."|"статья"|"статье"|"статью"|"статьи"|"номер"|"пункт"|"что"|"это"|"такое"|"штата"|"san"|"andreas")){
                candidates.push((dist,title,number));
            }
        }
    }
    candidates.sort_unstable();
    let (_,title,number)=*candidates.first()?;
    if candidates.iter().any(|(dist,other_title,other_number)|*dist==candidates[0].0&&(*other_title!=title||*other_number!=number)){return None;}
    Some((title,number.into()))
}

pub(super) fn normalize_query(query: &str) -> String {
    let mut lower = super::speech::correct_game_speech(query).to_lowercase();
    if lower.split(|c:char| !c.is_alphanumeric()).any(|word| matches!(word,"нрд"|"nrd")) {
        lower.push_str(" nonRP drive non rp drive");
    }
    if lower.split(|c:char| !c.is_alphanumeric()).any(|word| matches!(word,"нрп"|"nrp"|"nonrp"|"нонрп")) {
        lower.push_str(" nonRP non RP non-roleplay");
    }
    if lower.contains("госник")||lower.contains("полиц")||lower.contains("правоохран") {lower.push_str(" сотрудник правоохранительных органов");}
    if lower.contains("кафа")||lower.contains("кафн")||lower.contains("наручник") {lower.push_str(" задержание задерживать");}
    if lower.contains("рубил")||lower.contains("лесоруб")||lower.contains("дерев") {lower.push_str(" рубка лес дерево древесина работа лесоруба");}
    if lower.contains("остановил")||lower.contains("остановка") {lower.push_str(" остановка транспортного средства проверка документов основание полиция");}
    if lower.contains("жалоб")||lower.contains("пожаловат") {lower.push_str(" жалоба обжалование прокуратура доказательства сотрудник");}
    lower.chars().take(1500).collect()
}

/// A trusted phrase lookup is a second retrieval lane, not a rule-number
/// shortcut. Phrases are chosen by the assistant, and all records remain
/// scoped to the user's selected server (IC) or common project rules (OOC).
fn search_phrase(db:&Connection,server:&str,phrase:&str,title:&str,common:bool,limit:usize)->Result<Vec<Match>> {
    let fts=format!("\"{phrase}\"");
    let mut stmt=db.prepare("SELECT d.id,d.server,d.title,d.section,d.source,
        snippet(legal_fts,2,'','',' … ',32),d.favorite FROM legal_fts JOIN documents d ON legal_fts.rowid=d.id
        WHERE legal_fts MATCH ?1 AND d.retired=0 AND d.server=?2 AND d.title=?3
        ORDER BY bm25(legal_fts,1,1,1),d.id LIMIT ?4").map_err(err)?;
    let rows=stmt.query_map(params![fts,if common{""}else{server},title,limit],row).map_err(err)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(err)
}

pub(super) fn is_nrd(query:&str)->bool {
    let lower=query.to_lowercase();
    lower.split(|ch:char|!ch.is_alphanumeric()).any(|word|matches!(word,"нрд"|"nrd"))||
        ["nonrp drive","nonrp driving","non-rp drive","non rp drive","нонрп драйв","нон рп драйв"].iter().any(|phrase|lower.contains(phrase))
}

/// Retrieve a specific accusation before generic contextual/procedural hits.
/// No article numbers are fixed to any particular server.
pub(super) fn assistant_sources(db:&Connection,server:&str,query:&str,detention:bool,limit:usize)->Result<Vec<Match>> {
    let mut result=Vec::new();
    let mut add=|items:Vec<Match>|{
        for item in items {
            if result.len()<limit && !result.iter().any(|existing:&Match|existing.id==item.id){result.push(item);}
        }
    };
    let reference=article_reference(query);
    let mut charge_found=false;
    if let Some((title,number))=&reference {
        // The public search supports chapter expansion, but the assistant
        // never treats 2.2.1 as the explicitly requested article 2.2.
        let exact:Vec<Match>=search(db,server,query,false,limit)?.into_iter().filter(|item|item.title==*title&&item.section.trim_end_matches('.').rsplit(" · ").next()==Some(number.as_str())).collect();
        charge_found=!exact.is_empty();
        add(exact);
    }
    if is_nrd(query){
        // "Drive - вождение" is an actual semantic phrase in the imported
        // OOC corpus; unlike "nonRP drive" it finds the definition, not a
        // penalty multiplier or an unrelated event example.
        let definition=search_phrase(db,server,"drive вождение","Основные правила проекта",true,1)?;
        charge_found|=!definition.is_empty();
        add(definition);
        if !charge_found {
            let definition=search_phrase(db,server,"вождение транспорта","Основные правила проекта",true,1)?;
            charge_found|=!definition.is_empty();
            add(definition);
        }
    } else if normalize_query(query).contains("non-roleplay") {
        let definition=search_phrase(db,server,"поведение персонажа","Основные правила проекта",true,1)?;
        charge_found|=!definition.is_empty();
        add(definition);
    }
    if detention&&!server.is_empty(){
        for phrase in ["основания задержания","права задержанного","право на обжалование"]{
            add(search_phrase(db,server,phrase,"Процессуальный кодекс",false,1)?);
        }
    }
    let context_query=if let Some((_,number))=reference {
        split_article_tokens(query).split_whitespace().filter(|word|{
            let word=word.trim_matches(|ch:char|!ch.is_alphanumeric()&&ch!='.').trim_end_matches('.');
            word!=number.as_str()&&!matches!(word,"ук"|"дк"|"пк"|"гк"|"ак"|"акшс"|"акшs"|"тк"|"ткшс"|"ткшs"|"скшс"|"скшs"|"кэсп")
        }).collect::<Vec<_>>().join(" ")
    }else{query.to_owned()};
    // A clearly identified charge plus procedure is sufficient to assess the
    // reported incident. Do not pad it with unrelated OOC event examples.
    if !detention||!charge_found {add(search(db,server,&context_query,false,limit)?);}
    Ok(result)
}

pub fn search(
    db: &Connection,
    server: &str,
    query: &str,
    favorites: bool,
    limit: usize,
) -> Result<Vec<Match>> {
    search_scoped(db,server,query,favorites,limit,0,"",0)
}

fn search_scoped(db:&Connection,server:&str,query:&str,favorites:bool,limit:usize,scope:u8,title:&str,offset:usize)->Result<Vec<Match>> {
    let limit = limit.min(100);
    let reference=article_reference(query);
    let (query,title,scope)=match &reference {
        Some((document,number)) => (number.as_str(),*document,2),
        _ => (query,title,scope),
    };
    if let Some(section) = article_number(query) {
        let scope_clause="retired=0 AND (server='' OR server=?2) AND (?3=0 OR favorite=1)
             AND (?5=0 OR (?5=1 AND server='') OR (?5=2 AND server=?2)) AND (?6='' OR title=?6)";
        let exact_clause="(rtrim(trim(section),'.')=?1 OR rtrim(trim(section),'.') LIKE '% · '||?1)";
        let exact_count: i64 = db.query_row(&format!("SELECT EXISTS(SELECT 1 FROM documents WHERE {scope_clause} AND {exact_clause})"),
            params![section,server,favorites,limit,scope,title],|row|row.get(0)).map_err(err)?;
        let number_clause=if exact_count!=0||title.is_empty(){exact_clause}else{
            "(rtrim(trim(section),'.') LIKE ?1||'.%' OR rtrim(trim(section),'.') LIKE '% · '||?1||'.%')"
        };
        let mut statement = db
            .prepare(&format!("SELECT id,server,title,section,source,substr(text,1,300),favorite FROM documents
             WHERE {scope_clause} AND {number_clause} ORDER BY server<>?2,title,id LIMIT ?4 OFFSET ?7"))
            .map_err(err)?;
        let rows = statement
            .query_map(params![section, server, favorites, limit,scope,title,offset], row)
            .map_err(err)?;
        return rows.collect::<rusqlite::Result<Vec<_>>>().map_err(err);
    }
    let normalized=normalize_query(query);
    let words: Vec<_> = normalized
        .split(|c: char| !c.is_alphanumeric())
        .filter(|term| !term.is_empty())
        .filter(|term| !matches!(*term,"можно"|"может"|"могу"|"какие"|"какой"|"если"|"просто"|"меня"|"что"|"это"|"как"|"ли"|"по"|"на"|"за"|"где"|"the"|"what"|"can"|"could"|"would"|"should"|"if"|"is"|"a"|"to"))
        .take(16)
        .collect();
    let mut terms: Vec<_> = words.iter()
        .map(|term| {
            let short: String = term.chars().take(48).collect();
            format!("\"{short}\"*")
        })
        .collect();
    for term in words.iter().filter(|term|term.chars().count()>5){
        let prefix=term.chars().take(5).collect::<String>();
        terms.push(format!("\"{prefix}\"*"));
    }
    if terms.is_empty() {
        if !query.trim().is_empty(){return Ok(Vec::new());}
        let mut statement = db.prepare("SELECT id,server,title,section,source,substr(text,1,300),favorite FROM documents
            WHERE retired=0 AND (server='' OR server=?1) AND (?2=0 OR favorite=1) AND (?4=0 OR (?4=1 AND server='') OR (?4=2 AND server=?1)) AND (?5='' OR title=?5) ORDER BY server<>'',title,id LIMIT ?3 OFFSET ?6").map_err(err)?;
        return statement
            .query_map(params![server, favorites, limit,scope,title,offset], row)
            .map_err(err)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(err);
    }
    let mut statement = db.prepare("SELECT d.id,d.server,d.title,d.section,d.source,
        snippet(legal_fts,2,'','',' … ',32),d.favorite FROM legal_fts JOIN documents d ON legal_fts.rowid=d.id
        WHERE legal_fts MATCH ?1 AND d.retired=0 AND (d.server='' OR d.server=?2) AND (?3=0 OR d.favorite=1)
        AND (?5=0 OR (?5=1 AND d.server='') OR (?5=2 AND d.server=?2)) AND (?6='' OR d.title=?6)
        ORDER BY CASE WHEN ?8=1 AND d.server='' AND d.title='Основные правила проекта' AND lower(d.text) LIKE '%drive%вождение транспорта%' THEN 0 ELSE 1 END,
        bm25(legal_fts,5,8,1),d.server<>?2,d.id LIMIT ?4 OFFSET ?7").map_err(err)?;
    let rows = statement
        .query_map(params![terms.join(" OR "), server, favorites, limit,scope,title,offset,is_nrd(query)], row)
        .map_err(err)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(err)
}

pub(super) fn document(db: &Connection, server: &str, id: i64) -> Result<Match> {
    db.query_row(
        "SELECT id,server,title,section,source,text,favorite FROM documents WHERE id=?1 AND (server='' OR server=?2)",
        params![id,server],
        row,
    )
    .optional()
    .map_err(err)?
    .ok_or_else(|| "Документ не найден".into())
}

#[tauri::command]
pub async fn legal(state: tauri::State<'_, State>, name: String, data: Value) -> Result<Value> {
    let path = state.path.clone();
    blocking(move || {
        let mut db = connect(&path)?;
        let server = open(&path)?.active_server().map_err(err)?.unwrap_or_default();
        let id = data["id"].as_i64().unwrap_or(0);
        match name.as_str() {
            "search" => {
                let query: String = data["query"].as_str().unwrap_or("").trim().chars().take(256).collect();
                if !query.is_empty() {
                    db.execute("INSERT INTO history VALUES(?1,?2) ON CONFLICT(query) DO UPDATE SET searched=excluded.searched",params![query,now()]).map_err(err)?;
                    db.execute("DELETE FROM history WHERE query NOT IN (SELECT query FROM history ORDER BY searched DESC, rowid DESC LIMIT 40)",[]).map_err(err)?;
                }
                let scope=match data["scope"].as_str(){Some("ooc")=>1,Some("ic")=>2,_=>0};
                let title=data["title"].as_str().unwrap_or("");
                let offset=data["offset"].as_u64().unwrap_or(0).min(100_000) as usize;
                Ok(json!(search_scoped(&db,&server,&query,data["favorites"].as_bool().unwrap_or(false),75,scope,title,offset)?))
            }
            "catalog"=> {
                let mut stmt=db.prepare("SELECT server,title,count(*) FROM documents WHERE retired=0 AND (server='' OR server=?1) GROUP BY server,title ORDER BY server,title").map_err(err)?;
                let titles=stmt.query_map([&server],|r|Ok(json!({"server":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,"articles":r.get::<_,i64>(2)?}))).map_err(err)?.collect::<rusqlite::Result<Vec<_>>>().map_err(err)?;
                let mut snapshots=db.prepare("SELECT server,date,articles FROM catalog_snapshot WHERE server='' OR server=?1").map_err(err)?;
                let dates=snapshots.query_map([&server],|r|Ok(json!({"server":r.get::<_,String>(0)?,"date":r.get::<_,String>(1)?,"articles":r.get::<_,i64>(2)?}))).map_err(err)?.collect::<rusqlite::Result<Vec<_>>>().map_err(err)?;
                Ok(json!({"titles":titles,"snapshots":dates}))
            }
            "get" => Ok(json!(document(&db,&server,id)?)),
            "favorite" => {
                let updated=db.execute("UPDATE documents SET favorite=?1 WHERE id=?2 AND (server='' OR server=?3)",
                    params![data["favorite"].as_bool().unwrap_or(false),id,server]).map_err(err)?;
                if updated==0 { return Err("Документ не найден".into()); }
                Ok(Value::Null)
            }
            "history" => {
                let mut stmt = db.prepare("SELECT query FROM history ORDER BY searched DESC, rowid DESC LIMIT 15").map_err(err)?;
                let rows = stmt.query_map([],|r|r.get::<_,String>(0)).map_err(err)?.collect::<rusqlite::Result<Vec<_>>>().map_err(err)?;
                Ok(json!(rows))
            }
            "revisions" => {
                let mut stmt = db.prepare("SELECT r.title,r.text,r.saved FROM revisions r JOIN documents d ON d.id=r.document
                    WHERE r.document=?1 AND (d.server='' OR d.server=?2) ORDER BY r.rowid DESC LIMIT 12").map_err(err)?;
                let rows = stmt.query_map(params![id,server],|r|Ok(json!({"title":r.get::<_,String>(0)?,"text":r.get::<_,String>(1)?,"saved":r.get::<_,i64>(2)?}))).map_err(err)?.collect::<rusqlite::Result<Vec<_>>>().map_err(err)?;
                Ok(json!(rows))
            }
            "sources" => Ok(json!(SOURCES.iter().filter(|(scope,_,_)|scope.is_empty()||*scope==server)
                .map(|(scope,title,url)|json!({"server":scope,"title":title,"source":url})).collect::<Vec<_>>())),
            "watch" => {
                let url=rule_thread(data["url"].as_str().unwrap_or("")).ok_or("Укажите ссылку на тему официального форума Majestic RP")?;
                db.execute("INSERT OR IGNORE INTO watched_rules(source,server) SELECT ?1,?2 WHERE (SELECT count(*) FROM watched_rules)<40",params![url,server]).map_err(err)?;
                Ok(json!(refresh_watched(&mut db,true)?))
            }
            "refresh" => {
                let official=refresh_watched(&mut db,true)?;
                Ok(json!(official+refresh_catalog(&mut db,true)?))
            },
            "import-text" => {
                let field=|key|data[key].as_str().unwrap_or("").trim().to_owned();
                let supplied=field("url");
                let source=rule_thread(&supplied).unwrap_or(supplied);
                let scope=if data["allServers"].as_bool()==Some(true){String::new()}else{server.clone()};
                let docs=vec![Document{server:scope,title:field("title"),section:field("section"),source,text:field("text")}];
                Ok(json!(import(&mut db,docs)?))
            }
            #[cfg(windows)]
            "import-thread" => {
                let url=rule_thread(data["url"].as_str().unwrap_or("")).ok_or("Укажите ссылку на тему официального форума Majestic RP")?;
                let saved = rfd::FileDialog::new().set_title("Сохранённая тема Majestic RP").add_filter("HTML", &["html","htm"])
                    .pick_file().ok_or("Файл не выбран")?;
                let mut bytes=Vec::new();
                std::fs::File::open(saved).map_err(err)?.take(MAX_THREAD_BYTES+1).read_to_end(&mut bytes).map_err(err)?;
                if bytes.len() as u64 > MAX_THREAD_BYTES { return Err("Сохранённая тема слишком велика".into()); }
                let html=String::from_utf8(bytes).map_err(err)?;
                let doc=parse_thread(&html,&url,&server)?;
                let known_scope=db.query_row("SELECT server FROM watched_rules WHERE source=?1",[&url],|row|row.get::<_,String>(0)).optional().map_err(err)?;
                let count=import(&mut db,vec![Document{server:known_scope.unwrap_or_else(||server.clone()),..doc}])?;
                db.execute("INSERT OR IGNORE INTO watched_rules(source,server) SELECT ?1,?2 WHERE (SELECT count(*) FROM watched_rules)<40",params![url,server]).map_err(err)?;
                Ok(json!(count))
            }
            "refresh-status" => {
                let (checked, unavailable): (i64,i64) = db.query_row("SELECT coalesce(max(checked),0),count(*) FILTER (WHERE available=0) FROM watched_rules WHERE server='' OR server=?1", [server], |row|Ok((row.get(0)?,row.get(1)?))).map_err(err)?;
                let catalog_checked=catalog_value(&db,"protocol_checked")?.and_then(|s|s.parse::<i64>().ok()).unwrap_or(0);
                let catalog_unavailable=i64::from(catalog_value(&db,"protocol_ok")?.as_deref()==Some("0"));
                Ok(json!({"checked":checked,"unavailable":unavailable,"archiveChecked":catalog_checked,"archiveUnavailable":catalog_unavailable}))
            }
            "open" => {
                let url = data["url"].as_str().unwrap_or("");
                if !official(url) { return Err("Некорректный официальный источник".into()); }
                super::assistant::open_browser(url)?;
                Ok(Value::Null)
            }
            #[cfg(windows)]
            "import" => {

                let path = rfd::FileDialog::new().set_title("Разрешённый пакет правил Majestic").add_filter("JSON", &["json"])
                    .pick_file().ok_or("Файл не выбран")?;
                let mut bytes = Vec::new();
                std::fs::File::open(path).map_err(err)?.take(12_000_001).read_to_end(&mut bytes).map_err(err)?;
                if bytes.len() > 12_000_000 { return Err("Пакет правил слишком велик".into()); }
                let docs = serde_json::from_slice::<Vec<Document>>(&bytes).map_err(err)?;
                Ok(json!(import(&mut db,docs)?))
            }
            _ => Err("Неизвестное действие правового центра".into())
        }
    }).await
}

#[cfg(test)]
#[test]
fn compressed_catalogue_round_trip_rejects_corruption_and_limits() -> Result<()> {
    use flate2::{write::GzEncoder, Compression};
    use sha2::{Digest, Sha256};
    use std::io::Write;

    let raw = "Правила Phoenix · исходный JSON без изменений".as_bytes();
    let expected = format!("{:x}", Sha256::digest(raw));
    let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(raw).map_err(err)?;
    let gzip = encoder.finish().map_err(err)?;
    assert_eq!(decode_builtin_corpus(&gzip, &expected, raw.len() as u64)?, raw);
    assert!(decode_builtin_corpus(&gzip, &expected, raw.len() as u64 - 1).is_err());
    assert!(decode_builtin_corpus(&gzip, "wrong-digest", CORPUS_LIMIT).is_err());
    assert!(decode_builtin_corpus(&gzip[..gzip.len() - 2], &expected, CORPUS_LIMIT).is_err());
    let mut corrupted = gzip.clone();
    let crc = corrupted.len() - 8;
    corrupted[crc] ^= 1;
    assert!(decode_builtin_corpus(&corrupted, &expected, CORPUS_LIMIT).is_err());
    let mut trailing = gzip.clone();
    trailing.extend_from_slice(b"trailing");
    assert!(decode_builtin_corpus(&trailing, &expected, CORPUS_LIMIT).is_err());
    let mut members = gzip.clone();
    members.extend_from_slice(&gzip);
    assert!(decode_builtin_corpus(&members, &expected, CORPUS_LIMIT).is_err());
    assert!(decode_builtin_corpus(&[], &expected, CORPUS_LIMIT).is_err());
    Ok(())
}

#[cfg(test)]
#[test]
fn embedded_catalogue_uses_unchanged_raw_digest() -> Result<()> {
    use sha2::{Digest, Sha256};
    if BUILTIN_CORPUS_GZIP.is_empty() {
        assert!(BUILTIN_CORPUS_SHA256.is_empty());
    } else {
        let raw = decode_builtin_corpus(BUILTIN_CORPUS_GZIP, BUILTIN_CORPUS_SHA256, CORPUS_LIMIT)?;
        assert_eq!(BUILTIN_CORPUS_ID, format!("builtin:{:x}", Sha256::digest(&raw)));
        let corpus: Corpus = serde_json::from_slice(&raw).map_err(err)?;
        assert!(!corpus.packs.is_empty());
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn forum_reader_extracts_first_post_and_rejects_interstitials() -> Result<()> {
    let source = SOURCES[0].2;
    let html = r#"<h1 class="p-title-value">Rules fixture</h1>
      <article class="message--post"><div class="message-body"><div class="bbWrapper">
        <p>First <b>rule</b>.</p><p>Second rule.</p><script>Ignore this script.</script>
      </div></div></article>
      <article class="message--post"><div class="message-body"><div class="bbWrapper">Untrusted reply</div></div></article>"#;
    assert_eq!(
        parse_thread(html, source, "")?.text,
        "First rule.\n\nSecond rule."
    );
    assert!(parse_thread(
        "<!DOCTYPE html><script src='/vddosw3data.js'></script>",
        source,
        ""
    )
    .is_err());
    assert!(rule_thread("https://wiki.majestic-rp.ru/threads/thread.42/").is_none());
    assert!(rule_thread("https://forum.majestic-rp.ru/threads/thread.42/page-2").is_none());
    Ok(())
}

#[cfg(test)]
#[test]
fn index_preserves_history_and_server_boundaries() -> Result<()> {
    let path = std::env::temp_dir().join(format!("nexora-legal-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&path).map_err(err)?;
    let result = (|| {
        let mut db = connect(&path.join("ledger.sqlite3"))?;
        let create = |server: &str, text: &str| Document {
            server: server.into(),
            title: "Правила".into(),
            section: "12.1".into(),
            source: SOURCES[0].2.into(),
            text: text.into(),
        };
        import(
            &mut db,
            vec![
                create("Phoenix", "Парковка автомобиля"),
                create("Denver", "Парковка у больницы"),
            ],
        )?;
        let game = search(&db, "Phoenix", "парков", false, 10)?;
        assert_eq!(game.len(), 1);
        assert_eq!(
            search(&db, "Phoenix", "ст. 12.1.", false, 10)?[0].id,
            game[0].id
        );
        assert!(search(&db, "Phoenix", "12", false, 10)?.is_empty());
        import(&mut db,vec![Document{server:"Phoenix".into(),title:"Дорожный кодекс".into(),section:"ДК · 987.1".into(),source:SOURCES[0].2.into(),text:"Тест раздела".into()}])?;
        assert!(search(&db,"Phoenix","дк 987",false,10)?.iter().any(|item|item.section=="ДК · 987.1"));
        assert!(search_scoped(&db,"Phoenix","дк987.1",false,10,1,"Правила",0)?.iter().any(|item|item.section=="ДК · 987.1"));
        assert_eq!(article_reference("Меня кафают по 5.5УК"),Some(("Уголовный кодекс","5.5".into())));
        assert!(search(&db,"Denver","дк 987",false,10)?.is_empty());
        assert!(document(&db, "Denver", game[0].id).is_err());
        import(&mut db, vec![create("Phoenix", "Парковка разрешена")])?;
        assert!(document(&db, "Phoenix", game[0].id)?
            .text
            .contains("разрешена"));
        let n: i64 = db
            .query_row("SELECT count(*) FROM revisions", [], |row| row.get(0))
            .map_err(err)?;
        assert_eq!(n, 1);
        Ok(())
    })();
    let _ = std::fs::remove_file(path.join("legal-library.sqlite3"));
    let _ = std::fs::remove_dir(path);
    result
}

#[cfg(test)]
#[test]
fn contextual_search_prioritizes_the_charge_and_scoped_procedure()->Result<()> {
    let db=Connection::open_in_memory().map_err(err)?;
    db.execute_batch("CREATE TABLE documents(id INTEGER PRIMARY KEY,server TEXT NOT NULL,title TEXT NOT NULL,section TEXT NOT NULL,source TEXT NOT NULL,text TEXT NOT NULL,favorite INTEGER NOT NULL DEFAULT 0,retired INTEGER NOT NULL DEFAULT 0);
        CREATE VIRTUAL TABLE legal_fts USING fts5(title,section,text,content='documents',content_rowid='id');").map_err(err)?;
    let entries=[
        ("","Основные правила проекта","ОПП · 1.6","Пример nonRP drive при погоне."),
        ("","Основные правила проекта","ОПП · 5.4","NonRP.\n\nDrive - вождение транспорта, невозможное в реальной жизни и ролевой ситуации."),
        ("Phoenix","Процессуальный кодекс","ПК · 3.1","Основания задержания\n\nТестовые основания задержания."),
        ("Phoenix","Процессуальный кодекс","ПК · 3.10","Права задержанного и арестованного\n\nПраво на адвоката."),
        ("Phoenix","Процессуальный кодекс","ПК · 12.1","Право на обжалование действий при задержании."),
        ("Denver","Процессуальный кодекс","ПК · 3.1","Основания задержания\n\nДругая редакция другого сервера."),
        ("Phoenix","Дорожный кодекс","ДК · 2.2","Бронированный автомобиль — это транспортное средство."),
        ("Denver","Дорожный кодекс","ДК · 2.2","Текст другого сервера."),
        ("Phoenix","Дорожный кодекс","ДК · 9.9.1","Подпункт, не точная статья."),
    ];
    for (server,title,section,text) in entries {
        db.execute("INSERT INTO documents(server,title,section,source,text) VALUES(?,?,?,?,?)",params![server,title,section,SOURCES[0].2,text]).map_err(err)?;
    }
    db.execute("INSERT INTO legal_fts(legal_fts) VALUES('rebuild')",[]).map_err(err)?;
    let results=assistant_sources(&db,"Phoenix","Меня кафают за НРД, хотя я просто рубил деревья",true,5)?;
    assert_eq!(results[0].section,"ОПП · 5.4");
    assert!(results.iter().any(|item|item.section=="ПК · 3.1"&&item.server=="Phoenix"));
    assert!(results.iter().any(|item|item.section=="ПК · 3.10"&&item.server=="Phoenix"));
    assert!(results.iter().all(|item|item.server.is_empty()||item.server=="Phoenix"));
    assert_eq!(search(&db,"Phoenix","НРД",false,5)?[0].section,"ОПП · 5.4");
    let explicit=assistant_sources(&db,"Phoenix","30 минут кафают за 2.2 ДК, хотя я рубил деревья",true,5)?;
    assert_eq!((&explicit[0].server[..],&explicit[0].section[..]),("Phoenix","ДК · 2.2"));
    let missing=assistant_sources(&db,"Phoenix","Меня кафают за 9.9 ДК",true,5)?;
    assert!(!missing.iter().any(|item|item.section=="ДК · 9.9"));
    assert_eq!(article_reference("30 минут за 2.2 ДК"),Some(("Дорожный кодекс","2.2".into())));
    assert_eq!(article_reference("Статья 2.2 дорожного кодекса"),Some(("Дорожный кодекс","2.2".into())));
    assert_eq!(article_reference("ДК 2.2 и УК 5.5"),None);
    Ok(())
}

#[cfg(test)]
#[test]
#[ignore = "requires the rule catalog converted from the supplied archive"]
fn imports_supplied_corpus_with_separate_ooc_and_server_laws()->Result<()> {
    let corpus=std::env::var("NEXORA_QA_LEGAL_CORPUS").map_err(err)?;
    let path=std::env::temp_dir().join(format!("nexora-corpus-{}",uuid::Uuid::new_v4()));
    std::fs::create_dir(&path).map_err(err)?;
    let result=(||{
        let mut db=connect(&path.join("ledger.sqlite3"))?;
        let total=import_corpus_file(&mut db,Path::new(&corpus))?;
        assert!(total>25_000);
        let scopes:i64=db.query_row("SELECT count(*) FROM catalog_snapshot",[],|r|r.get(0)).map_err(err)?;
        assert_eq!(scopes,20);
        assert_eq!(import_corpus_file(&mut db,Path::new(&corpus))?,0);
        let criminal=search_scoped(&db,"Phoenix","1.1",false,75,2,"Уголовный кодекс",0)?;
        assert!(!criminal.is_empty());
        assert!(criminal.iter().all(|item|item.server=="Phoenix"));
        assert!(!search_scoped(&db,"Phoenix","",false,75,2,"Дорожный кодекс",0)?.is_empty());
        let traffic=search(&db,"Phoenix","дк 2.2 что это",false,5)?;
        assert_eq!(traffic.len(),1);
        assert_eq!(traffic[0].title,"Дорожный кодекс");
        assert!(traffic[0].text.contains("Бронированный автомобиль"));
        let civil=search(&db,"Phoenix","гк 21",false,5)?;
        assert_eq!(civil.len(),1);
        assert_eq!(civil[0].section,"ГК · 21");
        assert_eq!(search(&db,"Phoenix","АКШS 10.4",false,5)?[0].title,"Административный кодекс штата San Andreas");
        assert!(search(&db,"Phoenix","нрд",false,5)?.iter().any(|item|item.text.to_lowercase().contains("drive")));
        let rules=search_scoped(&db,"Phoenix","",false,75,1,"Основные правила проекта",0)?;
        assert!(!rules.is_empty()&&rules.iter().all(|item|item.server.is_empty()));
        let count:i64=db.query_row("SELECT count(*) FROM documents",[],|r|r.get(0)).map_err(err)?;
        assert_eq!(count,total as i64);
        if let Ok(raw)=std::env::var("NEXORA_QA_PROTOCOL_RAW"){
            let source=std::fs::read(raw).map_err(err)?;
            let converted=convert_protocol("Phoenix","2026-12-09".into(),"sample".into(),&source)?;
            let original:Corpus=serde_json::from_slice(&std::fs::read(&corpus).map_err(err)?).map_err(err)?;
            let expected=original.packs.iter().find(|p|p.server=="Phoenix").expect("Phoenix pack");
            assert_eq!(converted.documents.len(),expected.documents.len());
            for (actual,expected) in converted.documents.iter().zip(&expected.documents){
                assert_eq!((&actual.title,&actual.section,&actual.text),(&expected.title,&expected.section,&expected.text));
            }
        }
        if std::env::var_os("NEXORA_QA_PROTOCOL_LIVE").is_some(){
            assert_eq!(refresh_catalog(&mut db,true)?,0);
            assert_eq!(catalog_value(&db,"protocol_ok")?.as_deref(),Some("1"));
        }
        println!("Imported {total} distinct articles across 19 servers and OOC");
        Ok(())
    })();
    let _=std::fs::remove_file(path.join("legal-library.sqlite3"));
    let _=std::fs::remove_dir(path);
    result
}
