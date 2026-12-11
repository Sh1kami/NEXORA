#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use eframe::egui::{self, Color32, RichText};
use nexora::{Account, Day, Entry, FarmSession, FarmState, Goal, HistoryRow, Kind, Ledger, Trade};
use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

mod dashboard;
mod deposit_panel;
mod photo_panel;
mod players;
mod reconcile_panel;
mod sync_panel;
#[cfg(windows)]
mod tray;
mod updates;
mod widgets;
use widgets::WidgetWindow;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Income,
    Expense,
    Transfer,
    Opening,
    Reconciliation,
}

impl Mode {
    const OPTIONS: [Self; 5] = [
        Self::Income,
        Self::Expense,
        Self::Transfer,
        Self::Opening,
        Self::Reconciliation,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Income => "Доход",
            Self::Expense => "Расход",
            Self::Transfer => "Перевод",
            Self::Opening => "Начальный баланс",
            Self::Reconciliation => "Сверка",
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum TradeMode {
    Purchase,
    Sale,
    Expense,
    ExistingExpense,
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Home,
    Accounts,
    History,
    Goals,
    Trades,
    Farm,
    Widgets,
    Achievements,
    Players,
    Rankings,
    Settings,
}

impl Page {
    const ALL: [(Self, &'static str); 11] = [
        (Self::Home, "Главная"),
        (Self::Accounts, "Счета"),
        (Self::History, "История"),
        (Self::Goals, "Цели"),
        (Self::Trades, "Перекуп"),
        (Self::Farm, "Фарм"),
        (Self::Achievements, "Достижения"),
        (Self::Players, "Игроки"),
        (Self::Rankings, "Рейтинги"),
        (Self::Widgets, "Виджеты"),
        (Self::Settings, "Настройки"),
    ];
}

struct TradeForm {
    id: String,
    title: String,
    purchase: String,
    sale: Option<String>,
    removed: bool,
    version: i64,
    preview: Option<Vec<nexora::BalanceImpact>>,
}

impl TradeForm {
    fn edit(&self) -> Option<nexora::TradeEdit<'_>> {
        let sale = match &self.sale {
            Some(value) => Some(value.trim().parse().ok()?),
            None => None,
        };
        Some(nexora::TradeEdit {
            title: &self.title,
            purchase: self.purchase.trim().parse().ok()?,
            sale,
            removed: self.removed,
            version: self.version,
        })
    }
}

struct GoalForm {
    id: String,
    name: String,
    price: String,
    description: String,
    category: String,
    priority: u8,
    desired: String,
    main: bool,
}

struct RevisionForm {
    id: Uuid,
    version: i64,
    amount: String,
    category: String,
    comment: String,
    confirmed: bool,
}

struct App {
    ledger: Ledger,
    page: Page,
    timeline: Vec<Day>,
    goal_history: Vec<Day>,
    period: i64,
    achievements: Vec<nexora::Achievement>,
    revision: Option<RevisionForm>,
    history_search: String,
    deposit_panel: deposit_panel::DepositsPanel,
    reconcile_panel: reconcile_panel::ReconcilePanel,
    sync_panel: sync_panel::SyncPanel,
    players: players::Players,
    photos: photo_panel::PhotoPanel,
    updates: updates::Updates,
    ui_zoom: f32,
    compact: bool,
    server: String,
    active_server: String,
    accounts: Vec<Account>,
    history: Vec<HistoryRow>,
    goals: Vec<Goal>,
    farm: Vec<FarmSession>,
    farm_title: String,
    selected_farm: String,
    finishing_farm: Option<String>,
    actual_farm_balance: String,
    farm_sample_time: i64,
    trades: Vec<Trade>,
    trade_title: String,
    trade_amount: String,
    selected_trade: String,
    trade_mode: TradeMode,
    trade_form: Option<TradeForm>,
    trade_filter: usize,
    trade_search: String,
    trade_existing: Option<Uuid>,
    goal_name: String,
    goal_price: String,
    goal_form: Option<GoalForm>,
    goal_archive: bool,
    linked_expense: Option<Uuid>,
    selected_goal: Option<String>,
    actual_price: String,
    account_name: String,
    available: bool,
    source: String,
    target: String,
    amount: String,
    category: String,
    comment: String,
    mode: Mode,
    status: String,
    widgets: [WidgetWindow; 4],
    widgets_visible: bool,
    saved_widget_layout: String,
    candidate_widget_layout: String,
    widget_layout_changed: std::time::Instant,
    #[cfg(windows)]
    tray: Option<tray::Tray>,
    #[cfg(windows)]
    close_to_tray: bool,
    #[cfg(windows)]
    tray_hidden: bool,
    #[cfg(windows)]
    quit_requested: bool,
}

impl App {
    fn new(ledger: Ledger) -> nexora::Result<Self> {
        let active_server = ledger.active_server()?.unwrap_or_default();
        let reconcile_panel = reconcile_panel::ReconcilePanel::new(&ledger)?;
        let updates = updates::Updates::new(&ledger)?;
        let ui_zoom = ledger
            .local_setting("ui_zoom")?
            .and_then(|value| value.parse::<f32>().ok())
            .filter(|value| (0.75..=1.60).contains(value))
            .unwrap_or(1.0);
        let compact = ledger.local_setting("ui_compact")?.as_deref() == Some("1");
        #[cfg(windows)]
        let close_to_tray = ledger.local_setting("close_to_tray")?.as_deref() == Some("1");
        let saved_widget_layout = ledger.local_setting("widgets_layout")?.unwrap_or_default();
        let mut app = Self {
            ledger,
            page: Page::Home,
            timeline: Vec::new(),
            goal_history: Vec::new(),
            period: 30,
            achievements: Vec::new(),
            revision: None,
            history_search: String::new(),
            deposit_panel: Default::default(),
            reconcile_panel,
            sync_panel: Default::default(),
            players: Default::default(),
            photos: Default::default(),
            updates,
            ui_zoom,
            compact,
            server: active_server.clone(),
            active_server,
            accounts: Vec::new(),
            history: Vec::new(),
            goals: Vec::new(),
            farm: Vec::new(),
            farm_title: String::new(),
            selected_farm: String::new(),
            finishing_farm: None,
            actual_farm_balance: String::new(),
            farm_sample_time: 0,
            trades: Vec::new(),
            trade_title: String::new(),
            trade_amount: String::new(),
            selected_trade: String::new(),
            trade_mode: TradeMode::Purchase,
            trade_form: None,
            trade_filter: 0,
            trade_search: String::new(),
            trade_existing: None,
            goal_name: String::new(),
            goal_price: String::new(),
            goal_form: None,
            goal_archive: false,
            linked_expense: None,
            selected_goal: None,
            actual_price: String::new(),
            account_name: String::new(),
            available: true,
            source: String::new(),
            target: String::new(),
            amount: String::new(),
            category: String::new(),
            comment: String::new(),
            mode: Mode::Income,
            status: String::new(),
            widgets_visible: true,
            candidate_widget_layout: saved_widget_layout.clone(),
            saved_widget_layout,
            widget_layout_changed: std::time::Instant::now(),
            #[cfg(windows)]
            tray: None,
            #[cfg(windows)]
            close_to_tray,
            #[cfg(windows)]
            tray_hidden: false,
            #[cfg(windows)]
            quit_requested: false,
            widgets: [
                WidgetWindow::new("Баланс"),
                WidgetWindow::new("Цели"),
                WidgetWindow::new("Фарм"),
                WidgetWindow::new("Перекуп"),
            ],
        };
        if let Ok(layouts) = serde_json::from_str::<Vec<widgets::Layout>>(&app.saved_widget_layout)
        {
            for (widget, layout) in app.widgets.iter_mut().zip(layouts) {
                widget.restore(layout);
            }
        }
        app.reload();
        Ok(app)
    }

    fn reload_timeline(&mut self) {
        let today = unix_time().div_euclid(86_400);
        match self
            .ledger
            .timeline(&self.active_server, today - self.period + 1, today)
        {
            Ok(timeline) => self.timeline = timeline,
            Err(error) => self.status = error.to_string(),
        }
    }

    fn reload(&mut self) {
        self.sync_panel.changed();
        let today = unix_time().div_euclid(86_400);
        self.goal_history = self
            .ledger
            .timeline(&self.active_server, today - 29, today)
            .unwrap_or_default();
        match self.ledger.achievements(&self.active_server, unix_time()) {
            Ok(achievements) => self.achievements = achievements,
            Err(error) => self.status = error.to_string(),
        }
        self.reload_timeline();
        if let Err(error) = self.deposit_panel.load(&self.ledger, &self.active_server) {
            self.status = error.to_string();
        }
        self.farm_sample_time = unix_time();
        match self
            .ledger
            .farm_sessions(&self.active_server, self.farm_sample_time)
        {
            Ok(farm) => {
                if !farm.iter().any(|session| session.id == self.selected_farm) {
                    self.selected_farm.clear();
                }
                self.farm = farm;
            }
            Err(error) => self.status = error.to_string(),
        }
        match self.ledger.trades(&self.active_server) {
            Ok(trades) => {
                if !trades.iter().any(|trade| trade.id == self.selected_trade) {
                    self.selected_trade = trades
                        .first()
                        .map(|trade| trade.id.clone())
                        .unwrap_or_default();
                }
                self.trades = trades;
            }
            Err(error) => self.status = error.to_string(),
        }
        match self.ledger.goals(&self.active_server) {
            Ok(goals) => self.goals = goals,
            Err(error) => self.status = error.to_string(),
        }
        match (
            self.ledger.accounts(&self.active_server),
            self.ledger.history(&self.active_server, 200),
        ) {
            (Ok(accounts), Ok(history)) => {
                if !accounts.iter().any(|account| account.id == self.source) {
                    self.source = accounts
                        .first()
                        .map(|account| account.id.clone())
                        .unwrap_or_default();
                }
                if !accounts.iter().any(|account| account.id == self.target) {
                    self.target = accounts
                        .get(1)
                        .map(|account| account.id.clone())
                        .unwrap_or_default();
                }
                self.accounts = accounts;
                self.history = history;
            }
            (Err(error), _) | (_, Err(error)) => self.status = error.to_string(),
        }
    }

    fn save(&mut self) {
        let Ok(amount) = self.amount.trim().parse::<i64>() else {
            self.status = "Введите целую сумму".into();
            return;
        };
        let date = match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(time) => time.as_secs() as i64,
            Err(error) => {
                self.status = error.to_string();
                return;
            }
        };
        let result = if self.mode == Mode::Reconciliation {
            self.ledger
                .reconcile(&self.active_server, &self.source, amount, 500, date)
                .map(|delta| format!("Корректировка: {delta:+}"))
        } else {
            let source = Some(self.source.as_str());
            let target = Some(self.target.as_str());
            let (kind, debit, credit) = match self.mode {
                Mode::Income => (Kind::Income, None, source),
                Mode::Expense => (Kind::Expense, source, None),
                Mode::Transfer => (Kind::Transfer, source, target),
                Mode::Opening => (Kind::Opening, None, source),
                Mode::Reconciliation => unreachable!(),
            };
            let entry = Entry {
                id: Uuid::new_v4(),
                server: &self.active_server,
                kind,
                amount,
                debit,
                credit,
                date,
                category: self.category.trim(),
                comment: self.comment.trim(),
            };
            let result =
                if self.selected_farm.is_empty() || !matches!(kind, Kind::Income | Kind::Expense) {
                    self.ledger.post(&entry)
                } else {
                    self.ledger.post_farm_entry(&self.selected_farm, &entry)
                };
            result.map(|_| "Операция сохранена".into())
        };
        match result {
            Ok(status) => {
                self.status = status;
                self.amount.clear();
                self.comment.clear();
                self.reload();
            }
            Err(error) => self.status = error.to_string(),
        }
    }

    fn show_accounts(&mut self, ui: &mut egui::Ui) {
        ui.heading("Счета");
        let total: i128 = self.accounts.iter().map(|a| i128::from(a.balance)).sum();
        let available: i128 = self
            .accounts
            .iter()
            .filter(|a| a.available)
            .map(|a| i128::from(a.balance))
            .sum();
        ui.label(format!("Капитал: ${total}     Доступно: ${available}"));
        for account in &self.accounts {
            ui.label(format!("{}    ${}", account.name, account.balance));
        }
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut self.account_name);
            ui.checkbox(&mut self.available, "Доступен для покупок");
            if ui.button("Добавить счёт").clicked() && !self.account_name.trim().is_empty()
            {
                match self.ledger.create_account(
                    &self.active_server,
                    self.account_name.trim(),
                    self.available,
                ) {
                    Ok(_) => {
                        self.account_name.clear();
                        self.reload();
                    }
                    Err(error) => self.status = error.to_string(),
                }
            }
        });
        ui.separator();
        if self.deposit_panel.show(
            ui,
            &mut self.ledger,
            &self.active_server,
            &self.accounts,
            unix_time(),
            &mut self.status,
        ) {
            self.reload();
        }
    }

    fn show_operations(&mut self, ui: &mut egui::Ui) {
        ui.heading("Новая операция");
        ui.horizontal_wrapped(|ui| {
            for mode in Mode::OPTIONS {
                ui.selectable_value(&mut self.mode, mode, mode.label());
            }
        });
        if self.mode == Mode::Reconciliation {
            match self.reconcile_panel.show(
                ui,
                &mut self.ledger,
                &self.active_server,
                &self.accounts,
                &mut self.status,
            ) {
                reconcile_panel::Outcome::Complete => self.reload(),
                reconcile_panel::Outcome::EditHistory => self.page = Page::History,
                reconcile_panel::Outcome::Idle => {}
            }
            return;
        }
        Self::account_picker(ui, "Счёт", &mut self.source, &self.accounts);
        if self.mode == Mode::Transfer {
            Self::account_picker(ui, "Счёт зачисления", &mut self.target, &self.accounts);
        }
        ui.horizontal(|ui| {
            ui.label(if self.mode == Mode::Reconciliation {
                "Фактический баланс"
            } else {
                "Сумма"
            });
            ui.text_edit_singleline(&mut self.amount);
        });
        if self.mode != Mode::Reconciliation {
            ui.horizontal(|ui| {
                ui.label("Категория");
                ui.text_edit_singleline(&mut self.category);
                ui.label("Комментарий");
                ui.text_edit_singleline(&mut self.comment);
            });
        }
        if matches!(self.mode, Mode::Income | Mode::Expense) {
            let session_label = self
                .farm
                .iter()
                .find(|session| session.id == self.selected_farm)
                .map(|session| session.title.as_str())
                .unwrap_or("Без сессии");
            egui::ComboBox::from_label("Сессия фарма")
                .selected_text(session_label)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.selected_farm, String::new(), "Без сессии");
                    for session in &self.farm {
                        if matches!(session.state, FarmState::Running | FarmState::Paused) {
                            ui.selectable_value(
                                &mut self.selected_farm,
                                session.id.clone(),
                                &session.title,
                            );
                        }
                    }
                });
        }
        if ui.button("Сохранить").clicked() {
            self.save();
        }
    }

    fn show_home(&mut self, ui: &mut egui::Ui) {
        use dashboard::{chart, money, tile};
        ui.heading(RichText::new("Обзор капитала").size(29.0));
        if let Some(today) = self.timeline.last().copied() {
            ui.horizontal_wrapped(|ui| {
                tile(
                    ui,
                    "Капитал",
                    money(today.capital),
                    Color32::from_rgb(212, 196, 255),
                );
                tile(
                    ui,
                    "Доступно",
                    money(today.available),
                    Color32::from_rgb(52, 211, 153),
                );
                let color = if today.net() < 0 {
                    Color32::from_rgb(248, 113, 113)
                } else {
                    Color32::from_rgb(52, 211, 153)
                };
                tile(ui, "Результат сегодня · UTC", money(today.net()), color);
            });
        }
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            ui.label("График");
            for (days, text) in [(1, "Сегодня"), (7, "7 дней"), (30, "30 дней"), (365, "Год")]
            {
                if ui.selectable_label(self.period == days, text).clicked() {
                    self.period = days;
                    self.reload_timeline();
                }
            }
            ui.label(RichText::new("Капитал").color(Color32::from_rgb(212, 196, 255)));
            ui.label(RichText::new("Доступный баланс").color(Color32::from_rgb(52, 211, 153)));
        });
        chart(ui, &self.timeline);
        if let Some(goal) = self
            .goals
            .iter()
            .find(|goal| goal.main && !goal.archived && !goal.completed)
        {
            let available: i128 = self
                .accounts
                .iter()
                .filter(|account| account.available)
                .map(|account| i128::from(account.balance))
                .sum();
            ui.group(|ui| {
                ui.strong(format!("Основная цель · {}", goal.name));
                ui.label(format!(
                    "Осталось {}",
                    money((i128::from(goal.price) - available).max(0))
                ));
                if ui.button("Открыть цель").clicked() {
                    self.page = Page::Goals;
                }
                if ui.small_button("Фото").clicked() {
                    self.photos
                        .open(&self.active_server, "goal", &goal.id, &goal.name);
                }
            });
        }
        ui.add_space(16.0);
        self.show_operations(ui);
    }

    fn show_widget_options(&mut self, ui: &mut egui::Ui) {
        ui.heading("Закрепляемые виджеты");
        for widget in &mut self.widgets {
            widget.options(ui);
        }
        if ui.button("Включить щелчки во всех виджетах").clicked() {
            for widget in &mut self.widgets {
                widget.passthrough = false;
            }
        }
    }

    fn show_history(&mut self, ui: &mut egui::Ui) {
        ui.heading("История операций");
        ui.add(
            egui::TextEdit::singleline(&mut self.history_search)
                .hint_text("Категория, счёт или комментарий"),
        );
        if let Some(form) = &mut self.revision {
            let mut save = false;
            let mut cancel = false;
            let mut void = false;
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.strong("Изменить операцию");
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut form.amount).hint_text("Сумма"));
                    ui.add(egui::TextEdit::singleline(&mut form.category).hint_text("Категория"));
                    ui.add(egui::TextEdit::singleline(&mut form.comment).hint_text("Комментарий"));
                });
                ui.horizontal_wrapped(|ui| {
                    save = ui.button("Сохранить").clicked();
                    cancel = ui.button("Закрыть").clicked();
                    ui.checkbox(&mut form.confirmed, "Подтверждаю сторно");
                    void = ui
                        .add_enabled(form.confirmed, egui::Button::new("Сторнировать"))
                        .clicked();
                });
            });
            if save || void {
                let replacement = if save {
                    match form.amount.trim().parse::<i64>() {
                        Ok(amount) => Some((amount, form.category.as_str(), form.comment.as_str())),
                        Err(_) => {
                            self.status = "Введите целую сумму".into();
                            return;
                        }
                    }
                } else {
                    None
                };
                match self.ledger.revise_entry(
                    &self.active_server,
                    form.id,
                    form.version,
                    replacement,
                ) {
                    Ok(()) => {
                        self.revision = None;
                        self.status = "Журнал обновлён".into();
                        self.reload();
                    }
                    Err(error) => self.status = error.to_string(),
                }
            } else if cancel {
                self.revision = None;
            }
        }
        let search = self.history_search.trim().to_lowercase();
        for row in &self.history {
            let name = match row.kind {
                1 => "Начальный баланс",
                2 => "Доход",
                3 => "Расход",
                4 => "Покупка товара",
                5 => "Продажа товара",
                6 => "Перевод",
                7 => "Пополнение вклада",
                8 => "Снятие вклада",
                9 => "Проценты",
                10 => "Корректировка",
                11 => "Покупка цели",
                _ => "Операция",
            };
            let label = format!(
                "{name}   {}   {} → {}   {}   {}",
                dashboard::money(i128::from(row.amount)),
                row.debit.as_deref().unwrap_or("—"),
                row.credit.as_deref().unwrap_or("—"),
                row.category,
                row.comment
            );
            if !search.is_empty() && !label.to_lowercase().contains(&search) {
                continue;
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(label);
                if matches!(row.kind, 1 | 2 | 3 | 6 | 10) && ui.small_button("Изменить").clicked()
                {
                    self.revision = Some(RevisionForm {
                        id: row.id,
                        version: row.version,
                        amount: row.amount.to_string(),
                        category: row.category.clone(),
                        comment: row.comment.clone(),
                        confirmed: false,
                    });
                }
            });
        }
    }

    #[cfg(windows)]
    fn handle_tray(&mut self, ctx: &egui::Context) {
        if self.tray.is_none() {
            return;
        }
        for command in self
            .tray
            .as_ref()
            .map(tray::Tray::drain)
            .unwrap_or_default()
        {
            match command {
                tray::Command::Show => self.show_root(ctx, true),
                tray::Command::Toggle => self.show_root(ctx, self.tray_hidden),
                tray::Command::Widgets => self.widgets_visible = !self.widgets_visible,
                tray::Command::Clicks => {
                    for widget in &mut self.widgets {
                        widget.passthrough = false;
                    }
                }
                tray::Command::Farm => {
                    self.page = Page::Farm;
                    self.show_root(ctx, true);
                }
                tray::Command::Sync => self.sync_panel.start(),
                tray::Command::Quit => {
                    self.quit_requested = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        if self.close_to_tray
            && !self.quit_requested
            && ctx.input(|input| input.viewport().close_requested())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.show_root(ctx, false);
        }
    }

    #[cfg(windows)]
    fn show_root(&mut self, ctx: &egui::Context, visible: bool) {
        self.tray_hidden = !visible;
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(visible));
        if visible {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
    }

    #[cfg(windows)]
    fn tray_option(&mut self, ui: &mut egui::Ui) {
        if ui
            .add_enabled(
                self.tray.is_some(),
                egui::Checkbox::new(&mut self.close_to_tray, "Сворачивать в трей при закрытии"),
            )
            .changed()
        {
            let value = if self.close_to_tray { "1" } else { "0" };
            if let Err(error) = self.ledger.set_local_setting("close_to_tray", value) {
                self.status = error.to_string();
            }
        }
    }

    fn interface_options(&mut self, ui: &mut egui::Ui) {
        ui.collapsing("Интерфейс", |ui| {
            if ui
                .add(
                    egui::Slider::new(&mut self.ui_zoom, 0.75..=1.60)
                        .step_by(0.05)
                        .text("Масштаб"),
                )
                .changed()
            {
                ui.ctx().set_zoom_factor(self.ui_zoom);
                if let Err(error) = self
                    .ledger
                    .set_local_setting("ui_zoom", &self.ui_zoom.to_string())
                {
                    self.status = error.to_string();
                }
            }
            if ui.checkbox(&mut self.compact, "Компактный режим").changed() {
                self.apply_compact(ui.ctx());
                if let Err(error) = self
                    .ledger
                    .set_local_setting("ui_compact", if self.compact { "1" } else { "0" })
                {
                    self.status = error.to_string();
                }
            }
        });
    }

    fn apply_compact(&self, context: &egui::Context) {
        context.style_mut(|style| {
            style.spacing.item_spacing = if self.compact {
                egui::vec2(5.0, 3.0)
            } else {
                egui::Spacing::default().item_spacing
            };
        });
    }

    fn persist_widget_layout(&mut self, ctx: &egui::Context) {
        let layouts: Vec<_> = self.widgets.iter().map(WidgetWindow::layout).collect();
        let Ok(current) = serde_json::to_string(&layouts) else {
            return;
        };
        if current != self.candidate_widget_layout {
            self.candidate_widget_layout = current;
            self.widget_layout_changed = std::time::Instant::now();
        }
        if self.candidate_widget_layout == self.saved_widget_layout {
            return;
        }
        let delay = std::time::Duration::from_millis(450);
        if self.widget_layout_changed.elapsed() < delay
            && !ctx.input(|input| input.viewport().close_requested())
        {
            ctx.request_repaint_after(delay);
            return;
        }
        match self
            .ledger
            .set_local_setting("widgets_layout", &self.candidate_widget_layout)
        {
            Ok(()) => self
                .saved_widget_layout
                .clone_from(&self.candidate_widget_layout),
            Err(error) => self.status = error.to_string(),
        }
    }

    fn show_widget_windows(&mut self, ctx: &egui::Context) {
        if !self.widgets_visible || !self.widgets.iter().any(|widget| widget.enabled) {
            for widget in &mut self.widgets {
                widget.hide();
            }
            return;
        }
        let available: i128 = self
            .accounts
            .iter()
            .filter(|a| a.available)
            .map(|a| i128::from(a.balance))
            .sum();
        let now = unix_time();
        let data: [Vec<String>; 4] = [
            self.accounts
                .iter()
                .map(|a| format!("{}  $ {}", a.name, a.balance))
                .collect(),
            self.goals
                .iter()
                .filter(|goal| !goal.completed)
                .map(|goal| {
                    format!(
                        "{}  {}%",
                        goal.name,
                        available.max(0) * 100 / i128::from(goal.price)
                    )
                })
                .collect(),
            self.farm
                .iter()
                .filter(|s| matches!(s.state, FarmState::Running | FarmState::Paused))
                .map(|session| {
                    let active = if session.state == FarmState::Running {
                        ctx.request_repaint_after(std::time::Duration::from_secs(1));
                        session
                            .active_seconds
                            .saturating_add(now.saturating_sub(self.farm_sample_time).max(0) as u64)
                    } else {
                        session.active_seconds
                    };
                    format!(
                        "{}  {}:{:02}:{:02}  $ {}",
                        session.title,
                        active / 3600,
                        active / 60 % 60,
                        active % 60,
                        session.net
                    )
                })
                .collect(),
            self.trades
                .iter()
                .take(10)
                .map(|trade| {
                    let amount = trade.profit.unwrap_or(trade.purchase);
                    format!(
                        "{}  $ {}  {}",
                        trade.title,
                        amount,
                        if trade.profit.is_some() {
                            "прибыль"
                        } else {
                            "в продаже"
                        }
                    )
                })
                .collect(),
        ];
        for (widget, lines) in self.widgets.iter_mut().zip(&data) {
            widget.show(ctx, lines);
        }
    }

    fn show_farm(&mut self, ui: &mut egui::Ui) {
        ui.heading("Фарм");
        ui.add(egui::TextEdit::singleline(&mut self.farm_title).hint_text("Название работы"));
        let mut titles: Vec<&str> = self
            .farm
            .iter()
            .map(|session| session.title.as_str())
            .collect();
        titles.sort_unstable();
        titles.dedup();
        egui::ComboBox::from_label("Ранее введённые работы")
            .selected_text("Выбрать")
            .show_ui(ui, |ui| {
                for title in titles {
                    if ui.button(title).clicked() {
                        self.farm_title = title.to_owned();
                    }
                }
            });
        Self::account_picker(ui, "Счёт фарма", &mut self.source, &self.accounts);
        if ui.button("Начать сессию").clicked() {
            match self.ledger.start_farm(
                &self.active_server,
                &self.source,
                &self.farm_title,
                unix_time(),
            ) {
                Ok(_) => {
                    self.farm_title.clear();
                    self.reload();
                }
                Err(error) => self.status = error.to_string(),
            }
        }
        let now = unix_time();
        let mut action = None;
        for session in &self.farm {
            ui.horizontal_wrapped(|ui| {
                ui.strong(&session.title);
                let active = if session.state == FarmState::Running {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_secs(1));
                    session
                        .active_seconds
                        .saturating_add(now.saturating_sub(self.farm_sample_time).max(0) as u64)
                } else {
                    session.active_seconds
                };
                let state = match session.state {
                    FarmState::Running => "Идёт",
                    FarmState::Paused => "Пауза",
                    FarmState::Finished => "Завершена",
                    FarmState::Cancelled => "Отменена",
                };
                ui.label(format!(
                    "{state} • {}:{:02}:{:02} • $ {}",
                    active / 3600,
                    active / 60 % 60,
                    active % 60,
                    session.net
                ));
                if let Ok(Some(hourly)) = nexora::farm_hourly(session.net, active) {
                    ui.label(format!("$ {hourly}/ч"));
                }
                match session.state {
                    FarmState::Running | FarmState::Paused => {
                        let (button, next) = if session.state == FarmState::Running {
                            ("Пауза", FarmState::Paused)
                        } else {
                            ("Продолжить", FarmState::Running)
                        };
                        if ui.button(button).clicked() {
                            action = Some((session.id.clone(), next, None));
                        }
                        if ui.button("Завершить").clicked() {
                            self.finishing_farm = Some(session.id.clone());
                            self.actual_farm_balance.clear();
                        }
                        if ui.button("Отменить сессию").clicked() {
                            action = Some((session.id.clone(), FarmState::Cancelled, None));
                        }
                    }
                    FarmState::Finished | FarmState::Cancelled => {}
                }
            });
        }
        if let Some(session) = self.finishing_farm.clone() {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.actual_farm_balance)
                        .hint_text("Фактический баланс счёта"),
                );
                if ui.button("Подтвердить").clicked() {
                    match self.actual_farm_balance.trim().parse::<i64>() {
                        Ok(balance) => action = Some((session, FarmState::Finished, Some(balance))),
                        Err(_) => self.status = "Введите фактический баланс целым числом".into(),
                    }
                }
                if ui.button("Назад").clicked() {
                    self.finishing_farm = None;
                }
            });
        }
        if let Some((session, state, balance)) = action {
            match self
                .ledger
                .change_farm_state(&self.active_server, &session, state, now, balance)
            {
                Ok(()) => {
                    if matches!(state, FarmState::Finished | FarmState::Cancelled) {
                        self.finishing_farm = None;
                        if self.selected_farm == session {
                            self.selected_farm.clear();
                        }
                    }
                    self.reload();
                }
                Err(error) => self.status = error.to_string(),
            }
        }
    }

    fn show_trades(&mut self, ui: &mut egui::Ui) {
        ui.heading("Перекуп");
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.trade_mode, TradeMode::Purchase, "Купить товар");
            ui.selectable_value(&mut self.trade_mode, TradeMode::Sale, "Продать товар");
            ui.selectable_value(&mut self.trade_mode, TradeMode::Expense, "Новый расход");
            ui.selectable_value(
                &mut self.trade_mode,
                TradeMode::ExistingExpense,
                "Связать расход",
            );
        });
        if self.trade_mode == TradeMode::Purchase {
            ui.add(egui::TextEdit::singleline(&mut self.trade_title).hint_text("Название товара"));
        } else {
            let selected = self
                .trades
                .iter()
                .find(|trade| trade.id == self.selected_trade)
                .map(|trade| trade.title.as_str())
                .unwrap_or("Выберите сделку");
            egui::ComboBox::from_label("Сделка")
                .selected_text(selected)
                .show_ui(ui, |ui| {
                    for trade in &self.trades {
                        if !trade.removed
                            && (self.trade_mode != TradeMode::Sale || trade.sale.is_none())
                        {
                            ui.selectable_value(
                                &mut self.selected_trade,
                                trade.id.clone(),
                                &trade.title,
                            );
                        }
                    }
                });
        }
        if self.trade_mode == TradeMode::ExistingExpense {
            egui::ComboBox::from_label("Найти расход")
                .selected_text(
                    self.trade_existing
                        .map(|entry| entry.to_string())
                        .unwrap_or("Выбрать".into()),
                )
                .show_ui(ui, |ui| {
                    for row in self.history.iter().filter(|row| row.kind == 3) {
                        ui.selectable_value(
                            &mut self.trade_existing,
                            Some(row.id),
                            format!(
                                "{} · {}",
                                dashboard::money(i128::from(row.amount)),
                                row.comment
                            ),
                        );
                    }
                });
        } else {
            Self::account_picker(ui, "Счёт сделки", &mut self.source, &self.accounts);
        }
        if self.trade_mode != TradeMode::ExistingExpense {
            ui.add(egui::TextEdit::singleline(&mut self.trade_amount).hint_text("Сумма"));
        }
        if ui.button("Провести операцию по сделке").clicked() {
            match self.save_trade() {
                Ok(()) => {
                    self.trade_amount.clear();
                    self.trade_title.clear();
                    self.status = "Операция по сделке сохранена".into();
                    self.reload();
                }
                Err(error) => self.status = error,
            }
        }
        let mut gross_profit = 0_i128;
        let mut losses = 0_i128;
        let mut invested = 0_i128;
        for trade in self.trades.iter().filter(|trade| !trade.removed) {
            match trade.profit {
                Some(profit) if profit >= 0 => gross_profit += i128::from(profit),
                Some(profit) => losses -= i128::from(profit),
                None => invested += i128::from(trade.purchase) + i128::from(trade.expenses),
            }
        }
        ui.label(format!(
            "Чистая прибыль {} · Убытки {} · В непроданных товарах {}",
            dashboard::money(gross_profit - losses),
            dashboard::money(losses),
            dashboard::money(invested)
        ));
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.trade_search).hint_text("Название товара"));
            for (index, title) in [
                "Все",
                "Непроданные",
                "Прибыль",
                "Убыток",
                "Безубыточные",
                "Удалённые",
            ]
            .into_iter()
            .enumerate()
            {
                ui.selectable_value(&mut self.trade_filter, index, title);
            }
        });
        self.show_trade_edit(ui);
        let search = self.trade_search.trim().to_lowercase();
        for trade in &self.trades {
            let visible = match self.trade_filter {
                1 => !trade.removed && trade.sale.is_none(),
                2 => !trade.removed && trade.profit.is_some_and(|value| value > 0),
                3 => !trade.removed && trade.profit.is_some_and(|value| value < 0),
                4 => !trade.removed && trade.profit == Some(0),
                5 => trade.removed,
                _ => !trade.removed,
            };
            if !visible || !trade.title.to_lowercase().contains(&search) {
                continue;
            }
            let result = trade
                .profit
                .map(|profit| format!("Прибыль: $ {profit:+}"))
                .unwrap_or("В продаже".into());
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("Изменить").clicked() {
                    self.trade_form = Some(TradeForm {
                        id: trade.id.clone(),
                        title: trade.title.clone(),
                        purchase: trade.purchase.to_string(),
                        sale: trade.sale.map(|price| price.to_string()),
                        removed: trade.removed,
                        version: trade.version,
                        preview: None,
                    });
                }
                if ui.button("Фото").clicked() {
                    self.photos
                        .open(&self.active_server, "trade", &trade.id, &trade.title);
                }
                ui.label(format!(
                    "{}   •   Куплено за $ {}   •   Расходы $ {}   •   {result}",
                    trade.title, trade.purchase, trade.expenses
                ));
            });
        }
    }

    fn show_trade_edit(&mut self, ui: &mut egui::Ui) {
        let Some(form) = &mut self.trade_form else {
            return;
        };
        let mut close = false;
        let mut reload = false;
        ui.group(|ui| {
            ui.strong("Редактирование сделки");
            let mut changed = ui
                .add(egui::TextEdit::singleline(&mut form.title).hint_text("Товар"))
                .changed();
            changed |= ui
                .add(egui::TextEdit::singleline(&mut form.purchase).hint_text("Цена покупки"))
                .changed();
            if let Some(sale) = &mut form.sale {
                changed |= ui
                    .add(egui::TextEdit::singleline(sale).hint_text("Цена продажи"))
                    .changed();
            }
            changed |= ui.checkbox(&mut form.removed, "Удалена").changed();
            if changed {
                form.preview = None;
            }
            if ui.button("Предпросмотр балансов").clicked() {
                if let Some(edit) = form.edit() {
                    match self
                        .ledger
                        .trade_impact(&self.active_server, &form.id, &edit)
                    {
                        Ok(preview) => form.preview = Some(preview),
                        Err(error) => self.status = error.to_string(),
                    }
                } else {
                    self.status = "Укажите цены целыми числами".into();
                }
            }
            if let Some(preview) = &form.preview {
                for impact in preview {
                    ui.label(format!(
                        "{} · {} → {}",
                        impact.name,
                        dashboard::money(i128::from(impact.before)),
                        dashboard::money(i128::from(impact.after))
                    ));
                }
                if ui.button("Применить").clicked() {
                    if let Some(edit) = form.edit() {
                        match self.ledger.edit_trade(&self.active_server, &form.id, &edit) {
                            Ok(()) => {
                                close = true;
                                reload = true;
                            }
                            Err(error) => self.status = error.to_string(),
                        }
                    }
                }
            }
            if ui.button("Закрыть").clicked() {
                close = true;
            }
        });
        if close {
            self.trade_form = None;
        }
        if reload {
            self.reload();
        }
    }

    fn save_trade(&mut self) -> std::result::Result<(), String> {
        if self.trade_mode == TradeMode::ExistingExpense {
            let id = self
                .trade_existing
                .ok_or_else(|| "Выберите существующий расход".to_owned())?;
            return self
                .ledger
                .link_trade_expense(&self.active_server, &self.selected_trade, id)
                .map_err(|error| error.to_string());
        }
        let amount = self
            .trade_amount
            .trim()
            .parse::<i64>()
            .map_err(|_| "Введите целую сумму сделки".to_owned())?;
        let date = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| error.to_string())?
            .as_secs() as i64;
        let account = Some(self.source.as_str());
        let (kind, debit, credit) = match self.trade_mode {
            TradeMode::Purchase => (Kind::InventoryPurchase, account, None),
            TradeMode::Sale => (Kind::InventorySale, None, account),
            TradeMode::Expense => (Kind::Expense, account, None),
            TradeMode::ExistingExpense => unreachable!(),
        };
        let entry = Entry {
            id: Uuid::new_v4(),
            server: &self.active_server,
            kind,
            amount,
            debit,
            credit,
            date,
            category: "",
            comment: self.trade_title.trim(),
        };
        let result = match self.trade_mode {
            TradeMode::Purchase => self.ledger.purchase_item(entry),
            TradeMode::Sale => self.ledger.sell_item(&self.selected_trade, entry),
            TradeMode::Expense => self.ledger.add_trade_expense(&self.selected_trade, entry),
            TradeMode::ExistingExpense => unreachable!(),
        };
        result.map_err(|error| error.to_string())
    }

    fn show_goals(&mut self, ui: &mut egui::Ui, available: i128) {
        ui.heading("Цели");
        ui.checkbox(&mut self.goal_archive, "Архив");

        let mut archive = None;
        let mut reload = false;

        ui.label("Все цели используют общий доступный баланс.");
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.goal_name).hint_text("Название"));
            ui.add(egui::TextEdit::singleline(&mut self.goal_price).hint_text("Цена"));
            if ui.button("Добавить цель").clicked() {
                match self.goal_price.trim().parse::<i64>() {
                    Ok(price) => match self.ledger.create_goal(
                        &self.active_server,
                        self.goal_name.trim(),
                        price,
                    ) {
                        Ok(_) => {
                            self.goal_name.clear();
                            self.goal_price.clear();
                            self.reload();
                        }
                        Err(error) => self.status = error.to_string(),
                    },
                    Err(_) => self.status = "Введите целую цену цели".into(),
                }
            }
        });
        for goal in self
            .goals
            .iter()
            .filter(|goal| goal.archived == self.goal_archive)
        {
            ui.horizontal(|ui| {
                ui.strong(&goal.name);
                if goal.main {
                    ui.label("Основная");
                }
                if !goal.category.is_empty() {
                    ui.label(&goal.category);
                }
                if ui.small_button("Изменить").clicked() {
                    self.goal_form = Some(GoalForm {
                        id: goal.id.clone(),
                        name: goal.name.clone(),
                        price: goal.price.to_string(),
                        description: goal.description.clone(),
                        category: goal.category.clone(),
                        priority: goal.priority,
                        main: goal.main,
                        desired: goal.desired_date.clone().unwrap_or_default(),
                    });
                }
                if ui
                    .small_button(if goal.archived {
                        "Восстановить"
                    } else {
                        "В архив"
                    })
                    .clicked()
                {
                    archive = Some((goal.id.clone(), !goal.archived));
                }
                if ui.button("Фото").clicked() {
                    self.photos
                        .open(&self.active_server, "goal", &goal.id, &goal.name);
                }
                let status = if goal.completed {
                    "Куплено".into()
                } else {
                    let percent = available.max(0) * 100 / i128::from(goal.price);
                    format!(
                        "{}% • осталось ${}",
                        percent,
                        (i128::from(goal.price) - available).max(0)
                    )
                };
                ui.label(status);
                if !goal.completed && !goal.archived && ui.button("Покупка").clicked() {
                    self.actual_price = goal.price.to_string();
                    self.linked_expense = None;
                    self.selected_goal = Some(goal.id.clone());
                }
            });
            if !goal.description.is_empty() {
                ui.label(&goal.description);
            }
            if let Some(date) = &goal.desired_date {
                ui.label(format!("Желаемая дата {date}"));
            }
            if !goal.completed && !goal.archived {
                match nexora::goal_forecast(goal.price, available, &self.goal_history) {
                    Some(0) => {
                        ui.label("Достаточно средств");
                    }
                    Some(days) => {
                        ui.label(format!("Прогноз {days} дн."));
                    }
                    None => {
                        ui.label("Нет достаточной истории накопления");
                    }
                }
            }
        }
        if let Some((id, archived)) = archive {
            match self.ledger.archive_goal(&self.active_server, &id, archived) {
                Ok(()) => reload = true,
                Err(error) => self.status = error.to_string(),
            }
        }
        if let Some(form) = &mut self.goal_form {
            let mut close = false;
            ui.group(|ui| {
                ui.strong("Свойства цели");
                ui.add(egui::TextEdit::singleline(&mut form.name).hint_text("Название"));
                ui.add(egui::TextEdit::singleline(&mut form.price).hint_text("Цена"));
                ui.add(egui::TextEdit::multiline(&mut form.description).hint_text("Описание"));
                ui.add(egui::TextEdit::singleline(&mut form.category).hint_text("Категория"));
                ui.add(
                    egui::TextEdit::singleline(&mut form.desired)
                        .hint_text("Желаемая дата ГГГГ-ММ-ДД"),
                );
                ui.horizontal(|ui| {
                    for (priority, title) in [(0, "Низкий"), (1, "Обычный"), (2, "Высокий")]
                    {
                        ui.selectable_value(&mut form.priority, priority, title);
                    }
                });
                ui.checkbox(&mut form.main, "Основная цель");
                if ui.button("Сохранить свойства").clicked() {
                    match form.price.trim().parse::<i64>() {
                        Ok(price) => match self.ledger.update_goal(
                            &self.active_server,
                            &form.id,
                            &nexora::GoalDetails {
                                name: &form.name,
                                price,
                                description: &form.description,
                                category: &form.category,
                                priority: form.priority,
                                main: form.main,
                                desired_date: (!form.desired.trim().is_empty())
                                    .then(|| form.desired.trim()),
                            },
                        ) {
                            Ok(()) => {
                                close = true;
                                reload = true;
                            }
                            Err(error) => self.status = error.to_string(),
                        },
                        Err(_) => self.status = "Введите цену целым числом".into(),
                    }
                }
                if ui.button("Закрыть свойства").clicked() {
                    close = true;
                }
            });
            if close {
                self.goal_form = None;
            }
        }
        if reload {
            self.reload();
        }
        if let Some(goal) = self.selected_goal.clone() {
            egui::ComboBox::from_label("Существующий расход")
                .selected_text(
                    self.linked_expense
                        .map(|id| id.to_string())
                        .unwrap_or("Выбрать операцию".into()),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.linked_expense, None, "Новое списание");
                    for row in self.history.iter().filter(|row| row.kind == 3) {
                        ui.selectable_value(
                            &mut self.linked_expense,
                            Some(row.id),
                            format!(
                                "{} · {}",
                                dashboard::money(i128::from(row.amount)),
                                row.comment
                            ),
                        );
                    }
                });
            if let Some(expense) = self.linked_expense {
                if ui
                    .button("Связать расход без повторного списания")
                    .clicked()
                {
                    match self
                        .ledger
                        .link_goal_expense(&self.active_server, &goal, expense)
                    {
                        Ok(()) => {
                            self.selected_goal = None;
                            self.reload();
                        }
                        Err(error) => self.status = error.to_string(),
                    }
                }
                if ui.button("Отмена").clicked() {
                    self.selected_goal = None;
                }
                return;
            }

            ui.horizontal(|ui| {
                ui.label("Фактическая цена");
                ui.text_edit_singleline(&mut self.actual_price);
            });
            Self::account_picker(ui, "Счёт оплаты", &mut self.source, &self.accounts);
            ui.horizontal(|ui| {
                if ui.button("Подтвердить списание").clicked() {
                    let result = self
                        .actual_price
                        .trim()
                        .parse::<i64>()
                        .map_err(|_| "Введите целую цену покупки".to_owned())
                        .and_then(|price| {
                            let date = SystemTime::now()
                                .duration_since(UNIX_EPOCH)
                                .map_err(|error| error.to_string())?
                                .as_secs() as i64;
                            self.ledger
                                .purchase_goal(
                                    &self.active_server,
                                    &goal,
                                    &self.source,
                                    price,
                                    date,
                                )
                                .map_err(|error| error.to_string())
                        });
                    match result {
                        Ok(()) => {
                            self.selected_goal = None;
                            self.status = "Покупка сохранена".into();
                            self.reload();
                        }
                        Err(error) => self.status = error,
                    }
                }
                if ui.button("Отмена").clicked() {
                    self.selected_goal = None;
                }
            });
        }
    }

    fn account_picker(ui: &mut egui::Ui, label: &str, value: &mut String, accounts: &[Account]) {
        let name = accounts
            .iter()
            .find(|account| account.id == *value)
            .map(|account| account.name.as_str())
            .unwrap_or("Выберите счёт");
        egui::ComboBox::from_label(label)
            .selected_text(name)
            .show_ui(ui, |ui| {
                for account in accounts {
                    ui.selectable_value(value, account.id.clone(), &account.name);
                }
            });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        #[cfg(windows)]
        self.handle_tray(ctx);
        if self.sync_panel.tick(ctx, &self.ledger) {
            if let Ok(Some(server)) = self.ledger.active_server() {
                self.active_server = server.clone();
                self.server = server;
            }
            self.reload();
        }
        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.heading(
                    RichText::new("NEXORA")
                        .color(Color32::from_rgb(148, 117, 255))
                        .size(28.0),
                );
                ui.label("Every step counts.");
            });
            ui.horizontal(|ui| {
                ui.label("Сервер");
                ui.text_edit_singleline(&mut self.server);
                if ui.button("Открыть").clicked() && !self.server.trim().is_empty() {
                    let server = self.server.trim();
                    match self.ledger.select_server(server) {
                        Ok(()) => {
                            self.active_server = server.to_owned();
                            self.selected_goal = None;
                            self.goal_form = None;
                            self.trade_form = None;
                            self.finishing_farm = None;
                            self.selected_farm.clear();
                            self.revision = None;
                            self.reconcile_panel.reset();
                            self.status.clear();
                            self.reload();
                        }
                        Err(error) => self.status = error.to_string(),
                    }
                }
                if !self.active_server.is_empty() {
                    ui.strong(&self.active_server);
                }
            });
            ui.add_space(10.0);
        });
        if !self.active_server.is_empty() {
            egui::SidePanel::left("nexora_nav")
                .resizable(false)
                .default_width(140.0)
                .show(ctx, |ui| {
                    ui.add_space(12.0);
                    for (page, title) in Page::ALL {
                        ui.selectable_value(&mut self.page, page, RichText::new(title).size(17.0));
                        ui.add_space(5.0);
                    }
                });
        }
        egui::CentralPanel::default().show(ctx, |ui| {
            if self.active_server.is_empty() {
                ui.label("Введите название сервера Majestic RP.");
                if self.sync_panel.show(ui, &mut self.ledger, "") {
                    self.reload();
                }
                return;
            }
            egui::ScrollArea::vertical()
                .id_salt(self.page as u8)
                .show(ui, |ui| {
                    ui.add_space(16.0);
                    match self.page {
                        Page::Home => self.show_home(ui),
                        Page::Accounts => self.show_accounts(ui),
                        Page::History => self.show_history(ui),
                        Page::Goals => {
                            let available: i128 = self
                                .accounts
                                .iter()
                                .filter(|a| a.available)
                                .map(|a| i128::from(a.balance))
                                .sum();
                            self.show_goals(ui, available);
                        }
                        Page::Trades => self.show_trades(ui),
                        Page::Farm => self.show_farm(ui),
                        Page::Widgets => self.show_widget_options(ui),
                        Page::Achievements => {
                            ui.heading("Достижения");
                            let completed = self
                                .achievements
                                .iter()
                                .filter(|item| item.completed())
                                .count();
                            ui.label(format!(
                                "Открыто {completed} из {}",
                                self.achievements.len()
                            ));
                            for item in &self.achievements {
                                let progress = (item.progress.max(0) as f64 / item.target as f64)
                                    .min(1.0) as f32;
                                ui.group(|ui| {
                                    ui.strong(&item.name);
                                    ui.label(item.category);
                                    ui.add(egui::ProgressBar::new(progress).show_percentage());
                                });
                            }
                        }
                        Page::Players => self.players.show(ui, false),
                        Page::Rankings => self.players.show(ui, true),
                        Page::Settings => {
                            self.players.privacy(ui);
                            self.interface_options(ui);
                            self.updates.show(ui, &self.ledger);
                            #[cfg(windows)]
                            self.tray_option(ui);
                            if self
                                .sync_panel
                                .show(ui, &mut self.ledger, &self.active_server)
                            {
                                self.reload();
                            }
                        }
                    }
                    if !self.status.is_empty() {
                        ui.separator();
                        ui.label(&self.status);
                    }
                });
        });
        self.photos.show(ctx);
        self.show_widget_windows(ctx);
        self.persist_widget_layout(ctx);
    }

    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }
}

