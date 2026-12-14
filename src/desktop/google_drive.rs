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

const CREDENTIAL: &str = "google_drive_refresh";
const FILE: &str = "nexora-cloud-profile-v1.json";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const REVOKE_URL: &str = "https://oauth2.googleapis.com/revoke";
const DRIVE: &str = "https://www.googleapis.com/drive/v3/files";
const UPLOAD: &str = "https://www.googleapis.com/upload/drive/v3/files";
const LIMIT: u64 = 24_000;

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

fn authorize(client: &Client, id: &str, desktop_secret: &str) -> Result<Zeroizing<String>> {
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
        ("scope", "https://www.googleapis.com/auth/drive.appdata"),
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
    let deadline = Instant::now() + Duration::from_secs(150);
    let code = loop {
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
    token
        .refresh_token
        .take()
        .filter(|value| !value.is_empty())
        .map(Zeroizing::new)
        .ok_or_else(|| "Google не выдал разрешение для повторного входа".into())
}

#[derive(Deserialize)]
struct Token {
    access_token: String,
    refresh_token: Option<String>,
}
impl Drop for Token {
    fn drop(&mut self) {
        self.access_token.zeroize();
        self.refresh_token.zeroize();
    }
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

#[tauri::command]
pub async fn google_drive(state: tauri::State<'_, State>, name: String) -> Result<Value> {
    let state = state.inner().clone();
    blocking(move || {
        if !matches!(name.as_str(),"status"|"connect"|"disconnect"|"revoke"|"backup"|"backup-linked"|"restore") { return Err("Неизвестное действие Google Drive".into()); }
        let mut ledger = open(&state.path)?;
        if name == "status" { return Ok(json!({"available":configuration().is_some(),"connected":setting(&ledger,CREDENTIAL)?.is_some_and(|value|!value.is_empty())})); }
        let _guard = state.cloud.lock().map_err(err)?;
        if name=="restore" { ledger.ensure_empty_cloud().map_err(err)?; }
        if name == "disconnect" {
            ledger.set_local_setting(CREDENTIAL,"").map_err(err)?;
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
            }
            return Ok(Value::Null);
        }
        if name=="backup-linked" && stored.is_none() {
            return Ok(json!({"copied":false}));
        }
        let (id, desktop_secret) = configuration().ok_or("В этой сборке вход Google ещё не настроен")?;
        let new_connection = name=="connect" || stored.is_none();
        let refresh = if new_connection {
            authorize(&client,id,desktop_secret)?
        } else {
            stored_refresh(stored.as_deref().ok_or("Разрешение Google отсутствует")?)?
        };
        let protected = new_connection.then(||nexora::vault::protect(refresh.as_bytes()).map_err(err)).transpose()?;
        let response = client.post(TOKEN_URL).form(&[("client_id",id),("client_secret",desktop_secret),
            ("grant_type","refresh_token"),("refresh_token",refresh.as_str())]).send()
            .map_err(|_|"Не удалось подключиться к Google")?;
        if !response.status().is_success() {
            if !new_connection && oauth_error(response,"invalid_grant") {
                ledger.set_local_setting(CREDENTIAL,"").map_err(err)?;
                return Err("Разрешение Google истекло или отозвано. Войдите в Google снова.".into());
            }
            return Err("Google отклонил запрос доступа. Попробуйте повторить вход.".into());
        }
        let token = read_token(Ok(response))?;
        let drive = Drive{client:&client,token:&token.access_token};
        if name=="connect" {
            // Confirm access to the app data folder before marking the Google account connected.
            // The NEXORA profile and recovery copy can be linked later if its endpoint is offline.
            drive.file()?;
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
            "restore" => {
                let id = drive.file()?.ok_or("На этом Google Диске пока нет копии NEXORA")?;
                let data = drive.read(&id)?;
                let bytes = STANDARD.decode(&data.data).map_err(|_|"Повреждённая копия NEXORA")?;
                ledger.restore_cloud_recovery_bytes(&bytes,&data.code).map_err(err)?;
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
