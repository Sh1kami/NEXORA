use eframe::egui::{self, Color32, CornerRadius, Pos2, Shape, Stroke};

pub const BACKGROUND: Color32 = Color32::from_rgb(19, 23, 34);
pub const SURFACE: Color32 = Color32::from_rgb(35, 39, 56);
pub const MUTED: Color32 = Color32::from_rgb(165, 168, 183);
pub const ACCENT: Color32 = Color32::from_rgb(201, 191, 252);
pub const VIOLET: Color32 = Color32::from_rgb(152, 117, 255);
pub const INCOME: Color32 = Color32::from_rgb(150, 224, 201);
pub const EXPENSE: Color32 = Color32::from_rgb(245, 160, 176);
pub const TEXT: Color32 = Color32::from_rgb(242, 243, 247);

const INTER: &[u8] = include_bytes!("../assets/fonts/Inter.ttf");
const SYMBOL_FONT: &[u8] = include_bytes!("../assets/fonts/NotoSansSymbols-Regular.ttf");

pub fn apply(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let name = "Noto Sans".to_owned();
    fonts.font_data.insert(
        name.clone(),
        egui::FontData::from_static(nexora::UI_FONT).into(),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, name.clone());
    fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default()
        .insert(1, name);
    let symbols = "Noto Sans Symbols".to_owned();
    fonts.font_data.insert(
        symbols.clone(),
        egui::FontData::from_static(SYMBOL_FONT).into(),
    );
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        let fallbacks = fonts.families.entry(family).or_default();
        fallbacks.insert(1, symbols.clone());
    }
    let inter = "Inter".to_owned();
    fonts
        .font_data
        .insert(inter.clone(), egui::FontData::from_static(INTER).into());
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, inter);
    ctx.set_fonts(fonts);
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BACKGROUND;
    visuals.extreme_bg_color = Color32::from_rgb(24, 28, 41);
    visuals.faint_bg_color = Color32::from_rgb(40, 45, 61);
    visuals.hyperlink_color = ACCENT;
    visuals.error_fg_color = EXPENSE;
    visuals.warn_fg_color = Color32::from_rgb(239, 199, 147);
    visuals.window_stroke = Stroke::new(1.0_f32, Color32::from_rgb(64, 65, 89));
    visuals.window_shadow = egui::Shadow {
        offset: [0, 9],
        blur: 29,
        spread: 0,
        color: Color32::from_black_alpha(94),
    };
    visuals.popup_shadow = egui::Shadow {
        offset: [0, 5],
        blur: 17,
        spread: 0,
        color: Color32::from_black_alpha(105),
    };
    visuals.window_fill = SURFACE;
    visuals.window_corner_radius = CornerRadius::same(24);
    visuals.menu_corner_radius = CornerRadius::same(18);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, MUTED);
    for (style, fill) in [
        (&mut visuals.widgets.inactive, Color32::from_rgb(52, 55, 71)),
        (&mut visuals.widgets.hovered, Color32::from_rgb(66, 62, 88)),
        (&mut visuals.widgets.active, Color32::from_rgb(76, 65, 110)),
        (&mut visuals.widgets.open, Color32::from_rgb(62, 57, 84)),
    ] {
        style.bg_fill = fill;
        style.weak_bg_fill = fill;
        style.corner_radius = CornerRadius::same(12);
        style.fg_stroke = Stroke::new(1.0_f32, TEXT);
    }
    visuals.selection.bg_fill = Color32::from_rgb(65, 56, 95);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        style
            .text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
        style
            .text_styles
            .insert(egui::TextStyle::Heading, egui::FontId::proportional(27.0));
        style
            .text_styles
            .insert(egui::TextStyle::Button, egui::FontId::proportional(13.0));
        style.spacing.interact_size.y = 31.0;
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
        style.spacing.window_margin = egui::Margin::same(18);
        style.spacing.menu_margin = egui::Margin::same(8);
    });
}

pub fn background(ui: &egui::Ui) {
    let rect = ui.max_rect();
    if !rect.is_positive() || !rect.is_finite() {
        return;
    }
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), Color32::from_rgb(27, 31, 46));
    mesh.colored_vertex(
        Pos2::new(rect.right(), rect.top()),
        Color32::from_rgb(31, 32, 51),
    );
    mesh.colored_vertex(rect.right_bottom(), BACKGROUND);
    mesh.colored_vertex(Pos2::new(rect.left(), rect.bottom()), BACKGROUND);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    #[test]
    fn bundled_font_covers_financial_symbols_and_cyrillic() {
        use ab_glyph::{Font, FontArc};
        let font = FontArc::try_from_slice(nexora::UI_FONT).unwrap();
        let inter = FontArc::try_from_slice(super::INTER).unwrap();
        let symbols = FontArc::try_from_slice(super::SYMBOL_FONT).unwrap();
        for character in [' ', '↑', '↓', '→', '−', '$', '₽', 'Ё', 'Ж', 'я'] {
            assert!(
                font.glyph_id(character).0 != 0
                    || symbols.glyph_id(character).0 != 0
                    || inter.glyph_id(character).0 != 0,
                "missing U+{:04X}",
                character as u32
            );
        }
    }
}
