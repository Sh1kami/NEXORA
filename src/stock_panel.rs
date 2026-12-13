use eframe::egui;
use nexora::{Account, Ledger, StockOperation, StockProduct};
use uuid::Uuid;

#[derive(Default)]
pub struct StockPanel {
    products: Vec<StockProduct>,
    selected: Option<Uuid>,
    account: String,
    name: String,
    units: String,
    amount: String,
    expenses: String,
    commission: String,
    buyer: String,
    sale: bool,
    dialog: bool,
    search: String,
    offset: usize,
    load_error: Option<String>,
    status: String,
}

impl StockPanel {
    pub fn load(&mut self, ledger: &Ledger, server: &str) {
        match ledger.stock_products(server) {
            Ok(products) => {
                self.products = products;
                self.load_error = None;
                if !self
                    .products
                    .iter()
                    .any(|product| Some(product.id) == self.selected)
                {
                    self.selected = None;
                }
            }
            Err(error) => {
                self.products.clear();
                self.load_error = Some(error.to_string());
            }
        }
    }

    pub fn open(&mut self, sale: bool, product: Option<Uuid>, account: &str) {
        self.sale = sale;
        self.selected = product;
        if !account.is_empty() {
            self.account = account.to_owned();
        }
        self.status.clear();
        self.dialog = true;
    }

    pub fn show_dialog(
        &mut self,
        ctx: &egui::Context,
        ledger: &mut Ledger,
        server: &str,
        accounts: &[Account],
    ) -> bool {
        if !self.dialog {
            return false;
        }
        let response = egui::Modal::new(egui::Id::new("stock_operation"))
            .frame(super::components::dialog_frame())
            .show(ctx, |ui| {
                ui.set_width((ctx.screen_rect().width().min(500.0) - 48.0).max(230.0));
                egui::ScrollArea::vertical()
                    .max_height((ctx.screen_rect().height() - 110.0).max(120.0))
                    .show(ui, |ui| {
                        super::components::title(
                            ui,
                            if self.sale {
                                "Продажа товара"
                            } else {
                                "Покупка товара"
                            },
                            24.0,
                        );
                        let changed = self.form(ui, ledger, server, accounts);
                        let cancel =
                            super::components::action(ui, "Отмена", false, 100.0).clicked();
                        ui.add_space(4.0);
                        (changed, cancel)
                    })
                    .inner
            });
        let (changed, cancelled) = response.inner;
        if changed || cancelled || response.should_close() {
            self.dialog = false;
        }
        changed
    }

