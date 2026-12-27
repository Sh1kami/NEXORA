use super::{blocking, err, open, setting, Result, State};
use base64::{
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
    Engine,
};
use reqwest::blocking::{Client, Response};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    time::{Duration, Instant},
};
use uuid::Uuid;
use zeroize::{Zeroize, Zeroizing};
use chacha20poly1305::{aead::{Aead, KeyInit, Payload}, XChaCha20Poly1305, XNonce};

const CREDENTIAL: &str = "google_drive_refresh";
const FILE: &str = "nexora-cloud-profile-v1.json";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const REVOKE_URL: &str = "https://oauth2.googleapis.com/revoke";
const DRIVE: &str = "https://www.googleapis.com/drive/v3/files";
const UPLOAD: &str = "https://www.googleapis.com/upload/drive/v3/files";
const LIMIT: u64 = 24_000;
const FINANCE_LIMIT: u64 = 8_000_000;
static CANCELLED_LOGIN:std::sync::Mutex<std::collections::VecDeque<Uuid>>=std::sync::Mutex::new(std::collections::VecDeque::new());

fn check_login(request:Option<Uuid>)->Result<()> {
    if request.is_some_and(|id|CANCELLED_LOGIN.lock().is_ok_and(|items|items.contains(&id))){return Err("Вход Google отменён".into());}
    Ok(())
}

fn finance_prefix(owner: Uuid, key: &[u8; 32]) -> String {
    let tag = URL_SAFE_NO_PAD.encode(&Sha256::digest(key)[..12]);
    format!("nexora-finances-v1-{owner}-{tag}-")
}

fn finance_box(key: &[u8; 32], name: &str, archive: &[u8]) -> Result<Vec<u8>> {
    let mut nonce=[0;24];
    getrandom::fill(&mut nonce).map_err(err)?;
    let sealed=XChaCha20Poly1305::new(key.into()).encrypt(XNonce::from_slice(&nonce), Payload{msg:archive,aad:name.as_bytes()})
        .map_err(|_|"Не удалось зашифровать журнал финансов")?;
    let mut bytes=nonce.to_vec();
    bytes.extend(sealed);
    Ok(bytes)
}

fn open_finance_box(key: &[u8; 32], name: &str, bytes: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    let (nonce,data)=bytes.split_at_checked(24).ok_or("Повреждённый журнал финансов Google Drive")?;
    XChaCha20Poly1305::new(key.into()).decrypt(XNonce::from_slice(nonce),Payload{msg:data,aad:name.as_bytes()})
        .map(Zeroizing::new).map_err(|_|"Подлинность журнала финансов Google Drive не подтверждена".into())
}

fn configuration() -> Option<(&'static str, &'static str)> {
    let id = option_env!("NEXORA_GOOGLE_CLIENT_ID")?.trim();
    let secret = option_env!("NEXORA_GOOGLE_DESKTOP_SECRET")?.trim();
    (!secret.is_empty() && id.ends_with(".apps.googleusercontent.com")).then_some((id, secret))
}

fn random() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(err)?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn callback_code(target: &str, state: &str) -> Result<Option<Zeroizing<String>>> {
    if !target.starts_with("/nexora/google?") {
        return Ok(None);
    }
    let url = Url::parse(&format!("http://127.0.0.1{target}")).map_err(err)?;
    let params: std::collections::HashMap<_, _> = url.query_pairs().collect();
    if params.get("state").map(|value| value.as_ref()) != Some(state) {
        return Ok(None);
    }
    if params.contains_key("error") {
        return Err("Вход Google отменён".into());
    }
    Ok(params
        .get("code")
        .filter(|value| !value.is_empty() && value.len() < 4096)
        .map(|value| Zeroizing::new(value.to_string())))
}

fn authorize(client: &Client, id: &str, desktop_secret: &str,request:Option<Uuid>) -> Result<(Zeroizing<String>, Option<Zeroizing<String>>)> {
    check_login(request)?;
    let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(err)?;
    listener.set_nonblocking(true).map_err(err)?;
    let redirect = format!(
        "http://127.0.0.1:{}/nexora/google",
        listener.local_addr().map_err(err)?.port()
    );
    let state = random()?;
    let verifier = Zeroizing::new(random()?);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let mut url = Url::parse("https://accounts.google.com/o/oauth2/v2/auth").map_err(err)?;
    url.query_pairs_mut().extend_pairs([
        ("client_id", id),
        ("redirect_uri", &redirect),
        ("response_type", "code"),
        ("scope", "openid https://www.googleapis.com/auth/drive.appdata"),
        ("state", &state),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
        ("access_type", "offline"),
        ("prompt", "consent select_account"),
    ]);
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
        let address: Vec<u16> = url.as_str().encode_utf16().chain([0]).collect();
        let open: Vec<u16> = "open".encode_utf16().chain([0]).collect();
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                open.as_ptr(),
                address.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if result as isize <= 32 {
            return Err("Не удалось открыть страницу входа Google".into());
        }
    }
    let deadline = Instant::now() + Duration::from_secs(300);
    let code = loop {
        check_login(request)?;
        if Instant::now() >= deadline {
            return Err("Время ожидания входа Google истекло".into());
        }
        let mut stream = match listener.accept() {
            Ok((stream, _)) => stream,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(80));
                continue;
            }
            Err(e) => return Err(err(e)),
        };
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .map_err(err)?;
        stream
            .set_write_timeout(Some(Duration::from_secs(2)))
            .map_err(err)?;
        let mut line = String::new();
        if BufReader::new(&mut stream)
            .take(8192)
            .read_line(&mut line)
            .is_err()
        {
            continue;
        }
        let mut request = line.split_ascii_whitespace();
        let code = if request.next() == Some("GET") {
            callback_code(request.next().unwrap_or_default(), &state)
        } else {
            Ok(None)
        };
        let (status, body) = if matches!(&code, Ok(Some(_))) {
            ("200 OK", "Код Google получен. Вернитесь в NEXORA: вход завершится после подтверждения в приложении.")
        } else {
            (
                "400 Bad Request",
                "Ответ Google не принят. Вернитесь в NEXORA.",
            )
        };
        let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=UTF-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}", body.len());
        if let Some(code) = code? {
            break code;
        }
    };
    let mut token = read_token(
        client
            .post(TOKEN_URL)
            .form(&[
                ("client_id", id),
                ("client_secret", desktop_secret),
                ("grant_type", "authorization_code"),
                ("redirect_uri", redirect.as_str()),
                ("code", code.as_str()),
                ("code_verifier", verifier.as_str()),
            ])
            .send(),
    )?;
    check_login(request)?;
    let refresh = token
        .refresh_token
        .take()
        .filter(|value| !value.is_empty())
        .map(Zeroizing::new)
        .ok_or_else(|| "Google не выдал разрешение для повторного входа".to_owned())?;
    Ok((refresh, token.id_token.take().map(Zeroizing::new)))
}

#[derive(Deserialize)]
struct Token {
    access_token: String,
    refresh_token: Option<String>,
    id_token: Option<String>,
}
impl Drop for Token {
    fn drop(&mut self) {
        self.access_token.zeroize();
        self.refresh_token.zeroize();
        self.id_token.zeroize();
    }
}

