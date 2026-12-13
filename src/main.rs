#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use eframe::egui;
use nexora::{Account, Day, Entry, FarmSession, FarmState, Goal, HistoryRow, Kind, Ledger, Trade};
use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

mod components;
mod dashboard;
mod deposit_panel;
#[cfg(windows)]
mod game_helper;
#[cfg(windows)]
mod game_monitor;
mod listing;
mod photo_panel;
mod players;
mod reconcile_panel;
mod rental_panel;
mod stock_panel;
mod storage_recovery;
mod sync_panel;
mod theme;
#[cfg(windows)]
mod tray;
mod updates;
mod widgets;
mod workspace_ui;
use widgets::WidgetWindow;
mod analytics_panel;
mod expense_templates;
#[cfg(windows)]
mod startup;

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
    Income,
    Expense,
    History,
    Analytics,
    Goals,
    Trades,
    Stock,
    Rentals,
    Farm,
    Widgets,
    Achievements,
    Players,
    Rankings,
    Settings,
}

impl Page {
    const ALL: [(Self, &'static str); 16] = [
        (Self::Home, "Сегодня"),
        (Self::Goals, "Цели"),
        (Self::Trades, "Перекуп"),
        (Self::Stock, "Склад"),
        (Self::Farm, "Фарм"),
        (Self::Accounts, "Счета"),
        (Self::History, "История"),
        (Self::Income, "Доходы"),
        (Self::Expense, "Расходы"),
        (Self::Rentals, "Аренда"),
        (Self::Analytics, "Аналитика"),
        (Self::Players, "Игроки"),
        (Self::Rankings, "Рейтинги"),
        (Self::Achievements, "Достижения"),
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
    details: nexora::TradeDetails,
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
    original_date: i64,
    date: String,
    debit: Option<String>,
    credit: Option<String>,
}

struct FarmForm {
    id: String,
    title: String,
    comment: String,
    active: Option<String>,
}

struct App {
    ledger: Ledger,
    page: Page,
    timeline: Vec<Day>,
    goal_history: Vec<Day>,
    period: i64,
    analytics: analytics_panel::Analytics,
    achievements: Vec<nexora::Achievement>,
    revision: Option<RevisionForm>,
    history_search: String,
    history_order: usize,
    history_offset: u32,
    history_request: Option<(u8, usize, u32, String)>,
    filtered_history: Vec<HistoryRow>,
    deposit_panel: deposit_panel::DepositsPanel,
    reconcile_panel: reconcile_panel::ReconcilePanel,
    rental_panel: rental_panel::RentalPanel,
    sync_panel: sync_panel::SyncPanel,
    players: players::Players,
    photos: photo_panel::PhotoPanel,
    listing: listing::Listing,
    updates: updates::Updates,
    ui_zoom: f32,
    compact: bool,
    advanced: bool,
    quick_entry: bool,
    quick_amount_focused: bool,
    hide_reconcile_hint: bool,
    reduced_motion: bool,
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
    farm_opened_at: i64,
    farm_last_saved: i64,
    farm_confirmed: std::collections::HashSet<String>,
    farm_edit: Option<FarmForm>,
    trades: Vec<Trade>,
    trade_title: String,
    trade_amount: String,
    trade_date: String,
    trade_details: nexora::TradeDetails,
    trade_order: usize,
    selected_trade: String,
    trade_mode: TradeMode,
    stock_panel: stock_panel::StockPanel,
    trade_projection: nexora::TradeProjection,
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
    account_edit: Option<(String, String, bool)>,
    available: bool,
    source: String,
    target: String,
    amount: String,
    operation_date: String,
    templates: expense_templates::Templates,
    category: String,
    comment: String,
    mode: Mode,
    status: String,
    widgets: [WidgetWindow; 10],
    widget_goal: String,
    widgets_visible: bool,
    saved_widget_layout: String,
    candidate_widget_layout: String,
    widget_layout_changed: std::time::Instant,
    #[cfg(windows)]
    tray: Option<tray::Tray>,
    #[cfg(windows)]
    game: game_helper::Helper,
    #[cfg(windows)]
    close_to_tray: bool,
    #[cfg(windows)]
    auto_start: bool,
    #[cfg(windows)]
    tray_hidden: bool,
    #[cfg(windows)]
    hide_on_first_frame: bool,
    #[cfg(windows)]
    quit_requested: bool,
}

impl App {
    fn new(ledger: Ledger) -> nexora::Result<Self> {
        let active_server = ledger.active_server()?.unwrap_or_default();
        let advanced = ledger.local_setting("ui_advanced")?.as_deref() == Some("1");
        let reconcile_panel = reconcile_panel::ReconcilePanel::new(&ledger)?;
        let updates = updates::Updates::new(&ledger)?;
        let local_nickname = ledger
            .local_setting("profile_nickname")?
            .unwrap_or_default();
        let ui_zoom = ledger
            .local_setting("ui_zoom")?
            .and_then(|value| value.parse::<f32>().ok())
            .filter(|value| (0.75..=1.60).contains(value))
            .unwrap_or(1.0);
        let compact = ledger.local_setting("ui_compact")?.as_deref() == Some("1");
        let reduced_motion = ledger.local_setting("ui_reduced_motion")?.as_deref() == Some("1");
        let widget_goal = ledger.local_setting("widget_goal")?.unwrap_or_default();
        #[cfg(windows)]
        let game = game_helper::Helper::load(&ledger)?;
        #[cfg(windows)]
        let close_to_tray = ledger.local_setting("close_to_tray")?.as_deref() == Some("1");
        let saved_widget_layout = ledger.local_setting("widgets_layout")?.unwrap_or_default();
        let last_operation_account = ledger
            .local_setting("last_operation_account")?
            .unwrap_or_default();
        let mut app = Self {
            ledger,
            page: Page::Home,
            timeline: Vec::new(),
            goal_history: Vec::new(),
            period: 30,
            analytics: Default::default(),
            achievements: Vec::new(),
            revision: None,
            history_search: String::new(),
            history_order: 0,
            history_offset: 0,
            history_request: None,
            filtered_history: Vec::new(),
            deposit_panel: Default::default(),
            reconcile_panel,
            rental_panel: rental_panel::RentalPanel::default(),
            sync_panel: sync_panel::SyncPanel::with_local_nickname(local_nickname),
            players: Default::default(),
            photos: Default::default(),
            listing: Default::default(),
            updates,
            ui_zoom,
            compact,
            advanced,
            quick_entry: false,
            quick_amount_focused: false,
            hide_reconcile_hint: false,
            reduced_motion,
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
            farm_opened_at: unix_time(),
            farm_last_saved: 0,
            farm_confirmed: Default::default(),
            farm_edit: None,
            trades: Vec::new(),
            trade_title: String::new(),
            trade_amount: String::new(),
            trade_date: String::new(),
            trade_details: Default::default(),
            trade_order: 0,
            selected_trade: String::new(),
            trade_mode: TradeMode::Purchase,
            stock_panel: stock_panel::StockPanel::default(),
            trade_projection: nexora::TradeProjection::default(),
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
            account_edit: None,
            available: true,
            source: last_operation_account,
            target: String::new(),
            amount: String::new(),
            operation_date: String::new(),
            templates: Default::default(),
            category: String::new(),
            comment: String::new(),
            mode: Mode::Income,
            status: String::new(),
            widgets_visible: true,
            widget_goal,
            candidate_widget_layout: saved_widget_layout.clone(),
            saved_widget_layout,
            widget_layout_changed: std::time::Instant::now(),
            #[cfg(windows)]
            tray: None,
            #[cfg(windows)]
            game,
            #[cfg(windows)]
            close_to_tray,
            #[cfg(windows)]
            auto_start: startup::enabled().unwrap_or(false),
            #[cfg(windows)]
            tray_hidden: false,
            #[cfg(windows)]
            hide_on_first_frame: false,
            #[cfg(windows)]
            quit_requested: false,
            widgets: [
                WidgetWindow::new("Баланс"),
                WidgetWindow::new("Цели"),
                WidgetWindow::new("Фарм"),
                WidgetWindow::new("Перекуп"),
                WidgetWindow::new("Цель"),
                WidgetWindow::new("Доходы и расходы"),
                WidgetWindow::new("Заработок в час"),
                WidgetWindow::new("Игроки"),
                WidgetWindow::new("Рейтинги"),
                WidgetWindow::new("График капитала"),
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
        self.stock_panel.load(&self.ledger, &self.active_server);
        if let Ok(projection) = self.ledger.trade_projection(&self.active_server) {
            self.trade_projection = projection;
        } else {
            self.trade_projection = nexora::TradeProjection::default();
        }
        self.rental_panel.load(&self.ledger, &self.active_server);
        self.analytics.invalidate();
        self.history_request = None;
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
        let now = unix_time();
        let date = if self.operation_date.trim().is_empty() {
            now
        } else {
            match analytics_panel::parse_date(&self.operation_date) {
                Some(date) if date == now.div_euclid(86_400) * 86_400 => now,
                Some(date) if (0..=now).contains(&date) => date,
                _ => {
                    self.status =
                        "Введите дату операции в формате ГГГГ-ММ-ДД. Будущие даты недоступны."
                            .into();
                    return;
                }
            }
        };
        if self.mode == Mode::Reconciliation {
            return;
        }
        let result = {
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
                self.quick_entry = false;
                let _ = self
                    .ledger
                    .set_local_setting("last_operation_account", &self.source);
                self.reload();
            }
            Err(error) => self.status = error.to_string(),
        }
    }

    fn show_accounts(&mut self, ui: &mut egui::Ui) {
        components::title(ui, "Счета", 28.0);
        let total: i128 = self.accounts.iter().map(|a| i128::from(a.balance)).sum();
        let available: i128 = self
            .accounts
            .iter()
            .filter(|a| a.available)
            .map(|a| i128::from(a.balance))
            .sum();
        components::text(
            ui,
            format!(
                "Капитал {} · Доступно {}",
                dashboard::money(total),
                dashboard::money(available)
            ),
            14.0,
            theme::MUTED,
        );
        ui.add_space(10.0);
        let mut archive = None;
        let columns = if ui.available_width() >= 850.0 {
            3
        } else if ui.available_width() >= 565.0 {
            2
        } else {
            1
        };
        for accounts in self.accounts.chunks(columns) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                let width = (ui.available_width() - 14.0 * (columns - 1) as f32) / columns as f32;
                for account in accounts {
                    ui.push_id(&account.id, |ui| {
                        components::glass(ui, width, 140.0, false, |ui| {
                            components::text(ui, &account.name, 14.0, theme::MUTED);
                            components::title(
                                ui,
                                &dashboard::money(i128::from(account.balance)),
                                24.0,
                            );
                            ui.horizontal_wrapped(|ui| {
                                if components::action(ui, "Сверить", false, 77.0).clicked() {
                                    self.source = account.id.clone();
                                    self.mode = Mode::Reconciliation;
                                    self.reconcile_panel.use_account(&account.id);
                                    self.quick_entry = true;
                                }
                                if ui.small_button("Изменить").clicked() {
                                    self.account_edit = Some((
                                        account.id.clone(),
                                        account.name.clone(),
                                        account.available,
                                    ));
                                }
                                if ui
                                    .add_enabled(
                                        account.balance == 0,
                                        egui::Button::new("Архивировать").small(),
                                    )
                                    .clicked()
                                {
                                    archive = Some((account.id.clone(), true));
                                }
                            });
                        });
                    });
                }
            });
        }
        ui.add_space(8.0);
        if components::action(ui, "Перевести между счетами", true, 188.0).clicked()
        {
            self.mode = Mode::Transfer;
            self.quick_amount_focused = false;
            self.quick_entry = true;
        }
        ui.collapsing("Архив счетов", |ui| {
            match self.ledger.archived_accounts(&self.active_server) {
                Ok(accounts) => {
                    for account in accounts {
                        ui.push_id(&account.id, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(format!(
                                    "{}    {}",
                                    account.name,
                                    dashboard::money(i128::from(account.balance))
                                ));
                                if ui.small_button("Восстановить").clicked() {
                                    archive = Some((account.id.clone(), false));
                                }
                            });
                        });
                    }
                }
                Err(error) => {
                    ui.label(error.to_string());
                }
            }
        });
        if let Some((id, archived)) = archive {
            match self
                .ledger
                .archive_account(&self.active_server, &id, archived)
            {
                Ok(()) => {
                    self.account_edit = None;
                    self.reload();
                }
                Err(error) => self.status = error.to_string(),
            }
        }
        if let Some((id, name, available)) = &mut self.account_edit {
            let mut close = false;
            let mut saved = false;
            ui.group(|ui| {
                ui.label("Редактирование счёта");
                ui.text_edit_singleline(name);
                ui.checkbox(available, "Доступен для покупок");
                if ui.button("Сохранить счёт").clicked() {
                    match self
                        .ledger
                        .update_account(&self.active_server, id, name, *available)
                    {
                        Ok(()) => {
                            close = true;
                            saved = true;
                        }
                        Err(error) => self.status = error.to_string(),
                    }
                }
                close |= ui.button("Закрыть").clicked();
            });
            if close {
                self.account_edit = None;
            }
            if saved {
                self.reload();
            }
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

    fn show_operations(&mut self, ui: &mut egui::Ui, fixed_mode: Option<Mode>) {
        let title = match fixed_mode {
            Some(Mode::Income) => "Новый доход",
            Some(Mode::Expense) => "Быстрый расход",
            Some(Mode::Reconciliation) => "Сверить баланс",
            _ => "Новая операция",
        };
        if fixed_mode != Some(Mode::Reconciliation) {
            components::title(ui, title, 24.0);
        }
        if let Some(mode) = fixed_mode {
            self.mode = mode;
        } else {
            ui.horizontal_wrapped(|ui| {
                for mode in Mode::OPTIONS {
                    ui.selectable_value(&mut self.mode, mode, mode.label());
                }
            });
        }
        if self.mode == Mode::Reconciliation {
            match self.reconcile_panel.show(
                ui,
                &mut self.ledger,
                &self.active_server,
                &self.accounts,
                &mut self.status,
            ) {
                reconcile_panel::Outcome::Complete => {
                    self.quick_entry = false;
                    self.reload();
                }
                reconcile_panel::Outcome::EditHistory => self.page = Page::History,
                reconcile_panel::Outcome::Idle => {}
            }
            return;
        }
        Self::account_picker(ui, "Счёт", &mut self.source, &self.accounts);
        if self.mode == Mode::Transfer {
            Self::account_picker(ui, "Счёт зачисления", &mut self.target, &self.accounts);
        }
        let id = ui.id().with("operation_amount");
        let amount = ui.add(
            egui::TextEdit::singleline(&mut self.amount)
                .id(id)
                .hint_text("Сумма, $")
                .desired_width(ui.available_width().min(360.0)),
        );
        if self.quick_entry && !self.quick_amount_focused {
            amount.request_focus();
            self.quick_amount_focused = true;
        }
        ui.add(
            egui::TextEdit::singleline(&mut self.category)
                .hint_text("Категория")
                .desired_width(ui.available_width().min(360.0)),
        );
        if self.mode == Mode::Expense {
            ui.horizontal_wrapped(|ui| {
                for category in ["Заправка", "Еда", "Ремонт"] {
                    if components::action(ui, category, self.category == category, 76.0).clicked() {
                        self.category = category.into();
                    }
                }
            });
        }
        ui.collapsing("Дополнительные параметры", |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.operation_date)
                    .hint_text("Дата UTC · ГГГГ-ММ-ДД (сегодня)")
                    .desired_width(255.0),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.comment)
                    .hint_text("Комментарий")
                    .desired_width(255.0),
            );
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
                            if session.state != FarmState::Cancelled {
                                ui.selectable_value(
                                    &mut self.selected_farm,
                                    session.id.clone(),
                                    &session.title,
                                );
                            }
                        }
                    });
            }
        });
        if self.mode == Mode::Expense {
            self.templates.show(
                ui,
                &self.ledger,
                &self.active_server,
                &mut self.amount,
                &mut self.category,
                &mut self.comment,
            );
        }
        if components::action(ui, "Записать операцию", true, 165.0).clicked()
            || (self.quick_entry && ui.input(|input| input.key_pressed(egui::Key::Enter)))
        {
            self.save();
        }
    }

    fn show_widget_options(&mut self, ui: &mut egui::Ui) {
        components::title(ui, "Закрепляемые виджеты", 28.0);
        for widget in &mut self.widgets {
            widget.options(ui);
        }
        let selected = self
            .goals
            .iter()
            .find(|goal| goal.id == self.widget_goal && !goal.archived);
        let old = self.widget_goal.clone();
        egui::ComboBox::from_label("Цель в виджете")
            .selected_text(
                selected
                    .map(|goal| goal.name.as_str())
                    .unwrap_or("Основная цель"),
            )
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.widget_goal, String::new(), "Основная цель");
                for goal in self
                    .goals
                    .iter()
                    .filter(|goal| !goal.archived && !goal.completed)
                {
                    ui.selectable_value(&mut self.widget_goal, goal.id.clone(), &goal.name);
                }
            });
        if old != self.widget_goal {
            if let Err(error) = self
                .ledger
                .set_local_setting("widget_goal", &self.widget_goal)
            {
                self.status = error.to_string();
            }
        }
        if ui.button("Включить щелчки во всех виджетах").clicked() {
            for widget in &mut self.widgets {
                widget.passthrough = false;
            }
        }
    }

    fn show_history(&mut self, ui: &mut egui::Ui, mode: Option<Mode>) {
        components::title(ui, "История операций", 28.0);
        let kind = match mode {
            Some(Mode::Income) => 2,
            Some(Mode::Expense) => 3,
            _ => 0,
        };
        let mut query_changed = self
            .history_request
            .as_ref()
            .is_some_and(|request| request.0 != kind);
        ui.horizontal_wrapped(|ui| {
            query_changed |= ui
                .add(
                    egui::TextEdit::singleline(&mut self.history_search)
                        .hint_text("Категория, счёт или комментарий")
                        .char_limit(128),
                )
                .changed();
            egui::ComboBox::from_label("Порядок")
                .selected_text(["Сначала новые", "Сначала старые", "По сумме"][self.history_order])
                .show_ui(ui, |ui| {
                    for (index, title) in ["Сначала новые", "Сначала старые", "По сумме"]
                        .into_iter()
                        .enumerate()
                    {
                        query_changed |= ui
                            .selectable_value(&mut self.history_order, index, title)
                            .changed();
                    }
                });
        });
        if query_changed {
            self.history_offset = 0;
            self.revision = None;
        }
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
                    ui.label("Дата UTC");
                    ui.add(egui::TextEdit::singleline(&mut form.date).hint_text("ГГГГ-ММ-ДД"));
                    if let Some(debit) = &mut form.debit {
                        Self::account_picker(ui, "Счёт списания", debit, &self.accounts);
                    }
                    if let Some(credit) = &mut form.credit {
                        Self::account_picker(ui, "Счёт зачисления", credit, &self.accounts);
                    }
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
                let routing = if save {
                    let date =
                        if analytics_panel::date_label(form.original_date) == form.date.trim() {
                            Some(form.original_date)
                        } else {
                            let now = unix_time();
                            analytics_panel::parse_date(&form.date)
                                .filter(|date| (0..=now).contains(date))
                        };
                    let Some(date) = date else {
                        self.status = "Введите дату операции в формате ГГГГ-ММ-ДД".into();
                        return;
                    };
                    Some(nexora::EntryRouting {
                        debit: form.debit.as_deref(),
                        credit: form.credit.as_deref(),
                        date,
                    })
                } else {
                    None
                };
                match self.ledger.revise_routed_entry(
                    &self.active_server,
                    form.id,
                    form.version,
                    replacement,
                    routing,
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
        const PAGE: u32 = 60;
        let request = (
            kind,
            self.history_order,
            self.history_offset,
            self.history_search.clone(),
        );
        if self.history_request.as_ref() != Some(&request) {
            let order = [
                nexora::HistoryOrder::Newest,
                nexora::HistoryOrder::Oldest,
                nexora::HistoryOrder::Amount,
            ][self.history_order];
            match self.ledger.history_page(
                &self.active_server,
                kind,
                order,
                &self.history_search,
                PAGE + 1,
                self.history_offset,
            ) {
                Ok(rows) => self.filtered_history = rows,
                Err(error) => {
                    self.filtered_history.clear();
                    self.status = error.to_string();
                }
            }
            self.history_request = Some(request);
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(self.history_offset > 0, egui::Button::new("Назад"))
                .clicked()
            {
                self.history_offset = self.history_offset.saturating_sub(PAGE);
            }
            if ui
                .add_enabled(
                    self.filtered_history.len() > PAGE as usize,
                    egui::Button::new("Далее"),
                )
                .clicked()
            {
                self.history_offset = self.history_offset.saturating_add(PAGE);
            }
        });
        if self.filtered_history.is_empty() {
            ui.label("По выбранным условиям операций нет.");
        }
        for row in self.filtered_history.iter().take(PAGE as usize) {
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
            let detail = self.ledger.stock_history_description(
                &self.active_server,
                &row.category,
                &row.comment,
            );
            let label = detail
                .as_deref()
                .filter(|value| !value.is_empty())
                .or_else(|| (!row.comment.is_empty()).then_some(row.comment.as_str()))
                .unwrap_or(name);
            let outgoing = matches!(row.kind, 3 | 4 | 11);
            let incoming = matches!(row.kind, 2 | 5 | 9);
            components::glass(ui, ui.available_width(), 75.0, false, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.vertical(|ui| {
                        components::title(ui, label, 15.0);
                        components::text(
                            ui,
                            format!(
                                "{name} · {} · {} → {}",
                                analytics_panel::date_label(row.date),
                                row.debit.as_deref().unwrap_or("—"),
                                row.credit.as_deref().unwrap_or("—")
                            ),
                            12.0,
                            theme::MUTED,
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if matches!(row.kind, 1 | 2 | 3 | 6 | 10)
                            && ui.small_button("Изменить").clicked()
                        {
                            self.revision = Some(RevisionForm {
                                id: row.id,
                                version: row.version,
                                amount: row.amount.to_string(),
                                category: row.category.clone(),
                                comment: row.comment.clone(),
                                confirmed: false,
                                original_date: row.date,
                                date: analytics_panel::date_label(row.date),
                                debit: row.debit_id.clone(),
                                credit: row.credit_id.clone(),
                            });
                        }
                        components::text(
                            ui,
                            format!(
                                "{}{}",
                                if outgoing {
                                    "−"
                                } else if incoming {
                                    "+"
                                } else {
                                    ""
                                },
                                dashboard::money(i128::from(row.amount))
                            ),
                            15.0,
                            if outgoing {
                                theme::EXPENSE
                            } else if incoming {
                                theme::INCOME
                            } else {
                                theme::TEXT
                            },
                        );
                    });
                });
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
                tray::Command::Quick => self.game.toggle_quick(),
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

    fn mode_picker(&mut self, ui: &mut egui::Ui) {
        let previous = self.advanced;
        ui.selectable_value(&mut self.advanced, false, "Простой");
        ui.selectable_value(&mut self.advanced, true, "Расширенный");
        if previous != self.advanced {
            if let Err(error) = self
                .ledger
                .set_local_setting("ui_advanced", if self.advanced { "1" } else { "0" })
            {
                self.advanced = previous;
                self.status = error.to_string();
            }
        }
    }

    fn interface_options(&mut self, ui: &mut egui::Ui) {
        ui.collapsing("Интерфейс", |ui| {
            ui.horizontal(|ui| self.mode_picker(ui));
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
                self.apply_interface_style(ui.ctx());
                if let Err(error) = self
                    .ledger
                    .set_local_setting("ui_compact", if self.compact { "1" } else { "0" })
                {
                    self.status = error.to_string();
                }
            }
            if ui
                .checkbox(&mut self.reduced_motion, "Отключить анимации интерфейса")
                .changed()
            {
                self.apply_interface_style(ui.ctx());
                let value = if self.reduced_motion { "1" } else { "0" };
                if let Err(error) = self.ledger.set_local_setting("ui_reduced_motion", value) {
                    self.status = error.to_string();
                }
            }
            #[cfg(windows)]
            if ui
                .checkbox(
                    &mut self.auto_start,
                    "Запускать эту копию NEXORA при входе в Windows",
                )
                .changed()
            {
                if let Err(error) = startup::set_enabled(self.auto_start) {
                    self.auto_start = !self.auto_start;
                    self.status = format!("Не удалось изменить автозапуск: {error}");
                }
            }
        });
    }

    fn apply_interface_style(&self, context: &egui::Context) {
        context.style_mut(|style| {
            style.animation_time = if self.reduced_motion {
                0.0
            } else {
                egui::Style::default().animation_time
            };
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
        let data: [Vec<String>; 9] = [
            self.accounts
                .iter()
                .map(|a| format!("{}  $ {}", a.name, a.balance))
                .collect(),
            self.goals
                .iter()
                .filter(|goal| !goal.completed && !goal.archived)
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
            vec![
                format!(
                    "На складе {}",
                    dashboard::money(self.trade_projection.in_stock)
                ),
                format!(
                    "Выручка {}",
                    dashboard::money(self.trade_projection.revenue)
                ),
                format!("Прибыль {}", dashboard::money(self.trade_projection.profit)),
            ],
            self.goals
                .iter()
                .find(|goal| goal.id == self.widget_goal && !goal.completed && !goal.archived)
                .or_else(|| {
                    self.goals
                        .iter()
                        .find(|goal| goal.main && !goal.completed && !goal.archived)
                })
                .map(|goal| {
                    vec![
                        goal.name.clone(),
                        format!(
                            "{}% · осталось {}",
                            available.max(0) * 100 / i128::from(goal.price),
                            dashboard::money((i128::from(goal.price) - available).max(0))
                        ),
                    ]
                })
                .unwrap_or_else(|| vec!["Выберите основную цель в разделе «Цели».".into()]),
            self.timeline
                .last()
                .map(|today| {
                    vec![
                        "Сегодня · UTC".into(),
                        format!("Доходы {}", dashboard::money(today.income)),
                        format!("Расходы {}", dashboard::money(today.expense)),
                        format!("Результат {}", dashboard::money(today.net())),
                    ]
                })
                .unwrap_or_default(),
            self.farm
                .iter()
                .filter_map(|session| {
                    if session.state == FarmState::Cancelled
                        || self.farm_needs_confirmation(session)
                    {
                        return None;
                    }
                    let elapsed = if session.state == FarmState::Running {
                        ctx.request_repaint_after(std::time::Duration::from_secs(1));
                        session
                            .active_seconds
                            .saturating_add(now.saturating_sub(self.farm_sample_time).max(0) as u64)
                    } else {
                        session.active_seconds
                    };
                    let rate = nexora::farm_hourly(session.net, elapsed).ok()??;
                    Some(format!(
                        "{} · {}/ч",
                        session.title,
                        dashboard::money(i128::from(rate))
                    ))
                })
                .take(10)
                .collect(),
            self.players.widget_data(false),
            self.players.widget_data(true),
        ];
        let active_farm = self
            .farm
            .iter()
            .find(|session| session.state == FarmState::Running)
            .or_else(|| {
                self.farm
                    .iter()
                    .find(|session| session.state == FarmState::Paused)
            });
        let primary_goal = self
            .goals
            .iter()
            .find(|goal| goal.id == self.widget_goal && !goal.completed && !goal.archived)
            .or_else(|| {
                self.goals
                    .iter()
                    .find(|goal| goal.main && !goal.completed && !goal.archived)
            });
        let mut farm_action = None;
        for (index, (widget, lines)) in self.widgets.iter_mut().zip(&data).enumerate() {
            if let (2, Some(session)) = (index, active_farm) {
                let running = session.state == FarmState::Running;
                let elapsed = session.active_seconds.saturating_add(if running {
                    now.saturating_sub(self.farm_sample_time).max(0) as u64
                } else {
                    0
                });
                widget.show_content(ctx, |ui, zoom| {
                    components::text(ui, &session.title, 14.0 * zoom, theme::INCOME);
                    ui.horizontal_wrapped(|ui| {
                        components::title(
                            ui,
                            &format!(
                                "{:02}:{:02}:{:02}",
                                elapsed / 3600,
                                elapsed / 60 % 60,
                                elapsed % 60
                            ),
                            26.0 * zoom,
                        );
                        components::text(
                            ui,
                            dashboard::money(i128::from(session.net)),
                            18.0 * zoom,
                            theme::INCOME,
                        );
                    });
                    ui.horizontal_wrapped(|ui| {
                        if components::action(
                            ui,
                            if running {
                                "Пауза"
                            } else {
                                "Продолжить"
                            },
                            false,
                            105.0,
                        )
                        .clicked()
                        {
                            ui.data_mut(|data| {
                                data.insert_temp(egui::Id::new("widget-farm-action"), false)
                            });
                        }
                        if components::action(ui, "Завершить", true, 105.0).clicked() {
                            ui.data_mut(|data| {
                                data.insert_temp(egui::Id::new("widget-farm-action"), true)
                            });
                        }
                    });
                });
                if let Some(finish) = ctx
                    .data_mut(|data| data.remove_temp::<bool>(egui::Id::new("widget-farm-action")))
                {
                    farm_action = Some((session.id.clone(), running, finish));
                }
            } else if let (4, Some(goal)) = (index, primary_goal) {
                let fraction = (available as f64 / goal.price as f64).clamp(0.0, 1.0) as f32;
                widget.show_content(ctx, |ui, zoom| {
                    components::title(ui, &goal.name, 16.0 * zoom);
                    components::text(
                        ui,
                        format!("{:.1}%", fraction * 100.0).replace('.', ","),
                        27.0 * zoom,
                        theme::ACCENT,
                    );
                    components::text(
                        ui,
                        format!(
                            "Осталось {}",
                            dashboard::money((i128::from(goal.price) - available).max(0))
                        ),
                        13.0 * zoom,
                        theme::MUTED,
                    );
                    components::progress(ui, fraction);
                });
            } else {
                widget.show(ctx, lines);
            }
        }
        if let Some((id, running, finish)) = farm_action {
            if finish {
                self.page = Page::Farm;
                self.finishing_farm = Some(id);
                #[cfg(windows)]
                self.show_root(ctx, true);
            } else {
                let target = if running {
                    FarmState::Paused
                } else {
                    FarmState::Running
                };
                match self
                    .ledger
                    .change_farm_state(&self.active_server, &id, target, now, None)
                {
                    Ok(()) => self.reload(),
                    Err(error) => self.status = error.to_string(),
                }
            }
        }
        self.widgets[9].show_content(ctx, |ui, _| dashboard::chart(ui, &self.timeline));
    }

    fn show_farm(&mut self, ui: &mut egui::Ui) {
        components::title(ui, "Фарм", 28.0);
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
        let mut keep_running = None;
        let mut pause_at = None;
        for session in &self.farm {
            if session.state == FarmState::Running && self.farm_needs_confirmation(session) {
                ui.group(|ui| {
                    ui.label(format!(
                        "{} · Работа продолжалась, пока NEXORA была закрыта?",
                        session.title
                    ));
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Да, учесть прошедшее время").clicked() {
                            keep_running = Some(session.id.clone());
                        }
                        if ui.button("Нет, поставить на паузу").clicked() {
                            let checkpoint = self
                                .ledger
                                .local_setting(&format!("farm_checkpoint/{}", session.id))
                                .ok()
                                .flatten()
                                .and_then(|value| value.parse().ok());
                            let cutoff = checkpoint
                                .unwrap_or(session.transition_at)
                                .max(session.transition_at)
                                .min(now);
                            pause_at = Some((session.id.clone(), cutoff));
                        }
                    });
                });
                continue;
            }
            let is_active = matches!(session.state, FarmState::Running | FarmState::Paused);
            components::glass(
                ui,
                ui.available_width(),
                if is_active { 125.0 } else { 67.0 },
                is_active,
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        components::title(ui, &session.title, if is_active { 21.0 } else { 15.0 });
                        let active = if session.state == FarmState::Running {
                            ui.ctx()
                                .request_repaint_after(std::time::Duration::from_secs(1));
                            session.active_seconds.saturating_add(
                                now.saturating_sub(self.farm_sample_time).max(0) as u64,
                            )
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
                                    action = Some((session.id.clone(), next, None, None));
                                }
                                if ui.button("Завершить").clicked() {
                                    self.finishing_farm = Some(session.id.clone());
                                    self.actual_farm_balance.clear();
                                }
                                if ui.button("Отменить сессию").clicked() {
                                    action = Some((
                                        session.id.clone(),
                                        FarmState::Cancelled,
                                        None,
                                        None,
                                    ));
                                }
                            }
                            FarmState::Finished | FarmState::Cancelled => {}
                        }
                        if ui.small_button("Изменить").clicked() {
                            self.farm_edit = Some(FarmForm {
                                id: session.id.clone(),
                                title: session.title.clone(),
                                comment: session.comment.clone(),
                                active: (session.state == FarmState::Finished)
                                    .then(|| session.active_seconds.to_string()),
                            });
                        }
                    });
                },
            );
        }
        if let Some(id) = keep_running {
            self.farm_confirmed.insert(id);
            self.save_farm_checkpoints(now);
        }
        if let Some((id, cutoff)) = pause_at {
            match self.ledger.change_farm_state(
                &self.active_server,
                &id,
                FarmState::Paused,
                cutoff,
                None,
            ) {
                Ok(()) => self.reload(),
                Err(error) => self.status = error.to_string(),
            }
        }
        if let Some(form) = &mut self.farm_edit {
            let mut close = false;
            let mut saved = false;
            ui.group(|ui| {
                ui.heading("Редактирование сессии");
                ui.add(egui::TextEdit::singleline(&mut form.title).hint_text("Название"));
                ui.add(egui::TextEdit::multiline(&mut form.comment).hint_text("Комментарий"));
                if let Some(active) = &mut form.active {
                    ui.horizontal(|ui| {
                        ui.label("Активное время, секунд");
                        ui.text_edit_singleline(active);
                    });
                }
                if ui.button("Сохранить сессию").clicked() {
                    let active = form
                        .active
                        .as_deref()
                        .map(|value| value.trim().parse::<i64>())
                        .transpose();
                    match active {
                        Ok(active) => match self.ledger.edit_farm(
                            &self.active_server,
                            &form.id,
                            &form.title,
                            &form.comment,
                            active,
                        ) {
                            Ok(()) => {
                                close = true;
                                saved = true;
                            }
                            Err(error) => self.status = error.to_string(),
                        },
                        Err(_) => self.status = "Введите активное время в секундах".into(),
                    }
                }
                close |= ui.button("Закрыть").clicked();
            });
            if close {
                self.farm_edit = None;
            }
            if saved {
                self.reload();
            }
        }
        if let Some(session) = self.finishing_farm.clone() {
            let current = self
                .farm
                .iter()
                .find(|row| row.id == session)
                .and_then(|row| self.ledger.balance(&self.active_server, &row.account).ok());
            ui.group(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.actual_farm_balance)
                    .hint_text("Фактический баланс счёта"));
                let actual = self.actual_farm_balance.trim().parse::<i64>();
                if let (Ok(balance), Some(expected)) = (actual, current) {
                    let difference = i128::from(balance) - i128::from(expected);
                    ui.label(format!("По журналу $ {expected} · расхождение $ {difference:+}"));
                    if difference != 0 {
                        ui.label("Если расхождение относится к нескольким сессиям, сначала внесите доходы или расходы и укажите сессию для каждой операции.");
                        if ui.button("Отнести расхождение на эту сессию и завершить").clicked() {
                            action = Some((session.clone(), FarmState::Finished, Some(balance), Some(expected)));
                        }
                    }
                    if ui.button("Завершить по связанным операциям").clicked() {
                        action = Some((session, FarmState::Finished, Some(balance), None));
                    }
                }
                if ui.button("Назад").clicked() {
                    self.finishing_farm = None;
                }
            });
        }
        if let Some((session, state, balance, expected)) = action {
            let result = match (balance, expected) {
                (Some(actual), Some(expected)) => {
                    self.ledger
                        .settle_farm(&self.active_server, &session, now, actual, expected)
                }
                _ => self.ledger.change_farm_state(
                    &self.active_server,
                    &session,
                    state,
                    now,
                    balance,
                ),
            };
            match result {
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

    fn farm_needs_confirmation(&self, session: &FarmSession) -> bool {
        session.transition_at < self.farm_opened_at && !self.farm_confirmed.contains(&session.id)
    }

    fn save_farm_checkpoints(&mut self, now: i64) {
        for session in &self.farm {
            if session.state == FarmState::Running && !self.farm_needs_confirmation(session) {
                let key = format!("farm_checkpoint/{}", session.id);
                if let Err(error) = self.ledger.set_local_setting(&key, &now.to_string()) {
                    self.status = error.to_string();
                }
            }
        }
        self.farm_last_saved = now;
    }

    fn stock_actions(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if components::action(ui, "+ Покупка", true, 128.0).clicked() {
                self.stock_panel.open(false, None, &self.source);
            }
            if components::action(ui, "+ Продажа", false, 128.0).clicked() {
                self.stock_panel.open(true, None, &self.source);
            }
        });
    }

    fn show_stock(&mut self, ui: &mut egui::Ui) {
        components::title(ui, "Склад", 28.0);
        self.stock_actions(ui);
        ui.add_space(10.0);
        self.stock_panel.show_products(
            ui,
            &self.ledger,
            &self.active_server,
            &mut self.photos,
            &mut self.listing,
            &self.source,
        );
    }

    fn show_trades(&mut self, ui: &mut egui::Ui) {
        components::title(ui, "Перекуп", 28.0);
        self.stock_actions(ui);
        ui.add_space(10.0);
        let report = &self.trade_projection;
        components::glass(ui, ui.available_width(), 104.0, false, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (label, value, color) in [
                    ("В товаре", report.in_stock, theme::ACCENT),
                    ("Выручка", report.revenue, theme::TEXT),
                    ("Прибыль", report.profit, theme::INCOME),
                    ("Убытки", report.losses, theme::EXPENSE),
                ] {
                    ui.vertical(|ui| {
                        ui.set_min_width(154.0);
                        components::text(ui, label, 13.0, theme::MUTED);
                        components::text(ui, dashboard::money(value), 23.0, color);
                    });
                }
            });
        });
        ui.add_space(9.0);
        self.stock_panel.show_products(
            ui,
            &self.ledger,
            &self.active_server,
            &mut self.photos,
            &mut self.listing,
            &self.source,
        );
        ui.add_space(12.0);
        ui.collapsing(
            "Журнал индивидуальных сделок",
            |ui| self.show_legacy_trades(ui),
        );
    }

    fn show_legacy_trades(&mut self, ui: &mut egui::Ui) {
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
            trade_details_fields(ui, &mut self.trade_details, false);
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
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.trade_amount).hint_text("Сумма"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.trade_date)
                        .hint_text("Дата UTC · ГГГГ-ММ-ДД"),
                );
            });
        }
        if ui.button("Провести операцию по сделке").clicked() {
            match self.save_trade() {
                Ok(()) => {
                    self.trade_amount.clear();
                    self.trade_title.clear();
                    self.trade_details = Default::default();
                    self.trade_date.clear();
                    self.status = "Операция по сделке сохранена".into();
                    self.reload();
                }
                Err(error) => self.status = error,
            }
        }
        let projection = &self.trade_projection;
        let mut single_trade_profit = 0_i128;
        let mut sold = 0_u64;
        let mut profitable = 0_u64;
        let mut held_seconds = 0_i128;
        let mut roi_sum = 0.0;
        let mut best = None::<(&str, i64)>;
        let mut worst = None::<(&str, i64)>;
        for trade in self.trades.iter().filter(|trade| !trade.removed) {
            if let (Some(profit), Some(sold_at)) = (trade.profit, trade.sold_at) {
                sold += 1;
                profitable += u64::from(profit > 0);
                held_seconds += i128::from(sold_at.saturating_sub(trade.bought_at).max(0));
                let cost = i128::from(trade.purchase) + i128::from(trade.expenses);
                if cost > 0 {
                    roi_sum += profit as f64 * 100.0 / cost as f64;
                }
                if best.is_none_or(|(_, value)| profit > value) {
                    best = Some((&trade.title, profit));
                }
                if worst.is_none_or(|(_, value)| profit < value) {
                    worst = Some((&trade.title, profit));
                }
            }
            single_trade_profit += i128::from(trade.profit.unwrap_or_default());
        }
        ui.label(format!(
            "Чистая прибыль {} · Убытки {} · В непроданных товарах {}",
            dashboard::money(projection.profit),
            dashboard::money(projection.losses),
            dashboard::money(projection.in_stock)
        ));
        ui.label(format!(
            "Продажи {} · Выручка {} · Комиссии {}",
            projection.sales,
            dashboard::money(projection.revenue),
            dashboard::money(projection.commission)
        ));
        if sold > 0 {
            ui.label(format!(
                "Штучные сделки · продано {sold} · прибыльных {:.1}% · средняя прибыль {} · средний ROI {:.1}% · владение в среднем {:.1} ч",
                profitable as f64 * 100.0 / sold as f64,
                dashboard::money(single_trade_profit / i128::from(sold)),
                roi_sum / sold as f64,
                held_seconds as f64 / (3600.0 * sold as f64),
            ));
            if let (Some((best_name, best_value)), Some((worst_name, worst_value))) = (best, worst)
            {
                ui.label(format!(
                    "Лучшая · {best_name} {}   Худшая · {worst_name} {}",
                    dashboard::money(i128::from(best_value)),
                    dashboard::money(i128::from(worst_value))
                ));
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.trade_search)
                    .hint_text("Товар, категория, комментарий"),
            );
            egui::ComboBox::from_label("Сортировка")
                .selected_text(
                    ["Сначала новые", "Сначала старые", "По прибыли", "По цене"][self.trade_order],
                )
                .show_ui(ui, |ui| {
                    for (index, title) in
                        ["Сначала новые", "Сначала старые", "По прибыли", "По цене"]
                            .into_iter()
                            .enumerate()
                    {
                        ui.selectable_value(&mut self.trade_order, index, title);
                    }
                });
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
        let mut trades: Vec<_> = self.trades.iter().collect();
        match self.trade_order {
            1 => trades.reverse(),
            2 => trades.sort_by_key(|trade| std::cmp::Reverse(trade.profit)),
            3 => trades.sort_by_key(|trade| std::cmp::Reverse(trade.purchase)),
            _ => {}
        }
        for trade in trades {
            let visible = match self.trade_filter {
                1 => !trade.removed && trade.sale.is_none(),
                2 => !trade.removed && trade.profit.is_some_and(|value| value > 0),
                3 => !trade.removed && trade.profit.is_some_and(|value| value < 0),
                4 => !trade.removed && trade.profit == Some(0),
                5 => trade.removed,
                _ => !trade.removed,
            };
            if !visible
                || ![&trade.title, &trade.details.category, &trade.details.note]
                    .iter()
                    .any(|value| value.to_lowercase().contains(&search))
            {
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
                        details: trade.details.clone(),
                        preview: None,
                    });
                }
                if ui.button("Фото").clicked() {
                    self.photos
                        .open(&self.active_server, "trade", &trade.id, &trade.title);
                }
                if trade.sale.is_none() && !trade.removed && ui.button("Объявление").clicked()
                {
                    self.listing
                        .open(&trade.id, &trade.title, &trade.details.note);
                }
                ui.label(format!(
                    "{}   •   Куплено за $ {}   •   Расходы $ {}   •   {result}",
                    trade.title, trade.purchase, trade.expenses
                ));
            });
            if !trade.details.category.is_empty() {
                ui.label(&trade.details.category);
            }
            let purchase = format!(
                "Куплено {} · {}",
                analytics_panel::date_label(trade.bought_at),
                trade.purchase_account.as_deref().unwrap_or("—")
            );
            if let Some(date) = trade.sold_at {
                let basis = i128::from(trade.purchase) + i128::from(trade.expenses);
                let roi = if basis > 0 {
                    format!(
                        " · ROI {:.1}%",
                        trade.profit.unwrap_or(0) as f64 * 100.0 / basis as f64
                    )
                } else {
                    String::new()
                };
                ui.label(format!(
                    "{purchase} → продано {} · {}{roi}",
                    analytics_panel::date_label(date),
                    trade.sale_account.as_deref().unwrap_or("—")
                ));
            } else {
                ui.label(purchase);
            }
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
            changed |= trade_details_fields(ui, &mut form.details, form.sale.is_some());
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
                        match self.ledger.edit_trade_with_details(
                            &self.active_server,
                            &form.id,
                            &edit,
                            Some(&form.details),
                        ) {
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
        let date = if self.trade_date.trim().is_empty() {
            unix_time()
        } else {
            let now = unix_time();
            let date = analytics_panel::parse_date(&self.trade_date)
                .filter(|date| (0..=now).contains(date))
                .ok_or_else(|| "Введите дату сделки в формате ГГГГ-ММ-ДД".to_string())?;
            if date == now.div_euclid(86_400) * 86_400 {
                now
            } else {
                date
            }
        };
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
            category: &self.trade_details.category,
            comment: self.trade_title.trim(),
        };
        let result = match self.trade_mode {
            TradeMode::Purchase => self
                .ledger
                .purchase_item_with_details(entry, &self.trade_details),
            TradeMode::Sale => self.ledger.sell_item(&self.selected_trade, entry),
            TradeMode::Expense => self.ledger.add_trade_expense(&self.selected_trade, entry),
            TradeMode::ExistingExpense => unreachable!(),
        };
        result.map_err(|error| error.to_string())
    }

    fn show_goals(&mut self, ui: &mut egui::Ui, available: i128) {
        components::title(ui, "Цели", 28.0);
        ui.checkbox(&mut self.goal_archive, "Архив");

        let mut archive = None;
        let mut reload = false;
        let mut visibility = None;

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
            components::glass(ui, ui.available_width(), 144.0, false, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if self
                        .photos
                        .thumbnail(ui, &self.ledger, &self.active_server, "goal", &goal.id)
                        .on_hover_text("Фото цели")
                        .clicked()
                    {
                        self.photos
                            .open(&self.active_server, "goal", &goal.id, &goal.name);
                    }
                    ui.vertical(|ui| {
                        components::title(ui, &goal.name, 17.0);
                        components::text(
                            ui,
                            dashboard::money(i128::from(goal.price)),
                            13.0,
                            theme::MUTED,
                        );
                    });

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
                if !goal.archived {
                    let fraction = if goal.completed {
                        1.0
                    } else {
                        (available as f64 / goal.price as f64).clamp(0.0, 1.0) as f32
                    };
                    components::progress(ui, fraction);
                }
                if !goal.description.is_empty() {
                    ui.label(&goal.description);
                }
                if !goal.archived {
                    ui.push_id(&goal.id, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            let mut public = goal.is_public;
                            let mut photo = goal.public_photo;
                            let changed = ui
                                .checkbox(&mut public, "Показывать цель игрокам")
                                .changed();
                            let photo_changed = public
                                && ui.checkbox(&mut photo, "Показывать текущее фото").changed();
                            if changed || photo_changed {
                                visibility = Some((goal.id.clone(), public, photo));
                            }
                        });
                    });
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
            });
            ui.add_space(6.0);
        }
        if let Some((id, archived)) = archive {
            match self.ledger.archive_goal(&self.active_server, &id, archived) {
                Ok(()) => reload = true,
                Err(error) => self.status = error.to_string(),
            }
        }
        if let Some((id, public, photo)) = visibility {
            match self
                .ledger
                .set_goal_visibility(&self.active_server, &id, public, photo)
            {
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

impl App {
    fn render(&mut self, ctx: &egui::Context) {
        let now = unix_time();
        if self
            .timeline
            .last()
            .is_some_and(|day| day.unix_day != now.div_euclid(86_400))
        {
            self.reload_timeline();
        }
        if self
            .farm
            .iter()
            .any(|session| session.state == FarmState::Running)
        {
            if now.saturating_sub(self.farm_last_saved) >= 30 {
                self.save_farm_checkpoints(now);
            }
            ctx.request_repaint_after(std::time::Duration::from_secs(30));
        }
        #[cfg(windows)]
        {
            self.handle_tray(ctx);
            self.handle_game_events();
        }
        if self.sync_panel.tick(ctx, &self.ledger) {
            if let Ok(Some(server)) = self.ledger.active_server() {
                self.active_server = server.clone();
                self.server = server;
            }
            self.reload();
        }
        #[cfg(windows)]
        if self.tray_hidden {
            if std::mem::take(&mut self.hide_on_first_frame) {
                // eframe shows the root after its first paint before applying viewport commands.
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            }
            self.show_widget_windows(ctx);
            self.persist_widget_layout(ctx);
            self.show_game_windows(ctx);
            return;
        }
        self.titlebar(ctx);
        if !self.active_server.is_empty() {
            self.navigation(ctx);
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::BACKGROUND))
            .show(ctx, |ui| {
                theme::background(ui);
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(26, 20))
                    .show(ui, |ui| {
                        let width = ui.available_width().min(1720.0);
                        let alignment = (ui.available_width() - width) * 0.5;
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            ui.add_space(alignment);
                            ui.vertical(|ui| {
                                ui.set_width(width);
                                ui.spacing_mut().item_spacing.x = 8.0;
                                if self.active_server.is_empty() || self.page == Page::Settings {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label("Сервер");
                                        ui.text_edit_singleline(&mut self.server);
                                        if ui.button("Открыть").clicked()
                                            && !self.server.trim().is_empty()
                                        {
                                            let server = self.server.trim();
                                            match self.ledger.select_server(server) {
                                                Ok(()) => {
                                                    self.active_server = server.to_owned();
                                                    self.selected_goal = None;
                                                    self.goal_form = None;
                                                    self.account_edit = None;
                                                    self.trade_form = None;
                                                    self.stock_panel =
                                                        stock_panel::StockPanel::default();
                                                    self.listing = listing::Listing::default();
                                                    self.finishing_farm = None;
                                                    self.farm_edit = None;
                                                    self.selected_farm.clear();
                                                    self.revision = None;
                                                    self.history_offset = 0;
                                                    self.reconcile_panel.reset();
                                                    self.rental_panel =
                                                        rental_panel::RentalPanel::default();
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
                                }
                                if self.active_server.is_empty() {
                                    ui.label("Введите название сервера Majestic RP.");
                                    if self.sync_panel.show(ui, &mut self.ledger, "") {
                                        self.reload();
                                    }
                                    return;
                                }
                                egui::ScrollArea::vertical().id_salt(self.page as u8).show(
                                    ui,
                                    |ui| {
                                        ui.add_space(10.0);
                                        match self.page {
                                            Page::Home => self.show_home(ui),
                                            Page::Accounts => self.show_accounts(ui),
                                            Page::Income | Page::Expense => {
                                                let mode = if self.page == Page::Income {
                                                    Mode::Income
                                                } else {
                                                    Mode::Expense
                                                };
                                                self.show_operations(ui, Some(mode));
                                                ui.separator();
                                                self.show_history(ui, Some(mode));
                                            }
                                            Page::History => self.show_history(ui, None),
                                            Page::Analytics => self.analytics.show(
                                                ui,
                                                &self.ledger,
                                                &self.active_server,
                                                &self.farm,
                                                unix_time(),
                                            ),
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
                                            Page::Stock => self.show_stock(ui),
                                            Page::Rentals => {
                                                if self.rental_panel.show(
                                                    ui,
                                                    &mut self.ledger,
                                                    &self.active_server,
                                                    &self.accounts,
                                                    &mut self.photos,
                                                ) {
                                                    self.reload();
                                                }
                                            }
                                            Page::Farm => self.show_farm(ui),
                                            Page::Widgets => self.show_widget_options(ui),
                                            Page::Achievements => {
                                                components::title(ui, "Достижения", 28.0);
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
                                                    let progress = (item.progress.max(0) as f64
                                                        / item.target as f64)
                                                        .min(1.0)
                                                        as f32;
                                                    components::glass(
                                                        ui,
                                                        ui.available_width(),
                                                        103.0,
                                                        false,
                                                        |ui| {
                                                            components::title(ui, &item.name, 16.0);
                                                            components::text(
                                                                ui,
                                                                item.category,
                                                                12.0,
                                                                theme::MUTED,
                                                            );
                                                            components::progress(ui, progress);
                                                        },
                                                    );
                                                }
                                            }
                                            Page::Players => self.players.show(ui, false),
                                            Page::Rankings => self.players.show(ui, true),
                                            Page::Settings => {
                                                components::title(ui, "Настройки", 28.0);
                                                components::glass(
                                                    ui,
                                                    ui.available_width(),
                                                    120.0,
                                                    false,
                                                    |ui| {
                                                        components::title(ui, "Приложение", 19.0);
                                                        self.interface_options(ui);
                                                        self.updates.show(ui, &self.ledger);
                                                    },
                                                );
                                                #[cfg(windows)]
                                                {
                                                    self.tray_option(ui);
                                                    self.game_settings(ui);
                                                }
                                                ui.add_space(9.0);
                                                let mut changed = false;
                                                components::glass(
                                                    ui,
                                                    ui.available_width(),
                                                    138.0,
                                                    false,
                                                    |ui| {
                                                        self.players.privacy(ui);
                                                        changed = self.sync_panel.show(
                                                            ui,
                                                            &mut self.ledger,
                                                            &self.active_server,
                                                        );
                                                    },
                                                );
                                                if changed {
                                                    self.reload();
                                                }
                                            }
                                        }
                                        if !self.status.is_empty() {
                                            ui.separator();
                                            ui.label(&self.status);
                                        }
                                    },
                                );
                            });
                        });
                    });
            });
        self.show_quick_dialog(ctx);
        if self
            .stock_panel
            .show_dialog(ctx, &mut self.ledger, &self.active_server, &self.accounts)
        {
            self.reload();
        }
        self.photos.show(ctx);
        self.listing.show(ctx, &self.ledger, &self.active_server);
        #[cfg(windows)]
        self.show_game_windows(ctx);
        self.show_widget_windows(ctx);
        self.persist_widget_layout(ctx);
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.render(ctx);
    }

    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.save_farm_checkpoints(unix_time());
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

fn trade_details_fields(ui: &mut egui::Ui, details: &mut nexora::TradeDetails, sold: bool) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        changed |= ui
            .add(egui::TextEdit::singleline(&mut details.category).hint_text("Категория"))
            .changed();
        changed |= ui
            .add(egui::TextEdit::singleline(&mut details.note).hint_text("Комментарий"))
            .changed();
        changed |= ui
            .add(egui::TextEdit::singleline(&mut details.seller).hint_text("Ник продавца"))
            .changed();
        changed |= ui
            .add(
                egui::TextEdit::singleline(&mut details.seller_static).hint_text("Статик продавца"),
            )
            .changed();
        if sold {
            changed |= ui
                .add(egui::TextEdit::singleline(&mut details.buyer).hint_text("Ник покупателя"))
                .changed();
            changed |= ui
                .add(
                    egui::TextEdit::singleline(&mut details.buyer_static)
                        .hint_text("Статик покупателя"),
                )
                .changed();
        }
    });
    changed
}

