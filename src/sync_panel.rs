use eframe::egui;
use nexora::{cloud::CloudError, Ledger, SyncStatus};
use std::{
    fs::{File, OpenOptions},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};
use zeroize::{Zeroize, Zeroizing};

const REGULAR: Duration = Duration::from_secs(60);
const DEBOUNCE: Duration = Duration::from_secs(2);

enum Job {
    Sync,
    RotateKey,
    Check,
    Backup(PathBuf),
    Csv(PathBuf, String),
    Export(PathBuf),
    Restore(PathBuf, Zeroizing<String>),
}

enum Reply {
    Sync(SyncStatus),
    Diagnostic(&'static str),
    Exported(Zeroizing<String>),
    Restored(SyncStatus),
}

pub struct SyncPanel {
    path: Option<PathBuf>,
    endpoint: String,
    nickname: String,
    worker: Option<Receiver<Result<Reply, CloudError>>>,
    recovery_path: String,
    diagnostics_path: String,
    recovery_input: Zeroizing<String>,
    recovery_output: Option<Zeroizing<String>>,
    confirm_key_change: bool,
    next_sync: Instant,
    local_change: Instant,
    next_status: Instant,
    status: SyncStatus,
    failures: u32,
    activity: String,
}

impl Default for SyncPanel {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            path: None,
            endpoint: String::new(),
            nickname: String::new(),
            worker: None,
            recovery_path: String::new(),
            diagnostics_path: String::new(),
            recovery_input: Zeroizing::new(String::new()),
            recovery_output: None,
            confirm_key_change: false,
            next_sync: now,
            local_change: now,
            next_status: now,
            status: SyncStatus::default(),
            failures: 0,
            activity: "Локальный режим".into(),
        }
    }
}

impl SyncPanel {
    pub fn with_local_nickname(nickname: String) -> Self {
        Self {
            nickname,
            ..Self::default()
        }
    }

    pub fn activity(&self) -> &str {
        &self.activity
    }

    pub fn use_path(&mut self, path: PathBuf) {
        self.path = Some(path);
    }

    pub fn changed(&mut self) {
        self.local_change = Instant::now();
        self.next_status = self.local_change;
    }

