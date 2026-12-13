use super::{
    analytics_panel, components as design, dashboard, theme, unix_time, App, FarmState, Mode, Page,
};
use design::Icon;
use eframe::egui::{self, Align2, Color32, FontId, Layout, Sense, Stroke, Ui, ViewportCommand};

impl Page {
    pub(super) fn icon(self) -> Icon {
        match self {
            Self::Home => Icon::Home,
            Self::Goals => Icon::Goal,
            Self::Trades | Self::Stock => Icon::Box,
            Self::Rentals => Icon::Key,
            Self::Farm => Icon::Timer,
            Self::Accounts => Icon::Wallet,
            Self::Income => Icon::Income,
            Self::Expense => Icon::Expense,
            Self::History => Icon::History,
            Self::Analytics | Self::Rankings => Icon::Chart,
            Self::Achievements => Icon::Trophy,
            Self::Players => Icon::Users,
            Self::Widgets => Icon::Grid,
            Self::Settings => Icon::Settings,
        }
    }
}

impl App {
    pub(super) fn titlebar(&mut self, ctx: &egui::Context) {
        let maximized = ctx.input(|input| input.viewport().maximized.unwrap_or(false));
        egui::TopBottomPanel::top("titlebar")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(25, 28, 42))
                    .inner_margin(egui::Margin::symmetric(16, 4)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let available = (ui.available_width() - 136.0).max(40.0);
                    let (rect, drag) = ui
                        .allocate_exact_size(egui::vec2(available, 34.0), Sense::click_and_drag());
                    ui.painter().text(
                        rect.left_center() + egui::vec2(8.0, 0.0),
                        Align2::LEFT_CENTER,
                        "NEXORA",
                        FontId::proportional(13.0),
                        theme::ACCENT,
                    );
                    if drag.double_clicked() {
                        ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
                    } else if drag.drag_started() {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                    if design::window_button(ui, Icon::Minus, "Свернуть").clicked() {
                        ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                    }
                    if design::window_button(
                        ui,
                        Icon::Maximize,
                        if maximized {
                            "Восстановить"
                        } else {
                            "Развернуть"
                        },
                    )
                    .clicked()
                    {
                        ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
                    }
                    if design::window_button(ui, Icon::Close, "Закрыть NEXORA").clicked() {
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                });
                // These hit regions keep the borderless window resizable without covering its controls.
                if !maximized {
                    resize_edges(ctx);
                }
            });
    }

    pub(super) fn navigation(&mut self, ctx: &egui::Context) {
        let narrow = ctx.screen_rect().width() < 830.0;
        let width = if narrow { 64.0 } else { 206.0 };
        egui::SidePanel::left("nexora_nav")
            .resizable(false)
            .exact_width(width)
            .frame(
                egui::Frame::new()
                    .fill(theme::BACKGROUND)
                    .inner_margin(egui::Margin {
                        left: 16,
                        right: 0,
                        top: 10,
                        bottom: 16,
                    }),
            )
            .show(ctx, |ui| {
                let width = ui.available_width();
                let height = ui.available_height();
                egui::Frame::new()
                    .fill(Color32::from_rgb(35, 39, 56))
                    .stroke(Stroke::new(1.0_f32, design::GLASS_BORDER))
                    .corner_radius(24)
                    .inner_margin(egui::Margin::symmetric(7, 10))
                    .show(ui, |ui| {
                        ui.set_width((width - 16.0).max(30.0));
                        if !narrow {
                            ui.horizontal(|ui| {
                                ui.add_space(5.0);
                                design::title(ui, "NEXORA", 22.0);
                            });
                            ui.horizontal(|ui| {
                                ui.add_space(5.0);
                                design::text(ui, "Игровой помощник", 11.0, theme::MUTED);
                            });
                            ui.add_space(12.0);
                        }
                        egui::ScrollArea::vertical()
                            .id_salt("routes")
                            .max_height((height - if narrow { 24.0 } else { 141.0 }).max(64.0))
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                for (page, label) in Page::ALL {
                                    if design::nav(
                                        ui,
                                        label,
                                        page.icon(),
                                        self.page == page,
                                        narrow,
                                    )
                                    .clicked()
                                    {
                                        self.page = page;
                                    }
                                }
                            });
                        if !narrow {
                            ui.separator();
                            ui.label(egui::RichText::new(&self.active_server).strong());
                            design::text(ui, self.sync_panel.activity(), 11.0, theme::MUTED);
                        }
                    });
            });
    }

    fn start_quick_operation(&mut self, mode: Mode) {
        self.mode = mode;
        self.quick_amount_focused = false;
        self.quick_entry = true;
    }

    pub(super) fn show_home(&mut self, ui: &mut Ui) {
        use dashboard::money;
        let nick = self
            .ledger
            .cloud_profile()
            .ok()
            .flatten()
            .map(|profile| profile.nickname)
            .or_else(|| self.ledger.local_setting("profile_nickname").ok().flatten());
        let greeting = nick.map_or_else(
            || "Добро пожаловать".into(),
            |name| format!("Добро пожаловать, {name}"),
        );
        if ui.available_width() < 680.0 {
            design::title(ui, &greeting, 27.0);
            ui.horizontal_wrapped(|ui| self.mode_picker(ui));
        } else {
            ui.horizontal(|ui| {
                let max = ui.available_width() - 244.0;
                ui.allocate_ui_with_layout(
                    egui::vec2(max, 0.0),
                    Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_max_width(max);
                        design::title(ui, &greeting, 28.0);
                    },
                );
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.horizontal(|ui| self.mode_picker(ui));
                });
            });
        }
        #[cfg(windows)]
        let game = self.game.running;
        #[cfg(not(windows))]
        let game = false;
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(egui::Vec2::splat(9.0), Sense::hover());
            let color = if game { theme::INCOME } else { theme::MUTED };
            ui.painter().circle_filled(dot.center(), 3.5, color);
            design::text(
                ui,
                if game {
                    "GTA запущена · игровой режим активен"
                } else {
                    "GTA не запущена"
                },
                13.0,
                color,
            );
        });
        ui.add_space(18.0);

        let today = self.timeline.last().copied();
        let available = today.map_or(0, |day| day.available);
        let net = today.map_or(0, |day| day.net());
        let last = self
            .ledger
            .last_reconciliation(&self.active_server)
            .ok()
            .flatten();
        let needs_check = last.is_none_or(|last| unix_time().saturating_sub(last) >= 86_400);
        let mut open_reconcile = false;
        two_panels(
            ui,
            170.0,
            |ui| {
                design::text(ui, "Доступно для покупок", 13.0, theme::MUTED);
                let value = money(available);
                let size = if value.chars().count() > 15 {
                    30.0
                } else {
                    40.0
                };
                design::title(ui, &value, size);
                ui.add_space(1.0);
                ui.horizontal_wrapped(|ui| {
                    design::text(
                        ui,
                        format!(
                            "{}{amount} сегодня",
                            if net > 0 { "+" } else { "" },
                            amount = money(net)
                        ),
                        14.0,
                        if net < 0 {
                            theme::EXPENSE
                        } else {
                            theme::INCOME
                        },
                    );
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        if design::action(ui, "Сверить баланс", false, 150.0).clicked()
                        {
                            open_reconcile = true;
                        }
                    });
                });
            },
            |ui| self.home_farm(ui),
        );

        if open_reconcile {
            self.start_quick_operation(Mode::Reconciliation);
        }

        ui.add_space(13.0);
        design::title(ui, "Быстрые действия", 17.0);
        ui.add_space(4.0);
        let actions = [
            ("+ Доход", Some(Mode::Income), false),
            ("− Расход", Some(Mode::Expense), false),
            ("+ Покупка", None, false),
            ("+ Продажа", None, true),
        ];
        let cols = if ui.available_width() < 490.0 { 2 } else { 4 };
        for row in actions.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let width =
                    ((ui.available_width() - 12.0 * (cols - 1) as f32) / cols as f32).max(64.0);
                for (label, mode, sale) in row {
                    if design::action(ui, *label, *mode == Some(Mode::Income), width).clicked() {
                        if let Some(mode) = mode {
                            self.start_quick_operation(*mode);
                        } else {
                            self.stock_panel.open(*sale, None, &self.source);
                        }
                    }
                }
            });
        }
        ui.add_space(15.0);

        let target = self
            .goals
            .iter()
            .find(|goal| goal.main && !goal.archived && !goal.completed)
            .map(|goal| (goal.name.clone(), goal.price));
        let mut open_goals = false;
        let mut reconcile = false;
        let mut hide_hint = false;
        if needs_check && !self.hide_reconcile_hint {
            two_panels(
                ui,
                190.0,
                |ui| {
                    open_goals = goal_card(ui, target.as_ref(), available);
                },
                |ui| {
                    design::text(ui, "Помощник", 13.0, theme::ACCENT);
                    ui.add_space(8.0);
                    design::title(
                        ui,
                        if last.is_some() {
                            "Пора сверить баланс"
                        } else {
                            "Баланс ещё не сверялся"
                        },
                        17.0,
                    );
                    design::text(
                        ui,
                        last.map_or_else(
                            || "Сравните сумму в NEXORA с балансом в игре.".into(),
                            |date| {
                                format!("Последняя сверка · {}", analytics_panel::date_label(date))
                            },
                        ),
                        13.0,
                        theme::MUTED,
                    );
                    ui.add_space(7.0);
                    ui.horizontal_wrapped(|ui| {
                        reconcile = design::action(ui, "Сверить", false, 86.0).clicked();
                        hide_hint = design::action(ui, "Позже", false, 86.0).clicked();
                    });
                },
            );
        } else {
            design::glass(ui, ui.available_width(), 190.0, false, |ui| {
                open_goals = goal_card(ui, target.as_ref(), available);
            });
        }
        if open_goals {
            self.page = Page::Goals;
        }
        if reconcile {
            self.start_quick_operation(Mode::Reconciliation);
        }
        self.hide_reconcile_hint |= hide_hint;

        if self.advanced {
            ui.add_space(17.0);
            if let Some(today) = today {
                design::text(
                    ui,
                    format!(
                        "Капитал {}    Доходы {}    Расходы {}    Перекуп {}",
                        money(today.capital),
                        money(today.income),
                        money(today.expense),
                        money(today.realized_trade)
                    ),
                    14.0,
                    theme::MUTED,
                );
            }
            ui.horizontal_wrapped(|ui| {
                for (days, label) in [(1, "Сегодня"), (7, "7 дней"), (30, "30 дней"), (365, "Год")]
                {
                    if ui.selectable_label(self.period == days, label).clicked() {
                        self.period = days;
                        self.reload_timeline();
                    }
                }
            });
            dashboard::chart(ui, &self.timeline);
            ui.add_space(13.0);
            self.home_details(ui, available);
        }
        #[cfg(windows)]
        {
            ui.add_space(20.0);
            if !self.game.shortcut.is_empty() {
                design::text(
                    ui,
                    format!("Alt + {}  ·  Быстрое меню поверх игры", self.game.shortcut),
                    12.0,
                    theme::MUTED,
                );
            }
        }
    }

    fn home_details(&mut self, ui: &mut Ui, available: i128) {
        ui.horizontal_wrapped(|ui| {
            if design::action(ui, "Новая цель", false, 110.0).clicked() {
                self.page = Page::Goals;
            }
            if design::action(ui, "Перевод", false, 108.0).clicked() {
                self.start_quick_operation(Mode::Transfer);
            }
            if let Some(goal) = self
                .goals
                .iter()
                .find(|goal| goal.main && !goal.completed && !goal.archived)
            {
                if ui.button("Фото цели").clicked() {
                    self.photos
                        .open(&self.active_server, "goal", &goal.id, &goal.name);
                }
                if let Some(days) = nexora::goal_forecast(goal.price, available, &self.goal_history)
                {
                    if days > 0 {
                        design::text(
                            ui,
                            format!("При текущем темпе · около {days} дн."),
                            13.0,
                            theme::MUTED,
                        );
                    }
                }
            }
        });
        if !self.history.is_empty() {
            ui.add_space(9.0);
            design::title(ui, "Последние операции", 18.0);
            for row in self.history.iter().take(5) {
                let label = self
                    .ledger
                    .stock_history_description(&self.active_server, &row.category, &row.comment)
                    .unwrap_or_else(|| {
                        if row.comment.is_empty() {
                            row.category.clone()
                        } else {
                            row.comment.clone()
                        }
                    });
                design::text(
                    ui,
                    format!(
                        "{} · {} · {label}",
                        analytics_panel::date_label(row.date),
                        dashboard::money(i128::from(row.amount))
                    ),
                    13.0,
                    theme::MUTED,
                );
            }
        }
        let names = self
            .achievements
            .iter()
            .filter(|item| item.completed())
            .take(3)
            .map(|item| item.name.as_str())
            .collect::<Vec<_>>();
        if !names.is_empty() {
            ui.add_space(7.0);
            design::text(
                ui,
                format!("Достижения · {}", names.join(" · ")),
                13.0,
                theme::MUTED,
            );
        }
    }

    fn home_farm(&mut self, ui: &mut Ui) {
        design::text(ui, "Игровая сессия", 13.0, theme::MUTED);
        let active = self
            .farm
            .iter()
            .find(|farm| farm.state == FarmState::Running)
            .or_else(|| {
                self.farm
                    .iter()
                    .find(|farm| farm.state == FarmState::Paused)
            });
        if let Some(farm) = active {
            design::title(ui, &farm.title, 22.0);
            design::text(
                ui,
                format!(
                    "{} · {}",
                    if farm.state == FarmState::Running {
                        "В процессе"
                    } else {
                        "На паузе"
                    },
                    dashboard::money(i128::from(farm.net))
                ),
                13.0,
                theme::INCOME,
            );
        } else {
            design::title(ui, "Готов к фарму?", 22.0);
            design::text(ui, "Запусти таймер одним нажатием", 13.0, theme::MUTED);
        }
        if design::action(
            ui,
            if active.is_some() {
                "Открыть фарм"
            } else {
                "Начать фарм"
            },
            true,
            ui.available_width(),
        )
        .clicked()
        {
            self.page = Page::Farm;
        }
    }

    pub(super) fn show_quick_dialog(&mut self, ctx: &egui::Context) {
        if !self.quick_entry {
            return;
        }
        let width = ctx.screen_rect().width().min(500.0) - 48.0;
        let response = egui::Modal::new(egui::Id::new("quick_operation"))
            .frame(design::dialog_frame())
            .show(ctx, |ui| {
                ui.set_width(width.max(230.0));
                egui::ScrollArea::vertical()
                    .max_height((ctx.screen_rect().height() - 110.0).max(110.0))
                    .show(ui, |ui| {
                        self.show_operations(ui, Some(self.mode));
                        if !self.status.is_empty() {
                            design::text(ui, self.status.clone(), 13.0, theme::MUTED);
                        }
                        let close = design::action(ui, "Закрыть", false, 98.0).clicked();
                        ui.add_space(4.0);
                        close
                    })
                    .inner
            });
        if response.inner
            || response.should_close()
            || self.page == Page::History && self.mode == Mode::Reconciliation
        {
            self.quick_entry = false;
            self.quick_amount_focused = false;
        }
    }
}

