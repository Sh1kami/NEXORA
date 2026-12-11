use eframe::egui;
use nexora::Ledger;
use serde::Deserialize;
use std::{
    io::Read,
    sync::mpsc::{self, Receiver, TryRecvError},
    time::Duration,
};

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    body: Option<String>,
    draft: bool,
    prerelease: bool,
}

struct Update {
    version: String,
    notes: String,
    link: String,
}

pub struct Updates {
    repository: String,
    receiver: Option<Receiver<Result<Option<Update>, &'static str>>>,
    latest: Option<Update>,
    status: String,
}

impl Updates {
    pub fn new(ledger: &Ledger) -> nexora::Result<Self> {
        Ok(Self {
            repository: ledger
                .local_setting("updates_repository")?
                .unwrap_or_else(|| "Sh1kami/NEXORA_2".into()),
            receiver: None,
            latest: None,
            status: String::new(),
        })
    }

    pub fn show(&mut self, ui: &mut egui::Ui, ledger: &Ledger) {
        if let Some(receiver) = &self.receiver {
            match receiver.try_recv() {
                Ok(Ok(update)) => {
                    self.latest = update;
                    self.status = if self.latest.is_some() {
                        "Доступна новая версия"
                    } else {
                        "Обновлений нет"
                    }
                    .into();
                    self.receiver = None;
                }
                Ok(Err(error)) => {
                    self.status = error.into();
                    self.receiver = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.status = "Проверка прервана".into();
                    self.receiver = None;
                }
                Err(TryRecvError::Empty) => {
                    ui.ctx().request_repaint_after(Duration::from_millis(200))
                }
            }
        }
        ui.collapsing("Обновления", |ui| {
            ui.label(format!("Версия {}", env!("CARGO_PKG_VERSION")));
            ui.add(
                egui::TextEdit::singleline(&mut self.repository).hint_text("Владелец/репозиторий"),
            );
            if ui
                .add_enabled(
                    self.receiver.is_none(),
                    egui::Button::new("Проверить GitHub Releases"),
                )
                .clicked()
            {
                let Some(repo) = repository(self.repository.trim()) else {
                    self.status = "Укажите репозиторий в формате владелец/репозиторий".into();
                    return;
                };
                if let Err(error) = ledger.set_local_setting("updates_repository", &repo) {
                    self.status = error.to_string();
                    return;
                }
                let (send, receive) = mpsc::channel();
                match std::thread::Builder::new()
                    .name("nexora-updates".into())
                    .spawn(move || {
                        let _ = send.send(check(&repo));
                    }) {
                    Ok(_) => {
                        self.receiver = Some(receive);
                        self.latest = None;
                        self.status = "Проверка…".into();
                    }
                    Err(_) => self.status = "Не удалось начать проверку".into(),
                }
            }
            ui.label(&self.status);
            if let Some(update) = &self.latest {
                ui.strong(&update.version);
                ui.label(&update.notes);
                ui.hyperlink_to("Открыть официальный релиз", &update.link);
            }
        });
    }
}

fn repository(value: &str) -> Option<String> {
    let value = value
        .strip_prefix("https://github.com/")
        .unwrap_or(value)
        .trim_end_matches('/');
    let (owner, name) = value.split_once('/')?;
    let valid = |part: &str| {
        !part.is_empty()
            && part.len() <= 100
            && part != "."
            && part != ".."
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    };
    (valid(owner) && valid(name)).then(|| format!("{owner}/{name}"))
}

fn version(value: &str) -> Option<[u64; 3]> {
    let value = value.strip_prefix('v').unwrap_or(value);
    let mut fields = value.split('.');
    let result = [
        fields.next()?.parse().ok()?,
        fields.next()?.parse().ok()?,
        fields.next()?.parse().ok()?,
    ];
    fields.next().is_none().then_some(result)
}

fn check(repo: &str) -> Result<Option<Update>, &'static str> {
    let client = reqwest::blocking::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(40))
        .user_agent("NEXORA release checker")
        .build()
        .map_err(|_| "GitHub недоступен")?;
    let response = client
        .get(format!(
            "https://api.github.com/repos/{repo}/releases/latest"
        ))
        .send()
        .map_err(|_| "GitHub недоступен")?;
    if response.status().as_u16() == 404 {
        return Ok(None);
    }
    if !response.status().is_success() {
        return Err("GitHub отклонил запрос");
    }
    let mut bytes = Vec::new();
    response
        .take(131_073)
        .read_to_end(&mut bytes)
        .map_err(|_| "Ответ GitHub не прочитан")?;
    if bytes.len() > 131_072 {
        return Err("Ответ GitHub слишком велик");
    }
    let release: Release =
        serde_json::from_slice(&bytes).map_err(|_| "Некорректный ответ GitHub")?;
    if release.draft || release.prerelease {
        return Ok(None);
    }
    let remote = version(&release.tag_name).ok_or("Версия релиза имеет неподдерживаемый формат")?;
    if remote <= version(env!("CARGO_PKG_VERSION")).ok_or("Версия клиента некорректна")?
    {
        return Ok(None);
    }
    Ok(Some(Update {
        link: format!(
            "https://github.com/{repo}/releases/tag/{}",
            release.tag_name
        ),
        version: release.tag_name,
        notes: release
            .body
            .unwrap_or_default()
            .chars()
            .take(2400)
            .collect(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_repository_path_and_compares_numeric_versions() {
        assert_eq!(
            repository("https://github.com/Sh1kami/NEXORA/").as_deref(),
            Some("Sh1kami/NEXORA")
        );
        assert!(repository("https://evil.invalid/owner/repo").is_none());
        assert!(repository("owner/..").is_none());
        assert!(version("v1.10.0") > version("v1.2.9"));
        assert!(version("v1.2.3-preview").is_none());
    }
}