    pub fn tick(&mut self, ctx: &egui::Context, ledger: &Ledger) -> bool {
        if self.path.is_none() {
            return false;
        }
        let now = Instant::now();
        let mut changed = false;
        if let Some(worker) = &self.worker {
            match worker.try_recv() {
                Ok(Ok(Reply::Sync(status))) => {
                    changed = status.refreshed;
                    self.status = status;
                    self.activity = if self.status.conflicts > 0 {
                        "Конфликт"
                    } else if self.status.pending > 0 {
                        "Очередь"
                    } else {
                        "Синхронизировано"
                    }
                    .into();
                    self.next_sync = now + REGULAR;
                    self.failures = 0;
                    self.worker = None;
                }
                Ok(Ok(Reply::Restored(status))) => {
                    self.status = status;
                    self.activity = "Профиль восстановлен".into();
                    self.next_sync = now;
                    self.failures = 0;
                    self.worker = None;
                    changed = true;
                }
                Ok(Ok(Reply::Diagnostic(message))) => {
                    self.activity = message.into();
                    self.worker = None;
                }
                Ok(Ok(Reply::Exported(code))) => {
                    self.recovery_output = Some(code);
                    self.activity = "Файл восстановления сохранён".into();
                    self.worker = None;
                }
                Ok(Err(error)) => {
                    self.activity = error.to_string();
                    self.failures = (self.failures + 1).min(5);
                    self.next_sync = now + Duration::from_secs(5 * (1 << self.failures));
                    self.worker = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.activity = "Поток синхронизации прерван".into();
                    self.next_sync = now + REGULAR;
                    self.worker = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if self.worker.is_some() {
            ctx.request_repaint_after(Duration::from_millis(200));
            return changed;
        }
        let Ok(Some(_)) = ledger.cloud_profile() else {
            return changed;
        };
        if now >= self.next_status {
            if let Ok(status) = ledger.sync_status() {
                self.status = status;
            }
            self.next_status = now + DEBOUNCE;
        }
        let ready = self.status.pending > self.status.blocked
            && now.duration_since(self.local_change) >= DEBOUNCE
            && self.failures == 0
            && self.activity != "Очередь";
        if now >= self.next_sync || ready {
            self.start();
        }
        ctx.request_repaint_after(DEBOUNCE.min(self.next_sync.saturating_duration_since(now)));
        changed
    }

    pub fn show(&mut self, ui: &mut egui::Ui, ledger: &mut Ledger, server: &str) -> bool {
        ui.heading("Профиль и облако");
        let Ok(profile) = ledger.cloud_profile() else {
            ui.label("Не удалось прочитать профиль");
            return false;
        };
        let registered = profile
            .as_ref()
            .is_some_and(|profile| profile.owner.is_some());
        let empty = profile.is_none();
        if let Some(profile) = profile {
            ui.strong(&profile.nickname);
            ui.label(&profile.endpoint);
            if profile.owner.is_none() {
                ui.label("Регистрация ожидает подтверждения сервера.");
            }
            if ui
                .add_enabled(self.worker.is_none(), egui::Button::new("Синхронизировать"))
                .clicked()
            {
                self.start();
            }
        } else {
            ui.add(egui::TextEdit::singleline(&mut self.nickname).hint_text("Ник"));
            if ui.button("Сохранить локальный ник").clicked() {
                let nick = self.nickname.trim();
                if !(3..=32).contains(&nick.chars().count())
                    || !nick
                        .chars()
                        .all(|ch| ch.is_alphanumeric() || matches!(ch, ' ' | '_' | '-'))
                {
                    self.activity = "Ник должен содержать от 3 до 32 букв, цифр, пробелов, дефисов или подчёркиваний.".into();
                } else {
                    self.activity = match ledger.set_local_setting("profile_nickname", nick) {
                        Ok(()) => "Локальный ник сохранён".into(),
                        Err(error) => error.to_string(),
                    };
                }
            }
            ui.add(
                egui::TextEdit::singleline(&mut self.endpoint)
                    .hint_text("HTTPS-адрес Apps Script /exec"),
            );
            ui.label("Адрес нужен для регистрации и синхронизации с облаком.");
            if ui
                .add_enabled(
                    !server.is_empty(),
                    egui::Button::new("Зарегистрировать и подключить"),
                )
                .clicked()
            {
                match ledger.stage_cloud_profile(&self.endpoint, &self.nickname, server) {
                    Ok(()) => self.start(),
                    Err(error) => self.activity = error.to_string(),
                }
            }
        }
        if registered || empty {
            ui.collapsing("Восстановление профиля", |ui| {
                let pending = ledger.cloud_key_change_pending().unwrap_or(true);
                ui.add(
                    egui::TextEdit::singleline(&mut self.recovery_path)
                        .hint_text("Путь к файлу .nexora-profile"),
                );
                let path = PathBuf::from(self.recovery_path.trim());
                let ready = self.worker.is_none() && path.is_absolute();
                if registered {
                    if ui
                        .add_enabled(
                            ready && !pending,
                            egui::Button::new("Создать защищённый файл"),
                        )
                        .clicked()
                    {
                        self.recovery_output = None;
                        self.start_job(Job::Export(path));
                    }
                    let mut conceal = false;
                    if let Some(code) = &self.recovery_output {
                        ui.label("Храните этот код отдельно от зашифрованного файла.");
                        ui.monospace(code.as_str());
                        if ui.button("Скопировать код").clicked() {
                            ui.ctx().copy_text(code.to_string());
                        }
                        conceal = ui.button("Скрыть код").clicked();
                    }
                    if conceal {
                        self.recovery_output = None;
                    }
                    if pending {
                        ui.label("Смена ключа будет завершена при синхронизации.");
                    } else {
                        ui.checkbox(
                            &mut self.confirm_key_change,
                            "Сменить ключ и отозвать прежние файлы восстановления",
                        );
                        if ui
                            .add_enabled(
                                self.confirm_key_change && self.worker.is_none(),
                                egui::Button::new("Подтвердить смену ключа"),
                            )
                            .clicked()
                        {
                            self.confirm_key_change = false;
                            self.recovery_output = None;
                            self.start_job(Job::RotateKey);
                        }
                    }
                } else {
                    ui.add(
                        egui::TextEdit::singleline(&mut *self.recovery_input)
                            .hint_text("Код восстановления")
                            .password(true)
                            .char_limit(32),
                    );
                    if ui
                        .add_enabled(
                            ready && !self.recovery_input.is_empty(),
                            egui::Button::new("Восстановить существующий профиль"),
                        )
                        .clicked()
                    {
                        let code = Zeroizing::new(self.recovery_input.to_string());
                        self.recovery_input.zeroize();
                        self.start_job(Job::Restore(path, code));
                    }
                }
            });
        }
        ui.collapsing(
            "Резервные копии и диагностика",
            |ui| {
                if ui
                    .add_enabled(
                        self.worker.is_none(),
                        egui::Button::new("Проверить целостность SQLite"),
                    )
                    .clicked()
                {
                    self.start_job(Job::Check);
                }
                ui.add(
                    egui::TextEdit::singleline(&mut self.diagnostics_path)
                        .hint_text("Полный путь нового файла"),
                );
                let path = PathBuf::from(self.diagnostics_path.trim());
                let ready = self.worker.is_none() && path.is_absolute();
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(ready, egui::Button::new("Создать копию базы"))
                        .clicked()
                    {
                        self.start_job(Job::Backup(path.clone()));
                    }
                    if ui
                        .add_enabled(
                            ready && !server.is_empty(),
                            egui::Button::new("Экспортировать CSV"),
                        )
                        .clicked()
                    {
                        self.start_job(Job::Csv(path, server.to_owned()));
                    }
                });
            },
        );
        ui.label(&self.activity);
        ui.label(format!(
            "Очередь · {}     Конфликты · {}",
            self.status.pending, self.status.conflicts
        ));
        let mut changed = false;
        if let Ok(rejected) = ledger.stock_sync_rejections() {
            if !rejected.is_empty() {
                ui.colored_label(
                    egui::Color32::from_rgb(245, 160, 176),
                    "Конфликт складского остатка",
                );
                ui.label("Не принятые облаком операции сняты с локального учёта. После синхронизации проверьте остаток и при необходимости оформите новую операцию на складе.");
                for (id, description, amount) in rejected {
                    ui.push_id(&id, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(format!(
                                "{description} · {}",
                                crate::dashboard::money(i128::from(amount))
                            ));
                            if ui
                                .add_enabled(
                                    self.worker.is_none(),
                                    egui::Button::new("Отметить обработанной"),
                                )
                                .clicked()
                            {
                                match ledger.dismiss_stock_sync_rejection(&id) {
                                    Ok(()) => changed = true,
                                    Err(error) => self.activity = error.to_string(),
                                }
                            }
                        });
                    });
                }
            }
        }
        if let Ok(conflicts) = ledger.cloud_conflicts() {
            for conflict in &conflicts {
                let mut resolve = None;
                ui.group(|ui| {
                    ui.label(format!(
                        "{} · {} · ревизия {}",
                        conflict.entity, conflict.id, conflict.revision
                    ));
                    ui.collapsing("Локальная версия", |ui| {
                        ui.monospace(&conflict.local);
                    });
                    ui.collapsing("Облачная версия", |ui| {
                        ui.monospace(&conflict.remote);
                    });
                    ui.add_enabled_ui(self.worker.is_none(), |ui| {
                        ui.horizontal(|ui| {
                            if ui.button("Оставить локальную версию").clicked()
                            {
                                resolve = Some(true);
                            }
                            if ui
                                .add_enabled(
                                    conflict.remote != "null",
                                    egui::Button::new("Принять облачную версию"),
                                )
                                .clicked()
                            {
                                resolve = Some(false);
                            }
                        });
                    });
                });
                if let Some(keep_local) = resolve {
                    match ledger.resolve_cloud_conflict(conflict, keep_local) {
                        Ok(()) => {
                            self.changed();
                            self.next_sync = Instant::now();
                            changed = true;
                        }
                        Err(error) => self.activity = error.to_string(),
                    }
                }
            }
        }
        changed
    }

    pub fn start(&mut self) {
        self.start_job(Job::Sync);
    }

    fn start_job(&mut self, job: Job) {
        if self.worker.is_some() {
            return;
        }
        let Some(path) = self.path.clone() else {
            return;
        };
        let (send, receive) = mpsc::channel();
        let result = thread::Builder::new()
            .name("nexora-sync".into())
            .spawn(move || {
                let result = (|| {
                    let _exclusive = lock(&path).map_err(|_| CloudError::Busy)?;
                    let mut ledger = Ledger::open(path)?;
                    match job {
                        Job::Sync => ledger.sync_once().map(Reply::Sync),
                        Job::RotateKey => {
                            ledger.rotate_cloud_key()?;
                            Ok(Reply::Diagnostic(
                                "Ключ обновлён. Создайте новый файл восстановления",
                            ))
                        }
                        Job::Check => {
                            ledger.check_integrity()?;
                            Ok(Reply::Diagnostic("Проверка SQLite прошла"))
                        }
                        Job::Backup(path) => {
                            ledger.backup_to(&path)?;
                            Ok(Reply::Diagnostic("Копия базы сохранена"))
                        }
                        Job::Csv(path, server) => {
                            ledger.export_history(&server, &path)?;
                            Ok(Reply::Diagnostic("История экспортирована"))
                        }
                        Job::Export(path) => ledger.save_cloud_recovery(&path).map(Reply::Exported),
                        Job::Restore(path, code) => {
                            ledger.restore_cloud_profile(&path, &code)?;
                            let mut status = ledger.sync_status()?;
                            status.refreshed = true;
                            Ok(Reply::Restored(status))
                        }
                    }
                })();
                let _ = send.send(result);
            });
        if result.is_ok() {
            self.worker = Some(receive);
            self.activity = "Синхронизация…".into();
        } else {
            self.next_sync = Instant::now() + REGULAR;
            self.activity = "Не удалось запустить синхронизацию".into();
        }
    }
}

fn lock(path: &Path) -> std::io::Result<File> {
    let mut options = OpenOptions::new();
    options.create(true).write(true).truncate(false);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(0);
    }
    options.open(path.with_extension("sync-lock"))
}
