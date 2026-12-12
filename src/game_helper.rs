use super::{dashboard, App, Mode, Page};
use eframe::egui;
use nexora::{Entry, FarmState, Kind};
use std::time::{Duration, Instant};
use uuid::Uuid;

const QUICK_WINDOW: &str = "nexora_game_quick_menu";
const EVENT_WINDOW: &str = "nexora_game_notice";

pub struct Helper {
    pub worker: Option<super::game_monitor::Worker>,
    pub processes: String,
    pub shortcut: String,
    pub widgets: bool,
    pub notices: bool,
    pub running: bool,
    pub previous_widgets: Option<bool>,
    pub hotkey_error: bool,
    pub quick: bool,
    pub open_focus: bool,
    notice: Option<(String, Instant)>,
    submit: Option<Mode>,
    category: String,
    amount: String,
    status: String,
    operation: Uuid,
}

impl Helper {
    pub fn load(ledger: &nexora::Ledger) -> nexora::Result<Self> {
        Ok(Self {
            worker: None,
            processes: ledger
                .local_setting("game_processes")?
                .unwrap_or_else(|| super::game_monitor::GAME_PROCESSES.into()),
            shortcut: ledger
                .local_setting("game_hotkey")?
                .unwrap_or_else(|| "N".into()),
            widgets: ledger.local_setting("game_widgets")?.as_deref() == Some("1"),
            notices: ledger.local_setting("game_notices")?.as_deref() != Some("0"),
            running: false,
            previous_widgets: None,
            hotkey_error: false,
            quick: false,
            open_focus: false,
            notice: None,
            submit: None,
            category: String::new(),
            amount: String::new(),
            status: String::new(),
            operation: Uuid::new_v4(),
        })
    }

    pub fn options(&self) -> super::game_monitor::Options {
        super::game_monitor::Options {
            names: super::game_monitor::process_names(&self.processes),
            hotkey: self.shortcut.as_bytes().first().copied(),
        }
    }

    pub fn toggle_quick(&mut self) {
        self.quick = !self.quick;
        self.open_focus = self.quick;
        self.submit = None;
        self.amount.clear();
        self.status.clear();
        self.operation = Uuid::new_v4();
    }

    pub fn notify(&mut self, message: String) {
        if self.notices {
            self.notice = Some((message, Instant::now() + Duration::from_secs(8)));
        }
    }
}

impl App {
    pub fn game_settings(&mut self, ui: &mut egui::Ui) {
        ui.collapsing("Игровой помощник Windows", |ui| {
            ui.label(if self.game.running { "Игровой клиент обнаружен" } else { "Игровой клиент не запущен" });
            let mut processes = self.game.processes.clone();
            let changed = ui.add(egui::TextEdit::singleline(&mut processes)
                .hint_text("Имена EXE через запятую")).changed();
            let mut shortcut = self.game.shortcut.clone();
            let changed_key = ui.horizontal(|ui| {
                ui.label("Горячая клавиша Alt +");
                ui.add(egui::TextEdit::singleline(&mut shortcut).char_limit(1).desired_width(32.0))
                    .changed()
            }).inner;
            shortcut.make_ascii_uppercase();
            if changed_key && shortcut.bytes().all(|key| key.is_ascii_uppercase()) {
                if let Err(error) = self.ledger.set_local_setting("game_hotkey", &shortcut) {
                    self.status = error.to_string();
                } else {
                    self.game.shortcut = shortcut;
                    self.game.hotkey_error = false;
                }
            }
            if changed && processes.len() <= 4096 {
                if let Err(error) = self.ledger.set_local_setting("game_processes", &processes) {
                    self.status = error.to_string();
                } else {
                    self.game.processes = processes;
                }
            }
            if (changed || changed_key) && self.game.worker.is_some() {
                self.game.worker.as_ref().unwrap().reconfigure(self.game.options());
            }
            if self.game.hotkey_error {
                ui.label("Windows не зарегистрировала эту комбинацию. Выберите другую букву.");
            }
            if ui.checkbox(&mut self.game.widgets, "Показывать выбранные виджеты при запуске игры").changed() {
                if let Err(error) = self.ledger.set_local_setting("game_widgets", if self.game.widgets { "1" } else { "0" }) {
                    self.game.widgets = !self.game.widgets;
                    self.status = error.to_string();
                }
            }
            if ui.checkbox(&mut self.game.notices, "Уведомлять о запуске и выходе из игры").changed() {
                if let Err(error) = self.ledger.set_local_setting("game_notices", if self.game.notices { "1" } else { "0" }) {
                    self.game.notices = !self.game.notices;
                    self.status = error.to_string();
                }
            }
            if ui.button("Быстрое меню").clicked() {
                self.game.toggle_quick();
            }
            ui.label("В оконном и безрамочном режимах Windows показывает меню поверх игры. Для эксклюзивного полноэкранного режима переключитесь в окно или откройте NEXORA через трей.");
        });
    }

