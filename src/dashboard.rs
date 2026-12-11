use eframe::egui::{self, Color32, RichText, Stroke};
use nexora::Day;

pub fn money(amount: i128) -> String {
    let digits = amount.unsigned_abs().to_string();
    let mut result = if amount < 0 {
        "−$ ".to_owned()
    } else {
        "$ ".to_owned()
    };
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            result.push('\u{202f}');
        }
        result.push(digit);
    }
    result
}

pub fn tile(ui: &mut egui::Ui, label: &str, value: String, color: Color32) {
    egui::Frame::new()
        .fill(Color32::from_rgb(27, 27, 38))
        .corner_radius(12)
        .inner_margin(16)
        .show(ui, |ui| {
            ui.set_min_width(154.0);
            ui.label(RichText::new(label).color(Color32::from_rgb(176, 175, 196)));
            ui.label(RichText::new(value).color(color).strong().size(22.0));
        });
}

pub fn chart(ui: &mut egui::Ui, series: &[Day]) {
    let lines: [ChartLine; 2] = [
        ("Капитал", Color32::from_rgb(148, 117, 255), |d| {
            d.capital
        }),
        ("Доступно", Color32::from_rgb(52, 211, 153), |d| {
            d.available
        }),
    ];
    chart_lines(ui, series, &lines);
}

pub type ChartLine = (&'static str, Color32, fn(Day) -> i128);

pub fn chart_lines(ui: &mut egui::Ui, series: &[Day], lines: &[ChartLine]) {
    if series.is_empty() {
        return;
    }
    let size = egui::vec2(ui.available_width().max(96.0), 220.0);
    let (area, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter_at(area);
    painter.rect_filled(area, 12.0, Color32::from_rgb(27, 27, 38));
    let inner = area.shrink(20.0);
    let (low, high) = series
        .iter()
        .copied()
        .flat_map(|point| lines.iter().map(move |(_, _, value)| value(point)))
        .fold((i128::MAX, i128::MIN), |(low, high), value| {
            (low.min(value), high.max(value))
        });
    let scaling = high.saturating_sub(low).max(1) as f32;
    let x = |i: usize| {
        inner.left() + inner.width() * i as f32 / series.len().saturating_sub(1).max(1) as f32
    };
    let y =
        |value: i128| inner.bottom() - inner.height() * value.saturating_sub(low) as f32 / scaling;
    for row in 0..=4 {
        let height = inner.bottom() - inner.height() * row as f32 / 4.0;
        painter.hline(
            inner.x_range(),
            height,
            Stroke::new(1.0_f32, Color32::from_rgb(50, 47, 65)),
        );
    }
    for (_, color, value) in lines {
        let points: Vec<_> = series
            .iter()
            .enumerate()
            .step_by((series.len() / 1200).max(1))
            .map(|(i, point)| egui::pos2(x(i), y(value(*point))))
            .chain((series.len() > 1200).then(|| {
                let index = series.len() - 1;
                egui::pos2(x(index), y(value(series[index])))
            }))
            .collect();
        if points.len() == 1 {
            painter.circle_filled(points[0], 4.0, *color);
        } else {
            painter.add(egui::Shape::line(points, Stroke::new(2.4_f32, *color)));
        }
    }
    if let Some(pointer) = response.hover_pos() {
        let fraction = ((pointer.x - inner.left()) / inner.width()).clamp(0.0, 1.0);
        let index = (fraction * series.len().saturating_sub(1) as f32).round() as usize;
        let point = series[index];
        let mut tooltip = crate::analytics_panel::date_label(point.unix_day * 86_400);
        for (label, color, value) in lines {
            let amount = value(point);
            painter.circle_filled(egui::pos2(x(index), y(amount)), 4.0, *color);
            tooltip.push_str(&format!("\n{label} {}", money(amount)));
        }
        response.on_hover_text(tooltip);
    }
}
