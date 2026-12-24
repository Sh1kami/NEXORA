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
            ("200 OK", "Вернитесь в NEXORA для завершения входа.")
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
    let response=client.post(TOKEN_URL).form(&[
        ("client_id",id),("client_secret",secret),("grant_type","refresh_token"),("refresh_token",refresh.as_str())
    ]).send().map_err(|_|"Google недоступен. Локальный режим остаётся доступен.")?;
    let token=read_token(Ok(response))?;
    cache_identity(ledger,token.id_token.as_deref().ok_or("Повторно подключите Google, чтобы подтвердить личность.")?)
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

struct Drive<'a> {
    client: &'a Client,
    token: &'a str,
}
impl Drive<'_> {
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
        let response=self.client.get(DRIVE).bearer_auth(self.token).query(&[
            ("spaces","appDataFolder"),("q",&filter),("fields","files(id,name)"),("orderBy","name desc"),("pageSize","1"),
        ]).send().and_then(Response::error_for_status).map_err(|_|"Список журналов Google Drive недоступен")?;
        let value:Value=serde_json::from_slice(&limited(response,LIMIT)?).map_err(err)?;
        let files=value["files"].as_array().ok_or("Некорректный список Google Drive")?;
        let Some(file)=files.first() else {return Ok(None);};
        let id=file["id"].as_str().filter(|id|!id.is_empty() && id.bytes().all(|byte|byte.is_ascii_alphanumeric()||matches!(byte,b'-'|b'_'))).ok_or("Некорректный идентификатор журнала")?;
        let name=file["name"].as_str().ok_or("Некорректное имя журнала")?;
        let revision=name.strip_prefix(prefix).filter(|value|value.len()==20).and_then(|value|value.parse::<u64>().ok()).ok_or("Некорректная ревизия журнала")?;
        Ok(Some((id.to_owned(),name.to_owned(),revision)))
    }

    fn download_finances(&self,id:&str)->Result<Vec<u8>> {
        let response=self.client.get(format!("{DRIVE}/{id}")).query(&[("alt","media")]).bearer_auth(self.token)
            .send().and_then(Response::error_for_status).map_err(|_|"Не удалось скачать журнал финансов")?;
        limited(response,FINANCE_LIMIT)
    }

    fn upload_finances(&self,name:&str,bytes:Vec<u8>)->Result<()> {
        let boundary=format!("nexora-{}",Uuid::new_v4());
        let metadata=json!({"name":name,"parents":["appDataFolder"],"mimeType":"application/octet-stream"});
        let mut body=format!("--{boundary}\r\nContent-Type: application/json\r\n\r\n{metadata}\r\n--{boundary}\r\nContent-Type: application/octet-stream\r\n\r\n").into_bytes();
        body.extend(bytes);
        body.extend(format!("\r\n--{boundary}--\r\n").into_bytes());
        self.client.post(UPLOAD).query(&[("uploadType","multipart")]).bearer_auth(self.token)
            .header(reqwest::header::CONTENT_TYPE,format!("multipart/related; boundary={boundary}"))
            .body(body).send().and_then(Response::error_for_status).map_err(|_|"Не удалось сохранить журнал финансов")?;
        Ok(())
    }

    fn file(&self) -> Result<Option<String>> {
        let filter = format!("name = '{FILE}' and trashed = false");
        let response = self
            .client
            .get(DRIVE)
            .bearer_auth(self.token)
            .query(&[
                ("spaces", "appDataFolder"),
                ("q", &filter),
                ("fields", "files(id,appProperties)"),
                ("orderBy", "modifiedTime desc"),
                ("pageSize", "2"),
            ])
            .send()
            .and_then(Response::error_for_status)
            .map_err(|_| "Список файлов Google Drive недоступен")?;
        let value: Value = serde_json::from_slice(&limited(response, LIMIT)?).map_err(err)?;
        let files = value["files"]
            .as_array()
            .ok_or("Некорректный список файлов Google Drive")?;
        if files.len() > 1
            && files[0]["appProperties"]["owner"] != files[1]["appProperties"]["owner"]
        {
            return Err("На Google Диске найдены копии разных профилей NEXORA".into());
        }
        files
            .first()
            .map(|file| {
                file["id"]
                    .as_str()
                    .filter(|id| {
                        !id.is_empty()
                            && id
                                .bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                    })
                    .map(str::to_owned)
                    .ok_or_else(|| "Некорректный идентификатор файла Google Drive".into())
            })
            .transpose()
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
        let current = self.file()?;
        if let Some(id) = current.as_deref() {
            let previous = self.read(id)?;
            if previous.owner != recovery.owner {
                return Err("Google Drive уже связан с другим профилем NEXORA".into());
            }
        }
        let response = {
            let boundary = format!("nexora-{}", Uuid::new_v4());
            let mut metadata = json!({"name":FILE,"mimeType":"application/json","appProperties":{"owner":recovery.owner.to_string()}});
            let request = if let Some(id) = current {
                self.client.patch(format!("{UPLOAD}/{id}"))
            } else {
                metadata["parents"] = json!(["appDataFolder"]);
                self.client.post(UPLOAD)
            };
            let body = Zeroizing::new(format!("--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{metadata}\r\n--{boundary}\r\nContent-Type: application/json\r\n\r\n{content}\r\n--{boundary}--\r\n",content=content.as_str()));
            request
                .query(&[("uploadType", "multipart")])
                .header(
                    reqwest::header::CONTENT_TYPE,
                    format!("multipart/related; boundary={boundary}"),
                )
                .bearer_auth(self.token)
                .body(body.to_string())
                .send()
        };
        response
            .and_then(Response::error_for_status)
            .map_err(|_| "Не удалось сохранить копию в Google Drive")?;
        Ok(())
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
        if matches!(name.as_str(),"publish-finances"|"pull-finances")&&stored.is_none(){return Err("Сначала подключите Google в настройках".into());}
        let (id, desktop_secret) = configuration().ok_or("В этой сборке вход Google ещё не настроен")?;
        let new_connection = matches!(name.as_str(),"signin"|"connect") || stored.is_none();
        let (refresh,initial_identity) = if new_connection {
            authorize(&client,id,desktop_secret,request)?
        } else {
            (stored_refresh(stored.as_deref().ok_or("Разрешение Google отсутствует")?)?,None)
        };
        let protected = new_connection.then(||nexora::vault::protect(refresh.as_bytes()).map_err(err)).transpose()?;
        let response = client.post(TOKEN_URL).form(&[("client_id",id),("client_secret",desktop_secret),
            ("grant_type","refresh_token"),("refresh_token",refresh.as_str())]).send()
            .map_err(|_|"Не удалось подключиться к Google")?;
        if !response.status().is_success() {
            if !new_connection && oauth_error(response,"invalid_grant") {
                ledger.set_local_setting(CREDENTIAL,"").map_err(err)?;
                clear_identity(&ledger)?;
                return Err("Разрешение Google истекло или отозвано. Войдите в Google снова.".into());
            }
            return Err("Google отклонил запрос доступа. Попробуйте повторить вход.".into());
        }
        let token = read_token(Ok(response))?;
        check_login(request)?;
        let identity=token.id_token.as_deref().or_else(||initial_identity.as_deref().map(String::as_str));
        if name=="signin" {
            // Commit the protected refresh credential and identity together,
            // only after accepted OAuth response and cancellation check.
            let (identity_sealed,expires)=identity_cache_values(identity.ok_or("Google не подтвердил личность. Повторите вход.")?)?;
            let credential=STANDARD.encode(protected.as_ref().ok_or("Google не выдал разрешение")?);
            check_login(request)?;
            ledger.set_local_settings(&[(CREDENTIAL,&credential),("google_identity_token",&identity_sealed),("google_identity_expires",&expires)]).map_err(err)?;
            return Ok(json!({"connected":true}));
        }
        if let Some(identity)=identity{cache_identity(&ledger,identity)?;}
        else if name=="connect"||recovery.is_some(){return Err("Google не подтвердил личность. Повторите вход.".into());}
        let drive = Drive{client:&client,token:&token.access_token};
        if matches!(name.as_str(),"publish-finances"|"pull-finances") {
            let (owner,key)=ledger.drive_finance_key().map_err(err)?;
            let prefix=finance_prefix(owner,&key);
            let latest=drive.latest_finances(&prefix)?;
            if name=="publish-finances" {
                let (revision,batches)=ledger.capture_drive_finances(100).map_err(err)?;
                if latest.is_some_and(|(_,_,current)|current>=revision) {return Ok(json!({"revision":revision,"unchanged":true}));}
                let name=format!("{prefix}{revision:020}");
                let data=Zeroizing::new(serde_json::to_vec(&batches).map_err(err)?);
                if data.len() as u64 > FINANCE_LIMIT-40 {return Err("Журнал превышает 8 МБ. Копия не изменена".into());}
                drive.upload_finances(&name,finance_box(&key,&name,&data)?)?;
                return Ok(json!({"revision":revision}));
            }
            let (id,name,revision)=latest.ok_or("Для этого профиля нет журнала финансов на Google Drive")?;
            let data=open_finance_box(&key,&name,&drive.download_finances(&id)?)?;
            let batches:Vec<nexora::cloud::Batch>=serde_json::from_slice(&data).map_err(err)?;
            if batches.last().is_some_and(|batch|batch.revision>revision){return Err("Некорректная ревизия журнала Google Drive".into());}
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
                        let id=drive.file()?.ok_or("Сохранённая копия ключа не найдена. Выберите явное восстановление через Google с обновлением ключа.")?;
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
                let _ = ledger.sync_once();
            }
            _ => return Err("Неизвестное действие Google Drive".into()),
        }
        if let Some(protected) = protected {
            ledger.set_local_setting(CREDENTIAL,&STANDARD.encode(protected)).map_err(err)?;
        }
        Ok(json!({"copied":name=="backup"||name=="backup-linked"}))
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