fn main() -> eframe::Result {
    let start_in_tray = cfg!(windows) && std::env::args_os().any(|arg| arg == "--tray");
    eframe::run_native(
        "NEXORA",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([1280.0, 800.0])
                .with_min_inner_size([520.0, 380.0])
                .with_decorations(false)
                .with_visible(!start_in_tray)
                .with_active(!start_in_tray)
                .with_icon(egui::IconData {
                    rgba: include_bytes!("../packaging/nexora.rgba").to_vec(),
                    width: 48,
                    height: 48,
                }),
            ..Default::default()
        },
        Box::new(move |context| {
            theme::apply(&context.egui_ctx);
            let path = data_path()?;
            if nexora::recovery_pending(&path) {
                context
                    .egui_ctx
                    .send_viewport_cmd(egui::ViewportCommand::Visible(true));
                context
                    .egui_ctx
                    .send_viewport_cmd(egui::ViewportCommand::Decorations(true));
                return Ok(Box::new(storage_recovery::StorageRecovery::new(
                    path,
                    "Предыдущее восстановление базы было прервано.".into(),
                    true,
                )));
            }
            let database = Ledger::open(&path).and_then(|ledger| {
                ledger.check_integrity()?;
                Ok(ledger)
            });
            let mut app = match database.and_then(App::new) {
                Ok(app) => app,
                Err(error) => {
                    let writable = match &error {
                        nexora::Error::Integrity => true,
                        nexora::Error::Sqlite(rusqlite::Error::SqliteFailure(sqlite, _)) => {
                            matches!(
                                sqlite.code,
                                rusqlite::ErrorCode::DatabaseCorrupt
                                    | rusqlite::ErrorCode::NotADatabase
                            )
                        }
                        _ => false,
                    };
                    context
                        .egui_ctx
                        .send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    context
                        .egui_ctx
                        .send_viewport_cmd(egui::ViewportCommand::Decorations(true));
                    return Ok(Box::new(storage_recovery::StorageRecovery::new(
                        path,
                        format!("Не удалось открыть рабочую базу. {error}"),
                        writable,
                    )));
                }
            };
            context.egui_ctx.set_zoom_factor(app.ui_zoom);
            app.apply_interface_style(&context.egui_ctx);
            app.players.use_database(path.clone());
            app.photos.use_database(path.clone());
            app.sync_panel.use_path(path);
            #[cfg(windows)]
            {
                let wake = game_monitor::RootWake::new(context);
                match tray::Tray::new(wake.clone()) {
                    Ok(tray) => {
                        app.tray = Some(tray);
                        app.tray_hidden = start_in_tray;
                        app.hide_on_first_frame = start_in_tray;
                        if start_in_tray && app.game.widgets {
                            app.widgets_visible = false;
                        }
                    }
                    Err(error) => {
                        context
                            .egui_ctx
                            .send_viewport_cmd(egui::ViewportCommand::Visible(true));
                        app.status = format!("Не удалось запустить трей: {error}");
                    }
                }
                match game_monitor::Worker::new(wake, app.game.options()) {
                    Ok(worker) => app.game.worker = Some(worker),
                    Err(error) => app.status = error.to_string(),
                }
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

    #[test]
    fn all_routes_tessellate_at_common_window_sizes() {
        let mut ledger = Ledger::open(":memory:").expect("in-memory database");
        ledger.select_server("GUI QA").expect("test server");
        let mut app = App::new(ledger).expect("app state");
        for dimensions in [
            [1024.0, 768.0],
            [1280.0, 800.0],
            [1920.0, 1080.0],
            [2560.0, 1440.0],
            [3440.0, 1440.0],
            [3840.0, 2160.0],
        ] {
            let context = egui::Context::default();
            for (page, name) in Page::ALL {
                app.page = page;
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::Vec2::from(dimensions),
                    )),
                    ..Default::default()
                };
                let frame = context.run(input, |ctx| app.render(ctx));
                assert!(
                    !context
                        .tessellate(frame.shapes, frame.pixels_per_point)
                        .is_empty(),
                    "{name} did not produce drawing primitives at {dimensions:?}",
                );
            }
        }
    }
}