fn identity_cache_values(token:&str)->Result<(String,String)> {
    if token.len()>10_000{return Err("Некорректный токен Google".into());}
    let claims=token.split('.').nth(1).ok_or("Некорректный токен Google")?;
    let bytes=Zeroizing::new(URL_SAFE_NO_PAD.decode(claims).map_err(err)?);
    let claims:Value=serde_json::from_slice(&bytes).map_err(err)?;
    let now=super::now();
    let expires=claims["exp"].as_i64().filter(|value|*value>now+30).ok_or("Срок действия входа Google истёк")?;
    let protected=nexora::vault::protect(token.as_bytes()).map_err(err)?;
    Ok((STANDARD.encode(protected),expires.min(now+900).to_string()))
}
// Only an actual identity from the successful Google code exchange can avoid
// the redundant refresh exchange. Missing identity still needs a fresh
// Google response; invalid/expired identity fails the unchanged seal check.
fn signin_identity_values(
    initial: Option<&str>,
    fresh: impl FnOnce() -> Result<Zeroizing<String>>,
    seal: impl FnOnce(&str) -> Result<(String,String)>,
) -> Result<(String,String)> {
    match initial.filter(|identity|!identity.is_empty()) {
        Some(identity) => seal(identity),
        None => {
            let identity=fresh()?;
            seal(identity.as_str())
        }
    }
}

fn cache_identity(ledger:&nexora::Ledger, token:&str) -> Result<()> {
    let (protected,expires)=identity_cache_values(token)?;
    ledger.set_local_setting("google_identity_expires","0").map_err(err)?;
    ledger.set_local_setting("google_identity_token",&protected).map_err(err)?;
    ledger.set_local_setting("google_identity_expires",&expires).map_err(err)
}

fn clear_identity(ledger:&nexora::Ledger)->Result<()> {
    ledger.set_local_setting("google_identity_token","").map_err(err)?;
    ledger.set_local_setting("google_identity_expires","0").map_err(err)
}

pub fn ensure_identity_token(ledger:&nexora::Ledger)->Result<()> {
    ensure_identity_token_with(ledger,false)
}

/// Unlike ordinary sync, opening the private console requires a new
/// Google refresh exchange and fresh server authorization on every launch.
pub fn refresh_admin_identity_token(ledger:&nexora::Ledger)->Result<()> {
    ensure_identity_token_with(ledger,true)
}

fn ensure_identity_token_with(ledger:&nexora::Ledger,force:bool)->Result<()> {
    let stored=setting(ledger,CREDENTIAL)?.filter(|value|!value.is_empty()).ok_or("Войдите в Google в настройках NEXORA")?;
    let expires=setting(ledger,"google_identity_expires")?.and_then(|value|value.parse::<i64>().ok()).unwrap_or(0);
    if !force&&expires>super::now()+30&&setting(ledger,"google_identity_token")?.is_some_and(|value|!value.is_empty()){return Ok(());}
    let (id,secret)=configuration().ok_or("В этой сборке вход Google не настроен")?;
    let refresh=stored_refresh(&stored)?;
    let client=Client::builder().https_only(true).redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(20)).build().map_err(err)?;
    let identity=read_refresh_identity(client.post(TOKEN_URL).form(&[
        ("client_id",id),("client_secret",secret),("grant_type","refresh_token"),("refresh_token",refresh.as_str())
    ]).send())?;
    cache_identity(ledger,identity.as_str())
}

// A provider outage or incomplete refresh response is not an account logout.
const REFRESH_OFFLINE: &str = "Google недоступен. Локальный режим остаётся доступен.";
const REFRESH_REAUTH: &str = "Google отклонил вход. Войдите в аккаунт снова.";
const REFRESH_UNCONFIRMED: &str = "Google не подтвердил обновление входа. Повторите проверку позже.";
const REFRESH_NO_IDENTITY: &str = "Google обновил разрешение без подтверждения личности. Повторите проверку позже.";

fn refresh_failure(status:u16, invalid_grant:bool) -> &'static str {
    if status==429 || (500..600).contains(&status) { REFRESH_OFFLINE }
    else if status==400 && invalid_grant { REFRESH_REAUTH }
    else { REFRESH_UNCONFIRMED }
}

fn read_refresh_identity(result: reqwest::Result<Response>) -> Result<Zeroizing<String>> {
    let response=result.map_err(|_|REFRESH_OFFLINE)?;
    let status=response.status();
    if !status.is_success() {
        let rejected=status==reqwest::StatusCode::BAD_REQUEST && oauth_error(response,"invalid_grant");
        return Err(refresh_failure(status.as_u16(),rejected).into());
    }
    let mut token=read_token(Ok(response))?;
    token.id_token.take().filter(|value|!value.is_empty()).map(Zeroizing::new)
        .ok_or_else(||REFRESH_NO_IDENTITY.to_owned())
}

fn read_token(result: reqwest::Result<Response>) -> Result<Token> {
    let response = result.map_err(|_| "Не удалось подключиться к Google")?;
    if !response.status().is_success() {
        return Err("Google отклонил вход. Войдите в аккаунт снова.".into());
    }
    let bytes = Zeroizing::new(limited(response, 16_384)?);
    let token: Token = serde_json::from_slice(&bytes).map_err(|_| "Некорректный ответ Google")?;
    if token.access_token.is_empty() {
        return Err("Google не выдал токен доступа".into());
    }
    Ok(token)
}

fn oauth_error(response: Response, code: &str) -> bool {
    response.status() == reqwest::StatusCode::BAD_REQUEST
        && limited(response, 16_384)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&Zeroizing::new(bytes)).ok())
            .is_some_and(|body| body["error"] == code)
}

fn stored_refresh(value: &str) -> Result<Zeroizing<String>> {
    let protected = STANDARD
        .decode(value)
        .map_err(|_| "Некорректное разрешение Google")?;
    let bytes = Zeroizing::new(nexora::vault::unprotect(&protected).map_err(err)?);
    Ok(Zeroizing::new(
        std::str::from_utf8(&bytes)
            .map_err(|_| "Некорректное разрешение Google")?
            .to_owned(),
    ))
}

fn limited(response: Response, limit: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    response
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(err)?;
    if bytes.len() as u64 > limit {
        return Err("Ответ Google Drive превышает допустимый размер".into());
    }
    Ok(bytes)
}

#[derive(Serialize, Deserialize)]
struct Recovery {
    owner: Uuid,
    code: String,
    data: String,
}
impl Drop for Recovery {
    fn drop(&mut self) {
        self.code.zeroize();
        self.data.zeroize();
    }
}

// Google may return an empty/partial page before the end of a list.
// Never interpret a missing first-page match as a missing recovery copy.
const MAX_DRIVE_LIST_PAGES: usize = 20;
const DRIVE_LIST_FIELDS: &str = "nextPageToken,incompleteSearch,files(id,name,appProperties)";

fn drive_file_id(value: &Value) -> Result<&str> {
    value["id"].as_str().filter(|id| !id.is_empty() && id.len() <= 512 &&
        id.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte,b'-'|b'_')))
        .ok_or_else(|| "Некорректный идентификатор файла Google Drive".into())
}

fn drive_page(value: &Value) -> Result<(&[Value], Option<&str>)> {
    if value.get("incompleteSearch").is_some_and(|flag|flag.as_bool()!=Some(false)) {
        return Err("Google Drive не завершил поиск. Копии не изменены, повторите попытку.".into());
    }
    let next=match value.get("nextPageToken") {
        None|Some(Value::Null)=>None,
        Some(token)=>Some(token.as_str().filter(|value|!value.is_empty()&&value.len()<=4096)
            .ok_or("Некорректная страница Google Drive")?),
    };
    // Some API responses omit an empty repeated field. Accept that only
    // when a continuation token or explicit complete-search marker proves
    // this is a valid list page, never an arbitrary empty object.
    let files=match value.get("files") {
        Some(Value::Array(items))=>items.as_slice(),
        None if next.is_some()||value["incompleteSearch"].as_bool()==Some(false)=>&[],
        _=>return Err("Некорректный список Google Drive".into()),
    };
    Ok((files,next))
}