    pub fn handle_game_events(&mut self) {
        use super::game_monitor::Event;
        let events = self
            .game
            .worker
            .as_ref()
            .map(|worker| worker.events())
            .unwrap_or_default();
        for event in events {
            match event {
                Event::Game(running) => {
                    self.game.running = running;
                    if running {
                        if self.game.widgets {
                            self.game.previous_widgets = Some(self.widgets_visible);
                            self.widgets_visible = true;
                        }
                        self.game.notify(
                            "Игра запущена. Начните сессию через быстрое меню или раздел «Фарм»."
                                .into(),
                        );
                    } else {
                        if let Some(previous) = self.game.previous_widgets.take() {
                            self.widgets_visible = previous;
                        }
                        self.save_farm_checkpoints(super::unix_time());
                        self.sync_panel.start();
                        let active = self.farm.iter().any(|farm| {
                            farm.state == FarmState::Running || farm.state == FarmState::Paused
                        });
                        self.game.notify(if active {
                            "Игра закрыта. Завершите сессию фарма и при необходимости сверьте баланс.".into()
                        } else { "Игра закрыта. При необходимости сверьте баланс.".into() });
                    }
                }
                Event::QuickMenu => self.game.toggle_quick(),
                Event::HotkeyUnavailable => self.game.hotkey_error = true,
            }
        }
    }

