use crate::cloud_static::{RemoteStaticIdentity, StaticReply, StaticStatus, static_payload};
use reqwest::blocking::{Client, Response};
use reqwest::{redirect, Url};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{io::Read, time::Duration};
use uuid::Uuid;
use zeroize::Zeroizing;

const MAX_REPLY: u64 = 2_000_000;

#[derive(Debug, thiserror::Error)]
pub enum CloudError {
    #[error("Укажите HTTPS-адрес Apps Script, заканчивающийся на /exec")]
    InvalidEndpoint,
    #[error("Сервер недоступен")]
    Network,
    #[error("Google запрашивает вход. Проверьте анонимный доступ к веб-приложению")]
    RequiresLogin,
    #[error("Некорректный ответ API")]
    InvalidResponse,
    #[error("Ник уже занят. Восстановите свой профиль через Google или воспользуйтесь файлом восстановления.")]
    NicknameUnavailable,
    #[error("Секрет профиля не принят")]
    Unauthorized,
    #[error("Войдите в Google в настройках NEXORA для работы с облаком")]
    GoogleRequired,
    #[error("Этот Google-аккаунт уже связан с профилем NEXORA. Локальные данные сохранены. Восстановление доступно только в отдельном пустом профиле.")]
    GoogleAlreadyLinked,
    #[error("Войдите в Google-аккаунт, связанный с этим профилем NEXORA")]
    GoogleMismatch,
    #[error("К этому Google-аккаунту ещё не привязан облачный профиль NEXORA")]
    GoogleProfileMissing,
    #[error("Этот Static ID уже указан у другого профиля на выбранном сервере")]
    StaticIdUnavailable,
    #[error("Подтвердите игровой статик: от 1 до 12 цифр, не ноль")]
    StaticIdRequired,
    #[error("Статик уже подтверждён. Изменение возможно только через поддержку.")]
    StaticIdLocked,
    #[error("Ранее указанный статик изменился. Перепроверьте и подтвердите значение.")]
    StaticLegacyChanged,
    #[error("Облачная фиксация статика ещё недоступна. Локальные данные сохранены.")]
    StaticNotInitialized,
    #[error("Сервер занят или достигнута квота")]
    Busy,
    #[error("Сервис проверки Google временно недоступен")]
    AiIdentityUnavailable,
    #[error("На облачном сервере не настроены разрешения ИИ")]
    AiUnavailable,
    #[error("Квота облака исчерпана. Локальные изменения сохранены")]
    Quota,
    #[error("Пакет содержит конфликтующие изменения")]
    Conflict,
    #[error("Облако отклонило товарную операцию. Проверьте остаток и комиссию на другом устройстве. Локальные записи сохранены")]
    StockConflict,
    #[error("API отклонил запрос")]
    Rejected,
    #[error("Развёртывание Apps Script не привязано к таблице. Запустите initialize в редакторе проекта.")]
    NotInitialized,
    #[error("Хранилище фотографий не настроено. Запустите initializeImageStorage в Apps Script.")]
    ImageStorageNotInitialized,
    #[error("Невозможно создать или прочитать ключ профиля")]
    Credential,
    #[error("Эта база связана с другим профилем")]
    ProfileAlreadyBound,
    #[error("Для восстановления начните с пустой локальной базы")]
    RecoveryRequiresEmptyDatabase,
    #[error("Неверный код восстановления или повреждённый файл")]
    RecoveryFile,
    #[error("Не удалось прочитать или сохранить файл восстановления")]
    RecoveryIo,
    #[error("Смена ключа ожидает подтверждения. Подключитесь к облаку и синхронизируйте профиль")]
    KeyChangePending,
    #[error(transparent)]
    Storage(#[from] rusqlite::Error),
    #[error(transparent)]
    Ledger(#[from] crate::Error),
}

pub type Result<T> = std::result::Result<T, CloudError>;

pub struct Secret(Zeroizing<String>);

impl Secret {
    pub fn generate() -> Result<Self> {
        let mut bytes = Zeroizing::new([0_u8; 32]);
        getrandom::fill(bytes.as_mut()).map_err(|_| CloudError::Credential)?;
        let mut encoded = Zeroizing::new(String::with_capacity(64));
        const HEX: &[u8; 16] = b"0123456789abcdef";
        for byte in bytes.iter().copied() {
            encoded.push(HEX[(byte >> 4) as usize] as char);
            encoded.push(HEX[(byte & 15) as usize] as char);
        }
        Ok(Self(encoded))
    }

    pub fn protect(&self) -> Result<Vec<u8>> {
        crate::vault::protect(self.0.as_bytes()).map_err(|_| CloudError::Credential)
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    pub fn unprotect(protected: &[u8]) -> Result<Self> {
        let plain = crate::vault::unprotect(protected).map_err(|_| CloudError::Credential)?;
        let encoded = String::from_utf8(plain).map_err(|_| CloudError::Credential)?;
        Self::from_hex(Zeroizing::new(encoded))
    }

    pub(crate) fn from_hex(encoded: Zeroizing<String>) -> Result<Self> {
        if encoded.len() != 64
            || !encoded
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(CloudError::Credential);
        }
        Ok(Self(encoded))
    }
}

#[derive(Clone)]
pub struct Api {
    client: Client,
    endpoint: Url,
    google_token: Option<Zeroizing<String>>,
    owner: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct Identity {
    pub owner: Uuid,
    pub nickname: String,
    pub server: String,
    #[serde(default)]
    pub rental_sync: bool,
    #[serde(default)]
    pub farm_trip_sync: bool,
    #[serde(default)] pub static_locking: bool,
    #[serde(default)] pub static_identity: Option<RemoteStaticIdentity>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Change {
    pub entity: String,
    pub id: Uuid,
    pub base: u64,
    pub deleted: bool,
    pub data: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Batch {
    pub revision: u64,
    pub batch: Uuid,
    pub changes: Vec<Change>,
}

#[derive(Debug, Deserialize)]
pub struct Pull {
    pub cursor: u64,
    pub more: bool,
    pub batches: Vec<Batch>,
}

#[derive(Debug, Deserialize)]
pub struct RemoteVersion {
    #[serde(flatten)]
    pub change: Change,
    pub revision: u64,
}

#[derive(Debug, Deserialize)]
pub struct Conflict {
    pub proposed: Change,
    pub existing: Option<RemoteVersion>,
}

#[derive(Debug)]
pub enum Push {
    Applied(u64),
    Conflicts(Vec<Conflict>),
}

#[derive(Serialize)]
struct RequestEnvelope<'a, T> {
    version: u8,
    action: &'static str,
    nickname: &'a str,
    secret: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    google_token: Option<&'a str>,
    #[serde(flatten)]
    parameters: T,
}

impl Api {
    pub fn new(endpoint: &str) -> Result<Self> {
        let endpoint = parse_endpoint(endpoint)?;
        let policy = redirect::Policy::custom(|attempt| {
            let location = attempt.url();
            if attempt.previous().len() > 2
                || location.scheme() != "https"
                || location.host_str() != Some("script.googleusercontent.com")
                || !location.username().is_empty()
                || location.password().is_some()
                || location.port().is_some()
            {
                return attempt.stop();
            }
            attempt.follow()
        });
        let client = Client::builder()
            .redirect(policy)
            .timeout(Duration::from_secs(45))
            .connect_timeout(Duration::from_secs(18))
            .https_only(true)
            .build()
            .map_err(|_| CloudError::Network)?;
        Ok(Self { client, endpoint, google_token:None, owner:None })
    }

    pub(crate) fn with_google_token(mut self, token: Option<Zeroizing<String>>) -> Self {
        self.google_token=token;
        self
    }

    pub(crate) fn with_owner(mut self, owner:Option<Uuid>)->Self {
        self.owner=owner;
        self
    }

    // Cloud-session confirmation is only valid for an API configured with
    // the trusted Google identity; cloud_api never attaches it to other URLs.
    pub(crate) fn require_google_token(&self) -> Result<()> {
        if self.google_token.as_ref().is_some_and(|token| !token.is_empty()) {
            Ok(())
        } else {
            Err(CloudError::GoogleRequired)
        }
    }

    pub(crate) fn recover_google(&self, secret:&Secret)->Result<Identity> {
        if self.google_token.is_none(){return Err(CloudError::GoogleRequired);}
        parse_ok(self.post("google_recover","google-recovery",secret,serde_json::json!({}))?)
    }

    pub(crate) fn google_profile_exists(&self)->Result<bool>{
        #[derive(Deserialize)] struct Status{existing:bool}
        if self.google_token.is_none(){return Err(CloudError::GoogleRequired);}
        let temporary=Secret::generate()?;
        let response=self.post("google_profile_status","google-recovery",&temporary,serde_json::json!({}))?;
        parse_ok::<Status>(response).map(|status|status.existing)
    }

    pub fn health(&self) -> Result<()> {
        self.health_details().map(|_|())
    }

    pub fn health_details(&self)->Result<serde_json::Value>{
        let value = decode(
            self.client
                .get(self.endpoint.clone())
                .send()
                .map_err(|_| CloudError::Network)?,
        )?;
        if value.get("ok").and_then(serde_json::Value::as_bool) == Some(true)
            && value.get("version").and_then(serde_json::Value::as_u64) == Some(1)
        {
            if value["initialized"] == false {
                return Err(CloudError::NotInitialized);
            }
            Ok(value)
        } else {
            Err(CloudError::InvalidResponse)
        }
    }

    pub fn register(&self, nick: &str, server: &str, secret: &Secret) -> Result<Identity> {
        parse_ok(self.post(
            "register",
            nick,
            secret,
            serde_json::json!({ "server": server }),
        )?)
    }

    pub(crate) fn register_static(&self,nick:&str,server:&str,secret:&Secret,status:&StaticStatus)->Result<Identity>{
        parse_ok(self.post("register",nick,secret,static_payload(serde_json::json!({"server":server}),Some(status)))?)
    }

    pub(crate) fn static_identity(&self,nick:&str,secret:&Secret,server:&str,status:Option<&StaticStatus>)->Result<StaticReply>{
        parse_ok(self.post("profile_static",nick,secret,static_payload(serde_json::json!({"server":server}),status))?)
    }

    pub fn authenticate(&self, nick: &str, secret: &Secret) -> Result<Identity> {
        parse_ok(self.post("authenticate", nick, secret, serde_json::json!({}))?)
    }

    pub(crate) fn authenticate_owner(
        &self,
        nick: &str,
        secret: &Secret,
        owner: Uuid,
    ) -> Result<Identity> {
        parse_ok(self.post(
            "authenticate",
            nick,
            secret,
            serde_json::json!({"owner":owner}),
        )?)
    }

    pub(crate) fn rename_profile(
        &self,
        nick: &str,
        secret: &Secret,
        owner: Uuid,
        next: &str,
    ) -> Result<Identity> {
        parse_ok(self.post(
            "profile_nickname",
            nick,
            secret,
            serde_json::json!({"owner":owner,"next_nickname":next}),
        )?)
    }

    pub(crate) fn delete_account(&self, nick: &str, secret: &Secret, owner: Uuid) -> Result<()> {
        #[derive(Deserialize)]
        struct Receipt {
            owner: Uuid,
        }
        let result: Receipt = parse_ok(self.post(
            "delete_account",
            nick,
            secret,
            serde_json::json!({"owner":owner,"confirm":true}),
        )?)?;
        if result.owner != owner {
            return Err(CloudError::Unauthorized);
        }
        Ok(())
    }

    pub(crate) fn account_deletion_available(&self) -> Result<bool> {
        let response = self.client.get(self.endpoint.clone()).send().map_err(|_| CloudError::Network)?;
        let value = decode(response)?;
        Ok(value["ok"] == true && value["account_deletion"] == true)
    }

    pub(crate) fn ai_grant(
        &self,
        nick: &str,
        secret: &Secret,
        owner: Uuid,
        body_hash: &str,
    ) -> Result<zeroize::Zeroizing<String>> {
        #[derive(Deserialize)]
        struct Grant {
            token: String,
        }
        let result: Grant = parse_ok(self.post(
            "ai_grant",
            nick,
            secret,
            serde_json::json!({"owner":owner,"body_hash":body_hash}),
        )?)?;
        Ok(zeroize::Zeroizing::new(result.token))
    }

    pub(crate) fn rotate_key(&self, nick: &str, old: &Secret, new: &Secret) -> Result<Uuid> {
        #[derive(Deserialize)]
        struct Receipt {
            owner: Uuid,
        }
        let response = self.post(
            "rotate_key",
            nick,
            old,
            serde_json::json!({ "next_secret": new.as_str() }),
        )?;
        Ok(parse_ok::<Receipt>(response)?.owner)
    }

    pub(crate) fn set_profile_server(
        &self,
        nick: &str,
        secret: &Secret,
        server: &str,
        status: Option<&StaticStatus>,
    ) -> Result<StaticReply> {
        let response = self.post("profile_server",nick,secret,static_payload(serde_json::json!({"server":server}),status))?;
        parse_ok(response)
    }

    pub fn pull(&self, nick: &str, secret: &Secret, cursor: u64) -> Result<Pull> {
        parse_ok(self.post(
            "pull",
            nick,
            secret,
            serde_json::json!({ "after": cursor, "rental_sync": true, "farm_trip_sync":true }),
        )?)
    }

    pub fn push(
        &self,
        nick: &str,
        secret: &Secret,
        batch: Uuid,
        changes: &[Change],
    ) -> Result<Push> {
        let response = self.post(
            "push",
            nick,
            secret,
            serde_json::json!({
                "batch": batch, "changes": changes
            }),
        )?;
        if response.get("error").and_then(serde_json::Value::as_str) == Some("conflict") {
            let conflicts = response
                .get("conflicts")
                .cloned()
                .ok_or(CloudError::InvalidResponse)?;
            return serde_json::from_value(conflicts)
                .map(Push::Conflicts)
                .map_err(|_| CloudError::InvalidResponse);
        }
        #[derive(Deserialize)]
        struct Receipt {
            revision: u64,
        }
        parse_ok::<Receipt>(response).map(|receipt| Push::Applied(receipt.revision))
    }

    fn post<T: Serialize>(
        &self,
        action: &'static str,
        nickname: &str,
        secret: &Secret,
        parameters: T,
    ) -> Result<serde_json::Value> {
        let mut parameters=serde_json::to_value(parameters).map_err(|_|CloudError::InvalidResponse)?;
        if let (Some(owner),Some(fields))=(self.owner,parameters.as_object_mut()) {
            fields.entry("owner").or_insert_with(||serde_json::json!(owner));
        }
        let envelope = RequestEnvelope {
            version: 1,
            action,
            nickname,
            secret: &secret.0,
            google_token:self.google_token.as_deref().map(String::as_str),
            parameters,
        };
        let mut request=self.client.post(self.endpoint.clone()).json(&envelope);
        if matches!(action,"ai_grant"|"vexora_entitlement"){request=request.timeout(Duration::from_secs(15));}
        let response = request.send()
            .map_err(|_| CloudError::Network)?;
        decode(response)
    }
}

pub fn parse_endpoint(text: &str) -> Result<Url> {
    let url = Url::parse(text.trim()).map_err(|_| CloudError::InvalidEndpoint)?;
    let parts: Vec<_> = url.path_segments().into_iter().flatten().collect();
    if url.scheme() != "https"
        || url.host_str() != Some("script.google.com")
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || parts.len() != 4
        || parts[0] != "macros"
        || parts[1] != "s"
        || parts[3] != "exec"
        || parts[2].is_empty()
        || !parts[2]
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
    {
        return Err(CloudError::InvalidEndpoint);
    }
    Ok(url)
}

fn decode(response: Response) -> Result<serde_json::Value> {
    if response.status().is_redirection()
        || response.status().as_u16() == 401
        || response.status().as_u16() == 403
    {
        return Err(CloudError::RequiresLogin);
    }
    if response.status().as_u16() == 429 || response.status().is_server_error() {
        return Err(CloudError::Busy);
    }
    if !response.status().is_success() {
        return Err(CloudError::InvalidResponse);
    }
    let mut body = Vec::new();
    response
        .take(MAX_REPLY + 1)
        .read_to_end(&mut body)
        .map_err(|_| CloudError::Network)?;
    if body.len() as u64 > MAX_REPLY {
        return Err(CloudError::InvalidResponse);
    }
    serde_json::from_slice(&body).map_err(|_| CloudError::InvalidResponse)
}


fn parse_vexora_access(value:serde_json::Value)->Result<Option<i64>> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Reply {
        ok:bool,
        authorized:bool,
        expires:Option<i64>,
        support_required:Option<bool>,
    }
    let reply:Reply=serde_json::from_value(value).map_err(|_|CloudError::InvalidResponse)?;
    match (reply.ok,reply.authorized,reply.expires,reply.support_required) {
        (true,true,Some(expires),Some(_)) if expires>0=>Ok(Some(expires)),
        (true,false,None,None)=>Ok(None),
        _=>Err(CloudError::InvalidResponse),
    }
}

#[cfg(test)]
#[test]
fn vexora_requires_strict_fresh_server_entitlement_contract() {
    use serde_json::json;
    for required in [false,true] {
        assert_eq!(parse_vexora_access(json!({"ok":true,"authorized":true,"expires":132,"support_required":required})).unwrap(),Some(132));
    }
    assert_eq!(parse_vexora_access(json!({"ok":true,"authorized":false})).unwrap(),None);
    for value in [
        json!({"ok":true,"authorized":true}),
        json!({"ok":true,"authorized":"true","expires":132,"support_required":false}),
        json!({"ok":true,"authorized":true,"expires":132,"support_required":"false"}),
        json!({"ok":true,"authorized":true,"expires":132,"support_required":false,"payment":"secret"}),
        json!({"ok":false,"authorized":true,"expires":132,"support_required":false}),
        json!({"ok":true,"authorized":false,"expires":132,"support_required":false}),
    ] { assert!(parse_vexora_access(value).is_err()); }
}

fn parse_admin_panel_authorization(value:serde_json::Value)->Result<bool>{
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Status{ok:bool,authorized:bool}
    let status:Status=parse_ok(value)?;
    Ok(status.ok&&status.authorized)
}

fn parse_ok<T: DeserializeOwned>(value: serde_json::Value) -> Result<T> {
    if value.get("ok").and_then(serde_json::Value::as_bool) == Some(true) {
        return serde_json::from_value(value).map_err(|_| CloudError::InvalidResponse);
    }
    Err(
        match value.get("error").and_then(serde_json::Value::as_str) {
            Some("nickname_unavailable") => CloudError::NicknameUnavailable,
            Some("unauthorized") => CloudError::Unauthorized,
            Some("google_required") => CloudError::GoogleRequired,
            Some("google_already_linked") => CloudError::GoogleAlreadyLinked,
            Some("google_profile_missing") => CloudError::GoogleProfileMissing,
            Some("static_id_unavailable") => CloudError::StaticIdUnavailable,
            Some("static_id_required" | "invalid_static_id") => CloudError::StaticIdRequired,
            Some("static_id_locked") => CloudError::StaticIdLocked,
            Some("static_legacy_changed") => CloudError::StaticLegacyChanged,
            Some("static_not_initialized") => CloudError::StaticNotInitialized,
            Some("google_mismatch") => CloudError::GoogleMismatch,
            Some("busy" | "temporarily_unavailable") => CloudError::Busy,
            Some("ai_identity_unavailable")=>CloudError::AiIdentityUnavailable,
            Some("ai_unavailable")=>CloudError::AiUnavailable,
            Some("quota") => CloudError::Quota,
            Some("conflict") => CloudError::Conflict,
            Some("invalid_stock") => CloudError::StockConflict,
            Some("not_initialized") => CloudError::NotInitialized,
            Some("image_storage_not_initialized") => CloudError::ImageStorageNotInitialized,
            _ => CloudError::Rejected,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admin_panel_requires_explicit_boolean_server_authorization(){
        let parse=|value|parse_admin_panel_authorization(value).unwrap_or(false);
        assert!(parse(serde_json::json!({"ok":true,"authorized":true})));
        for reply in [
            serde_json::json!({"ok":true,"authorized":false}),
            serde_json::json!({"ok":true}),
            serde_json::json!({"ok":true,"authorized":"true"}),
            serde_json::json!({"ok":true,"cosmetics":{"owner":true}}),
            serde_json::json!({"ok":true,"authorized":true,"secret":"must-not-return"}),
            serde_json::json!({"ok":false,"authorized":true}),
            serde_json::json!({"authorized":true}),
        ]{assert!(!parse(reply));}
    }

    #[test]
    fn only_accepts_script_execution_urls() {
        assert!(parse_endpoint("https://script.google.com/macros/s/test_API-1/exec").is_ok());
        for endpoint in [
            "http://script.google.com/macros/s/test/exec",
            "https://script.google.com.evil.invalid/macros/s/test/exec",
            "https://script.google.com/macros/s/test/dev",
            "https://script.google.com/macros/s/test/exec?secret=value",
            "https://id@script.google.com/macros/s/test/exec",
        ] {
            assert!(parse_endpoint(endpoint).is_err());
        }
    }

    #[test]
    fn directory_cosmetics_are_optional_and_only_visual_fields_survive() {
        let legacy: Directory = serde_json::from_value(serde_json::json!({
            "players": [{"nickname":"Fixture", "server":"QA", "self":false, "stats":{}}], "more":false
        })).unwrap();
        assert!(legacy.players[0].cosmetics.is_none());
        let decorated: Directory = serde_json::from_value(serde_json::json!({
            "players": [{"nickname":"Fixture", "server":"QA", "self":false, "stats":{},
                "cosmetics":{"owner":true,"supporter":"gold","owner_id":"not-public","permissions":["admin"]}}], "more":false
        })).unwrap();
        let serialized = serde_json::to_value(decorated).unwrap();
        assert_eq!(serialized["players"][0]["cosmetics"], serde_json::json!({"owner":true,"supporter":"gold"}));
    }

    #[test]
    fn identity_styles_reject_untrusted_css_and_degrade_unentitled_names() {
        let valid=serde_json::json!({"gradient":"aurora","glow":"soft","shimmer":"subtle","font":"noto"});
        let decoded:IdentityStyle=serde_json::from_value(valid.clone()).unwrap();
        assert_eq!(serde_json::to_value(decoded).unwrap(),valid);
        for bad in [
            serde_json::json!({"gradient":"url(https://invalid.example)","glow":"soft","shimmer":"subtle","font":"noto"}),
            serde_json::json!({"gradient":"aurora","glow":"soft","shimmer":"subtle","font":"https://invalid.example/font.woff"}),
            serde_json::json!({"gradient":"aurora","glow":"soft","shimmer":"subtle","font":"noto","owner":true}),
            serde_json::json!({"gradient":"aurora","glow":"soft","font":"noto"}),
        ]{
            assert!(serde_json::from_value::<IdentityStyle>(bad.clone()).is_err());
            let cosmetics:PublicCosmetics=serde_json::from_value(serde_json::json!({"owner":true,"style":bad})).unwrap();
            assert!(cosmetics.style.is_none());
        }
        for rank in [serde_json::Value::Null,serde_json::json!("fake-owner")]{
            let cosmetics:PublicCosmetics=serde_json::from_value(serde_json::json!({"owner":false,"supporter":rank,"style":valid})).unwrap();
            assert!(cosmetics.style.is_none());
        }
        let cosmetics:PublicCosmetics=serde_json::from_value(serde_json::json!({"owner":false,"supporter":"gold","style":valid})).unwrap();
        assert!(cosmetics.style.is_some());
    }

    #[test]
    #[ignore = "set NEXORA_TEST_API_URL to a real Apps Script deployment"]
    fn live_health() -> Result<()> {
        let endpoint =
            std::env::var("NEXORA_TEST_API_URL").map_err(|_| CloudError::InvalidEndpoint)?;
        let api = Api::new(&endpoint)?;
        let response = api
            .client
            .get(api.endpoint.clone())
            .send()
            .map_err(|error| {
                eprintln!("Connection diagnosis: {:?}", error.without_url());
                CloudError::Network
            })?;
        let value = decode(response)?;
        assert_eq!(
            value.get("version").and_then(serde_json::Value::as_u64),
            Some(1)
        );
        Ok(())
    }
}
#[derive(Deserialize, serde::Serialize)]
pub struct PublicPlayer {
    pub nickname: String,
    pub server: String,
    #[serde(rename = "self")]
    pub current_user: bool,
    pub stats: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub goals: Vec<PublicGoal>,
    pub last_work: Option<String>,
    pub last_sync: Option<i64>,
    pub static_id: Option<String>,
    /// Optional visual-only metadata supplied by the authenticated directory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cosmetics: Option<PublicCosmetics>,
}

/// Only locally known presets can cross the desktop IPC boundary. Never carry
/// raw colors, CSS, remote font URLs, entitlement grants or arbitrary strings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum IdentityGradient { None, Aurora, Violet, Ember, Ocean, Mint }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum IdentityGlow { None, Soft, Bright }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum IdentityShimmer { None, Subtle }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum IdentityFont { Default, Inter, Noto, Display }

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct IdentityStyle {
    pub gradient: IdentityGradient,
    pub glow: IdentityGlow,
    pub shimmer: IdentityShimmer,
    pub font: IdentityFont,
}

#[derive(Serialize)]
pub struct PublicCosmetics {
    pub owner: bool,
    pub supporter: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<IdentityStyle>,
}
impl<'de> Deserialize<'de> for PublicCosmetics {
    fn deserialize<D:serde::Deserializer<'de>>(deserializer:D)->std::result::Result<Self,D::Error>{
        #[derive(Deserialize)]
        struct Wire {
            #[serde(default)] owner: bool,
            #[serde(default)] supporter: Option<String>,
            #[serde(default)] style: Option<serde_json::Value>,
        }
        let wire=Wire::deserialize(deserializer)?;
        let supporter=wire.supporter.filter(|value|matches!(value.as_str(),"supporter"|"silver"|"gold"|"diamond"|"legendary"));
        // A malformed style degrades one name, never the entire directory.
        // Unknown supporter labels cannot authorize a decoration.
        let style=if wire.owner||supporter.is_some(){
            wire.style.and_then(|value|serde_json::from_value::<IdentityStyle>(value).ok())
        }else{None};
        Ok(Self{owner:wire.owner,supporter,style})
    }
}

#[derive(Deserialize, Serialize)]
pub struct IdentityStyleState {
    pub entitled: bool,
    pub style: Option<IdentityStyle>,
}


#[derive(Deserialize, serde::Serialize)]
pub struct PublicGoal {
    pub id: Uuid,
    pub title: String,
    pub main: bool,
    pub percent: Option<u8>,
    pub photo: bool,
    #[serde(default)]
    pub target: Option<String>,
}

#[derive(Deserialize, serde::Serialize)]
pub struct Directory {
    pub players: Vec<PublicPlayer>,
    pub more: bool,
}

pub type Privacy = std::collections::BTreeMap<String, bool>;

fn hidden_qa(nickname: &str) -> bool {
    nickname
        .trim()
        .to_ascii_lowercase()
        .starts_with("nexora_qa_")
}

impl crate::Ledger {
    pub fn shared_goal_action(&self, action: &str, data: &serde_json::Value) -> Result<serde_json::Value> {
        let auth = self.cloud_credentials()?.ok_or(CloudError::Credential)?;
        let owner = auth.profile.owner.ok_or(CloudError::Credential)?;
        let (endpoint_action, fields): (&'static str, &[&str]) = match action {
            "shared-list" => ("shared_goal_list", &["offset"]),
            "shared-notifications" => ("shared_goal_notifications", &[]),
            "shared-create" => ("shared_goal_create", &["id", "title", "target"]),
            "shared-invite" => ("shared_goal_invite", &["goal", "invitee"]),
            "shared-join" => ("shared_goal_join", &["goal"]),
            "shared-respond" => ("shared_goal_respond", &["goal", "id", "accept"]),
            "shared-contribute" => ("shared_goal_contribute", &["goal", "amount"]),
            _ => return Err(CloudError::Rejected),
        };
        let mut payload = serde_json::json!({"owner":owner});
        for key in fields {
            if let Some(value) = data.get(key) {
                payload[*key] = value.clone();
            }
        }
        parse_ok(self.cloud_api(&auth.profile.endpoint)?.post(endpoint_action, &auth.profile.nickname, &auth.secret, payload)?)
    }
    pub fn public_goal_image(&self, player: &str, goal: Uuid) -> Result<Vec<u8>> {
        if hidden_qa(player) {
            return Err(CloudError::Rejected);
        }
        let auth = self.cloud_credentials()?.ok_or(CloudError::Unauthorized)?;
        let api = self.cloud_api(&auth.profile.endpoint)?;
        let reply = api.post(
            "public_goal_image",
            &auth.profile.nickname,
            &auth.secret,
            serde_json::json!({ "player": player, "goal": goal }),
        )?;
        decode_image(reply)
    }

    pub fn public_directory(
        &self,
        rank: Option<&str>,
        server: &str,
        period: &str,
        offset: usize,
    ) -> Result<Directory> {
        let auth = self.cloud_credentials()?.ok_or(CloudError::Unauthorized)?;
        let api = self.cloud_api(&auth.profile.endpoint)?;
        let mut directory: Directory = parse_ok(api.post(
            if rank.is_some() { "rankings" } else { "players" }, &auth.profile.nickname, &auth.secret,
            serde_json::json!({ "metric": rank, "server": server, "period": period, "offset": offset }),
        )?)?;
        directory
            .players
            .retain(|player| !hidden_qa(&player.nickname));
        Ok(directory)
    }

    pub fn public_privacy(&self, options: Option<Privacy>) -> Result<Privacy> {
        #[derive(Deserialize)]
        struct Reply {
            options: Privacy,
        }
        let auth = self.cloud_credentials()?.ok_or(CloudError::Unauthorized)?;
        let api = self.cloud_api(&auth.profile.endpoint)?;
        let response = if let Some(options) = options {
            api.post(
                "privacy_set",
                &auth.profile.nickname,
                &auth.secret,
                serde_json::json!({"options": options}),
            )?
        } else {
            api.post(
                "privacy_get",
                &auth.profile.nickname,
                &auth.secret,
                serde_json::json!({}),
            )?
        };
        parse_ok::<Reply>(response).map(|reply| reply.options)
    }

    /// Entitlement and persistence are decided only by the authenticated
    /// server. No local rank, nickname or UI preference can grant access.
    pub fn identity_style(&self, update: Option<Option<IdentityStyle>>) -> Result<IdentityStyleState> {
        let auth = self.cloud_credentials()?.ok_or(CloudError::Unauthorized)?;
        let owner = auth.profile.owner.ok_or(CloudError::Unauthorized)?;
        let api = self.cloud_api(&auth.profile.endpoint)?;
        let (action,payload)=match update {
            Some(style)=>("identity_style_set",serde_json::json!({"owner":owner,"style":style})),
            None=>("identity_style_get",serde_json::json!({"owner":owner})),
        };
        let value=api.post(action,&auth.profile.nickname,&auth.secret,payload)?;
        // A verified refusal removes the editor immediately; it must not keep
        // a stale entitlement or cache the rejected style.
        if value.get("error").and_then(serde_json::Value::as_str)==Some("not_entitled")&&
            value.get("entitled").and_then(serde_json::Value::as_bool)==Some(false)&&
            value.get("style").is_some_and(serde_json::Value::is_null){
            return Ok(IdentityStyleState{entitled:false,style:None});
        }
        if value.get("ok").and_then(serde_json::Value::as_bool)==Some(true)&&value.get("style").is_none(){return Err(CloudError::InvalidResponse);}
        let mut state:IdentityStyleState=parse_ok(value)?;
        if !state.entitled{state.style=None;}
        Ok(state)
    }

    /// The admin launcher is a convenience, not an administrative API. Only
    /// a fresh authenticated server response can permit it; a visual owner
    /// badge or locally cached entitlement is never consulted.
    pub fn admin_panel_authorized(&self) -> Result<bool> {
        let auth=self.cloud_credentials()?.ok_or(CloudError::Unauthorized)?;
        let owner=auth.profile.owner.ok_or(CloudError::Unauthorized)?;
        if self.cloud_key_change_pending()?{return Err(CloudError::KeyChangePending);}
        // In particular, do not send a profile credential or Google ID token
        // to an old/overridden endpoint and trust it for administrative access.
        let configured=option_env!("NEXORA_CLOUD_ENDPOINT")
            .and_then(|value|parse_endpoint(value).ok()).ok_or(CloudError::InvalidEndpoint)?;
        if parse_endpoint(&auth.profile.endpoint)?!=configured{return Err(CloudError::InvalidEndpoint);}
        let api=self.cloud_api(&auth.profile.endpoint)?;
        if api.google_token.is_none(){return Err(CloudError::GoogleRequired);}
        parse_admin_panel_authorization(api.post("admin_panel_status",&auth.profile.nickname,&auth.secret,
            serde_json::json!({"owner":owner}))?)
    }


    /// Read-only eligibility check. The local check permits a server request,
    /// never a VEXORA session. Ignore badges, nicknames and local settings
    /// claiming donations or authority.
    pub fn vexora_local_owner(&self) -> Result<Option<Uuid>> {
        if self.local_setting("cloud_disabled")?.as_deref()==Some("1")
            || self.local_setting("google_drive_refresh")?.is_none_or(|v|v.is_empty())
            || self.cloud_key_change_pending()? { return Ok(None); }
        let Some(profile)=self.cloud_profile()? else { return Ok(None); };
        let configured=option_env!("NEXORA_CLOUD_ENDPOINT")
            .and_then(|v|parse_endpoint(v).ok()).ok_or(CloudError::InvalidEndpoint)?;
        if parse_endpoint(&profile.endpoint)?!=configured { return Ok(None); }
        Ok(profile.owner)
    }

    /// Only a fresh authenticated server decision for this Google-linked
    /// profile can issue a bounded VEXORA lease. No local paywall inference.
    pub fn vexora_access_until(&self) -> Result<Option<i64>> {
        let owner=self.vexora_local_owner()?.ok_or(CloudError::Unauthorized)?;
        let auth=self.cloud_credentials()?.ok_or(CloudError::Unauthorized)?;
        if auth.profile.owner!=Some(owner) { return Err(CloudError::Unauthorized); }
        let api=self.cloud_api(&auth.profile.endpoint)?;
        if api.google_token.is_none() { return Err(CloudError::GoogleRequired); }
        let result=api.post("vexora_entitlement",&auth.profile.nickname,&auth.secret,
            serde_json::json!({"owner":owner}))?;
        parse_vexora_access(result)
    }

    pub fn public_static(&self, update: Option<Option<&str>>) -> Result<Option<String>> {
        #[derive(Deserialize)]
        struct Reply {
            static_id: Option<String>,
        }
        let auth = self.cloud_credentials()?.ok_or(CloudError::Unauthorized)?;
        let api = self.cloud_api(&auth.profile.endpoint)?;
        let server = self.active_server()?.ok_or(CloudError::Rejected)?;
        let payload = update.map_or_else(|| serde_json::json!({"server":server}), |value| serde_json::json!({"server":server,"static_id":value}));
        let response = api.post("public_static", &auth.profile.nickname, &auth.secret, payload)?;
        parse_ok::<Reply>(response).map(|reply| reply.static_id)
    }
}

impl Api {
    pub(crate) fn put_image(
        &self,
        nick: &str,
        secret: &Secret,
        id: Uuid,
        data: &[u8],
    ) -> Result<()> {
        use base64::Engine;
        let response = self.post(
            "image_put",
            nick,
            secret,
            serde_json::json!({
                "id": id, "data": base64::engine::general_purpose::STANDARD.encode(data)
            }),
        )?;
        parse_ok::<serde_json::Value>(response).map(|_| ())
    }

    pub(crate) fn get_image(&self, nick: &str, secret: &Secret, id: Uuid) -> Result<Vec<u8>> {
        let response = self.post("image_get", nick, secret, serde_json::json!({ "id": id }))?;
        decode_image(response)
    }
}

fn decode_image(response: serde_json::Value) -> Result<Vec<u8>> {
    use base64::Engine;
    #[derive(Deserialize)]
    struct Data {
        data: String,
    }
    let data: Data = parse_ok(response)?;
    base64::engine::general_purpose::STANDARD
        .decode(data.data)
        .map_err(|_| CloudError::InvalidResponse)
}