fn next_drive_page(next: &str, seen: &mut std::collections::HashSet<String>) -> Result<String> {
    if !seen.insert(next.to_owned()) {
        return Err("Google Drive повторил страницу. Копии не изменены.".into());
    }
    Ok(next.to_owned())
}

#[derive(Debug,PartialEq,Eq)]
struct RecoveryFile { id: String, owner: Option<Uuid> }

fn recovery_file(value: &Value) -> Result<RecoveryFile> {
    // Exact filename, also when this function is compiled into the isolated
    // QA namespace. Never read or patch a differently named Drive object.
    if value["name"].as_str()!=Some(FILE) {
        return Err("Google Drive вернул файл вне пространства копий профиля".into());
    }
    let owner=match value["appProperties"].get("owner") {
        None=>None, // older copies can omit appProperties; body is checked before use
        Some(owner)=>Some(owner.as_str().and_then(|id|Uuid::parse_str(id).ok())
            .ok_or("Некорректный владелец копии Google Drive")?),
    };
    Ok(RecoveryFile{id:drive_file_id(value)?.to_owned(),owner})
}

fn collect_recovery_files(mut fetch:impl FnMut(&str)->Result<Value>) -> Result<Vec<RecoveryFile>> {
    let mut page=String::new();
    let mut seen=std::collections::HashSet::new();
    let mut files:Vec<RecoveryFile>=Vec::new();
    for _ in 0..MAX_DRIVE_LIST_PAGES {
        let reply=fetch(&page)?;
        let (items,next)=drive_page(&reply)?;
        for item in items {
            let file=recovery_file(item)?;
            if let Some(existing)=files.iter().find(|existing|existing.id==file.id) {
                if existing!=&file {return Err("Google Drive вернул противоречивую копию".into());}
                continue;
            }
            if files.len()>=32 {return Err("Слишком много копий профиля Google Drive".into());}
            files.push(file);
        }
        match next {
            None=>return Ok(files),
            Some(next)=>page=next_drive_page(next,&mut seen)?,
        }
    }
    Err("Поиск копии Google Drive не завершён. Копии не изменены.".into())
}

fn select_recovery_file(files:&[RecoveryFile], mut read_owner:impl FnMut(&str)->Result<Uuid>) -> Result<Option<String>> {
    if files.len()>1 {
        // Validate every duplicate's owner, including old files without metadata.
        let mut owner=None;
        for file in files {
            let actual=read_owner(&file.id)?;
            if file.owner.is_some_and(|value|value!=actual)||owner.is_some_and(|value|value!=actual) {
                return Err("На Google Диске найдены копии разных профилей NEXORA".into());
            }
            owner=Some(actual);
        }
    }
    Ok(files.first().map(|file|file.id.clone()))
}

fn verify_recovery_upload(expected:&Recovery, metadata:&Value, previous:Option<&str>,
    mut read:impl FnMut(&str)->Result<Recovery>,
    mut discover:impl FnMut()->Result<Option<String>>,
    mut pause:impl FnMut(usize)) -> Result<()> {
    let uploaded=recovery_file(metadata)?;
    if uploaded.owner!=Some(expected.owner)||previous.is_some_and(|id|id!=uploaded.id.as_str()) {
        return Err("Google Drive не подтвердил владельца или идентификатор новой копии".into());
    }
    let saved=read(&uploaded.id)?;
    if saved.owner!=expected.owner||saved.code!=expected.code||saved.data!=expected.data {
        return Err("Содержимое новой копии Google Drive не подтверждено".into());
    }
    // Allow a short indexing delay, without uploading twice or deleting
    // anything. A successful status means a new session can find the copy.
    for attempt in 0..3 {
        if discover()?.as_deref()==Some(uploaded.id.as_str()) {return Ok(());}
        if attempt<2 {pause(attempt);}
    }
    Err("Google принял копию, но поиск ещё не подтвердил восстановление. Повторите проверку позже.".into())
}

fn latest_finance_file(prefix:&str,mut fetch:impl FnMut(&str)->Result<Value>) -> Result<Option<(String,String,u64)>> {
    let mut page=String::new();
    let mut seen=std::collections::HashSet::new();
    for _ in 0..MAX_DRIVE_LIST_PAGES {
        let reply=fetch(&page)?;
        let (items,next)=drive_page(&reply)?;
        // API orderBy=name desc returns greatest zero-padded revision first.
        // Validate the complete first non-empty page, not a foreign prefix.
        let mut latest:Option<(String,String,u64)>=None;
        for item in items {
            let id=drive_file_id(item)?.to_owned();
            let name=item["name"].as_str().ok_or("Некорректное имя журнала Google Drive")?;
            let revision=name.strip_prefix(prefix).filter(|value|value.len()==20&&value.bytes().all(|byte|byte.is_ascii_digit()))
                .and_then(|value|value.parse::<u64>().ok()).ok_or("Некорректная ревизия журнала Google Drive")?;
            if latest.as_ref().is_none_or(|(_,_,current)|revision>*current){
                latest=Some((id,name.to_owned(),revision));
            }
        }
        if latest.is_some(){return Ok(latest);}
        match next {
            None=>return Ok(None),
            Some(next)=>page=next_drive_page(next,&mut seen)?,
        }
    }
    Err("Поиск журнала Google Drive не завершён".into())
}

fn verify_finance_upload(name:&str,expected:[u8;32],metadata:&Value,
    mut read:impl FnMut(&str)->Result<Vec<u8>>,
    mut discover:impl FnMut()->Result<Option<(String,String,u64)>>,
    mut pause:impl FnMut(usize))->Result<()> {
    if metadata["name"].as_str()!=Some(name){return Err("Google Drive не подтвердил имя журнала".into());}
    let id=drive_file_id(metadata)?;
    let actual:[u8;32]=Sha256::digest(read(id)?).into();
    if actual!=expected {return Err("Содержимое записанного журнала Google Drive не подтверждено".into());}
    for attempt in 0..3 {
        if discover()?.is_some_and(|(file,found,_)|file==id&&found==name){return Ok(());}
        if attempt<2 {pause(attempt);}
    }
    Err("Google принял журнал, но поиск ещё не подтвердил его доступность. Повторите проверку позже.".into())
}

fn verified_finance_batches(key:&[u8;32],name:&str,revision:u64,bytes:&[u8])->Result<Vec<nexora::cloud::Batch>> {
    let data=open_finance_box(key,name,bytes)?;
    let batches:Vec<nexora::cloud::Batch>=serde_json::from_slice(&data).map_err(err)?;
    let mut previous=0;
    for batch in &batches {
        if batch.revision<=previous||batch.revision>revision {
            return Err("Некорректная ревизия журнала Google Drive".into());
        }
        previous=batch.revision;
    }
    Ok(batches)
}

// Drive names are not unique. A generated ID makes retries of a single
// creation idempotent (Google returns 409 when that ID already exists).
// It does not establish a cross-device unique-name lock. Never regenerate
// a fresh ID inside the retry or delete another device's existing archive.
enum DriveCreateReply {
    Created(Value),
    Conflict,
    Retry,
}

fn retry_drive_create(id:&str,mut create:impl FnMut(&str)->Result<DriveCreateReply>,
    mut read_metadata:impl FnMut(&str)->Result<Value>) -> Result<Value> {
    for _ in 0..2 {
        let metadata=match create(id)? {
            DriveCreateReply::Created(metadata)=>metadata,
            DriveCreateReply::Conflict=>read_metadata(id)?,
            DriveCreateReply::Retry=>continue,
        };
        if drive_file_id(&metadata)?!=id {
            return Err("Google Drive вернул другой идентификатор новой копии".into());
        }
        return Ok(metadata);
    }
    // The last request could have reached Drive despite its failed reply.
    // Read the very same ID; never issue another create with a new ID.
    let metadata=read_metadata(id)?;
    if drive_file_id(&metadata)?!=id {
        return Err("Google Drive вернул другой идентификатор новой копии".into());
    }
    Ok(metadata)
}

