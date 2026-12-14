use base64::{engine::general_purpose::STANDARD, Engine};
use ed25519_dalek::{Signature, VerifyingKey};
use reqwest::{
    blocking::{Client, Response},
    header,
};
use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use crate::{install, paths, Options};
const REPO: &str = "Sh1kami/NEXORA";
const REPO_ID: &str = "1493284579";
const MAX_REDIRECTS: usize = 5;
const KEY: Option<&str> = option_env!("NEXORA_UPDATE_PUBLIC_KEY");
pub const MANIFEST: &str = "update-manifest.json";
pub const SIGNATURE: &str = "update-manifest.sig";
pub const MAX_FILE: u64 = 120_000_000;

#[derive(Debug)]
pub struct Failure {
    pub status: &'static str,
    pub message: String,
}
impl Failure {
    pub fn new(status: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }
}
impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for Failure {}
impl From<std::io::Error> for Failure {
    fn from(e: std::io::Error) -> Self {
        Self::new(
            "error",
            format!("Не удалось выполнить файловую операцию. {e}"),
        )
    }
}
pub type Result<T> = std::result::Result<T, Failure>;

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub format: u32,
    pub version: Version,
    pub minimum_updater: Version,
    pub minimum_windows_build: u32,
    pub architecture: String,
    pub max_input_schema: u32,
    pub output_schema: u32,
    pub key_id: String,
    pub files: Vec<FileEntry>,
    #[serde(default)]
    pub obsolete: Vec<String>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FileEntry {
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Clone, Deserialize, Serialize)]
struct Release {
    tag_name: String,
    published_at: Option<String>,
    body: Option<String>,
    draft: bool,
    prerelease: bool,
}

pub struct Offer {
    pub manifest: Manifest,
    pub raw: Vec<u8>,
    pub signature: Vec<u8>,
    pub date: Option<String>,
    pub notes: String,
    pub tag: String,
}

fn network(e: reqwest::Error) -> Failure {
    Failure::new(
        if e.is_connect() || e.is_timeout() {
            "offline"
        } else {
            "error"
        },
        "Не удалось получить ответ GitHub.",
    )
}

fn client() -> Result<Client> {
    Client::builder()
        .https_only(true)
        .user_agent("NEXORA-Updater")
        .referer(false)
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(90))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() <= MAX_REDIRECTS
                && attempt
                    .previous()
                    .last()
                    .is_some_and(|previous| allowed_redirect(previous, attempt.url()))
            {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .map_err(network)
}

fn allowed_redirect(previous: &reqwest::Url, url: &reqwest::Url) -> bool {
    if url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return false;
    }
    let path = url.path();
    let release_api = |prefix: &str| {
        path == prefix
            || path.strip_prefix(prefix).is_some_and(|suffix| {
                suffix
                    .strip_prefix("/tags/")
                    .and_then(tag_version)
                    .is_some()
            })
    };
    let release_page = || {
        path.strip_prefix(&format!("/{REPO}/releases/download/"))
            .is_some_and(|value| {
                value.split_once('/').is_some_and(|(tag, name)| {
                    tag_version(tag).is_some()
                        && matches!(name, MANIFEST | SIGNATURE | paths::APP | paths::UPDATER)
                })
            })
    };
    let github_storage = |host: &str| {
        matches!(
            host,
            "release-assets.githubusercontent.com" | "objects.githubusercontent.com"
        )
    };
    match (previous.host_str(), url.host_str()) {
        (Some("api.github.com"), Some("api.github.com")) => {
            release_api(&format!("/repos/{REPO}/releases"))
                || release_api(&format!("/repositories/{REPO_ID}/releases"))
        }
        (Some("github.com"), Some("github.com")) => release_page(),
        (Some("github.com"), Some(to)) if github_storage(to) => true,
        (Some(from), Some(to)) if github_storage(from) && github_storage(to) => true,
        _ => false,
    }
}

