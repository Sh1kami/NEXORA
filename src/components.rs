use eframe::egui::{
    self, Align2, Color32, FontId, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
};

use crate::theme::{self, ACCENT, MUTED, SURFACE, TEXT};

pub const GAP: f32 = 16.0;
pub const EDGE: i8 = 22;
pub const GLASS_BORDER: Color32 = Color32::from_rgba_premultiplied(66, 64, 92, 170);
const GLASS_LIGHT: Color32 = Color32::from_rgb(43, 46, 65);

#[derive(Clone, Copy)]
pub enum Icon {
    Home,
    Goal,
    Box,
    Timer,
    Wallet,
    History,
    Users,
    Grid,
    Settings,
    Income,
    Expense,
    Chart,
    Trophy,
    Key,
    Minus,
    Maximize,
    Close,
}

fn draw_icon(ui: &Ui, icon: Icon, rect: Rect, color: Color32) {
    use Icon::*;
    let at = |x, y| rect.min + egui::vec2(rect.width() * x, rect.height() * y);
    let stroke = Stroke::new(1.4_f32, color);
    let painter = ui.painter();
    let path = |points: &[(f32, f32)]| {
        painter.add(egui::Shape::line(
            points.iter().map(|&(x, y)| at(x, y)).collect(),
            stroke,
        ));
    };
    let line = |a, b| {
        painter.line_segment([a, b], stroke);
    };
    let circle = |x, y, r| {
        painter.circle_stroke(at(x, y), r * rect.width(), stroke);
    };
    let border = |a, b| {
        painter.rect_stroke(Rect::from_min_max(a, b), 2, stroke, StrokeKind::Inside);
    };
    match icon {
        Home => path(&[
            (0.08, 0.47),
            (0.5, 0.1),
            (0.92, 0.47),
            (0.82, 0.47),
            (0.82, 0.87),
            (0.18, 0.87),
            (0.18, 0.47),
            (0.08, 0.47),
        ]),
        Goal => {
            circle(0.5, 0.5, 0.39);
            circle(0.5, 0.5, 0.19);
        }
        Box => {
            border(at(0.10, 0.21), at(0.90, 0.85));
            line(at(0.10, 0.43), at(0.90, 0.43));
            line(at(0.40, 0.61), at(0.60, 0.61));
        }
        Timer => {
            circle(0.5, 0.55, 0.35);
            path(&[(0.5, 0.32), (0.5, 0.55), (0.67, 0.55)]);
            line(at(0.38, 0.08), at(0.62, 0.08));
        }
        Wallet => {
            border(at(0.1, 0.20), at(0.90, 0.80));
            path(&[(0.91, 0.40), (0.65, 0.40), (0.65, 0.61), (0.91, 0.61)]);
        }
        History => {
            circle(0.51, 0.52, 0.35);
            path(&[(0.10, 0.12), (0.10, 0.46), (0.39, 0.46)]);
            path(&[(0.51, 0.33), (0.51, 0.54), (0.64, 0.65)]);
        }
        Users => {
            circle(0.38, 0.32, 0.16);
            path(&[
                (0.09, 0.86),
                (0.09, 0.70),
                (0.23, 0.58),
                (0.53, 0.58),
                (0.67, 0.70),
                (0.67, 0.86),
            ]);
            path(&[(0.68, 0.20), (0.80, 0.25), (0.81, 0.37), (0.72, 0.47)]);
            path(&[(0.76, 0.60), (0.89, 0.69), (0.89, 0.84)]);
        }
        Grid => {
            for y in [0.10, 0.55] {
                for x in [0.10, 0.55] {
                    border(at(x, y), at(x + 0.33, y + 0.33));
                }
            }
        }
        Settings => {
            circle(0.5, 0.5, 0.18);
            path(&[
                (0.31, 0.20),
                (0.36, 0.08),
                (0.64, 0.08),
                (0.69, 0.20),
                (0.86, 0.25),
                (0.92, 0.50),
                (0.82, 0.61),
                (0.83, 0.76),
                (0.64, 0.90),
                (0.50, 0.84),
                (0.36, 0.90),
                (0.17, 0.76),
                (0.18, 0.61),
                (0.08, 0.50),
                (0.14, 0.25),
                (0.31, 0.20),
            ]);
        }
        Income => {
            line(at(0.19, 0.5), at(0.81, 0.5));
            line(at(0.5, 0.19), at(0.5, 0.81));
        }
        Expense | Minus => line(at(0.19, 0.5), at(0.81, 0.5)),
        Chart => path(&[(0.1, 0.85), (0.34, 0.51), (0.56, 0.63), (0.88, 0.18)]),
        Trophy => {
            path(&[
                (0.26, 0.14),
                (0.74, 0.14),
                (0.70, 0.47),
                (0.50, 0.62),
                (0.30, 0.47),
                (0.26, 0.14),
            ]);
            line(at(0.5, 0.62), at(0.5, 0.85));
            line(at(0.28, 0.85), at(0.72, 0.85));
        }
        Key => {
            circle(0.33, 0.32, 0.21);
            path(&[(0.47, 0.48), (0.88, 0.89), (0.90, 0.69), (0.77, 0.69)]);
        }
        Maximize => border(at(0.17, 0.17), at(0.83, 0.83)),
        Close => {
            line(at(0.24, 0.24), at(0.76, 0.76));
            line(at(0.24, 0.76), at(0.76, 0.24));
        }
    }
}

