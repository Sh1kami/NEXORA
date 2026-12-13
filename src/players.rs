use eframe::egui::{self, Color32, RichText};
use nexora::{
    cloud::{CloudError, Directory, Privacy},
    Ledger,
};
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
    time::Duration,
};

const METRICS: [(&str, &str); 10] = [
    ("capital", "Капитал"),
    ("available", "Доступно"),
    ("earnings", "Чистый заработок"),
    ("expense", "Расходы"),
    ("farm", "Фарм"),
    ("hourly", "Заработок в час"),
    ("trade", "Прибыль перекупа"),
    ("goals", "Купленные цели"),
    ("achievements", "Достижения"),
    ("farmSeconds", "Время фарма"),
];

enum Reply {
    Directory(Directory),
    Privacy(Privacy),
    Photo(String, egui::ColorImage),
}

enum Request {
    Directory(Option<String>, String, String, usize),
    Privacy(Option<Privacy>),
    Photo(String, uuid::Uuid, String),
}

pub struct Players {
    path: Option<PathBuf>,
    server: String,
    period: &'static str,
    metric: &'static str,
    directory: Option<Directory>,
    directory_rank: bool,
    widget_cache: [Vec<String>; 2],
    offset: usize,
    options: Option<Privacy>,
    worker: Option<Receiver<Result<Reply, CloudError>>>,
    message: String,
    photo: Option<(String, egui::TextureHandle)>,
}

impl Default for Players {
    fn default() -> Self {
        Self {
            path: None,
            server: String::new(),
            period: "all",
            metric: "capital",
            directory: None,
            directory_rank: false,
            widget_cache: Default::default(),
            offset: 0,
            options: None,
            worker: None,
            message: String::new(),
            photo: None,
        }
    }
}

impl Players {
    pub fn widget_data(&self, ranking: bool) -> Vec<String> {
        let lines = &self.widget_cache[usize::from(ranking)];
        if lines.is_empty() {
            let section = if ranking {
                "Рейтинги"
            } else {
                "Игроки"
            };
            vec![format!("Загрузите данные в разделе «{section}».")]
        } else {
            lines.clone()
        }
    }

    pub fn use_database(&mut self, path: PathBuf) {
        self.path = Some(path);
    }