fn reusable_finance_revision(current:u64,revision:u64,saved:&[u8],expected:&[u8])->Result<bool> {
    if current>revision {
        return Err("На Google Drive журнал новее полученных данных. Повторите синхронизацию.".into());
    }
    let identical=saved==expected;
    if current==revision&&!identical {
        return Err("Журнал той же ревизии Google Drive не совпадает. Копия не изменена.".into());
    }
    // Global sync cursors also advance for unrelated owners. Reuse the
    // exact already-verified archive when the owner's finance bytes match.
    Ok(identical)
}

struct Drive<'a> {
    client: &'a Client,
    token: &'a str,
}
impl Drive<'_> {
    fn generated_appdata_id(&self)->Result<String> {
        let response=self.client.get(format!("{DRIVE}/generateIds")).bearer_auth(self.token)
            .query(&[("count","1"),("space","appDataFolder"),("type","files")])
            .send().and_then(Response::error_for_status)
            .map_err(|_|"Google Drive не выдал идентификатор новой копии")?;
        let value:Value=serde_json::from_slice(&limited(response,LIMIT)?).map_err(err)?;
        let ids=value["ids"].as_array().filter(|ids|ids.len()==1)
            .ok_or("Google Drive не подтвердил идентификатор новой копии")?;
        Ok(drive_file_id(&json!({"id":ids[0]}))?.to_owned())
    }

    fn created_metadata(&self,id:&str)->Result<Value> {
        let response=self.client.get(format!("{DRIVE}/{id}")).bearer_auth(self.token)
            .query(&[("fields","id,name,appProperties,spaces,trashed")])
            .send().and_then(Response::error_for_status)
            .map_err(|_|"Google Drive не подтвердил создание копии. Повторите синхронизацию позже.")?;
        let value:Value=serde_json::from_slice(&limited(response,LIMIT)?).map_err(err)?;
        if value["trashed"].as_bool()!=Some(false) ||
            !value["spaces"].as_array().is_some_and(|spaces|spaces.iter().any(|space|space.as_str()==Some("appDataFolder"))) {
            return Err("Google Drive вернул копию вне хранилища NEXORA".into());
        }
        Ok(value)
    }

    fn create_retry(&self,id:&str,boundary:&str,body:&[u8])->Result<Value> {
        retry_drive_create(id,|_same_id|{
            let response=self.client.post(UPLOAD)
                .query(&[("uploadType","multipart"),("fields","id,name,appProperties")])
                .header(reqwest::header::CONTENT_TYPE,format!("multipart/related; boundary={boundary}"))
                .bearer_auth(self.token).body(body.to_vec()).send();
            let response=match response {Ok(value)=>value,Err(_)=>return Ok(DriveCreateReply::Retry)};
            if response.status()==reqwest::StatusCode::CONFLICT {return Ok(DriveCreateReply::Conflict);}
            if response.status().is_server_error() {return Ok(DriveCreateReply::Retry);}
            let response=response.error_for_status().map_err(|_|"Не удалось сохранить копию в Google Drive")?;
            let metadata=serde_json::from_slice(&limited(response,LIMIT)?)
                .map_err(|_|"Google Drive не подтвердил метаданные новой копии")?;
            Ok(DriveCreateReply::Created(metadata))
        },|same_id|self.created_metadata(same_id))
    }

    fn delete_profile_files(&self, owner: Uuid) -> Result<()> {
        let owner = owner.to_string();
        let prefix = format!("nexora-finances-v1-{owner}-");
        let filter = format!("(name = '{FILE}' or name contains '{prefix}') and trashed = false");
        let mut page = String::new();
        let mut ids = Vec::new();
        for _ in 0..100 {
            let response = self.client.get(DRIVE).bearer_auth(self.token).query(&[
                ("spaces", "appDataFolder"), ("q", filter.as_str()),
                ("fields", "nextPageToken,files(id,name,appProperties)"),
                ("pageSize", "100"), ("pageToken", page.as_str()),
            ]).send().and_then(Response::error_for_status)
                .map_err(|_| "Не удалось получить список копий Google Drive")?;
            let value: Value = serde_json::from_slice(&limited(response, 200_000)?).map_err(err)?;
            for file in value["files"].as_array().ok_or("Некорректный список Google Drive")? {
                let id = file["id"].as_str().filter(|id| !id.is_empty() &&
                    id.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_'))
                    .ok_or("Некорректный ID Google Drive")?;
                let name = file["name"].as_str().ok_or("Некорректное название файла")?;
                let owned = if name == FILE {
                    if let Some(saved_owner) = file["appProperties"]["owner"].as_str() {
                        saved_owner == owner
                    } else {
                        self.read(id)?.owner.to_string() == owner
                    }
                } else { name.starts_with(&prefix) };
                if owned { ids.push(id.to_owned()); }
            }
            if let Some(next) = value["nextPageToken"].as_str().filter(|next| !next.is_empty()) {
                page = next.to_owned();
            } else {
                for id in ids {
                    let response = self.client.delete(format!("{DRIVE}/{id}"))
                        .bearer_auth(self.token).send().map_err(|_| "Не удалось удалить копию Google Drive")?;
                    if !response.status().is_success() && response.status().as_u16() != 404 {
                        return Err("Google Drive не подтвердил удаление копии".into());
                    }
                }
                return Ok(());
            }
        }
        Err("Список копий слишком велик. Попробуйте снова позже".into())
    }

    fn latest_finances(&self,prefix:&str)->Result<Option<(String,String,u64)>> {
        let filter=format!("name contains '{prefix}' and trashed = false");
        let deadline=Instant::now()+Duration::from_secs(45);
        latest_finance_file(prefix,|page|self.list_page(&filter,"name desc",page,deadline))
    }

    fn download_finances(&self,id:&str)->Result<Vec<u8>> {
        let response=self.client.get(format!("{DRIVE}/{id}")).query(&[("alt","media")]).bearer_auth(self.token)
            .send().and_then(Response::error_for_status).map_err(|_|"Не удалось скачать журнал финансов")?;
        limited(response,FINANCE_LIMIT)
    }

    fn upload_finances(&self,prefix:&str,name:&str,revision:u64,key:&[u8;32],
        data:&[u8],bytes:Vec<u8>)->Result<Option<u64>> {
        let expected:[u8;32]=Sha256::digest(&bytes).into();
        let boundary=format!("nexora-{}",Uuid::new_v4());
        let id=self.generated_appdata_id()?;
        // The ID allocation is another round trip. Recheck the latest copy
        // before creating so a now-visible concurrent archive is reused.
        if let Some(current)=self.reusable_finances(prefix,key,revision,data)?{return Ok(Some(current));}
        let metadata=json!({"id":id,"name":name,"parents":["appDataFolder"],"mimeType":"application/octet-stream"});
        let mut body=format!("--{boundary}\r\nContent-Type: application/json\r\n\r\n{metadata}\r\n--{boundary}\r\nContent-Type: application/octet-stream\r\n\r\n").into_bytes();
        body.extend(bytes);
        body.extend(format!("\r\n--{boundary}--\r\n").into_bytes());
        let metadata=self.create_retry(&id,&boundary,&body)?;
        verify_finance_upload(name,expected,&metadata,|id|self.download_finances(id),||self.latest_finances(prefix),
            |attempt|std::thread::sleep(Duration::from_millis(500*(attempt as u64+1))))?;
        Ok(None)
    }

    fn reusable_finances(&self,prefix:&str,key:&[u8;32],revision:u64,data:&[u8])->Result<Option<u64>> {
        let Some((id,name,current))=self.latest_finances(prefix)? else{return Ok(None);};
        if current>revision {
            return Err("На Google Drive журнал новее полученных данных. Повторите синхронизацию.".into());
        }
        let saved=verified_finance_batches(key,&name,current,&self.download_finances(&id)?)?;
        let saved=Zeroizing::new(serde_json::to_vec(&saved).map_err(err)?);
        Ok(reusable_finance_revision(current,revision,&saved,data)?.then_some(current))
    }

    fn list_page(&self,filter:&str,order:&str,page:&str,deadline:Instant)->Result<Value> {
        let remaining=deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero(){return Err("Поиск копии Google Drive не завершён".into());}
        let request=self.client.get(DRIVE).bearer_auth(self.token).timeout(remaining.min(Duration::from_secs(15)))
            .query(&[("spaces","appDataFolder"),("q",filter),("fields",DRIVE_LIST_FIELDS),("orderBy",order),("pageSize","100")]);
        let request=if page.is_empty(){request}else{request.query(&[("pageToken",page)])};
        let response=request.send().and_then(Response::error_for_status).map_err(|_|"Список файлов Google Drive недоступен")?;
        serde_json::from_slice(&limited(response,200_000)?).map_err(err)
    }

    fn file(&self) -> Result<Option<String>> {
        let filter=format!("name = '{FILE}' and trashed = false");
        let deadline=Instant::now()+Duration::from_secs(45);
        let files=collect_recovery_files(|page|self.list_page(&filter,"modifiedTime desc",page,deadline))?;
        select_recovery_file(&files,|id|Ok(self.read(id)?.owner))
    }

    fn read(&self, id: &str) -> Result<Recovery> {
        let response = self
            .client
            .get(format!("{DRIVE}/{id}"))
            .query(&[("alt", "media")])
            .bearer_auth(self.token)
            .send()
            .and_then(Response::error_for_status)
            .map_err(|_| "Копия профиля Google Drive недоступна")?;
        let bytes = Zeroizing::new(limited(response, LIMIT)?);
        serde_json::from_slice(&bytes).map_err(|_| "Повреждённая копия профиля Google Drive".into())
    }

    fn write(&self, recovery: &Recovery) -> Result<()> {
        let content = Zeroizing::new(serde_json::to_string(recovery).map_err(err)?);
        if content.len() as u64>LIMIT {return Err("Копия профиля превышает допустимый размер. Копии не изменены.".into());}
        let mut current = self.file()?;
        // A second device may have created its first copy while we requested
        // the generated ID. Recheck fully before the create; only the same
        // bucket/owner is accepted. Drive has no globally unique file names.
        let generated=if current.is_none(){
            let id=self.generated_appdata_id()?;
            current=self.file()?;
            Some(id)
        }else{None};
        if let Some(id) = current.as_deref() {
            let previous = self.read(id)?;
            if previous.owner != recovery.owner {
                return Err("Google Drive уже связан с другим профилем NEXORA".into());
            }
            // Identical already-discoverable recovery material needs no
            // extra Drive revision. Legacy owner-less metadata remains
            // readable; actual body ownership was checked above.
            if previous.code==recovery.code&&previous.data==recovery.data {return Ok(());}
        }
        let id=current.as_deref().or(generated.as_deref()).ok_or("Google Drive не выдал идентификатор новой копии")?;
        let boundary = format!("nexora-{}", Uuid::new_v4());
        let mut metadata = json!({"name":FILE,"mimeType":"application/json","appProperties":{"owner":recovery.owner.to_string()}});
        if current.is_none(){
            metadata["id"]=json!(id);
            metadata["parents"]=json!(["appDataFolder"]);
        }
        let body = Zeroizing::new(format!("--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{metadata}\r\n--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{content}\r\n--{boundary}--\r\n",content=content.as_str()));
        let metadata=if current.is_some(){
            let response=self.client.patch(format!("{UPLOAD}/{id}"))
                .query(&[("uploadType","multipart"),("fields","id,name,appProperties")])
                .header(reqwest::header::CONTENT_TYPE,format!("multipart/related; boundary={boundary}"))
                .bearer_auth(self.token).body(body.to_string()).send()
                .and_then(Response::error_for_status).map_err(|_|"Не удалось сохранить копию в Google Drive")?;
            serde_json::from_slice(&limited(response,LIMIT)?)
                .map_err(|_|"Google Drive не подтвердил метаданные новой копии")?
        }else{self.create_retry(id,&boundary,body.as_bytes())?};
        verify_recovery_upload(recovery,&metadata,Some(id),|id|self.read(id),||self.file(),
            |attempt|std::thread::sleep(Duration::from_millis(500*(attempt as u64+1))))
    }
}