pub fn icon(ui: &mut Ui, icon: Icon, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    draw_icon(ui, icon, rect, color);
}

pub fn nav(ui: &mut Ui, label: &str, icon: Icon, selected: bool, narrow: bool) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, label)
    });
    let hover = ui.ctx().animate_bool_with_time(
        response.id,
        response.hovered() || response.has_focus(),
        ui.style().animation_time,
    );
    let paint = ui.painter();
    if selected || hover > 0.0 {
        let fill = if selected {
            Color32::from_rgb(72, 67, 102)
        } else {
            SURFACE.gamma_multiply(hover)
        };
        paint.rect(
            rect,
            11,
            fill,
            Stroke::new(1.0_f32, GLASS_BORDER),
            StrokeKind::Inside,
        );
    }
    if response.has_focus() {
        paint.rect_stroke(
            rect.shrink(2.0),
            9,
            Stroke::new(1.0_f32, ACCENT),
            StrokeKind::Inside,
        );
    }
    let color = if selected { ACCENT } else { MUTED };
    let center = if narrow {
        rect.center()
    } else {
        Pos2::new(rect.left() + 22.0, rect.center().y)
    };
    draw_icon(
        ui,
        icon,
        Rect::from_center_size(center, Vec2::splat(17.0)),
        color,
    );
    if narrow {
        return response.on_hover_text(label);
    }
    paint.text(
        Pos2::new(rect.left() + 40.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(14.0),
        color,
    );
    response
}

pub fn window_button(ui: &mut Ui, icon: Icon, label: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(38.0, 34.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    if response.hovered() || response.has_focus() {
        let fill = if matches!(icon, Icon::Close) {
            Color32::from_rgb(100, 47, 67)
        } else {
            SURFACE
        };
        ui.painter().rect_filled(rect, 8, fill);
    }
    draw_icon(
        ui,
        icon,
        Rect::from_center_size(rect.center(), Vec2::splat(15.0)),
        MUTED,
    );
    response.on_hover_text(label)
}

pub fn action(ui: &mut Ui, label: &str, primary: bool, width: f32) -> Response {
    let font = FontId::proportional(13.0);
    let target = ui
        .painter()
        .layout_no_wrap(label.into(), font.clone(), TEXT)
        .size()
        .x
        + 24.0;
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width.max(target), 40.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    let hover = ui.ctx().animate_bool_with_time(
        response.id,
        response.hovered() || response.has_focus(),
        ui.style().animation_time,
    );
    let mut fill = if primary {
        ACCENT
    } else {
        Color32::from_rgb(53, 56, 73)
    };
    let highlight = if primary {
        Color32::from_rgb(222, 211, 255)
    } else {
        Color32::from_rgb(76, 73, 105)
    };
    fill = egui::lerp(egui::Rgba::from(fill)..=egui::Rgba::from(highlight), hover).into();
    if response.is_pointer_button_down_on() {
        fill = fill.gamma_multiply(0.86);
    }
    let color = if primary { theme::BACKGROUND } else { TEXT };
    let stroke = if response.has_focus() {
        ACCENT
    } else {
        GLASS_BORDER
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        12,
        fill,
        Stroke::new(1.0_f32, stroke),
        StrokeKind::Inside,
    );
    painter.text(rect.center(), Align2::CENTER_CENTER, label, font, color);
    response
}

pub fn dialog_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(SURFACE)
        .corner_radius(23)
        .inner_margin(egui::Margin::same(22))
        .stroke(Stroke::new(1.0_f32, GLASS_BORDER))
        .shadow(egui::Shadow {
            offset: [0, 8],
            blur: 22,
            spread: 0,
            color: Color32::from_black_alpha(96),
        })
}