    pub fn show(&mut self, ui: &mut egui::Ui, ranking: bool) {
        self.poll(ui.ctx());
        let mut photo_request = None;
        super::components::title(
            ui,
            if ranking {
                "Рейтинги"
            } else {
                "Игроки"
            },
            28.0,
        );
        super::components::text(
            ui,
            "Данные внесены игроками вручную.",
            13.0,
            super::theme::MUTED,
        );
        ui.add_space(7.0);
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.server).hint_text("Все серверы"));
            if ranking {
                egui::ComboBox::from_label("Показатель")
                    .selected_text(label(self.metric))
                    .show_ui(ui, |ui| {
                        for (metric, title) in METRICS {
                            ui.selectable_value(&mut self.metric, metric, title);
                        }
                    });
                egui::ComboBox::from_label("Период")
                    .selected_text(period_label(self.period))
                    .show_ui(ui, |ui| {
                        for value in ["day", "week", "month", "all"] {
                            ui.selectable_value(&mut self.period, value, period_label(value));
                        }
                    });
            }
            if ui
                .add_enabled(self.worker.is_none(), egui::Button::new("Загрузить"))
                .clicked()
            {
                self.offset = 0;
                self.directory_rank = ranking;
                self.directory = None;
                self.start(Request::Directory(
                    ranking.then(|| self.metric.to_owned()),
                    self.server.trim().to_owned(),
                    self.period.to_owned(),
                    self.offset,
                ));
            }
        });
        if let Some(directory) = self
            .directory
            .as_ref()
            .filter(|_| self.directory_rank == ranking)
        {
            if directory.players.is_empty() {
                ui.label("По выбранным условиям игроков нет.");
            }
            for (index, player) in directory.players.iter().enumerate() {
                super::components::glass(ui, ui.available_width(), 82.0, false, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ranking {
                            ui.label((self.offset + index + 1).to_string());
                        }
                        let title = RichText::new(&player.nickname).strong();
                        ui.label(if player.current_user {
                            title.color(Color32::from_rgb(212, 196, 255))
                        } else {
                            title
                        });
                        ui.label(&player.server);
                    });
                    ui.horizontal_wrapped(|ui| {
                        for (key, value) in &player.stats {
                            ui.label(format!("{} {}", label(key), formatted(key, value)));
                        }
                    });
                    if let Some(work) = &player.last_work {
                        ui.label(format!("Последняя работа · {work}"));
                    }
                    if let Some(date) = player.last_sync {
                        ui.label(format!(
                            "Данные обновлены · {} UTC",
                            crate::analytics_panel::date_label(date)
                        ));
                    }
                    for goal in &player.goals {
                        ui.push_id(goal.id, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                if goal.main {
                                    ui.strong("Основная цель");
                                }
                                ui.label(&goal.title);
                                if let Some(percent) = goal.percent {
                                    ui.label(format!("{percent}%"));
                                }
                                if goal.photo
                                    && ui
                                        .add_enabled(
                                            self.worker.is_none(),
                                            egui::Button::new("Фото").small(),
                                        )
                                        .clicked()
                                {
                                    photo_request = Some(Request::Photo(
                                        player.nickname.clone(),
                                        goal.id,
                                        goal.title.clone(),
                                    ));
                                }
                            });
                        });
                    }
                });
            }
            let previous = self.offset > 0;
            let next = directory.more;
            let mut page = None;
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        previous && self.worker.is_none(),
                        egui::Button::new("Назад"),
                    )
                    .clicked()
                {
                    page = Some(self.offset.saturating_sub(50));
                }
                if ui
                    .add_enabled(next && self.worker.is_none(), egui::Button::new("Далее"))
                    .clicked()
                {
                    page = Some(self.offset + 50);
                }
            });
            if let Some(page) = page {
                self.offset = page;
                self.directory = None;
                self.start(Request::Directory(
                    ranking.then(|| self.metric.to_owned()),
                    self.server.trim().to_owned(),
                    self.period.to_owned(),
                    page,
                ));
            }
        }
        if let Some(request) = photo_request {
            self.start(request);
        }
        if let Some((title, texture)) = &self.photo {
            let mut open = true;
            egui::Window::new(title)
                .id(egui::Id::new("public-goal-photo"))
                .open(&mut open)
                .show(ui.ctx(), |ui| {
                    ui.image((texture.id(), texture.size_vec2()));
                });
            if !open {
                self.photo = None;
            }
        }
        ui.label(&self.message);
    }

    pub fn privacy(&mut self, ui: &mut egui::Ui) {
        self.poll(ui.ctx());
        ui.collapsing(
            "Видимость публичных показателей",
            |ui| {
                if ui
                    .add_enabled(
                        self.worker.is_none(),
                        egui::Button::new("Получить настройки"),
                    )
                    .clicked()
                {
                    self.start(Request::Privacy(None));
                }
                if let Some(options) = &mut self.options {
                    for (metric, title) in METRICS {
                        ui.checkbox(options.entry(metric.into()).or_insert(false), title);
                    }
                    for (key, title) in [
                        ("lastWork", "Последняя работа"),
                        ("lastSync", "Дата обновления данных"),
                        ("goalProgress", "Процент публичных целей"),
                    ] {
                        ui.checkbox(options.entry(key.into()).or_insert(false), title);
                    }
                    if ui
                        .add_enabled(
                            self.worker.is_none(),
                            egui::Button::new("Сохранить видимость"),
                        )
                        .clicked()
                    {
                        let options = options.clone();
                        self.start(Request::Privacy(Some(options)));
                    }
                }
                ui.label(&self.message);
            },
        );
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let Some(worker) = &self.worker else {
            return;
        };
        match worker.try_recv() {
            Ok(Ok(Reply::Directory(result))) => {
                let ranking = self.directory_rank;
                let lines = &mut self.widget_cache[usize::from(ranking)];
                *lines = result
                    .players
                    .iter()
                    .take(10)
                    .enumerate()
                    .map(|(index, player)| {
                        let name = format!("{} · {}", player.nickname, player.server);
                        if ranking {
                            let metric = player
                                .stats
                                .get(self.metric)
                                .map(|value| formatted(self.metric, value))
                                .unwrap_or_default();
                            format!("{}. {name} · {metric}", self.offset + index + 1)
                        } else {
                            name
                        }
                    })
                    .collect();
                if lines.is_empty() {
                    lines.push("По выбранным условиям игроков нет.".into());
                }
                self.directory = Some(result);
                self.message.clear();
            }
            Ok(Ok(Reply::Privacy(result))) => {
                self.options = Some(result);
                self.message = "Настройки получены".into();
            }
            Ok(Ok(Reply::Photo(title, pixels))) => {
                self.photo = Some((
                    title,
                    ctx.load_texture("public-goal", pixels, egui::TextureOptions::LINEAR),
                ));
                self.message.clear();
            }
            Ok(Err(CloudError::Rejected)) => {
                self.message = "Обновите развёртывание Apps Script для каталога и рейтингов.".into()
            }
            Ok(Err(error)) => self.message = error.to_string(),
            Err(TryRecvError::Disconnected) => self.message = "Запрос прервался".into(),
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(200));
                return;
            }
        }
        self.worker = None;
    }

    fn start(&mut self, request: Request) {
        let Some(path) = self.path.clone() else {
            return;
        };
        if self.worker.is_some() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        match std::thread::Builder::new()
            .name("nexora-players".into())
            .spawn(move || {
                let result = Ledger::open(path)
                    .map_err(CloudError::from)
                    .and_then(|ledger| match request {
                        Request::Directory(rank, server, period, offset) => ledger
                            .public_directory(rank.as_deref(), &server, &period, offset)
                            .map(Reply::Directory),
                        Request::Privacy(options) => {
                            ledger.public_privacy(options).map(Reply::Privacy)
                        }
                        Request::Photo(player, goal, title) => {
                            let bytes = ledger.public_goal_image(&player, goal)?;
                            let rgba = nexora::photos::decode(&bytes)?
                                .thumbnail(680, 500)
                                .into_rgba8();
                            let size = [rgba.width() as usize, rgba.height() as usize];
                            Ok(Reply::Photo(
                                title,
                                egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()),
                            ))
                        }
                    });
                let _ = sender.send(result);
            }) {
            Ok(_) => {
                self.worker = Some(receiver);
                self.message = "Запрос к облаку…".into();
            }
            Err(_) => self.message = "Не удалось запустить запрос".into(),
        }
    }
}

fn label(key: &str) -> &str {
    METRICS
        .iter()
        .find(|(metric, _)| *metric == key)
        .map(|(_, title)| *title)
        .unwrap_or(key)
}

fn period_label(period: &str) -> &str {
    match period {
        "day" => "День",
        "week" => "7 дней",
        "month" => "30 дней",
        _ => "Всё время",
    }
}

fn formatted(key: &str, value: &str) -> String {
    let Ok(value) = value.parse::<i128>() else {
        return "—".into();
    };
    match key {
        "goals" | "achievements" => value.to_string(),
        "farmSeconds" => format!("{} ч {} мин", value / 3600, value / 60 % 60),
        _ => crate::dashboard::money(value),
    }
}