fn two_panels(ui: &mut Ui, height: f32, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui)) {
    let width = ui.available_width();
    if width >= 565.0 {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = design::GAP;
            let left_width = (width - design::GAP) * 0.626;
            design::glass(ui, left_width, height, false, left);
            design::glass(ui, width - left_width - design::GAP, height, false, right);
        });
    } else {
        design::glass(ui, width, height, false, left);
        ui.add_space(6.0);
        design::glass(ui, width, height, false, right);
    }
}

fn goal_card(ui: &mut Ui, goal: Option<&(String, i64)>, available: i128) -> bool {
    design::text(ui, "Главная цель", 13.0, theme::MUTED);
    let Some((name, price)) = goal else {
        design::title(ui, "Выберите цель", 22.0);
        design::text(
            ui,
            "Следите за прогрессом накопления прямо здесь.",
            13.0,
            theme::MUTED,
        );
        ui.add_space(8.0);
        return design::action(ui, "Открыть цели", false, 120.0).clicked();
    };
    design::title(ui, name, 24.0);
    design::text(
        ui,
        format!(
            "Осталось {}",
            dashboard::money((i128::from(*price) - available).max(0))
        ),
        14.0,
        theme::MUTED,
    );
    let progress = (available as f64 / *price as f64).clamp(0.0, 1.0) as f32;
    ui.add_space(8.0);
    design::progress(ui, progress);
    let mut clicked = false;
    ui.horizontal_wrapped(|ui| {
        design::text(
            ui,
            format!("{:.1}% накоплено", progress * 100.0).replace('.', ","),
            13.0,
            theme::ACCENT,
        );
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            clicked = ui.link("Все цели →").clicked();
        });
    });
    clicked
}