fn unix_time() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|time| time.as_secs() as i64)
        .unwrap_or(0)
}

fn data_path() -> std::io::Result<PathBuf> {
    let executable = std::env::current_exe()?;
    let executable_dir = executable.parent().unwrap_or(std::path::Path::new("."));
    let portable = executable_dir.join("nexora-data");
    if !executable_dir.join("nexora-installed").is_file() {
        match std::fs::create_dir_all(&portable).and_then(|()| {
            let probe = portable.join(format!(".write-test-{}", Uuid::new_v4()));
            let file = std::fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&probe)?;
            drop(file);
            std::fs::remove_file(probe)
        }) {
            Ok(()) => return Ok(portable.join("ledger.sqlite3")),
            Err(error)
                if error.kind() == std::io::ErrorKind::PermissionDenied && !portable.exists() => {}
            Err(error) => return Err(error),
        }
    }
    let root = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Nexora");
    std::fs::create_dir_all(&root)?;
    Ok(root.join("ledger.sqlite3"))
}

fn main() -> eframe::Result {
    eframe::run_native(
        "NEXORA",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([1000.0, 720.0])
                .with_icon(egui::IconData {
                    rgba: include_bytes!("../packaging/nexora.rgba").to_vec(),
                    width: 48,
                    height: 48,
                }),
            ..Default::default()
        },
        Box::new(|context| {
            let mut visuals = egui::Visuals::dark();
            visuals.panel_fill = Color32::from_rgb(17, 17, 24);
            visuals.window_fill = Color32::from_rgb(27, 27, 38);
            visuals.selection.bg_fill = Color32::from_rgb(95, 68, 172);
            context.egui_ctx.set_visuals(visuals);
            let path = data_path()?;
            let mut app = App::new(Ledger::open(&path)?)?;
            context.egui_ctx.set_zoom_factor(app.ui_zoom);
            app.apply_compact(&context.egui_ctx);
            app.players.use_database(path.clone());
            app.photos.use_database(path.clone());
            app.sync_panel.use_path(path);
            #[cfg(windows)]
            match tray::Tray::new(&context.egui_ctx) {
                Ok(tray) => app.tray = Some(tray),
                Err(error) => app.status = format!("Не удалось запустить трей: {error}"),
            }
            Ok(Box::new(app))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashboard_renders_without_using_the_desktop() {
        let mut ledger = Ledger::open(":memory:").expect("in-memory database");
        ledger.select_server("GUI QA").expect("test server");
        let mut app = App::new(ledger).expect("app state");
        let context = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            ..Default::default()
        };
        let frame = context.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| app.show_home(ui));
        });
        assert!(!frame.shapes.is_empty());
        assert_eq!(app.timeline.last().expect("today").capital, 0);
    }
}