pub fn delete_linked_copies(ledger: &nexora::Ledger) -> Result<()> {
    let Some(stored) = setting(ledger, CREDENTIAL)?.filter(|value| !value.is_empty()) else {
        return Ok(());
    };
    let owner = ledger.cloud_profile().map_err(err)?.and_then(|profile| profile.owner)
        .ok_or("Облачный профиль не подключён")?;
    let (id, secret) = configuration().ok_or("В этой сборке вход Google не настроен")?;
    let refresh = stored_refresh(&stored)?;
    let client = Client::builder().https_only(true).redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(30)).build().map_err(err)?;
    let response = client.post(TOKEN_URL).form(&[
        ("client_id", id), ("client_secret", secret),
        ("grant_type", "refresh_token"), ("refresh_token", refresh.as_str()),
    ]).send().map_err(|_| "Google недоступен. Повторите удаление профиля позже.")?;
    let token = read_token(Ok(response))?;
    Drive { client: &client, token: &token.access_token }.delete_profile_files(owner)
}

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
enum ProfileRecovery { Backup, ConfirmedGoogle }

fn profile_recovery_mode(name:&str,confirmed:Option<bool>)->Result<Option<ProfileRecovery>> {
    match (name,confirmed) {
        ("restore",_)=>Ok(Some(ProfileRecovery::Backup)),
        ("recover-identity",Some(true))=>Ok(Some(ProfileRecovery::ConfirmedGoogle)),
        ("recover-identity",_)=>Err("Подтвердите обновление ключа профиля и повторный вход на других устройствах".into()),
        _=>Ok(None),
    }
}

// A failed or absent backup must NEVER implicitly select the key-rotating
// route. An explicit, separately confirmed Google recovery bypasses stale
// backup files instead of reading them again.
fn run_profile_recovery<T>(mode:ProfileRecovery, context:&mut T,
    backup:impl FnOnce(&mut T)->Result<()>, google:impl FnOnce(&mut T)->Result<()>) -> Result<()> {
    match mode {ProfileRecovery::Backup=>backup(context),ProfileRecovery::ConfirmedGoogle=>google(context)}
}