    pub fn show_game_windows(&mut self, root: &egui::Context) {
        if self.game.quick {
            let mut action = None;
            let mut cancel = false;
            let viewport = egui::ViewportBuilder::default()
                .with_title("NEXORA · Быстрое меню")
                .with_inner_size([405.0, 265.0])
                .with_resizable(false)
                .with_taskbar(false)
                .with_always_on_top();
            root.show_viewport_immediate(
                egui::ViewportId::from_hash_of(QUICK_WINDOW),
                viewport,
                |ctx, _| {
                    cancel = ctx.input(|input| {
                        input.viewport().close_requested() || input.key_pressed(egui::Key::Escape)
                    });
                    if self.game.open_focus {
                        self.game.open_focus = false;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    }
                    egui::CentralPanel::default().show(ctx, |ui| {
                        super::theme::background(ui);
                        let available: i128 = self
                            .accounts
                            .iter()
                            .filter(|account| account.available)
                            .map(|account| i128::from(account.balance))
                            .sum();
                        ui.heading(dashboard::money(available));
                        if let Some(mode) = self.game.submit {
                            ui.label(
                                self.accounts
                                    .iter()
                                    .find(|account| account.id == self.source)
                                    .map_or("Создайте счёт в NEXORA", |account| {
                                        &account.name
                                    }),
                            );
                            let amount = ui.add(
                                egui::TextEdit::singleline(&mut self.game.amount)
                                    .hint_text("Сумма"),
                            );
                            if self.game.amount.is_empty()
                                && !ctx.memory(|memory| memory.focused().is_some())
                            {
                                amount.request_focus();
                            }
                            ui.add(
                                egui::TextEdit::singleline(&mut self.game.category)
                                    .hint_text("Категория"),
                            );
                            let mut categories = self
                                .history
                                .iter()
                                .filter(|row| {
                                    row.kind == if mode == Mode::Income { 2 } else { 3 }
                                        && !row.category.is_empty()
                                })
                                .map(|row| row.category.as_str())
                                .collect::<Vec<_>>();
                            categories.sort_unstable();
                            categories.dedup();
                            ui.horizontal_wrapped(|ui| {
                                for category in categories.into_iter().take(6) {
                                    if ui.small_button(category).clicked() {
                                        self.game.category = category.to_owned();
                                    }
                                }
                            });
                            if ui.button("Подтвердить").clicked()
                                || ctx.input_mut(|input| {
                                    input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                                })
                            {
                                self.post_quick_operation(mode);
                            }
                            if ui.button("Назад").clicked() {
                                self.game.submit = None;
                            }
                        } else {
                            ui.horizontal_wrapped(|ui| {
                                for (mode, label) in
                                    [(Mode::Income, "Доход"), (Mode::Expense, "Расход")]
                                {
                                    if ui
                                        .add_enabled(
                                            !self.source.is_empty(),
                                            egui::Button::new(label),
                                        )
                                        .clicked()
                                    {
                                        self.game.submit = Some(mode);
                                        self.game.operation = Uuid::new_v4();
                                        self.game.amount.clear();
                                        self.game.status.clear();
                                    }
                                }
                                for (label, page, mode, trade) in [
                                    ("Сверка", Page::Home, Some(Mode::Reconciliation), None),
                                    (
                                        "Покупка",
                                        Page::Trades,
                                        None,
                                        Some(super::TradeMode::Purchase),
                                    ),
                                    ("Продажа", Page::Trades, None, Some(super::TradeMode::Sale)),
                                    ("Фарм", Page::Farm, None, None),
                                    ("Открыть NEXORA", self.page, None, None),
                                ] {
                                    if ui.button(label).clicked() {
                                        action = Some((page, mode, trade));
                                    }
                                }
                            });
                        }
                        ui.label(&self.game.status);
                    });
                },
            );
            if let Some((page, mode, trade)) = action {
                self.page = page;
                if let Some(mode) = mode {
                    self.mode = mode;
                    self.quick_entry = true;
                }
                if let Some(trade) = trade {
                    self.trade_mode = trade;
                }
                self.show_root(root, true);
                cancel = true;
            }
            self.game.quick = !cancel;
        }
        if let Some((notice, expires)) = &self.game.notice {
            let mut dismiss = !self.game.notices;
            if let Some(remaining) = expires
                .checked_duration_since(Instant::now())
                .filter(|_| !dismiss)
            {
                root.request_repaint_after(remaining);
                let viewport = egui::ViewportBuilder::default()
                    .with_title("NEXORA · Игровой помощник")
                    .with_inner_size([350.0, 120.0])
                    .with_active(false)
                    .with_taskbar(false)
                    .with_always_on_top();
                root.show_viewport_immediate(
                    egui::ViewportId::from_hash_of(EVENT_WINDOW),
                    viewport,
                    |ctx, _| {
                        dismiss = ctx.input(|input| input.viewport().close_requested());
                        egui::CentralPanel::default().show(ctx, |ui| {
                            super::theme::background(ui);
                            ui.label(notice);
                            dismiss |= ui.small_button("Закрыть").clicked();
                        });
                    },
                );
            } else {
                dismiss = true;
            }
            if dismiss {
                self.game.notice = None;
            }
        }
    }

    fn post_quick_operation(&mut self, mode: Mode) {
        let Some(amount) = self
            .game
            .amount
            .trim()
            .parse::<i64>()
            .ok()
            .filter(|amount| *amount > 0)
        else {
            self.game.status = "Введите целую положительную сумму".into();
            return;
        };
        let account = Some(self.source.as_str());
        let income = mode == Mode::Income;
        let entry = Entry {
            id: self.game.operation,
            server: &self.active_server,
            amount,
            kind: if income { Kind::Income } else { Kind::Expense },
            debit: if income { None } else { account },
            credit: if income { account } else { None },
            date: super::unix_time(),
            category: self.game.category.trim(),
            comment: "",
        };
        let mut active = self
            .farm
            .iter()
            .filter(|farm| farm.state == FarmState::Running);
        let farm = active.next().filter(|_| active.next().is_none());
        let result = if let Some(farm) = farm {
            self.ledger.post_farm_entry(&farm.id, &entry)
        } else {
            self.ledger.post(&entry)
        };
        match result {
            Ok(_) => {
                self.game.submit = None;
                self.game.status = "Операция сохранена".into();
                self.reload();
            }
            Err(error) => {
                self.game.status = error.to_string();
            }
        }
    }
}
