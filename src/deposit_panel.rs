use eframe::egui::{self, RichText};
use nexora::{Account, Deposit, DepositTerms, Entry, Kind, Ledger};
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Fund,
    Withdraw,
    Interest,
}

pub struct DepositsPanel {
    name: String,
    rate: String,
    period: String,
    compound: bool,
    spendable: bool,
    selected: String,
    account: String,
    amount: String,
    action: Action,
    deposits: Vec<Deposit>,
}

impl Default for DepositsPanel {
    fn default() -> Self {
        Self {
            name: String::new(),
            rate: String::new(),
            period: "30".into(),
            compound: false,
            spendable: false,
            selected: String::new(),
            account: String::new(),
            amount: String::new(),
            action: Action::Fund,
            deposits: Vec::new(),
        }
    }
}

impl DepositsPanel {
    pub fn load(&mut self, ledger: &Ledger, server: &str) -> nexora::Result<()> {
        self.deposits = ledger.deposits(server)?;
        if !self
            .deposits
            .iter()
            .any(|deposit| deposit.account == self.selected)
        {
            self.selected = self
                .deposits
                .first()
                .map(|deposit| deposit.account.clone())
                .unwrap_or_default();
        }
        Ok(())
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        ledger: &mut Ledger,
        server: &str,
        accounts: &[Account],
        now: i64,
        status: &mut String,
    ) -> bool {
        ui.heading("Вклады");
        for deposit in &self.deposits {
            let projected = deposit
                .estimate(90)
                .map(|amount| crate::dashboard::money(i128::from(amount)))
                .unwrap_or_else(|error| error.to_string());
            ui.horizontal_wrapped(|ui| {
                ui.strong(&deposit.name);
                ui.label(crate::dashboard::money(i128::from(deposit.balance)));
                ui.label(format!("Прогноз на 90 дней: {projected}"));
            });
        }
        let mut changed = false;
        ui.collapsing("Открыть вклад", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.name).hint_text("Название"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.rate).hint_text("Ставка за период, б.п."),
                );
                ui.add(egui::TextEdit::singleline(&mut self.period).hint_text("Дней в периоде"));
            });
            ui.label("100 базисных пунктов = 1% за период.");
            ui.checkbox(&mut self.compound, "Капитализация");
            ui.checkbox(&mut self.spendable, "Доступен для покупок");
            if ui.button("Открыть вклад").clicked() {
                let rate = self.rate.trim().parse::<u32>();
                let period = self.period.trim().parse::<u32>();
                match (rate, period) {
                    (Ok(rate_bps), Ok(period_days)) => {
                        let terms = DepositTerms {
                            rate_bps,
                            period_days,
                            compound: self.compound,
                        };
                        match ledger.open_deposit(
                            server,
                            self.name.trim(),
                            self.spendable,
                            terms,
                            now,
                        ) {
                            Ok(id) => {
                                self.selected = id;
                                self.name.clear();
                                self.rate.clear();
                                *status = "Вклад открыт".to_owned();
                                changed = true;
                            }
                            Err(error) => *status = error.to_string(),
                        }
                    }
                    _ => *status = "Укажите ставку и период целыми числами".to_owned(),
                }
            }
        });
        if self.deposits.is_empty() {
            return changed;
        }
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.action, Action::Fund, "Пополнить");
            ui.selectable_value(&mut self.action, Action::Withdraw, "Снять");
            ui.selectable_value(&mut self.action, Action::Interest, "Подтвердить проценты");
        });
        let title = self
            .deposits
            .iter()
            .find(|d| d.account == self.selected)
            .map(|d| d.name.as_str())
            .unwrap_or("Выбрать");
        egui::ComboBox::from_label("Вклад")
            .selected_text(title)
            .show_ui(ui, |ui| {
                for d in &self.deposits {
                    ui.selectable_value(&mut self.selected, d.account.clone(), &d.name);
                }
            });
        if self.action != Action::Interest {
            super::App::account_picker(ui, "Другой счёт", &mut self.account, accounts);
        }
        ui.add(egui::TextEdit::singleline(&mut self.amount).hint_text("Сумма операции"));
        if ui.button("Провести операцию по вкладу").clicked() {
            match self.amount.trim().parse::<i64>() {
                Ok(amount) => {
                    let other = Some(self.account.as_str());
                    let deposit = Some(self.selected.as_str());
                    let (kind, debit, credit) = match self.action {
                        Action::Fund => (Kind::DepositIn, other, deposit),
                        Action::Withdraw => (Kind::DepositOut, deposit, other),
                        Action::Interest => (Kind::Interest, None, deposit),
                    };
                    let entry = Entry {
                        id: Uuid::new_v4(),
                        server,
                        kind,
                        amount,
                        debit,
                        credit,
                        date: now,
                        category: "Вклады",
                        comment: "",
                    };
                    match ledger.post_deposit_entry(&self.selected, &entry) {
                        Ok(_) => {
                            self.amount.clear();
                            *status = "Операция по вкладу проведена".into();
                            changed = true;
                        }
                        Err(error) => *status = error.to_string(),
                    }
                }
                Err(_) => *status = "Введите целую сумму".into(),
            }
        }
        ui.label(RichText::new("Прогноз рассчитан для текущего остатка. Начисление отражается после подтверждения.").small());
        changed
    }
}