#[tauri::command]
pub async fn google_drive(app:tauri::AppHandle,state: tauri::State<'_, State>, name: String,request_id:Option<String>,confirmed:Option<bool>) -> Result<Value> {
    let recovery=profile_recovery_mode(&name,confirmed)?;
    let request=request_id.as_deref().map(Uuid::parse_str).transpose().map_err(err)?;
    if name=="cancel"{
        let id=request.ok_or("Неизвестная попытка входа Google")?;
        let mut cancelled=CANCELLED_LOGIN.lock().map_err(err)?;
        if cancelled.len()>=64{cancelled.pop_front();}
        cancelled.push_back(id);
        return Ok(Value::Null);
    }
    let state = state.inner().clone();
    blocking(move || {
        if !matches!(name.as_str(),"status"|"signin"|"connect"|"disconnect"|"revoke"|"backup"|"backup-linked"|"restore"|"recover-identity"|"publish-finances"|"pull-finances") { return Err("Неизвестное действие Google Drive".into()); }
        let mut ledger = open(&state.path)?;
        if name == "status" { return Ok(json!({"available":configuration().is_some(),"connected":setting(&ledger,CREDENTIAL)?.is_some_and(|value|!value.is_empty())})); }
        let _access_hold=matches!(name.as_str(),"disconnect"|"revoke"|"signin"|"connect")
            .then(||super::vexora::suspend_access(&app));
        let _guard = state.cloud.lock().map_err(err)?;
        check_login(request)?;
        if recovery.is_some() { ledger.ensure_empty_cloud().map_err(err)?; }
        if name == "disconnect" {
            ledger.set_local_setting(CREDENTIAL,"").map_err(err)?;
            clear_identity(&ledger)?;
            return Ok(Value::Null);
        }
        let client = Client::builder().https_only(true).redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(30)).build().map_err(err)?;
        let stored = setting(&ledger,CREDENTIAL)?.filter(|value|!value.is_empty());
        if name == "revoke" {
            if let Some(stored) = stored {
                let token = stored_refresh(&stored)?;
                let response = client.post(REVOKE_URL).form(&[("token",token.as_str())]).send()
                    .map_err(|_|"Google недоступен. Попробуйте отозвать разрешение позже.")?;
                if !response.status().is_success() && !oauth_error(response,"invalid_token") {
                    return Err("Google не подтвердил отзыв разрешения".into());
                }
                ledger.set_local_setting(CREDENTIAL,"").map_err(err)?;
                clear_identity(&ledger)?;
            }
            return Ok(Value::Null);
        }
        if name=="backup-linked" && stored.is_none() {
            return Ok(json!({"copied":false}));
        }
        if matches!(name.as_str(),"backup"|"publish-finances"|"pull-finances")&&stored.is_none(){return Err("Сначала подключите Google в настройках".into());}
        let (id, desktop_secret) = configuration().ok_or("В этой сборке вход Google ещё не настроен")?;
        let new_connection = matches!(name.as_str(),"signin"|"connect") || stored.is_none();

        let (refresh,initial_identity) = if new_connection {
            authorize(&client,id,desktop_secret,request)?
        } else {
            (stored_refresh(stored.as_deref().ok_or("Разрешение Google отсутствует")?)?,None)
        };
        let protected = new_connection.then(||nexora::vault::protect(refresh.as_bytes()).map_err(err)).transpose()?;
        if name=="signin" {
            // The browser code exchange already obtained a refresh grant and
            // identity. Commit only after the same validation/protection and
            // cancellation checks; cloud access is still verified separately.
            let (identity_sealed,expires)=signin_identity_values(
                initial_identity.as_deref().map(String::as_str),
                ||read_refresh_identity(client.post(TOKEN_URL).form(&[
                    ("client_id",id),("client_secret",desktop_secret),
                    ("grant_type","refresh_token"),("refresh_token",refresh.as_str()),
                ]).send()),
                identity_cache_values,
            )?;
            let credential=STANDARD.encode(protected.as_ref().ok_or("Google не выдал разрешение")?);
            check_login(request)?;
            ledger.set_local_settings(&[(CREDENTIAL,&credential),("google_identity_token",&identity_sealed),("google_identity_expires",&expires)]).map_err(err)?;
            return Ok(json!({"connected":true}));
        }
        let response = client.post(TOKEN_URL).form(&[("client_id",id),("client_secret",desktop_secret),
            ("grant_type","refresh_token"),("refresh_token",refresh.as_str())]).send()
            .map_err(|_|"Не удалось подключиться к Google")?;
        if !response.status().is_success() {
            if !new_connection && oauth_error(response,"invalid_grant") {
                super::vexora::revoke_access(&app);
                ledger.set_local_setting(CREDENTIAL,"").map_err(err)?;
                clear_identity(&ledger)?;
                return Err("Разрешение Google истекло или отозвано. Войдите в Google снова.".into());
            }
            return Err("Google отклонил запрос доступа. Попробуйте повторить вход.".into());
        }
        let token = read_token(Ok(response))?;
        check_login(request)?;
        let identity=token.id_token.as_deref().or_else(||initial_identity.as_deref().map(String::as_str));
        if let Some(identity)=identity{cache_identity(&ledger,identity)?;}
        else if name=="connect"||recovery.is_some(){return Err("Google не подтвердил личность. Повторите вход.".into());}
        else if matches!(name.as_str(),"backup"|"backup-linked"|"publish-finances") {ensure_identity_token(&ledger)?;}
        let drive = Drive{client:&client,token:&token.access_token};
        if matches!(name.as_str(),"publish-finances"|"pull-finances") {
            let (owner,key)=ledger.drive_finance_key().map_err(err)?;
            let prefix=finance_prefix(owner,&key);
            if name=="publish-finances" {
                let (revision,batches)=ledger.capture_drive_finances(100).map_err(err)?;
                // revision is a global log cursor, not necessarily a change
                // owned by this profile. Report the highest actual retained
                // finance batch separately for the local replay check.
                let finance_revision=batches.last().map_or(0,|batch|batch.revision);
                let data=Zeroizing::new(serde_json::to_vec(&batches).map_err(err)?);
                if data.len() as u64 > FINANCE_LIMIT-40 {return Err("Журнал превышает 8 МБ. Копия не изменена".into());}
                // Discover after the full cloud capture, not before it:
                // another device may already have backed up these bytes.
                if let Some(current)=drive.reusable_finances(&prefix,&key,revision,&data)? {
                    return Ok(json!({"revision":current,"finance_revision":finance_revision,"unchanged":true,"verified":true}));
                }
                let name=format!("{prefix}{revision:020}");
                if let Some(current)=drive.upload_finances(&prefix,&name,revision,&key,&data,finance_box(&key,&name,&data)?)? {
                    return Ok(json!({"revision":current,"finance_revision":finance_revision,"unchanged":true,"verified":true}));
                }
                return Ok(json!({"revision":revision,"finance_revision":finance_revision,"verified":true}));
            }
            let (id,name,revision)=drive.latest_finances(&prefix)?.ok_or("Для этого профиля нет журнала финансов на Google Drive")?;
            let batches=verified_finance_batches(&key,&name,revision,&drive.download_finances(&id)?)?;
            let applied=ledger.apply_drive_finances(owner,&batches).map_err(err)?;
            use tauri::Emitter;
            let _=app.emit("nexora-refresh",());
            return Ok(json!({"revision":revision,"applied":applied}));
        }
        if name=="connect" {
            // Confirm access to the app data folder before marking the Google account connected.
            // The NEXORA profile and recovery copy can be linked later if its endpoint is offline.
            drive.file()?;
            check_login(request)?;
            if let Some(ref protected) = protected {
                ledger.set_local_setting(CREDENTIAL,&STANDARD.encode(protected)).map_err(err)?;
            }
            let result=(|| -> Result<bool> {
                let Some(owner)=ledger.cloud_profile().map_err(err)?.and_then(|profile|profile.owner) else {return Ok(false);};
                let (data,code)=ledger.verified_cloud_recovery_bytes().map_err(err)?;
                drive.write(&Recovery {owner,code:code.to_string(),data:STANDARD.encode(data)})?;
                Ok(true)
            })();
            return Ok(match result {
                Ok(copied) => json!({"connected":true,"copied":copied}),
                Err(message) => json!({"connected":true,"copied":false,"backupError":message}),
            });
        }
        let mut restore_sync_reason=None;
        match name.as_str() {
            "backup" | "backup-linked" => {
                if let Some(owner) = ledger.cloud_profile().map_err(err)?.and_then(|profile|profile.owner) {
                    let (data,code) = ledger.verified_cloud_recovery_bytes().map_err(err)?;
                    drive.write(&Recovery {owner,code:code.to_string(),data:STANDARD.encode(data)})?;
                } else {
                    return Err("Сначала войдите в профиль NEXORA".into());
                }
            }
            "restore" | "recover-identity" => {
                let mode=recovery.ok_or("Неизвестный режим восстановления")?;
                // Recheck immediately before the actual operation, not just
                // before OAuth. No local profile or records can be replaced.
                ledger.ensure_empty_cloud().map_err(err)?;
                run_profile_recovery(mode,&mut ledger,
                    |ledger| {
                        let id=drive.file()?.ok_or("Сохранённая копия ключа не найдена после полного поиска Google Drive. Проверьте копию на исходном устройстве; обновление ключа требует отдельного подтверждения.")?;
                        let data=drive.read(&id)?;
                        let bytes=STANDARD.decode(&data.data).map_err(|_|"Повреждённая копия NEXORA")?;
                        ledger.restore_cloud_recovery_bytes(&bytes,&data.code).map_err(err)
                    },
                    |ledger| {
                        let endpoint=super::endpoint(ledger)?.ok_or("Облачный сервис не настроен")?;
                        ledger.restore_google_profile(&endpoint).map_err(err)?;
                        // Once the verified Google account has restored its own
                        // profile, backup refresh is best effort, never a
                        // reason to report a successful new key as a failure.
                        if let (Ok(Some(profile)),Ok((data,code)))=(ledger.cloud_profile(),ledger.verified_cloud_recovery_bytes()) {
                            if let Some(owner)=profile.owner {let _=drive.write(&Recovery{owner,code:code.to_string(),data:STANDARD.encode(data)});}
                        }
                        Ok(())
                    })?;
                ledger.set_local_setting("cloud_disabled","0").map_err(err)?;
                // The Drive restore is already committed. Preserve it even
                // when the initial sync cannot run, and report that separately.
                restore_sync_reason=ledger.sync_once().err().map(|error|super::media::session_reason(&error));
            }
            _ => return Err("Неизвестное действие Google Drive".into()),
        }
        if let Some(protected) = protected {
            ledger.set_local_setting(CREDENTIAL,&STANDARD.encode(protected)).map_err(err)?;
        }
        Ok(json!({"copied":name=="backup"||name=="backup-linked","restored":matches!(name.as_str(),"restore"|"recover-identity"),"syncReason":restore_sync_reason}))
    }).await
}

