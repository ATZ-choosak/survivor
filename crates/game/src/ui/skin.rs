//! Paper, wood, leather and brass for the boards and buttons, made by tools/blender/materials.py.

use egui::{
    Color32, ColorImage, CornerRadius, Id, Painter, Pos2, Rect, Shape, Stroke, StrokeKind,
    TextureHandle, TextureOptions, epaint::RectShape, vec2,
};

/// Points along one side of a tile.
const SIDE: usize = 256;

/// In the order of the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Skin {
    Paper,
    Wood,
    Leather,
    Brass,
}

#[derive(Clone)]
struct Tiles([TextureHandle; 4]);

/// Uploads the tiles once and keeps them with the context.
pub fn install(context: &egui::Context) {
    let bytes = include_bytes!("../../assets/ui.grey");
    let tiles = [0, 1, 2, 3].map(|i| {
        let tile = &bytes[i * SIDE * SIDE..(i + 1) * SIDE * SIDE];
        let image = ColorImage::from_gray([SIDE, SIDE], tile);
        context.load_texture(format!("skin {i}"), image, TextureOptions::LINEAR_REPEAT)
    });
    context.data_mut(|data| data.insert_temp(Id::NULL, Tiles(tiles)));
}

/// A rectangle of this material. The tiles are a little darker than `color`; see [`toned`].
pub fn shape(
    context: &egui::Context,
    rect: Rect,
    round: impl Into<CornerRadius>,
    skin: Skin,
    color: Color32,
) -> Shape {
    let filled = RectShape::filled(rect, round, color);
    let tiles = context.data(|data| data.get_temp::<Tiles>(Id::NULL));
    let Some(Tiles(tiles)) = tiles else {
        return filled.into();
    };
    let side = SIDE as f32;
    // Every board shows another part, which stays where it is when the board grows.
    let from = vec2((rect.top() * 0.37).fract(), (rect.left() * 0.61).fract()).to_pos2();
    let uv = Rect::from_min_size(from, rect.size() / side);
    filled.with_texture(tiles[skin as usize].id(), uv).into()
}

pub fn fill(
    painter: &Painter,
    rect: Rect,
    round: impl Into<CornerRadius>,
    skin: Skin,
    color: Color32,
) {
    painter.add(shape(painter.ctx(), rect, round, skin, color));
}

/// Light on the upper edge and shade on the lower one, as if the board stood out.
pub fn bevel(painter: &Painter, rect: Rect, strength: f32) {
    let alpha = |full: f32| (full * strength).clamp(0.0, 255.0) as u8;
    let line = |a: Pos2, b: Pos2, color: Color32| {
        painter.line_segment([a, b], Stroke::new(1.5, color));
    };
    let light = Color32::from_white_alpha(alpha(60.0));
    let shade = Color32::from_black_alpha(alpha(150.0));
    let inner = rect.shrink(1.0);
    let cut = vec2(5.0, 0.0);
    line(inner.left_top() + cut, inner.right_top() - cut, light);
    line(inner.left_bottom() + cut, inner.right_bottom() - cut, shade);
}

/// A leather board in a brass frame with a rivet in every corner.
pub fn board(painter: &Painter, rect: Rect, edge: Color32) {
    painter.add(shadow(rect, 8.0));
    fill(painter, rect, 6.0, Skin::Brass, toned(edge));
    let inside = rect.shrink(3.0);
    let leather = Color32::from_rgba_unmultiplied(46, 39, 34, 238);
    fill(painter, inside, 4.0, Skin::Leather, leather);
    bevel(painter, rect, 1.0);
    if rect.width().min(rect.height()) > 80.0 {
        for corner in [
            inside.left_top() + vec2(9.0, 9.0),
            inside.right_top() + vec2(-9.0, 9.0),
            inside.left_bottom() + vec2(9.0, -9.0),
            inside.right_bottom() + vec2(-9.0, -9.0),
        ] {
            painter.circle_filled(corner + vec2(0.6, 1.0), 3.6, Color32::from_black_alpha(150));
            painter.circle_filled(corner, 3.0, Color32::from_rgb(120, 88, 48));
            let glint = Color32::from_rgb(214, 176, 112);
            painter.circle_filled(corner - vec2(0.8, 0.9), 1.1, glint);
        }
    }
}

/// So that a skin comes out in this color on average.
pub fn toned(color: Color32) -> Color32 {
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    let more = |v: u8| (f32::from(v) * 1.2).min(255.0) as u8;
    Color32::from_rgba_unmultiplied(more(r), more(g), more(b), a)
}

fn shadow(rect: Rect, size: f32) -> Shape {
    let rings = (0..4).map(|i| {
        let grow = size * (i + 1) as f32 / 4.0;
        let shade = Color32::from_black_alpha(26);
        Shape::rect_filled(
            rect.expand(grow).translate(vec2(0.0, 2.0)),
            8.0 + grow,
            shade,
        )
    });
    Shape::Vec(rings.collect())
}

/// Old paper with dark edges, with a shadow below it.
pub fn paper(painter: &Painter, rect: Rect, round: f32, color: Color32) {
    painter.add(shadow(rect, 10.0));
    let burnt = Color32::from_rgb(176, 132, 80);
    fill(painter, rect.expand(2.0), round, Skin::Paper, burnt);
    let worn = color.lerp_to_gamma(burnt, 0.45);
    fill(painter, rect.shrink(1.5), round, Skin::Paper, toned(worn));
    fill(painter, rect.shrink(6.0), round, Skin::Paper, toned(color));
}

/// A wooden button. Returns whether it was clicked.
pub fn button(ui: &mut egui::Ui, text: &str, size: egui::Vec2) -> bool {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, text));
    let warmth = ui.ctx().animate_bool_with_time(
        response.id,
        response.hovered() || response.has_focus(),
        0.12,
    );
    let painter = ui.painter();
    let wood = Color32::from_rgb(92, 66, 44);
    let lit = Color32::from_rgb(160, 110, 62);
    let color = wood.lerp_to_gamma(lit, warmth);
    let faded = if enabled { 1.0 } else { 0.45 };
    painter.add(shadow(rect, 5.0));
    fill(painter, rect, 4.0, Skin::Wood, color.gamma_multiply(faded));
    bevel(painter, rect, faded);
    if warmth > 0.0 {
        let edge = super::ACCENT.gamma_multiply(warmth);
        painter.rect_stroke(rect, 4.0, Stroke::new(1.5, edge), StrokeKind::Inside);
    }
    let down = if response.is_pointer_button_down_on() {
        1.5
    } else {
        0.0
    };
    let at = rect.center() + vec2(0.0, down);
    let font = egui::FontId::proportional(21.0);
    let dark = Color32::from_black_alpha((170.0 * faded) as u8);
    let align = egui::Align2::CENTER_CENTER;
    painter.text(at + vec2(1.0, 1.5), align, text, font.clone(), dark);
    let color = super::TEXT.lerp_to_gamma(Color32::from_rgb(255, 232, 180), warmth);
    painter.text(at, align, text, font, color.gamma_multiply(faded));
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_has_every_skin() {
        let bytes = include_bytes!("../../assets/ui.grey");
        assert_eq!(bytes.len(), (Skin::Brass as usize + 1) * SIDE * SIDE);
    }
}