#[cfg(test)]
#[test]
fn redirects_keep_release_metadata_and_downloads_in_trusted_routes() {
    let url = |value| reqwest::Url::parse(value).unwrap();
    let old = url("https://api.github.com/repos/Sh1kami/NEXORA_2/releases?per_page=30");
    let canonical = url("https://api.github.com/repositories/1493284579/releases?per_page=30");
    let download =
        url("https://github.com/Sh1kami/NEXORA/releases/download/v0.5.3/update-manifest.sig");
    let cdn = url("https://release-assets.githubusercontent.com/github-production-release-asset/1493284579/fixture");
    assert!(allowed_redirect(&old, &canonical));
    assert!(allowed_redirect(
        &old,
        &url("https://api.github.com/repositories/1493284579/releases/tags/v0.5.3")
    ));
    assert!(allowed_redirect(&download, &cdn));
    assert!(allowed_redirect(
        &url("https://github.com/Sh1kami/NEXORA_2/releases/download/v0.5.3/update.exe"),
        &download
    ));
    for unexpected in [
        "http://api.github.com/repositories/1493284579/releases",
        "https://api.github.com/repositories/12/releases",
        "https://api.github.com:444/repositories/1493284579/releases",
        "https://example.com/repositories/1493284579/releases",
        "https://someone@api.github.com/repositories/1493284579/releases",
        "https://api.github.com/repositories/1493284579/releases/tags/v0.5.3/extra",
    ] {
        assert!(!allowed_redirect(&old, &url(unexpected)), "{unexpected}");
    }
    assert!(!allowed_redirect(&old, &cdn));
    assert!(!allowed_redirect(&cdn, &url("https://github.com/login")));
}

fn response(value: Response) -> Result<Response> {
    let status = value.status().as_u16();
    if value.status().is_success() {
        return Ok(value);
    }
    if status == 429
        || status == 403
            && value
                .headers()
                .get("x-ratelimit-remaining")
                .is_some_and(|v| v == "0")
    {
        return Err(Failure::new(
            "rate_limited",
            "GitHub временно ограничил частоту проверок.",
        ));
    }
    if matches!(status, 301 | 302 | 303 | 307 | 308) {
        return Err(Failure::new(
            "error",
            format!("GitHub вернул недопустимое перенаправление (HTTP {status})."),
        ));
    }
    Err(Failure::new(
        "error",
        format!("Артефакт или ответ GitHub недоступен (HTTP {status})."),
    ))
}

fn read_limit(mut source: impl Read, limit: u64) -> Result<Vec<u8>> {
    let mut result = Vec::new();
    source.by_ref().take(limit + 1).read_to_end(&mut result)?;
    if result.len() as u64 > limit {
        return Err(Failure::new("error", "Размер ответа превышает допустимый."));
    }
    Ok(result)
}

fn tag_version(tag: &str) -> Option<Version> {
    let parsed = Version::parse(tag.strip_prefix('v').unwrap_or(tag)).ok()?;
    if tag.len() > 80
        || !tag
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'))
    {
        return None;
    }
    Some(parsed)
}

fn asset(tag: &str, name: &str) -> String {
    format!("https://github.com/{REPO}/releases/download/{tag}/{name}")
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|v| format!("{v:02x}")).collect()
}

pub fn verify(raw: &[u8], signature: &[u8], installed: &Version, repair: bool) -> Result<Manifest> {
    let invalid = || Failure::new("invalid_signature", "Подпись пакета не подтверждена.");
    let trusted = KEY.ok_or_else(|| {
        Failure::new(
            "invalid_signature",
            "В сборке не настроен доверенный ключ выпуска.",
        )
    })?;
    let public: [u8; 32] = STANDARD
        .decode(trusted.trim())
        .map_err(|_| invalid())?
        .try_into()
        .map_err(|_| invalid())?;
    let public_key = VerifyingKey::from_bytes(&public).map_err(|_| invalid())?;
    let signature = STANDARD
        .decode(
            std::str::from_utf8(signature)
                .map_err(|_| invalid())?
                .trim(),
        )
        .map_err(|_| invalid())?;
    let signature = Signature::from_slice(&signature).map_err(|_| invalid())?;
    public_key
        .verify_strict(raw, &signature)
        .map_err(|_| invalid())?;
    let manifest: Manifest = serde_json::from_slice(raw)
        .map_err(|_| Failure::new("incompatible", "Формат манифеста не поддерживается."))?;
    let updater = Version::parse(env!("CARGO_PKG_VERSION")).expect("package version");
    if manifest.key_id != hex(&Sha256::digest(public)) {
        return Err(invalid());
    }
    if manifest.format != 1
        || manifest.architecture != "windows-x86_64"
        || !cfg!(all(target_os = "windows", target_arch = "x86_64"))
        || manifest.minimum_updater > updater
        || manifest.minimum_windows_build > install::windows_build()
        || manifest.max_input_schema > manifest.output_schema
        || (manifest.version < *installed || !repair && manifest.version == *installed)
        || !manifest.obsolete.is_empty()
    {
        return Err(Failure::new(
            "incompatible",
            "Релиз несовместим с установленной версией, Windows или архитектурой.",
        ));
    }
    if manifest.files.len() != 2
        || [paths::APP, paths::UPDATER].iter().any(|name| {
            manifest
                .files
                .iter()
                .filter(|item| &item.path == name)
                .count()
                != 1
        })
        || manifest.files.iter().any(|f| {
            f.size == 0
                || f.size > MAX_FILE
                || f.sha256.len() != 64
                || !f
                    .sha256
                    .bytes()
                    .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
        })
    {
        return Err(Failure::new(
            "incompatible",
            "Список управляемых файлов не соответствует формату обновления.",
        ));
    }
    Ok(manifest)
}

