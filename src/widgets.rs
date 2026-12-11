use eframe::egui::{
    self, Color32, RichText, ViewportBuilder, ViewportCommand, ViewportId, WindowLevel,
};

pub struct WidgetWindow {
    pub name: &'static str,
    pub enabled: bool,
    pub pinned: bool,
    pub passthrough: bool,
    pub framed: bool,
    pub opacity: u8,
    pub zoom: f32,
    size: egui::Vec2,
}

impl WidgetWindow {
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            enabled: false,
            pinned: true,
            passthrough: false,
            framed: true,
            opacity: 245,
            zoom: 1.0,
            size: egui::vec2(310.0, 170.0),
        }
    }

    pub fn options(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.enabled, self.name);
            if self.enabled {
                ui.checkbox(&mut self.pinned, "Поверх окон");
                ui.checkbox(&mut self.framed, "Рамка");
                ui.checkbox(&mut self.passthrough, "Пропускать щелчки");
                ui.add(egui::Slider::new(&mut self.opacity, 64..=255).text("Непрозрачность"));
                ui.add(egui::Slider::new(&mut self.zoom, 0.8..=1.6).text("Масштаб"));
            }
        });
    }

    pub fn show(&mut self, root: &egui::Context, lines: &[String]) {
        if !self.enabled {
            return;
        }
        let builder = ViewportBuilder::default()
            .with_title(format!("NEXORA · {}", self.name))
            .with_inner_size(self.size)
            .with_min_inner_size([190.0, 90.0])
            .with_decorations(self.framed)
            .with_mouse_passthrough(self.passthrough)
            .with_transparent(true)
            .with_window_level(if self.pinned {
                WindowLevel::AlwaysOnTop
            } else {
                WindowLevel::Normal
            });
        let id = ViewportId::from_hash_of(("nexora_widget", self.name));
        let mut close = false;
        root.show_viewport_immediate(id, builder, |ctx, _class| {
            close = ctx.input(|input| input.viewport().close_requested());
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(27, 27, 38, self.opacity))
                        .inner_margin(14),
                )
                .show(ctx, |ui| {
                    let title = ui.add(
                        egui::Label::new(
                            RichText::new(self.name)
                                .size(19.0 * self.zoom)
                                .color(Color32::from_rgb(212, 196, 255)),
                        )
                        .sense(egui::Sense::click_and_drag()),
                    );
                    if !self.framed && title.drag_started() {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for line in lines {
                            ui.label(RichText::new(line).size(14.0 * self.zoom));
                        }
                    });
                });
        });
        if close {
            self.enabled = false;
        }
    }
}
