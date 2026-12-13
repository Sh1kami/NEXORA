use std::collections::BTreeMap;

use eframe::egui::{self, Color32, RichText};
use nexora::{suggested_transfers, Account, Allocation, Ledger, ReportedBalance};

#[derive(Clone, Copy, PartialEq)]
enum Reason {
    Adjustment,
    Omitted,
    Transfer,
}

struct Row {
    reason: Reason,
    source: String,
    target: String,
    amount: String,
}

pub struct ReconcilePanel {
    reported: BTreeMap<String, String>,
    focus_account: Option<String>,
    allocation: Vec<Row>,
    threshold: u64,
    threshold_edit: String,
}

#[derive(PartialEq)]
pub enum Outcome {
    Idle,
    Complete,
    EditHistory,
}

impl ReconcilePanel {
    pub fn new(ledger: &Ledger) -> nexora::Result<Self> {
        let threshold = ledger
            .local_setting("reconciliation_threshold")?
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(200);
        Ok(Self {
            reported: BTreeMap::new(),
            focus_account: None,
            allocation: Vec::new(),
            threshold,
            threshold_edit: threshold.to_string(),
        })
    }

    pub fn reset(&mut self) {
        self.reported.clear();
        self.allocation.clear();
    }

    pub fn use_account(&mut self, id: &str) {
        self.focus_account = Some(id.to_owned());
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        ledger: &mut Ledger,
        server: &str,
        accounts: &[Account],
        status: &mut String,
    ) -> Outcome {
        super::components::title(ui, "Сверить баланс", 24.0);
        ui.collapsing(
            "Порог автоматической корректировки",
            |ui| {
                ui.add(egui::TextEdit::singleline(&mut self.threshold_edit).desired_width(85.0));
                if ui.button("Изменить порог").clicked() {
                    let result = self
                        .threshold_edit
                        .trim()
                        .parse::<u64>()
                        .ok()
                        .filter(|value| *value <= i64::MAX as u64);
                    match result {
                        Some(threshold) => match ledger
                            .set_local_setting("reconciliation_threshold", &threshold.to_string())
                        {
                            Ok(()) => {
                                self.threshold = threshold;
                                *status = "Порог сохранён".into();
                            }
                            Err(error) => *status = error.to_string(),
                        },
                        None => *status = "Порог должен быть целым неотрицательным числом".into(),
                    }
                }
            },
        );
        let mut reports = Vec::new();
        let mut invalid = false;
        let focus = self.focus_account.take();
        for account in accounts {
            let input = self.reported.entry(account.id.clone()).or_default();
            ui.horizontal_wrapped(|ui| {
                ui.strong(&account.name);
                ui.label(crate::dashboard::money(i128::from(account.balance)));
                let response = ui.add(
                    egui::TextEdit::singleline(input)
                        .hint_text("Фактический баланс")
                        .desired_width(160.0),
                );
                if focus.as_deref() == Some(&account.id) {
                    response.request_focus();
                }
                if !input.trim().is_empty() {
                    match input.trim().parse::<i64>() {
                        Ok(actual) => {
                            let row = ReportedBalance {
                                account: account.id.clone(),
                                expected: account.balance,
                                actual,
                            };
                            let value = row.difference();
                            let color = if value.unsigned_abs() > u128::from(self.threshold) {
                                Color32::from_rgb(248, 113, 113)
                            } else {
                                Color32::from_rgb(212, 196, 255)
                            };
                            let percent = row
                                .basis_points()
                                .map(|bp| format!(" · {}.{:02}%", bp / 100, bp % 100))
                                .unwrap_or_default();
                            ui.label(RichText::new(format!("{value:+}{percent}")).color(color));
                            reports.push(row);
                        }
                        Err(_) => {
                            invalid = true;
                            ui.colored_label(Color32::from_rgb(248, 113, 113), "Нужна целая сумма");
                        }
                    }
                }
            });
        }
        if reports.is_empty() || invalid {
            return Outcome::Idle;
        }
        let needs_reason = reports
            .iter()
            .any(|row| row.difference().unsigned_abs() > u128::from(self.threshold));
        if needs_reason {
            ui.label(
                "Распределите расхождение полностью. Положительная сумма означает зачисление.",
            );
        }
        let transfers = suggested_transfers(&reports);
        if !transfers.is_empty() && ui.button("Предложить встречные переводы").clicked()
        {
            self.allocation = transfers
                .into_iter()
                .filter_map(|allocation| match allocation {
                    Allocation::Transfer {
                        source,
                        target,
                        amount,
                    } => Some(Row {
                        reason: Reason::Transfer,
                        source,
                        target,
                        amount: amount.to_string(),
                    }),
                    _ => None,
                })
                .collect();
        }
        if needs_reason || !self.allocation.is_empty() {
            let mut remove = None;
            for (index, row) in self.allocation.iter_mut().enumerate() {
                ui.push_id(index, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(&mut row.reason, Reason::Adjustment, "Корректировка");
                        ui.selectable_value(&mut row.reason, Reason::Omitted, "Доход или расход");
                        ui.selectable_value(&mut row.reason, Reason::Transfer, "Перевод");
                        if ui.small_button("Убрать строку").clicked() {
                            remove = Some(index);
                        }
                    });
                    crate::App::account_picker(ui, "Счёт", &mut row.source, accounts);
                    if row.reason == Reason::Transfer {
                        crate::App::account_picker(
                            ui,
                            "Счёт зачисления",
                            &mut row.target,
                            accounts,
                        );
                    }
                    ui.add(egui::TextEdit::singleline(&mut row.amount).hint_text("Сумма"));
                });
                ui.separator();
            }
            if let Some(index) = remove {
                self.allocation.remove(index);
            }
        }
        if ui.button("Добавить часть расхождения").clicked() {
            self.allocation.push(Row {
                reason: Reason::Adjustment,
                source: reports[0].account.clone(),
                target: String::new(),
                amount: String::new(),
            });
        }
        if ui.button("Исправить запись в журнале").clicked() {
            return Outcome::EditHistory;
        }
        if ui.button("Отложить сверку").clicked() {
            self.reset();
            *status = "Сверка отложена".into();
            return Outcome::Complete;
        }
        if ui
            .add_enabled(
                !needs_reason || !self.allocation.is_empty(),
                egui::Button::new("Подтвердить сверку"),
            )
            .clicked()
        {
            let mut allocations = Vec::new();
            for row in &self.allocation {
                let Ok(amount) = row.amount.trim().parse::<i64>() else {
                    *status = "Введите целую сумму каждой части расхождения".into();
                    return Outcome::Idle;
                };
                allocations.push(match row.reason {
                    Reason::Adjustment => Allocation::Adjustment {
                        account: row.source.clone(),
                        delta: amount,
                    },
                    Reason::Omitted => Allocation::Unrecorded {
                        account: row.source.clone(),
                        delta: amount,
                    },
                    Reason::Transfer => Allocation::Transfer {
                        source: row.source.clone(),
                        target: row.target.clone(),
                        amount,
                    },
                });
            }
            let plan = (!allocations.is_empty()).then_some(allocations.as_slice());
            match ledger.reconcile_accounts(
                server,
                &reports,
                plan,
                self.threshold,
                crate::unix_time(),
            ) {
                Ok(()) => {
                    self.reset();
                    *status = "Сверка сохранена".into();
                    return Outcome::Complete;
                }
                Err(error) => *status = error.to_string(),
            }
        }
        Outcome::Idle
    }
}
