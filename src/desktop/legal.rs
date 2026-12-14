use super::{blocking, err, now, open, Result, State};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{io::Read, path::Path};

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
    let db = Connection::open(path.with_file_name("legal-library.sqlite3")).map_err(err)?;
    db.busy_timeout(std::time::Duration::from_secs(4))
        .map_err(err)?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS documents (
            id INTEGER PRIMARY KEY, server TEXT NOT NULL, title TEXT NOT NULL, section TEXT NOT NULL,
            source TEXT NOT NULL, text TEXT NOT NULL, favorite INTEGER NOT NULL DEFAULT 0,
            UNIQUE(server,source,section));
         CREATE TABLE IF NOT EXISTS revisions (document INTEGER, text TEXT NOT NULL, title TEXT NOT NULL, saved INTEGER NOT NULL);
         CREATE TABLE IF NOT EXISTS history (query TEXT PRIMARY KEY, searched INTEGER NOT NULL);
         CREATE VIRTUAL TABLE IF NOT EXISTS legal_fts USING fts5(title, section, text,
            content='documents', content_rowid='id', tokenize='unicode61');
         CREATE TRIGGER IF NOT EXISTS legal_insert AFTER INSERT ON documents BEGIN
           INSERT INTO legal_fts(rowid,title,section,text) VALUES(new.id,new.title,new.section,new.text); END;
         CREATE TRIGGER IF NOT EXISTS legal_update AFTER UPDATE OF title,section,text ON documents BEGIN
           INSERT INTO legal_fts(legal_fts,rowid,title,section,text) VALUES('delete',old.id,old.title,old.section,old.text);
           INSERT INTO legal_fts(rowid,title,section,text) VALUES(new.id,new.title,new.section,new.text); END;"
    ).map_err(err)?;
    Ok(db)
}

fn import(db: &mut Connection, documents: Vec<Document>) -> Result<usize> {
    if documents.is_empty() || documents.len() > 10_000 {
        return Err("Пакет должен содержать от 1 до 10 000 статей".into());
    }
    let tx = db.transaction().map_err(err)?;
    for d in &documents {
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
          ON CONFLICT(server,source,section) DO UPDATE SET title=excluded.title,text=excluded.text
          WHERE documents.title<>excluded.title OR documents.text<>excluded.text",
            params![d.server, d.title, d.section, d.source, d.text],
        )
        .map_err(err)?;
    }
    tx.commit().map_err(err)?;
    Ok(documents.len())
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

pub fn search(
    db: &Connection,
    server: &str,
    query: &str,
    favorites: bool,
    limit: usize,
) -> Result<Vec<Match>> {
    let limit = limit.min(100);
    if let Some(section) = article_number(query) {
        let mut statement = db
            .prepare(
                "SELECT id,server,title,section,source,substr(text,1,300),favorite FROM documents
             WHERE rtrim(trim(section),'.')=?1 AND (server='' OR server=?2) AND (?3=0 OR favorite=1)
             ORDER BY server<>?2,title,id LIMIT ?4",
            )
            .map_err(err)?;
        let rows = statement
            .query_map(params![section, server, favorites, limit], row)
            .map_err(err)?;
        return rows.collect::<rusqlite::Result<Vec<_>>>().map_err(err);
    }
    let terms: Vec<_> = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|term| !term.is_empty())
        .take(16)
        .map(|term| {
            let short: String = term.chars().take(48).collect();
            format!("\"{short}\"*")
        })
        .collect();
    if terms.is_empty() {
        let mut statement = db.prepare("SELECT id,server,title,section,source,substr(text,1,300),favorite FROM documents
            WHERE (server='' OR server=?1) AND (?2=0 OR favorite=1) ORDER BY server<>'',title,section LIMIT ?3").map_err(err)?;
        return statement
            .query_map(params![server, favorites, limit], row)
            .map_err(err)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(err);
    }
    let mut statement = db.prepare("SELECT d.id,d.server,d.title,d.section,d.source,
        snippet(legal_fts,2,'','',' … ',32),d.favorite FROM legal_fts JOIN documents d ON legal_fts.rowid=d.id
        WHERE legal_fts MATCH ?1 AND (d.server='' OR d.server=?2) AND (?3=0 OR d.favorite=1)
        ORDER BY bm25(legal_fts,5,8,1),d.server<>?2,d.id LIMIT ?4").map_err(err)?;
    let rows = statement
        .query_map(params![terms.join(" OR "), server, favorites, limit], row)
        .map_err(err)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(err)
}

fn document(db: &Connection, server: &str, id: i64) -> Result<Match> {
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
                Ok(json!(search(&db,&server,&query,data["favorites"].as_bool().unwrap_or(false),75)?))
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