fn remote(o: &Options, repair: bool, cache: &Path) -> Result<Option<Offer>> {
    let client = client()?;
    let url = if repair {
        format!(
            "https://api.github.com/repos/{REPO}/releases/tags/v{}",
            o.current
        )
    } else {
        format!("https://api.github.com/repos/{REPO}/releases?per_page=30")
    };
    let etag = cache.join("releases.etag");
    let cached = cache.join("releases.json");
    let mut request = client
        .get(url)
        .header(header::ACCEPT, "application/vnd.github+json");
    if !repair && paths::safe(&etag, false)? && paths::safe(&cached, false)? {
        if let Ok(text) = fs::read_to_string(&etag) {
            if text.len() < 512 {
                request = request.header(header::IF_NONE_MATCH, text);
            }
        }
    }
    let reply = request.send().map_err(network)?;
    if reply.status().as_u16() == 404 && repair {
        return Err(Failure::new(
            "incompatible",
            "Пакет установленной версии недоступен. Можно проверить более новую версию.",
        ));
    }
    let bytes = if reply.status().as_u16() == 304 && !repair {
        read_limit(fs::File::open(&cached)?, 1_000_000)?
    } else {
        let reply = response(reply)?;
        let tag = reply
            .headers()
            .get(header::ETAG)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let bytes = read_limit(reply, 1_000_000)?;
        if !repair {
            let _ = install::atomic_write(&cached, &bytes);
            if let Some(tag) = tag {
                let _ = install::atomic_write(&etag, tag.as_bytes());
            }
        }
        bytes
    };
    let releases: Vec<Release> = if repair {
        serde_json::from_slice(&bytes).map(|r| vec![r])
    } else {
        serde_json::from_slice(&bytes)
    }
    .map_err(|_| Failure::new("error", "Некорректное описание релизов."))?;
    let best = releases
        .into_iter()
        .filter(|r| !r.draft && (o.preview || !r.prerelease || repair))
        .filter_map(|r| tag_version(&r.tag_name).map(|version| (version, r)))
        .filter(|(v, _)| {
            if repair {
                v == &o.current
            } else {
                v > &o.current && (o.preview || v.pre.is_empty())
            }
        })
        .max_by(|a, b| a.0.cmp(&b.0));
    let Some((version, release)) = best else {
        return Ok(None);
    };
    let raw = read_limit(
        response(
            client
                .get(asset(&release.tag_name, MANIFEST))
                .send()
                .map_err(network)?,
        )?,
        32_768,
    )?;
    let signature = read_limit(
        response(
            client
                .get(asset(&release.tag_name, SIGNATURE))
                .send()
                .map_err(network)?,
        )?,
        512,
    )?;
    let manifest = verify(&raw, &signature, &o.current, repair)?;
    if manifest.version != version {
        return Err(Failure::new(
            "invalid_signature",
            "Версия релиза отличается от подписанной версии.",
        ));
    }
    Ok(Some(Offer {
        manifest,
        raw,
        signature,
        date: release.published_at,
        notes: release
            .body
            .unwrap_or_default()
            .chars()
            .take(12000)
            .collect(),
        tag: release.tag_name,
    }))
}

pub fn offer(o: &Options, repair: bool, cache: &Path) -> Result<Option<Offer>> {
    if let Some(dir) = &o.package {
        if !paths::safe(dir, true)? {
            return Err(Failure::new("error", "Папка пакета отсутствует."));
        }
        let read = |name, max| {
            let p = dir.join(name);
            paths::safe(&p, false)?;
            read_limit(fs::File::open(p)?, max)
        };
        let raw = read(MANIFEST, 32768)?;
        let signature = read(SIGNATURE, 512)?;
        let manifest = verify(&raw, &signature, &o.current, repair)?;
        return Ok(Some(Offer {
            manifest,
            raw,
            signature,
            date: None,
            notes: String::new(),
            tag: String::new(),
        }));
    }
    remote(o, repair, cache)
}

pub fn matches(path: &Path, item: &FileEntry) -> Result<bool> {
    if !paths::safe(path, false)? {
        return Ok(false);
    }
    let mut file = fs::File::open(path)?;
    if file.metadata()?.len() != item.size {
        return Ok(false);
    }
    let mut hash = Sha256::new();
    let size = std::io::copy(&mut file, &mut hash)?;
    Ok(size == item.size && hex(&hash.finalize()) == item.sha256)
}

