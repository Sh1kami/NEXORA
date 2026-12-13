use eframe::egui::{
    self, Color32, RichText, ViewportBuilder, ViewportCommand, ViewportId, WindowLevel,
};

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Layout {
    enabled: bool,
    pinned: bool,
    passthrough: bool,
    framed: bool,
    opacity: u8,
    zoom: f32,
    size: [f32; 2],
    position: Option<[f32; 2]>,
}

pub struct WidgetWindow {
    pub name: &'static str,
    pub enabled: bool,
    pub pinned: bool,
    pub passthrough: bool,
    pub framed: bool,
    pub opacity: u8,
    pub zoom: f32,
    size: egui::Vec2,
    position: Option<egui::Pos2>,
    shown: bool,
}

impl WidgetWindow {
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            enabled: false,
            pinned: true,
            passthrough: false,
            framed: false,
            opacity: 245,
            zoom: 1.0,
            size: egui::vec2(340.0, 174.0),
            position: None,
            shown: false,
        }
    }

    pub fn layout(&self) -> Layout {
        Layout {
            enabled: self.enabled,
            pinned: self.pinned,
            passthrough: self.passthrough,
            framed: self.framed,
            opacity: self.opacity,
            zoom: self.zoom,
            size: [self.size.x, self.size.y],
            position: self.position.map(|position| [position.x, position.y]),
        }
    }

    pub fn restore(&mut self, value: Layout) {
        self.enabled = value.enabled;
        self.pinned = value.pinned;
        self.passthrough = value.passthrough;
        self.framed = value.framed;
        self.opacity = value.opacity.clamp(64, 255);
        self.zoom = if value.zoom.is_finite() {
            value.zoom.clamp(0.8, 1.6)
        } else {
            1.0
        };
        if value.size.into_iter().all(f32::is_finite) {
            self.size = egui::vec2(
                value.size[0].clamp(190.0, 1600.0),
                value.size[1].clamp(90.0, 1200.0),
            );
        }
        self.position = value
            .position
            .filter(|xy| xy.iter().all(|n| n.is_finite()))
            .map(|xy| egui::pos2(xy[0], xy[1]));
    }

    pub fn hide(&mut self) {
        self.shown = false;
    }

    pub fn options(&mut self, ui: &mut egui::Ui) {
        use super::components as design;
        design::glass(ui, ui.available_width(), 72.0, false, |ui| {
            design::toggle(ui, self.name, &mut self.enabled);
            if self.enabled {
                let width = ui.available_width();
                if width > 560.0 {
                    ui.columns(2, |cols| {
                        design::toggle(&mut cols[0], "Поверх окон", &mut self.pinned);
                        design::toggle(&mut cols[1], "Пропускать щелчки", &mut self.passthrough);
                    });
                } else {
                    design::toggle(ui, "Поверх окон", &mut self.pinned);
                    design::toggle(ui, "Пропускать щелчки", &mut self.passthrough);
                }
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut self.framed, "Системная рамка");
                    ui.add(egui::Slider::new(&mut self.opacity, 64..=255).text("Непрозрачность"));
                    ui.add(egui::Slider::new(&mut self.zoom, 0.8..=1.6).text("Масштаб"));
                });
            }
        });
    }

    pub fn show(&mut self, root: &egui::Context, lines: &[String]) {
        self.show_content(root, |ui, zoom| {
            if lines.is_empty() {
                super::components::text(
                    ui,
                    "Здесь появятся данные",
                    13.0 * zoom,
                    super::theme::MUTED,
                );
            }
            for (index, line) in lines.iter().enumerate() {
                let size = if index == 0 { 16.0 } else { 13.0 };
                super::components::text(ui, line, size * zoom, super::theme::TEXT);
                if index + 1 < lines.len() {
                    ui.separator();
                }
            }
        });
    }

    pub fn show_content(&mut self, root: &egui::Context, content: impl Fn(&mut egui::Ui, f32)) {
        if !self.enabled {
            self.hide();
            return;
        }
        let mut builder = ViewportBuilder::default()
            .with_title(format!("NEXORA · {}", self.name))
            .with_min_inner_size([190.0, 90.0])
            .with_decorations(self.framed)
            .with_active(false)
            .with_mouse_passthrough(self.passthrough)
            .with_transparent(true)
            .with_window_level(if self.pinned {
                WindowLevel::AlwaysOnTop
            } else {
                WindowLevel::Normal
            });
        if !self.shown {
            builder = builder.with_inner_size(self.size);
            if let Some(position) = self
                .position
                .filter(|position| on_monitor(*position, self.size, root))
            {
                builder = builder.with_position(position);
            }
        }
        self.shown = true;
        let id = ViewportId::from_hash_of(("nexora_widget", self.name));
        let mut close = false;
        root.show_viewport_immediate(id, builder, |ctx, _class| {
            ctx.input(|input| {
                let viewport = input.viewport();
                close = viewport.close_requested();
                if let Some(rect) = viewport.outer_rect {
                    self.position = Some(rect.min);
                }
                if let Some(rect) = viewport.inner_rect {
                    self.size = rect.size();
                }
            });
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(32, 37, 55, self.opacity))
                        .stroke(egui::Stroke::new(1.0_f32, super::components::GLASS_BORDER))
                        .corner_radius(24)
                        .inner_margin(17),
                )
                .show(ctx, |ui| {
                    let painter = ui.painter();
                    let rect = ui.max_rect();
                    painter.line_segment(
                        [
                            egui::pos2(rect.left() + 12.0, rect.top() - 16.0),
                            egui::pos2(rect.right() - 12.0, rect.top() - 16.0),
                        ],
                        egui::Stroke::new(1.0_f32, super::theme::ACCENT.gamma_multiply(0.3)),
                    );
                    ui.horizontal(|ui| {
                        let icon = match self.name {
                            "Цель" | "Цели" => super::components::Icon::Goal,
                            "Фарм" | "Заработок в час" => {
                                super::components::Icon::Timer
                            }
                            "Счета" => super::components::Icon::Wallet,
                            "Перекуп" => super::components::Icon::Box,
                            _ => super::components::Icon::Grid,
                        };
                        super::components::icon(ui, icon, 15.0, super::theme::ACCENT);
                        let title = ui.add(
                            egui::Label::new(
                                RichText::new(self.name)
                                    .size(13.0 * self.zoom)
                                    .color(super::theme::ACCENT),
                            )
                            .sense(egui::Sense::click_and_drag()),
                        );
                        if !self.framed && title.drag_started() {
                            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                        }
                        if !self.framed && !self.passthrough {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if super::components::window_button(
                                        ui,
                                        super::components::Icon::Close,
                                        "Закрыть виджет",
                                    )
                                    .clicked()
                                    {
                                        close = true;
                                    }
                                },
                            );
                        }
                    });
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        content(ui, self.zoom);
                    });
                });
        });
        if close {
            self.enabled = false;
            self.hide();
        }
    }
}

#[cfg(windows)]
fn on_monitor(position: egui::Pos2, size: egui::Vec2, root: &egui::Context) -> bool {
    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    #[link(name = "user32")]
    extern "system" {
        fn MonitorFromRect(rect: *const Rect, flags: u32) -> *mut core::ffi::c_void;
    }
    let scale = root.input(|input| input.viewport().native_pixels_per_point.unwrap_or(1.0));
    let rect = Rect {
        left: (position.x * scale) as i32,
        top: (position.y * scale) as i32,
        right: ((position.x + size.x.min(50.0)) * scale) as i32,
        bottom: ((position.y + size.y.min(24.0)) * scale) as i32,
    };
    // Windows reads the initialized RECT and returns null if no monitor intersects it.
    !unsafe { MonitorFromRect(&rect, 0) }.is_null()
}

#[cfg(not(windows))]
fn on_monitor(_: egui::Pos2, _: egui::Vec2, _: &egui::Context) -> bool {
    true
}
