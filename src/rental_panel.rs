use super::{analytics_panel, dashboard, photo_panel::PhotoPanel, unix_time, App};
use eframe::egui;
use nexora::{
    Account, Entry, Error, Kind, Ledger, Rental, RentalAsset, RentalPayment, RentalTerms,
};
use uuid::Uuid;

pub struct RentalPanel {
    assets: Vec<RentalAsset>,
    contracts: Vec<Rental>,
    payments: Vec<RentalPayment>,
    asset_id: String,
    contract_id: String,
    account: String,
    title: String,
    category: String,
    value: String,
    renter: String,
    static_id: String,
    rate: String,
    period: String,
    duration: String,
    start_date: String,
    extension: String,
    confirm_close: bool,
    cost: bool,
    amount: String,
    note: String,
    status: String,
}

impl Default for RentalPanel {
    fn default() -> Self {
        Self {
            assets: Vec::new(),
            contracts: Vec::new(),
            payments: Vec::new(),
            asset_id: String::new(),
            contract_id: String::new(),
            account: String::new(),
            title: String::new(),
            category: String::new(),
            value: String::new(),
            renter: String::new(),
            static_id: String::new(),
            rate: String::new(),
            period: "1".into(),
            duration: "1".into(),
            start_date: String::new(),
            extension: "1".into(),
            confirm_close: false,
            cost: false,
            amount: String::new(),
            note: String::new(),
            status: String::new(),
        }
    }
}

impl RentalPanel {
    pub fn load(&mut self, ledger: &Ledger, server: &str) {
        match ledger.rental_assets(server) {
            Ok(assets) => self.assets = assets,
            Err(error) => {
                self.status = error.to_string();
                return;
            }
        }
        if !self.assets.iter().any(|asset| asset.id == self.asset_id) {
            self.asset_id = self
                .assets
                .first()
                .map(|asset| asset.id.clone())
                .unwrap_or_default();
        }
        self.load_contracts(ledger, server);
    }

    fn load_contracts(&mut self, ledger: &Ledger, server: &str) {
        match ledger.rentals(server, &self.asset_id) {
            Ok(contracts) => {
                self.contracts = contracts;
                if !self
                    .contracts
                    .iter()
                    .any(|contract| contract.id == self.contract_id)
                {
                    self.contract_id = self
                        .contracts
                        .first()
                        .map(|contract| contract.id.clone())
                        .unwrap_or_default();
                }
            }
            Err(error) => {
                self.contracts.clear();
                self.status = error.to_string();
            }
        }
        self.load_payments(ledger, server);
    }