    pub fn show_products(
        &mut self,
        ui: &mut egui::Ui,
        ledger: &Ledger,
        server: &str,
        photos: &mut super::photo_panel::PhotoPanel,
        listing: &mut super::listing::Listing,
        account: &str,
    ) {
        use super::{components as design, dashboard::money, theme};
        if let Some(error) = &self.load_error {
            ui.colored_label(theme::EXPENSE, error);
            return;
        }
        if ui
            .add(
                super::components::field(&mut self.search, "Поиск по названию")
                    .desired_width(ui.available_width().min(430.0)),
            )
            .changed()
        {
            self.offset = 0;
        }
        ui.add_space(8.0);
        let search = self.search.trim().to_lowercase();
        let mut matched = self
            .products
            .iter()
            .filter(|product| product.name.to_lowercase().contains(&search));
        let count = matched.clone().count();
        if self.offset >= count {
            self.offset = 0;
        }
        let mut sell = None;
        let width = ui.available_width();
        for product in matched.by_ref().skip(self.offset).take(20) {
            ui.push_id(product.id, |ui| {
                design::glass(ui, width, 88.0, false, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let card = product.id.to_string();
                        let photo = photos.thumbnail(ui, ledger, server, "trade", &card);
                        if photo.on_hover_text("Открыть фото товара").clicked() {
                            photos.open(server, "trade", &card, &product.name);
                        }
                        ui.vertical(|ui| {
                            design::title(ui, &product.name, 17.0);
                            design::text(
                                ui,
                                format!(
                                    "{} шт. · {}",
                                    product.units,
                                    money(i128::from(product.cost))
                                ),
                                13.0,
                                theme::MUTED,
                            );
                            design::text(
                                ui,
                                if product.units > 0 {
                                    "В наличии"
                                } else {
                                    "Продано"
                                },
                                12.0,
                                if product.units > 0 {
                                    theme::INCOME
                                } else {
                                    theme::MUTED
                                },
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add_enabled_ui(product.units > 0, |ui| {
                                    design::action(ui, "Продать", true, 90.0)
                                })
                                .inner
                                .clicked()
                            {
                                sell = Some(product.id);
                            }
                            if ui
                                .add_enabled(product.units > 0, egui::Button::new("Объявление"))
                                .clicked()
                            {
                                listing.open(&card, &product.name, "");
                            }
                        });
                    });
                });
            });
            ui.add_space(4.0);
        }
        if count == 0 {
            design::text(
                ui,
                if search.is_empty() {
                    "Добавьте первую партию кнопкой «Покупка»."
                } else {
                    "По этому названию ничего не найдено."
                },
                14.0,
                theme::MUTED,
            );
        }
        if count > 20 {
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(self.offset > 0, egui::Button::new("Назад"))
                    .clicked()
                {
                    self.offset = self.offset.saturating_sub(20);
                }
                ui.label(format!(
                    "{}–{} из {count}",
                    self.offset + 1,
                    (self.offset + 20).min(count)
                ));
                if ui
                    .add_enabled(self.offset + 20 < count, egui::Button::new("Далее"))
                    .clicked()
                {
                    self.offset += 20;
                }
            });
        }
        if sell.is_some() {
            self.open(true, sell, account);
        }
    }

    fn form(
        &mut self,
        ui: &mut egui::Ui,
        ledger: &mut Ledger,
        server: &str,
        accounts: &[Account],
    ) -> bool {
        let selected = self
            .products
            .iter()
            .find(|product| Some(product.id) == self.selected);
        let prompt = if self.sale {
            "Выберите товар"
        } else {
            "Новый товар"
        };
        egui::ComboBox::from_id_salt("stock-product")
            .selected_text(selected.map_or(prompt, |product| &product.name))
            .show_ui(ui, |ui| {
                if !self.sale {
                    ui.selectable_value(&mut self.selected, None, prompt);
                }
                for product in &self.products {
                    ui.selectable_value(
                        &mut self.selected,
                        Some(product.id),
                        format!("{} · {} шт.", product.name, product.units),
                    );
                }
            });
        let selected = self
            .products
            .iter()
            .find(|product| Some(product.id) == self.selected);
        if let Some(product) = selected {
            ui.label(format!(
                "Остаток {} шт. · себестоимость ${}",
                product.units, product.cost
            ));
        } else if !self.sale {
            ui.add(
                super::components::field(&mut self.name, "Название товара")
                    .desired_width(ui.available_width()),
            );
        }
        if !accounts.iter().any(|account| account.id == self.account) {
            self.account = accounts
                .first()
                .map(|account| account.id.clone())
                .unwrap_or_default();
        }
        let hint = if self.sale {
            "Цена продажи за штуку"
        } else {
            "Цена покупки за штуку"
        };
        ui.horizontal_wrapped(|ui| {
            let width = (ui.available_width() - 14.0).max(140.0);
            ui.add(super::components::field(&mut self.amount, hint).desired_width(width * 0.61));
            ui.add(
                super::components::field(&mut self.units, "Количество").desired_width(width * 0.33),
            );
        });
        super::App::account_picker(ui, "Счёт партии", &mut self.account, accounts);
        ui.collapsing("Дополнительные параметры", |ui| {
            if self.sale {
                ui.add(egui::TextEdit::singleline(&mut self.commission).hint_text("Комиссия, %"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.buyer).hint_text("Покупатель и Static ID"),
                );
            } else {
                ui.add(
                    egui::TextEdit::singleline(&mut self.expenses)
                        .hint_text("Доп. расходы на всю партию"),
                );
            }
        });
        let enter = ui.input(|input| input.key_pressed(egui::Key::Enter));
        let name = selected.map_or(self.name.trim(), |product| product.name.as_str());
        let product = self.selected.unwrap_or_else(Uuid::new_v4);
        let units = self.units.trim().parse::<i64>().unwrap_or(0);
        let price = self.amount.trim().parse::<i64>().unwrap_or(0);
        let operation = StockOperation {
            id: Uuid::new_v4(),
            server,
            product,
            account: &self.account,
            units,
            date: super::unix_time(),
        };
        let mut result = None;
        let mut can_submit = false;
        if self.sale {
            let commission = percent_basis_points(&self.commission);
            if let Some(commission) =
                commission.filter(|_| selected.is_some() && units > 0 && price > 0)
            {
                match ledger.stock_quote(&operation, price, commission) {
                    Ok(quote) => {
                        let roi = if quote.cost > 0 {
                            format!("{:.2}%", quote.profit as f64 / quote.cost as f64 * 100.0)
                        } else {
                            "—".into()
                        };
                        ui.label(format!(
                            "Выручка ${} · комиссия ${} · зачисление ${}",
                            quote.gross, quote.commission, quote.proceeds
                        ));
                        ui.label(format!(
                            "Себестоимость ${} · чистая прибыль ${} · ROI {}",
                            quote.cost, quote.profit, roi
                        ));
                        let enabled = !self.account.is_empty() && quote.proceeds > 0;
                        can_submit = true;
                        if ui
                            .add_enabled_ui(enabled, |ui| {
                                super::components::action(ui, "Подтвердить продажу", true, 180.0)
                            })
                            .inner
                            .clicked()
                            || (enabled && enter)
                        {
                            result = Some(ledger.sell_stock(
                                &operation,
                                price,
                                commission,
                                quote.cost,
                                &self.buyer,
                            ));
                        }
                    }
                    Err(error) => {
                        ui.label(error.to_string());
                    }
                }
            } else if commission.is_none() {
                ui.label("Введите комиссию от 0 до 99,99% с точностью до сотых.");
            }
        } else {
            let expenses = if self.expenses.trim().is_empty() {
                Some(0)
            } else {
                self.expenses
                    .trim()
                    .parse::<i64>()
                    .ok()
                    .filter(|value| *value >= 0)
            };
            let cost =
                expenses.and_then(|expenses| units.checked_mul(price)?.checked_add(expenses));
            if let Some(cost) = cost.filter(|_| units > 0 && price > 0) {
                ui.label(format!("Будет списано ${cost}"));
                let enabled = !name.is_empty() && !self.account.is_empty();
                can_submit = true;
                if ui
                    .add_enabled_ui(enabled, |ui| {
                        super::components::action(ui, "Записать покупку", true, 156.0)
                    })
                    .inner
                    .clicked()
                    || (enabled && enter)
                {
                    result = Some(ledger.purchase_stock(&operation, name, cost));
                }
            }
        }
        if !can_submit {
            ui.add_enabled_ui(false, |ui| {
                super::components::action(
                    ui,
                    if self.sale {
                        "Подтвердить продажу"
                    } else {
                        "Записать покупку"
                    },
                    true,
                    180.0,
                )
            });
        }
        match result {
            Some(Ok(_)) => {
                self.selected = Some(product);
                self.units.clear();
                self.amount.clear();
                self.expenses.clear();
                self.buyer.clear();
                self.status = "Операция сохранена".into();
                true
            }
            Some(Err(error)) => {
                self.status = error.to_string();
                false
            }
            None => {
                if !self.status.is_empty() {
                    ui.label(&self.status);
                }
                false
            }
        }
    }
}

fn percent_basis_points(input: &str) -> Option<u16> {
    let input = input.trim();
    if input.is_empty() {
        return Some(0);
    }
    let (whole, fractional) = input.split_once([',', '.']).unwrap_or((input, ""));
    let whole = if whole.is_empty() {
        0
    } else {
        whole.parse::<u16>().ok()?
    };
    if fractional.len() > 2 || !fractional.bytes().all(|digit| digit.is_ascii_digit()) {
        return None;
    }
    let remainder = match fractional.len() {
        0 => 0,
        1 => fractional.parse::<u16>().ok()? * 10,
        _ => fractional.parse::<u16>().ok()?,
    };
    let points = whole.checked_mul(100)?.checked_add(remainder)?;
    (points < 10_000).then_some(points)
}

#[cfg(test)]
mod tests {
    #[test]
    fn percentage_accepts_decimal_comma_and_preserves_minor_units() {
        for (input, expected) in [
            ("", Some(0)),
            ("3", Some(300)),
            ("3,7", Some(370)),
            ("3.07", Some(307)),
            ("100", None),
            ("-1", None),
            ("1,001", None),
        ] {
            assert_eq!(super::percent_basis_points(input), expected);
        }
    }
}