pub fn field<'a>(value: &'a mut String, hint: &str) -> egui::TextEdit<'a> {
    egui::TextEdit::singleline(value)
        .margin(egui::Margin::symmetric(11, 7))
        .hint_text(egui::RichText::new(hint).color(MUTED))
}

pub fn glass(ui: &mut Ui, width: f32, height: f32, accent: bool, contents: impl FnOnce(&mut Ui)) {
    let margin = f32::from(EDGE);
    egui::Frame::new()
        .fill(if accent { GLASS_LIGHT } else { SURFACE })
        .stroke(Stroke::new(1.0_f32, GLASS_BORDER))
        .corner_radius(24)
        .inner_margin(EDGE)
        .show(ui, |ui| {
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width((width - 2.0 * (margin + 1.0)).max(0.0));
                ui.set_min_height((height - 2.0 * (margin + 1.0)).max(0.0));
                contents(ui);
            });
        });
}

pub fn text(ui: &mut Ui, label: impl Into<String>, size: f32, color: Color32) -> Response {
    ui.label(egui::RichText::new(label.into()).size(size).color(color))
}

pub fn title(ui: &mut Ui, label: &str, size: f32) -> Response {
    ui.label(egui::RichText::new(label).size(size).color(TEXT).strong())
}

pub fn progress(ui: &mut Ui, fraction: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 8.0), Sense::hover());
    let value = fraction.clamp(0.0, 1.0);
    ui.painter()
        .rect_filled(rect, 4, Color32::from_rgb(75, 78, 99));
    if value > 0.0 {
        let fill = Rect::from_min_size(rect.min, egui::vec2(rect.width() * value, rect.height()));
        ui.painter().rect_filled(fill, 4, ACCENT);
    }
}

pub fn toggle(ui: &mut Ui, label: &str, value: &mut bool) -> Response {
    let (rect, mut response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *value, label)
    });
    let slide = ui
        .ctx()
        .animate_bool_with_time(response.id, *value, ui.style().animation_time);
    let track = Rect::from_center_size(
        egui::pos2(rect.right() - 22.0, rect.center().y),
        egui::vec2(42.0, 22.0),
    );
    ui.painter().rect(
        track,
        11,
        if *value { ACCENT } else { SURFACE },
        Stroke::new(
            1.0_f32,
            if response.has_focus() {
                ACCENT
            } else {
                GLASS_BORDER
            },
        ),
        StrokeKind::Inside,
    );
    ui.painter().circle_filled(
        egui::pos2(
            egui::lerp(track.left() + 11.0..=track.right() - 11.0, slide),
            track.center().y,
        ),
        7.0,
        if *value { theme::BACKGROUND } else { MUTED },
    );
    ui.painter_at(Rect::from_min_max(
        rect.min,
        egui::pos2(track.left() - 6.0, rect.bottom()),
    ))
    .text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(14.0),
        TEXT,
    );
    response
}