#[cfg(test)]
#[test]
fn finance_archive_rejects_tampering_cross_profile_and_revision_changes() {
    let owner=Uuid::new_v4();
    let key=[9;32];
    let name=format!("{}{:020}",finance_prefix(owner,&key),7);
    let payload=br#"[{"amount":"9007199254740993"}]"#;
    let mut sealed=finance_box(&key,&name,payload).unwrap();
    assert_eq!(open_finance_box(&key,&name,&sealed).unwrap().as_slice(),payload);
    assert!(open_finance_box(&[8;32],&name,&sealed).is_err());
    assert!(open_finance_box(&key,&format!("{name}0"),&sealed).is_err());
    sealed[24]^=1;
    assert!(open_finance_box(&key,&name,&sealed).is_err());
}

#[cfg(test)]
#[test]
fn successful_initial_identity_does_not_depend_on_a_second_refresh() {
    let called=std::cell::Cell::new(0);
    let result=signin_identity_values(Some("synthetic-code-identity"), ||{
        called.set(called.get()+1);Err(REFRESH_OFFLINE.into())
    }, |id| {
        assert_eq!(id,"synthetic-code-identity");Ok(("synthetic-sealed".into(),"123".into()))
    }).unwrap();
    assert_eq!(called.get(),0);
    assert_eq!(result,("synthetic-sealed".to_owned(),"123".to_owned()));
    let error=signin_identity_values(Some("synthetic-invalid"), ||{
        called.set(called.get()+1);unreachable!()
    }, |_|Err("seal rejected".into())).unwrap_err();
    assert_eq!(error,"seal rejected");
    assert_eq!(called.get(),0);
    let fresh=signin_identity_values(None, ||{
        called.set(called.get()+1);Ok(Zeroizing::new("synthetic-refresh-identity".into()))
    }, |id| {
        assert_eq!(id,"synthetic-refresh-identity");Ok(("synthetic-sealed".into(),"123".into()))
    }).unwrap();
    assert_eq!(fresh,("synthetic-sealed".to_owned(),"123".to_owned()));
    assert_eq!(called.get(),1);
    let empty=signin_identity_values(Some(""), ||{
        called.set(called.get()+1);Ok(Zeroizing::new("synthetic-refresh-identity".to_owned()))
    }, |id| {
        assert_eq!(id,"synthetic-refresh-identity");Ok(("synthetic-sealed".to_owned(),"123".to_owned()))
    }).unwrap();
    assert_eq!(empty,("synthetic-sealed".to_owned(),"123".to_owned()));
    assert_eq!(called.get(),2);
    assert_eq!(signin_identity_values(None, ||Err(REFRESH_OFFLINE.into()), |_|unreachable!()).unwrap_err(),REFRESH_OFFLINE);
}

#[cfg(test)]
#[test]
fn refresh_failures_do_not_confuse_outage_with_revoked_grant() {
    for code in [429,500,503] { assert_eq!(refresh_failure(code,false),REFRESH_OFFLINE); }
    assert_eq!(refresh_failure(400,true),REFRESH_REAUTH);
    for code in [400,401,403,404] { assert_eq!(refresh_failure(code,false),REFRESH_UNCONFIRMED); }
    assert_eq!(refresh_failure(403,true),REFRESH_UNCONFIRMED);
}

#[cfg(test)]
#[test]
fn google_callback_requires_the_same_state_and_expected_path() {
    assert!(callback_code("/?state=correct&code=code", "correct")
        .unwrap()
        .is_none());
    assert!(
        callback_code("/nexora/google?state=wrong&code=code", "correct")
            .unwrap()
            .is_none()
    );
    assert!(callback_code(
        "/nexora/google?state=correct&error=access_denied",
        "correct"
    )
    .is_err());
    assert_eq!(
        callback_code("/nexora/google?state=correct&code=code", "correct")
            .unwrap()
            .unwrap()
            .as_str(),
        "code"
    );
}

#[cfg(test)]
#[test]
fn cancelled_google_attempt_does_not_start_oauth_or_cancel_next_attempt(){
    let request=Uuid::new_v4();
    CANCELLED_LOGIN.lock().unwrap().push_back(request);
    assert!(check_login(Some(request)).is_err());
    assert!(authorize(&Client::new(),"unused","unused",Some(request)).is_err());
    assert!(check_login(Some(Uuid::new_v4())).is_ok());
}

#[cfg(test)]
mod profile_recovery_tests {
    use super::*;
    #[test]
    fn stale_backup_failure_never_rotates_and_explicit_confirmed_recovery_bypasses_backup() {
        let mode=profile_recovery_mode("restore",None).unwrap().unwrap();
        let mut calls=Vec::new();
        let result=run_profile_recovery(mode,&mut calls,|calls|{calls.push("stale_backup_exists");Err("old key rejected".into())},|calls|{calls.push("rotated");Ok(())});
        assert!(result.is_err());assert_eq!(calls,vec!["stale_backup_exists"]);
        assert!(profile_recovery_mode("recover-identity",None).is_err());
        assert!(profile_recovery_mode("recover-identity",Some(false)).is_err());
        let mode=profile_recovery_mode("recover-identity",Some(true)).unwrap().unwrap();
        let result=run_profile_recovery(mode,&mut calls,|_|panic!("confirmed Google recovery must not reread stale backup"),|calls|{calls.push("verified_google_recovery");Ok(())});
        assert!(result.is_ok());assert_eq!(calls,vec!["stale_backup_exists","verified_google_recovery"]);
    }
}

