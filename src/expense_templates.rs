use eframe::egui;
use nexora::Ledger;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Template {
    title: String,
    amount: String,
    category: String,
    comment: String,
}

#[derive(Default)]
pub struct Templates {
    items: Vec<Template>,
    server: String,
    title: String,
}

impl Templates {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        ledger: &Ledger,
        server: &str,
        amount: &mut String,
        category: &mut String,
        comment: &mut String,
    ) {
        let key = format!("expense_templates/{server}");
        if self.server != server {
            self.items = ledger
                .local_setting(&key)
                .ok()
                .flatten()
                .and_then(|json| serde_json::from_str(&json).ok())
                .unwrap_or_default();
            self.server = server.to_owned();
            self.title.clear();
        }
        ui.collapsing("Шаблоны расходов", |ui| {
            let mut remove = None;
            for (index, item) in self.items.iter().enumerate() {
                ui.push_id(index, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(&item.title).clicked() {
                            amount.clone_from(&item.amount);
                            category.clone_from(&item.category);
                            comment.clone_from(&item.comment);
                        }
                        if ui.small_button("Удалить шаблон").clicked() {
                            remove = Some(index);
                        }
                    });
                });
            }
            ui.add(
                egui::TextEdit::singleline(&mut self.title)
                    .hint_text("Название нового шаблона")
                    .char_limit(64),
            );
            let valid = !self.title.trim().is_empty()
                && amount.trim().parse::<i64>().is_ok_and(|value| value > 0);
            let add = ui
                .add_enabled(
                    valid && self.items.len() < 100,
                    egui::Button::new("Сохранить текущие поля как шаблон"),
                )
                .clicked();
            if add || remove.is_some() {
                let mut next = self.items.clone();
                if let Some(index) = remove {
                    next.remove(index);
                }
                if add {
                    next.push(Template {
                        title: self.title.trim().to_owned(),
                        amount: amount.trim().to_owned(),
                        category: category.clone(),
                        comment: comment.clone(),
                    });
                }
                let saved = serde_json::to_string(&next)
                    .ok()
                    .is_some_and(|json| ledger.set_local_setting(&key, &json).is_ok());
                if saved {
                    self.items = next;
                    self.title.clear();
                } else {
                    ui.label("Не удалось сохранить шаблоны.");
                }
            }
        });
    }
}