fn resize_edges(ctx: &egui::Context) {
    use egui::{CursorIcon, ResizeDirection};
    let rect = ctx.screen_rect();
    let Some(mouse) = ctx.pointer_hover_pos() else {
        return;
    };
    let left = mouse.x <= rect.left() + 5.0;
    let right = mouse.x >= rect.right() - 5.0;
    let top = mouse.y <= rect.top() + 5.0;
    let bottom = mouse.y >= rect.bottom() - 5.0;
    let (direction, cursor) = match (left, right, top, bottom) {
        (true, _, true, _) => (ResizeDirection::NorthWest, CursorIcon::ResizeNwSe),
        (_, true, true, _) => (ResizeDirection::NorthEast, CursorIcon::ResizeNeSw),
        (true, _, _, true) => (ResizeDirection::SouthWest, CursorIcon::ResizeNeSw),
        (_, true, _, true) => (ResizeDirection::SouthEast, CursorIcon::ResizeNwSe),
        (true, _, _, _) => (ResizeDirection::West, CursorIcon::ResizeHorizontal),
        (_, true, _, _) => (ResizeDirection::East, CursorIcon::ResizeHorizontal),
        (_, _, true, _) => (ResizeDirection::North, CursorIcon::ResizeVertical),
        (_, _, _, true) => (ResizeDirection::South, CursorIcon::ResizeVertical),
        _ => return,
    };
    ctx.set_cursor_icon(cursor);
    if ctx.input(|input| input.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
    }
}