#[cfg(test)]
mod verified_drive_tests {
    use super::*;

    fn meta(id:&str,owner:Uuid)->Value {
        json!({"id":id,"name":FILE,"appProperties":{"owner":owner.to_string()}})
    }
    fn recovery(owner:Uuid)->Recovery { Recovery{owner,code:"fixture-code".into(),data:"fixture-data".into()} }

    #[test]
    fn retries_reuse_exact_preallocated_id_after_lost_create_response() {
        let mut attempts=0;
        let mut ids=Vec::new();
        let metadata=retry_drive_create("one_id",|id|{
            ids.push(id.to_owned()); attempts+=1;
            Ok(if attempts==1 {DriveCreateReply::Retry}else {DriveCreateReply::Conflict})
        },|id|Ok(json!({"id":id,"name":FILE}))).unwrap();
        assert_eq!(ids,["one_id","one_id"]);
        assert_eq!(metadata["id"],"one_id");
        assert!(retry_drive_create("one_id",|_|Ok(DriveCreateReply::Conflict),
            |_|Ok(json!({"id":"foreign_id"}))).is_err());
        assert!(retry_drive_create("one_id",|_|Ok(DriveCreateReply::Created(json!({"id":"foreign_id"}))),
            |_|panic!("wrong acknowledgement must fail")).is_err());
        let mut retries=0;
        assert!(retry_drive_create("one_id",|_|{retries+=1;Ok(DriveCreateReply::Retry)},
            |_|Err("copy unconfirmed".into())).is_err());
        assert_eq!(retries,2);
    }

    #[test]
    fn global_cursor_change_without_new_personal_finance_bytes_reuses_verified_file() {
        assert!(reusable_finance_revision(17,17,b"same",b"same").unwrap());
        assert!(reusable_finance_revision(17,99,b"same",b"same").unwrap());
        assert!(!reusable_finance_revision(17,99,b"old",b"new").unwrap());
        assert!(reusable_finance_revision(17,17,b"old",b"new").is_err());
        assert!(reusable_finance_revision(99,17,b"same",b"same").is_err());
    }

    #[test]
    fn drive_recovery_follows_empty_pages_and_checks_all_duplicate_owners() {
        let owner=Uuid::new_v4();
        let other=Uuid::new_v4();
        let mut calls=Vec::new();
        let files=collect_recovery_files(|page|{
            calls.push(page.to_owned());
            match page {
                ""=>Ok(json!({"files":[],"nextPageToken":"next","incompleteSearch":false})),
                "next"=>Ok(json!({"files":[meta("new_id",owner)],"nextPageToken":"later"})),
                "later"=>Ok(json!({"files":[{"id":"old_id","name":FILE}]})),
                _=>panic!("unexpected page"),
            }
        }).unwrap();
        assert_eq!(calls,vec!["","next","later"]);
        assert_eq!(files.len(),2);
        assert_eq!(select_recovery_file(&files,|_|Ok(owner)).unwrap().as_deref(),Some("new_id"));
        assert!(select_recovery_file(&files,|id|Ok(if id=="old_id"{other}else{owner})).is_err());
        assert!(collect_recovery_files(|_|Ok(json!({"files":[],"incompleteSearch":true}))).is_err());
        assert!(collect_recovery_files(|_|Ok(json!({"files":[],"nextPageToken":"repeat"}))).is_err());
        assert!(collect_recovery_files(|_|Ok(json!({"files":[{"id":"outside","name":"another-namespace.json"}]}))).is_err());
        assert!(collect_recovery_files(|_|Ok(json!({"files":[{"id":"../wrong","name":FILE}]}))).is_err());
        assert!(collect_recovery_files(|_|Ok(json!({"files":[]}))).unwrap().is_empty());
        assert!(collect_recovery_files(|_|Ok(json!({"incompleteSearch":false}))).unwrap().is_empty());
        assert!(collect_recovery_files(|_|Ok(json!({}))).is_err());
    }

    #[test]
    fn drive_recovery_write_requires_exact_ack_readback_and_discoverability() {
        let owner=Uuid::new_v4();
        let expected=recovery(owner);
        let ack=meta("copy_id",owner);
        let mut discoveries=0;
        let mut pauses=0;
        verify_recovery_upload(&expected,&ack,Some("copy_id"),|id|{
            assert_eq!(id,"copy_id");Ok(recovery(owner))
        },||{
            discoveries+=1;
            Ok((discoveries==2).then(||"copy_id".to_owned()))
        },|_|pauses+=1).unwrap();
        assert_eq!((discoveries,pauses),(2,1));
        // An accepted HTTP upload with malformed metadata must not attempt
        // content access or report success.
        assert!(verify_recovery_upload(&expected,&meta("other",owner),Some("copy_id"),
            |_|panic!("wrong id must not be read"),||panic!("wrong id must not be discovered"),|_|{}).is_err());
        assert!(verify_recovery_upload(&expected,&meta("copy_id",Uuid::new_v4()),None,
            |_|panic!("wrong owner must not be read"),||panic!("wrong owner must not be discovered"),|_|{}).is_err());
        assert!(verify_recovery_upload(&expected,&ack,None,|_|Ok(Recovery{owner,code:"wrong".into(),data:"fixture-data".into()}),
            ||panic!("incorrect readback must fail first"),|_|{}).is_err());
        let mut attempts=0;
        assert!(verify_recovery_upload(&expected,&ack,None,|_|Ok(recovery(owner)),||{attempts+=1;Ok(None)},|_|{}).is_err());
        assert_eq!(attempts,3);
    }

    #[test]
    fn drive_finance_pages_and_readback_reject_wrong_prefix_or_content() {
        let prefix=finance_prefix(Uuid::new_v4(),&[5;32]);
        let name=format!("{prefix}{:020}",17);
        let mut calls=0;
        let found=latest_finance_file(&prefix,|page|{
            calls+=1;
            if page.is_empty(){Ok(json!({"files":[],"nextPageToken":"more"}))}
            else{Ok(json!({"files":[{"id":"journal","name":name.clone()}]}))}
        }).unwrap();
        assert_eq!(calls,2);
        assert_eq!(found,Some(("journal".to_owned(),name.clone(),17)));
        assert!(latest_finance_file(&prefix,|_|Ok(json!({"files":[{"id":"journal","name":"wrong"}]}))).is_err());
        let bytes=b"synthetic encrypted bytes".to_vec();
        let expected:[u8;32]=Sha256::digest(&bytes).into();
        let ack=json!({"id":"journal","name":name.clone()});
        verify_finance_upload(&name,expected,&ack,|id|{assert_eq!(id,"journal");Ok(bytes.clone())},
            ||Ok(Some(("journal".into(),name.clone(),17))),|_|{}).unwrap();
        assert!(verify_finance_upload(&name,expected,&ack,|_|Ok(b"wrong".to_vec()),||panic!("wrong bytes"),|_|{}).is_err());
        assert!(verify_finance_upload(&name,expected,&ack,|_|Ok(bytes.clone()),||Ok(None),|_|{}).is_err());
        let sealed=finance_box(&[5;32],&name,br#"[]"#).unwrap();
        assert!(verified_finance_batches(&[5;32],&name,17,&sealed).unwrap().is_empty());
        let invalid=serde_json::to_vec(&json!([{"revision":9,"batch":Uuid::new_v4(),"changes":[]},{"revision":8,"batch":Uuid::new_v4(),"changes":[]}])).unwrap();
        let sealed=finance_box(&[5;32],&name,&invalid).unwrap();
        assert!(verified_finance_batches(&[5;32],&name,17,&sealed).is_err());
    }
}
