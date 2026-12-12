use eframe::egui::{self, Color32, CornerRadius, Pos2, Shape, Stroke};

pub const BACKGROUND: Color32 = Color32::from_rgb(19, 23, 34);
pub const SURFACE: Color32 = Color32::from_rgb(36, 40, 54);
pub const MUTED: Color32 = Color32::from_rgb(165, 168, 183);
pub const ACCENT: Color32 = Color32::from_rgb(201, 191, 252);
pub const VIOLET: Color32 = Color32::from_rgb(152, 117, 255);
pub const INCOME: Color32 = Color32::from_rgb(150, 224, 201);
pub const EXPENSE: Color32 = Color32::from_rgb(245, 160, 176);
const TEXT: Color32 = Color32::from_rgb(242, 243, 247);

pub fn apply(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BACKGROUND;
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