    fn load_payments(&mut self, ledger: &Ledger, server: &str) {
        match ledger.rental_payments(server, &self.contract_id) {
            Ok(payments) => self.payments = payments,
            Err(error) => {
                self.payments.clear();
                self.status = error.to_string();
            }
        }
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        ledger: &mut Ledger,
        server: &str,
        accounts: &[Account],
        photos: &mut PhotoPanel,
    ) -> bool {
        super::components::title(ui, "Аренда", 28.0);
        ui.add_space(8.0);
        let mut changed = false;
        ui.collapsing("Добавить имущество", |ui| {
            field(ui, &mut self.title, "Название имущества");
            field(ui, &mut self.category, "Категория");
            field(ui, &mut self.value, "Стоимость");
            if ui.button("Добавить").clicked() {
                let value = if self.value.trim().is_empty() {
                    Some(0)
                } else {
                    self.value.trim().parse::<i64>().ok()
                };
                match value.ok_or(Error::InvalidEntry).and_then(|value| {
                    ledger.add_rental_asset(server, &self.title, &self.category, value)
                }) {
                    Ok(id) => {
                        self.asset_id = id;
                        self.title.clear();
                        self.category.clear();
                        self.value.clear();
                        self.status = "Имущество добавлено".into();
                        self.load(ledger, server);
                    }
                    Err(error) => self.status = error.to_string(),
                }
            }
        });
        if self.assets.is_empty() {
            ui.label("Добавьте имущество, чтобы оформить первую аренду.");
        }
        let previous = self.asset_id.clone();
        let label = self
            .assets
            .iter()
            .find(|asset| asset.id == self.asset_id)
            .map_or("Выберите имущество", |asset| {
                asset.title.as_str()
            });
        egui::ComboBox::from_label("Имущество")
            .selected_text(label)
            .show_ui(ui, |ui| {
                for asset in &self.assets {
                    ui.selectable_value(&mut self.asset_id, asset.id.clone(), &asset.title);
                }
            });
        if previous != self.asset_id {
            self.confirm_close = false;
            self.load_contracts(ledger, server);
        }
        if let Some(asset) = self.assets.iter().find(|asset| asset.id == self.asset_id) {
            super::components::glass(ui, ui.available_width(), 112.0, false, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if photos
                        .thumbnail(ui, ledger, server, "rental", &asset.id)
                        .clicked()
                    {
                        photos.open(server, "rental", &asset.id, &asset.title);
                    }
                    ui.vertical(|ui| {
                        super::components::title(ui, &asset.title, 19.0);
                        super::components::text(ui, &asset.category, 13.0, super::theme::MUTED);
                        super::components::text(
                            ui,
                            dashboard::money(i128::from(asset.value)),
                            17.0,
                            super::theme::ACCENT,
                        );
                    });
                });
            });
            let active = self
                .contracts
                .iter()
                .any(|contract| contract.ended.is_none());
            if !active {
                ui.collapsing("Сдать в аренду", |ui| {
                    self.begin(ui, ledger, server)
                });
            }
            changed = self.show_contracts(ui, ledger, server, accounts);
        }
        if !self.status.is_empty() {
            ui.label(&self.status);
        }
        changed
    }

    fn begin(&mut self, ui: &mut egui::Ui, ledger: &Ledger, server: &str) {
        field(ui, &mut self.renter, "Ник арендатора");
        field(ui, &mut self.static_id, "Static ID арендатора");
        field(ui, &mut self.rate, "Ставка за период");
        field(ui, &mut self.period, "Период, дней");
        field(ui, &mut self.duration, "Общий срок, дней");
        field(
            ui,
            &mut self.start_date,
            "Начало ГГГГ-ММ-ДД (пусто — сейчас)",
        );
        if ui.button("Оформить договор").clicked() {
            let started = if self.start_date.trim().is_empty() {
                Some(unix_time())
            } else {
                analytics_panel::parse_date(self.start_date.trim())
            };
            let terms = RentalTerms {
                renter: &self.renter,
                static_id: &self.static_id,
                rate: self.rate.trim().parse().unwrap_or(0),
                period_days: self.period.trim().parse().unwrap_or(0),
                duration_days: self.duration.trim().parse().unwrap_or(0),
                started: started.unwrap_or(-1),
            };
            match ledger.start_rental(server, &self.asset_id, &terms) {
                Ok(id) => {
                    self.contract_id = id;
                    self.renter.clear();
                    self.static_id.clear();
                    self.start_date.clear();
                    self.status = "Договор оформлен".into();
                    self.load_contracts(ledger, server);
                }
                Err(error) => self.status = error.to_string(),
            }
        }
    }

    fn show_contracts(
        &mut self,
        ui: &mut egui::Ui,
        ledger: &mut Ledger,
        server: &str,
        accounts: &[Account],
    ) -> bool {
        if self.contracts.is_empty() {
            return false;
        }
        ui.separator();
        let old_contract = self.contract_id.clone();
        egui::ComboBox::from_label("История договоров")
            .selected_text(
                self.contracts
                    .iter()
                    .find(|contract| contract.id == self.contract_id)
                    .map_or("Выберите договор".into(), contract_label),
            )
            .show_ui(ui, |ui| {
                for contract in &self.contracts {
                    ui.selectable_value(
                        &mut self.contract_id,
                        contract.id.clone(),
                        contract_label(contract),
                    );
                }
            });
        if old_contract != self.contract_id {
            self.confirm_close = false;
            self.load_payments(ledger, server);
        }
        let Some(contract) = self
            .contracts
            .iter()
            .find(|contract| contract.id == self.contract_id)
        else {
            return false;
        };
        let now = unix_time();
        ui.label(format!(
            "Арендатор {} · Static ID {}",
            contract.renter,
            if contract.static_id.is_empty() {
                "—"
            } else {
                &contract.static_id
            }
        ));
        ui.label(format!(
            "Начало {} · срок до {} · {} за {} дн.",
            analytics_panel::date_label(contract.started),
            analytics_panel::date_label(contract.due),
            dashboard::money(i128::from(contract.rate)),
            contract.period_days
        ));
        ui.label(format!(
            "По договору {} · получено {} · осталось {}",
            dashboard::money(contract.expected()),
            dashboard::money(contract.paid),
            dashboard::money((contract.expected() - contract.paid).max(0))
        ));
        ui.label(format!(
            "Расходы {} · чистый доход {}",
            dashboard::money(contract.costs),
            dashboard::money(contract.paid - contract.costs)
        ));
        if let Some(ended) = contract.ended {
            ui.label(format!("Завершён {}", analytics_panel::date_label(ended)));
        } else {
            if now > contract.due {
                ui.strong("Срок аренды истёк");
            }
            let mut update = None;
            ui.horizontal(|ui| {
                field(ui, &mut self.extension, "Дней продления");
                if ui.button("Продлить").clicked() {
                    update = Some(ledger.extend_rental(
                        server,
                        &contract.id,
                        contract.due,
                        self.extension.trim().parse().unwrap_or(0),
                    ));
                }
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.confirm_close, "Подтвердить завершение");
                if ui
                    .add_enabled(
                        self.confirm_close && now >= contract.started,
                        egui::Button::new("Завершить сейчас"),
                    )
                    .clicked()
                {
                    update = Some(ledger.end_rental(server, &contract.id, now));
                }
            });
            if let Some(update) = update {
                self.status =
                    update.map_or_else(|error| error.to_string(), |()| "Договор обновлён".into());
                self.confirm_close = false;
                self.load_contracts(ledger, server);
                return false;
            }
        }
        ui.collapsing("История платежей и расходов", |ui| {
            if self.payments.is_empty() {
                ui.label("Операций пока нет.");
            }
            for payment in &self.payments {
                let sign = if payment.expense { "−" } else { "+" };
                ui.label(format!(
                    "{} · {}{} · {} {}",
                    analytics_panel::date_label(payment.date),
                    sign,
                    dashboard::money(i128::from(payment.amount)),
                    payment.account,
                    payment.note
                ));
            }
        });
        ui.separator();
        if !accounts.iter().any(|account| account.id == self.account) {
            self.account = accounts
                .first()
                .map(|account| account.id.clone())
                .unwrap_or_default();
        }
        App::account_picker(ui, "Счёт аренды", &mut self.account, accounts);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.cost, false, "Фактическая оплата");
            ui.selectable_value(&mut self.cost, true, "Расход");
        });
        field(ui, &mut self.amount, "Сумма");
        field(ui, &mut self.note, "Комментарий");
        let payment = self
            .amount
            .trim()
            .parse::<i64>()
            .ok()
            .filter(|amount| *amount > 0);
        if !ui
            .add_enabled(
                payment.is_some() && !self.account.is_empty() && now >= contract.started,
                egui::Button::new("Записать операцию"),
            )
            .clicked()
        {
            return false;
        }
        let account = Some(self.account.as_str());
        let entry = Entry {
            id: Uuid::new_v4(),
            server,
            amount: payment.unwrap_or(0),
            date: now,
            kind: if self.cost {
                Kind::Expense
            } else {
                Kind::Income
            },
            debit: if self.cost { account } else { None },
            credit: if self.cost { None } else { account },
            category: "Аренда",
            comment: self.note.trim(),
        };
        match ledger.post_rental_entry(&contract.id, &entry) {
            Ok(_) => {
                self.amount.clear();
                self.note.clear();
                self.status = "Операция записана".into();
                true
            }
            Err(error) => {
                self.status = error.to_string();
                false
            }
        }
    }
}

fn field(ui: &mut egui::Ui, value: &mut String, hint: &str) {
    ui.add(egui::TextEdit::singleline(value).hint_text(hint));
}

fn contract_label(contract: &Rental) -> String {
    format!(
        "{} · {} · {}",
        contract.renter,
        analytics_panel::date_label(contract.started),
        if contract.ended.is_some() {
            "завершён"
        } else {
            "действует"
        }
    )
}
