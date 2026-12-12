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

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        ledger: &mut Ledger,
        server: &str,
        accounts: &[Account],
        photos: &mut super::photo_panel::PhotoPanel,
        listing: &mut super::listing::Listing,
    ) -> bool {
        let response = ui.collapsing("Товарные партии", |ui| {
            if let Some(error) = &self.load_error {
                ui.label(error);
                return false;
            }
            let changed = self.form(ui, ledger, server, accounts);
            if let Some(product) = self
                .products
                .iter()
                .find(|product| Some(product.id) == self.selected)
            {
                ui.horizontal(|ui| {
                    let card = product.id.to_string();
                    if ui.button("Фото товара").clicked() {
                        photos.open(server, "trade", &card, &product.name);
                    }
                    if ui
                        .add_enabled(product.units > 0, egui::Button::new("Объявление"))
                        .clicked()
                    {
                        listing.open(&card, &product.name, "");
                    }
                });
            }
            changed
        });
        response.body_returned.unwrap_or(false)
    }

    fn form(
        &mut self,
        ui: &mut egui::Ui,
        ledger: &mut Ledger,
        server: &str,
        accounts: &[Account],
    ) -> bool {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.sale, false, "Купить партию");
            ui.selectable_value(&mut self.sale, true, "Продать количество");
        });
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
            ui.add(egui::TextEdit::singleline(&mut self.name).hint_text("Название товара"));
        }
        if !accounts.iter().any(|account| account.id == self.account) {
            self.account = accounts
                .first()
                .map(|account| account.id.clone())
                .unwrap_or_default();
        }
        super::App::account_picker(ui, "Счёт партии", &mut self.account, accounts);
        ui.add(egui::TextEdit::singleline(&mut self.units).hint_text("Количество"));
        let hint = if self.sale {
            "Цена продажи за штуку"
        } else {
            "Цена покупки за штуку"
        };
        ui.add(egui::TextEdit::singleline(&mut self.amount).hint_text(hint));
        if self.sale {
            ui.add(egui::TextEdit::singleline(&mut self.commission).hint_text("Комиссия, %"));
            ui.add(
                egui::TextEdit::singleline(&mut self.buyer)
                    .hint_text("Покупатель и Static ID (необязательно)"),
            );
        } else {
            ui.add(
                egui::TextEdit::singleline(&mut self.expenses)
                    .hint_text("Доп. расходы на всю партию"),
            );
        }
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
                        if ui
                            .add_enabled(
                                !self.account.is_empty() && quote.proceeds > 0,
                                egui::Button::new("Подтвердить продажу"),
                            )
                            .clicked()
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
                if ui
                    .add_enabled(
                        !name.is_empty() && !self.account.is_empty(),
                        egui::Button::new("Записать покупку"),
                    )
                    .clicked()
                {
                    result = Some(ledger.purchase_stock(&operation, name, cost));
                }
            }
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
