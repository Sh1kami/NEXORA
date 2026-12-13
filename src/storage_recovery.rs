use eframe::egui;
use std::path::PathBuf;

pub struct StorageRecovery {
    database: PathBuf,
    error: String,
    backups: Vec<PathBuf>,
    confirmed: bool,
    restored: bool,
    writable: bool,
}

impl StorageRecovery {
    pub fn new(database: PathBuf, error: String, writable: bool) -> Self {
        let backups = nexora::recovery_backups(&database);
        Self {
            database,
            error,
            backups,
            confirmed: false,
            restored: false,
            writable,
        }
    }

    fn recover(&mut self, backup: Option<PathBuf>) {
        self.confirmed = false;
        match nexora::recover_database(&self.database, backup.as_deref()) {
            Ok(saved) => {
                self.restored = true;
                self.error = format!(
                    "База готова. Предыдущая копия сохранена в {}",
                    saved.display()
                );
            }
            Err(error) => self.error = format!("Восстановление прервано. {error}"),
        }
    }
}

impl eframe::App for StorageRecovery {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Диагностика хранилища NEXORA");
            ui.label(&self.error);
            ui.label(self.database.display().to_string());
            if self.restored {
                if ui.button("Перезапустить NEXORA").clicked() {
                    let launched = std::env::current_exe().and_then(|exe| std::process::Command::new(exe).spawn());
                    match launched {
                        Ok(_) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                        Err(error) => self.error = format!("Не удалось запустить NEXORA. {error}"),
                    }
                }
                return;
            }
            ui.horizontal(|ui| {
                #[cfg(windows)]
                if ui.button("Открыть папку данных").clicked() {
                    if let Some(path) = self.database.parent() {
                        if let Err(error) = std::process::Command::new("explorer.exe").arg(path).spawn() {
                            self.error = error.to_string();
                        }
                    }
                }
                if ui.button("Обновить список копий").clicked() {
                    self.backups = nexora::recovery_backups(&self.database);
                }
            });
            if !self.writable {
                ui.label("Закройте другие экземпляры NEXORA и проверьте доступ к папке, затем перезапустите приложение.");
                return;
            }
            ui.separator();
            ui.checkbox(&mut self.confirmed, "Сохранить прежние файлы и заменить рабочую базу");
            let mut selected = None;
            ui.heading("Резервные копии");
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                if self.backups.is_empty() {
                    ui.label("В папке резервных копий нет файлов.");
                }
                for backup in &self.backups {
                    let label = backup.file_name().unwrap_or_default().to_string_lossy();
                    if ui.add_enabled(self.confirmed, egui::Button::new(label)).clicked() {
                        selected = Some(backup.clone());
                    }
                }
            });
            #[cfg(windows)]
            if ui.add_enabled(self.confirmed, egui::Button::new("Выбрать файл резервной копии…")).clicked() {
                selected = rfd::FileDialog::new().add_filter("SQLite", &["sqlite3", "db"]).pick_file();
            }
            if let Some(backup) = selected {
                self.recover(Some(backup));
            } else if ui.add_enabled(self.confirmed, egui::Button::new("Создать пустую базу")).clicked() {
                self.recover(None);
            }
        });
    }
}