pub fn verify_local_package(o: &Options) -> Result<Version> {
    let dir = o
        .package
        .as_ref()
        .ok_or_else(|| Failure::new("error", "Укажите папку пакета."))?;
    let bundle = offer(o, true, dir)?.expect("local package");
    for item in &bundle.manifest.files {
        if !matches(&dir.join(&item.path), item)? {
            return Err(Failure::new(
                "invalid_signature",
                "SHA-256 файла не совпадает с манифестом.",
            ));
        }
    }
    Ok(bundle.manifest.version)
}

pub fn check(o: &Options) -> Value {
    let result = (|| {
        let cache = install::control(&o.root)?;
        let offer = offer(o, false, &cache)?;
        Ok::<_, Failure>(match offer {
            Some(offer) => {
                json!({"status":"update_available","latest_version":offer.manifest.version,
                "release_notes":offer.notes,"release_date":offer.date,
                "download_size":offer.manifest.files.iter().map(|x|x.size).sum::<u64>()})
            }
            None => json!({"status":"up_to_date"}),
        })
    })();
    let mut value = result.unwrap_or_else(|error| super::report(&error));
    value["current_version"] = json!(o.current);
    value["checked_at"] = json!(install::epoch());
    if let Ok(dir) = install::control(&o.root) {
        let _ = install::atomic_write(&dir.join("last-check.json"), value.to_string().as_bytes());
    }
    value
}

pub fn download(
    o: &Options,
    offer: &Offer,
    item: &FileEntry,
    dir: &Path,
    job: &install::Job,
    progress: &dyn Fn(Value),
) -> Result<PathBuf> {
    let ready = dir.join(format!("{}.verified", item.path));
    if matches(&ready, item)? {
        return Ok(ready);
    }
    let partial = dir.join(format!("{}.part", item.path));
    if paths::safe(&partial, false)?
        && (fs::metadata(&partial)?.len() >= item.size || o.package.is_some())
    {
        if matches(&partial, item)? {
            install::replace(&partial, &ready)?;
            return Ok(ready);
        }
        fs::remove_file(&partial)?;
    }
    for attempt in 0..3 {
        job.check_cancel()?;
        let start = Instant::now();
        let mut offset = if paths::safe(&partial, false)? {
            fs::metadata(&partial)?.len()
        } else {
            0
        };
        let source: Box<dyn Read> = if let Some(path) = &o.package {
            let path = path.join(&item.path);
            paths::safe(&path, false)?;
            Box::new(fs::File::open(path)?)
        } else {
            let client = client()?;
            let request = client.get(asset(&offer.tag, &item.path));
            let reply = if offset == 0 {
                request
            } else {
                request.header(header::RANGE, format!("bytes={offset}-"))
            }
            .send();
            let reply = match reply {
                Ok(result) => response(result)?,
                Err(_) if attempt < 2 => continue,
                Err(e) => return Err(network(e)),
            };
            if offset > 0 {
                if reply.status().as_u16() == 200 {
                    offset = 0;
                } else if reply.status().as_u16() != 206
                    || !reply.headers().get(header::CONTENT_RANGE).is_some_and(|h| {
                        h.to_str().is_ok_and(|v| {
                            v == format!("bytes {offset}-{}/{}", item.size - 1, item.size)
                        })
                    })
                {
                    return Err(Failure::new(
                        "error",
                        "Сервер вернул неверный диапазон загрузки.",
                    ));
                }
            }
            Box::new(reply)
        };
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(offset == 0)
            .append(offset > 0)
            .open(&partial)?;
        let mut source = source.take(item.size - offset + 1);
        let mut buffer = [0; 65536];
        let mut count = offset;
        let mut last = Instant::now();
        while let Ok(n) = source.read(&mut buffer) {
            if n == 0 {
                break;
            }
            job.check_cancel()?;
            count += n as u64;
            if count > item.size {
                return Err(Failure::new(
                    "invalid_signature",
                    "Размер файла не совпал с манифестом.",
                ));
            }
            file.write_all(&buffer[..n])?;
            if last.elapsed() > Duration::from_millis(140) || count == item.size {
                progress(
                    json!({"stage":"download","file":item.path,"bytes":count,"total":item.size,
                    "bytes_per_second":(count-offset) as f64/start.elapsed().as_secs_f64().max(0.01)}),
                );
                last = Instant::now();
            }
        }
        file.sync_all()?;
        drop(file);
        if count == item.size {
            if !matches(&partial, item)? {
                fs::remove_file(&partial)?;
                return Err(Failure::new(
                    "invalid_signature",
                    "Контрольная сумма файла не совпала.",
                ));
            }
            install::replace(&partial, &ready)?;
            return Ok(ready);
        }
    }
    Err(Failure::new(
        "offline",
        "Загрузка прервана. Проверенная часть пакета сохранена для повтора.",
    ))
}
