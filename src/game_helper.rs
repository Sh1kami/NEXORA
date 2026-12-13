use super::{components as design, dashboard, theme, App, Mode, Page};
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
    pub settings_open: bool,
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
            settings_open: false,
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
        if design::action(ui, "Настройки игрового помощника", false, 228.0).clicked()
        {
            self.game.settings_open = true;
        }
    }

    fn game_settings_body(&mut self, ui: &mut egui::Ui) {
        design::title(ui, "Игровой помощник", 24.0);
        ui.label(if self.game.running {
            "Игровой клиент обнаружен"
        } else {
            "Игровой клиент не запущен"
        });
        let mut processes = self.game.processes.clone();
        let changed = ui
            .add(egui::TextEdit::singleline(&mut processes).hint_text("Имена EXE через запятую"))
            .changed();
        let mut shortcut = self.game.shortcut.clone();
        let changed_key = ui
            .horizontal(|ui| {
                ui.label("Горячая клавиша Alt +");
                ui.add(
                    egui::TextEdit::singleline(&mut shortcut)
                        .char_limit(1)
                        .desired_width(32.0),
                )
                .changed()
            })
            .inner;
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
            self.game
                .worker
                .as_ref()
                .unwrap()
                .reconfigure(self.game.options());
        }
        if self.game.hotkey_error {
            ui.label("Windows не зарегистрировала эту комбинацию. Выберите другую букву.");
        }
        if design::toggle(
            ui,
            "Показывать виджеты при запуске игры",
            &mut self.game.widgets,
        )
        .changed()
        {
            if let Err(error) = self
                .ledger
                .set_local_setting("game_widgets", if self.game.widgets { "1" } else { "0" })
            {
                self.game.widgets = !self.game.widgets;
                self.status = error.to_string();
            }
        }
        if design::toggle(
            ui,
            "Уведомлять о запуске и выходе из игры",
            &mut self.game.notices,
        )
        .changed()
        {
            if let Err(error) = self
                .ledger
                .set_local_setting("game_notices", if self.game.notices { "1" } else { "0" })
            {
                self.game.notices = !self.game.notices;
                self.status = error.to_string();
            }
        }
        if ui.button("Быстрое меню").clicked() {
            self.game.toggle_quick();
        }
        ui.label("В оконном и безрамочном режимах Windows показывает меню поверх игры. Для эксклюзивного полноэкранного режима переключитесь в окно или откройте NEXORA через трей.");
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
        if self.game.settings_open && !self.tray_hidden {
            let response = egui::Modal::new(egui::Id::new("game_settings"))
                .frame(design::dialog_frame())
                .show(root, |ui| {
                    ui.set_width((root.screen_rect().width().min(620.0) - 48.0).max(240.0));
                    egui::ScrollArea::vertical()
                        .max_height((root.screen_rect().height() - 110.0).max(110.0))
                        .show(ui, |ui| {
                            self.game_settings_body(ui);
                            self.tray_option(ui);
                            let done = design::action(ui, "Готово", true, 125.0).clicked();
                            ui.add_space(5.0);
                            done
                        })
                        .inner
                });
            if response.inner || response.should_close() {
                self.game.settings_open = false;
            }
        }
        if self.game.quick {
            let mut action = None;
            let mut cancel = false;
            let viewport = egui::ViewportBuilder::default()
                .with_title("NEXORA · Быстрое меню")
                .with_inner_size(if self.game.submit.is_some() {
                    [420.0, 330.0]
                } else {
                    [460.0, 390.0]
                })
                .with_decorations(false)
                .with_transparent(true)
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
                    let size = if self.game.submit.is_some() {
                        egui::vec2(420.0, 330.0)
                    } else {
                        egui::vec2(460.0, 390.0)
                    };
                    if ctx.input(|input| {
                        input
                            .viewport()
                            .inner_rect
                            .is_some_and(|rect| (rect.size() - size).length() > 1.0)
                    }) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
                    }
                    if self.game.open_focus {
                        self.game.open_focus = false;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    }
                    egui::CentralPanel::default()
                        .frame(overlay_frame())
                        .show(ctx, |ui| {
                            ui.horizontal(|ui| {
                                design::text(ui, "NEXORA", 15.0, theme::ACCENT);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        cancel |= design::window_button(
                                            ui,
                                            design::Icon::Close,
                                            "Закрыть",
                                        )
                                        .clicked();
                                    },
                                );
                            });
                            if let Some(mode) = self.game.submit {
                                design::title(
                                    ui,
                                    if mode == Mode::Expense {
                                        "Быстрый расход"
                                    } else {
                                        "Быстрый доход"
                                    },
                                    23.0,
                                );
                            }
                            let available: i128 = self
                                .accounts
                                .iter()
                                .filter(|account| account.available)
                                .map(|account| i128::from(account.balance))
                                .sum();
                            if self.game.submit.is_none() {
                                design::text(ui, "Доступно", 13.0, theme::MUTED);
                                design::title(ui, &dashboard::money(available), 29.0);
                                ui.add_space(10.0);
                            }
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
                                        .hint_text("Сумма, $")
                                        .font(egui::FontId::proportional(23.0))
                                        .desired_width(ui.available_width()),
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
                                if design::action(
                                    ui,
                                    "Записать операцию",
                                    true,
                                    ui.available_width(),
                                )
                                .clicked()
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
                                let actions = [
                                    ("Доход", Page::Home, Some(Mode::Income), None),
                                    ("Расход", Page::Home, Some(Mode::Expense), None),
                                    ("Сверка", Page::Home, Some(Mode::Reconciliation), None),
                                    (
                                        "Покупка",
                                        Page::Trades,
                                        None,
                                        Some(super::TradeMode::Purchase),
                                    ),
                                    ("Продажа", Page::Trades, None, Some(super::TradeMode::Sale)),
                                    ("Фарм", Page::Farm, None, None),
                                ];
                                for (index, row) in actions.chunks(2).enumerate() {
                                    ui.horizontal(|ui| {
                                        let width = (ui.available_width()
                                            - ui.spacing().item_spacing.x)
                                            * 0.5;
                                        for (label, page, mode, trade) in row {
                                            let direct =
                                                matches!(mode, Some(Mode::Income | Mode::Expense));
                                            if ui
                                                .add_enabled_ui(
                                                    !direct || !self.source.is_empty(),
                                                    |ui| {
                                                        design::action(
                                                            ui,
                                                            *label,
                                                            index == 0
                                                                && *mode == Some(Mode::Income),
                                                            width,
                                                        )
                                                    },
                                                )
                                                .inner
                                                .clicked()
                                            {
                                                if direct {
                                                    self.game.submit = *mode;
                                                    self.game.operation = Uuid::new_v4();
                                                    self.game.amount.clear();
                                                    self.game.status.clear();
                                                } else {
                                                    action = Some((*page, *mode, *trade));
                                                }
                                            }
                                        }
                                    });
                                }
                                ui.add_space(14.0);
                                if ui.link("Открыть приложение →").clicked() {
                                    action = Some((self.page, None, None));
                                }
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
                    self.stock_panel
                        .open(trade == super::TradeMode::Sale, None, &self.source);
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
                    .with_inner_size([420.0, 174.0])
                    .with_decorations(false)
                    .with_transparent(true)
                    .with_active(false)
                    .with_taskbar(false)
                    .with_always_on_top();
                root.show_viewport_immediate(
                    egui::ViewportId::from_hash_of(EVENT_WINDOW),
                    viewport,
                    |ctx, _| {
                        dismiss = ctx.input(|input| input.viewport().close_requested());
                        egui::CentralPanel::default()
                            .frame(overlay_frame())
                            .show(ctx, |ui| {
                                design::text(ui, "NEXORA · Игровой помощник", 13.0, theme::ACCENT);
                                design::title(
                                    ui,
                                    if self.game.running {
                                        "GTA запущена"
                                    } else {
                                        "GTA закрыта"
                                    },
                                    21.0,
                                );
                                design::text(ui, notice, 13.0, theme::MUTED);
                                ui.horizontal_wrapped(|ui| {
                                    if self.game.running
                                        && design::action(ui, "Открыть фарм", true, 146.0).clicked()
                                    {
                                        self.page = Page::Farm;
                                        root.send_viewport_cmd_to(
                                            egui::ViewportId::ROOT,
                                            egui::ViewportCommand::Visible(true),
                                        );
                                        root.send_viewport_cmd_to(
                                            egui::ViewportId::ROOT,
                                            egui::ViewportCommand::Focus,
                                        );
                                        self.tray_hidden = false;
                                        dismiss = true;
                                    }
                                    dismiss |= design::action(ui, "Позже", false, 115.0).clicked();
                                });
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

fn overlay_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(egui::Color32::from_rgba_unmultiplied(29, 33, 48, 250))
        .corner_radius(24)
        .inner_margin(20)
        .stroke(egui::Stroke::new(1.0_f32, design::GLASS_BORDER))
}
