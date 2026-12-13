use crate::dashboard::{chart_lines, money, tile, ChartLine};
use eframe::egui::{self, Color32};
use nexora::{Day, FarmSession, FarmState, Ledger};
use std::collections::BTreeMap;
use time::{Date, OffsetDateTime};

const DAY: i64 = 86_400;
const PURPLE: Color32 = Color32::from_rgb(148, 117, 255);
const GREEN: Color32 = Color32::from_rgb(52, 211, 153);
const RED: Color32 = Color32::from_rgb(248, 113, 113);
const LILAC: Color32 = Color32::from_rgb(212, 196, 255);

pub fn parse_date(input: &str) -> Option<i64> {
    let format = time::macros::format_description!("[year]-[month]-[day]");
    Some(
        Date::parse(input.trim(), &format)
            .ok()?
            .midnight()
            .assume_utc()
            .unix_timestamp(),
    )
}

pub fn date_label(timestamp: i64) -> String {
    OffsetDateTime::from_unix_timestamp(timestamp)
        .map(|date| date.date().to_string())
        .unwrap_or_else(|_| "Некорректная дата".into())
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Period {
    Today,
    Yesterday,
    Week,
    #[default]
    Last7,
    Month,
    Last30,
    All,
    Custom,
}

#[derive(Default)]
pub struct Analytics {
    period: Period,
    start: String,
    end: String,
    metric: usize,
    query: Option<(i64, i64)>,
    days: Vec<Day>,
    categories: Vec<(String, i128, i128)>,
    error: String,
}

impl Analytics {
    pub fn invalidate(&mut self) {
        self.query = None;
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        ledger: &Ledger,
        server: &str,
        farm: &[FarmSession],
        now: i64,
    ) {
        super::components::title(ui, "Аналитика", 28.0);
        ui.horizontal_wrapped(|ui| {
            for (period, label) in [
                (Period::Today, "Сегодня"),
                (Period::Yesterday, "Вчера"),
                (Period::Week, "Эта неделя"),
                (Period::Last7, "7 дней"),
                (Period::Month, "Этот месяц"),
                (Period::Last30, "30 дней"),
                (Period::All, "Всё время"),
                (Period::Custom, "Свой период"),
            ] {
                ui.selectable_value(&mut self.period, period, label);
            }
        });
        if self.period == Period::Custom {
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.start).hint_text("С · ГГГГ-ММ-ДД"));
                ui.add(egui::TextEdit::singleline(&mut self.end).hint_text("По · ГГГГ-ММ-ДД"));
            });
        }
        let Some((from, to)) = self.range(ledger, server, now) else {
            ui.label("Укажите даты начала и конца периода.");
            return;
        };
        if from > to {
            ui.label("Дата начала позже даты окончания.");
            return;
        }
        if self.query != Some((from, to)) {
            self.query = Some((from, to));
            let data = ledger.timeline(server, from, to).and_then(|days| {
                ledger
                    .category_totals(server, from * DAY, (to + 1) * DAY)
                    .map(|categories| (days, categories))
            });
            match data {
                Ok((days, categories)) => {
                    self.days = days;
                    self.categories = categories;
                    self.error.clear();
                }
                Err(error) => self.error = error.to_string(),
            }
        }
        if !self.error.is_empty() {
            ui.colored_label(RED, &self.error);
            return;
        }
        ui.label(format!(
            "{} — {} · UTC",
            date_label(from * DAY),
            date_label(to * DAY)
        ));
        let income: i128 = self.days.iter().map(|day| day.income).sum();
        let expense: i128 = self.days.iter().map(|day| day.expense).sum();
        let net: i128 = self.days.iter().map(|day| day.net()).sum();
        ui.horizontal_wrapped(|ui| {
            tile(ui, "Доходы", money(income), GREEN);
            tile(ui, "Расходы", money(expense), RED);
            tile(
                ui,
                "Чистый результат",
                money(net),
                if net < 0 { RED } else { GREEN },
            );
            tile(
                ui,
                "В среднем за день",
                money(net / i128::from(to - from + 1)),
                LILAC,
            );
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            for (index, label) in ["Капитал", "Денежные потоки", "Перекуп и вклады"]
                .into_iter()
                .enumerate()
            {
                ui.selectable_value(&mut self.metric, index, label);
            }
        });
        let lines: &[ChartLine] = match self.metric {
            1 => &[
                ("Доходы", GREEN, |d| d.income),
                ("Расходы", RED, |d| d.expense),
                ("Результат", PURPLE, Day::net),
            ],
            2 => &[
                ("Прибыль перекупа", PURPLE, |d| {
                    d.realized_trade
                }),
                ("Проценты", GREEN, |d| d.interest),
            ],
            _ => &[
                ("Капитал", PURPLE, |d| d.capital),
                ("Доступно", GREEN, |d| d.available),
            ],
        };
        ui.horizontal_wrapped(|ui| {
            for (name, color, _) in lines {
                ui.colored_label(*color, *name);
            }
        });
        super::components::glass(ui, ui.available_width(), 263.0, false, |ui| {
            chart_lines(ui, &self.days, lines)
        });
        if let Some(best) = self
            .days
            .iter()
            .filter(|day| day.net() > 0)
            .max_by_key(|day| day.net())
        {
            ui.label(format!(
                "Лучший день · {} · {}",
                date_label(best.unix_day * DAY),
                money(best.net())
            ));
        }
        ui.collapsing("Категории", |ui| {
            if self.categories.is_empty() {
                ui.label("За этот период нет операций по категориям.");
            }
            for (name, income, expense) in &self.categories {
                ui.label(format!(
                    "{} · доходы {} · расходы {}",
                    if name.is_empty() {
                        "Без категории"
                    } else {
                        name
                    },
                    money(*income),
                    money(*expense)
                ));
            }
        });
        ui.collapsing("Завершённые сессии фарма", |ui| {
            let mut work = BTreeMap::<&str, (i128, i128)>::new();
            for session in farm.iter().filter(|row| {
                row.state == FarmState::Finished
                    && row
                        .ended
                        .is_some_and(|date| (from..=to).contains(&date.div_euclid(DAY)))
            }) {
                let (net, seconds) = work.entry(&session.title).or_default();
                *net += i128::from(session.net);
                *seconds += i128::from(session.active_seconds);
            }
            if work.is_empty() {
                ui.label("За этот период нет завершённых сессий.");
                return;
            }
            let total = work
                .values()
                .fold((0, 0), |(net, seconds), &(n, s)| (net + n, seconds + s));
            farm_row(ui, "Все работы", total);
            for (title, performance) in work {
                farm_row(ui, title, performance);
            }
        });
    }

    fn range(&self, ledger: &Ledger, server: &str, now: i64) -> Option<(i64, i64)> {
        let date = OffsetDateTime::from_unix_timestamp(now).ok()?;
        let today = now.div_euclid(DAY);
        Some(match self.period {
            Period::Today => (today, today),
            Period::Yesterday => (today - 1, today - 1),
            Period::Week => (
                today - i64::from(date.weekday().number_days_from_monday()),
                today,
            ),
            Period::Last7 => (today - 6, today),
            Period::Month => (today - i64::from(date.day()) + 1, today),
            Period::Last30 => (today - 29, today),
            Period::All => (
                ledger
                    .first_entry_day(server)
                    .ok()
                    .flatten()
                    .unwrap_or(today)
                    .min(today),
                today,
            ),
            Period::Custom => (parse_date(&self.start)? / DAY, parse_date(&self.end)? / DAY),
        })
    }
}

fn farm_row(ui: &mut egui::Ui, title: &str, (net, seconds): (i128, i128)) {
    let rate = if seconds == 0 {
        "—".to_owned()
    } else {
        format!("{}/ч", money(net * 3600 / seconds))
    };
    ui.label(format!(
        "{title} · {} ч {:02} мин · {} · {rate}",
        seconds / 3600,
        seconds / 60 % 60,
        money(net)
    ));
}
