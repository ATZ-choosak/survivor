//! What every part of the HUD is drawn with: boards, bars, gauges, key caps and words.

use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, pos2, vec2};

use super::{
    ACCENT, EDGE, TEXT, heading_font,
    icons::{self, Icon},
    skin,
};

pub struct Pen<'a> {
    pub painter: &'a egui::Painter,
    pub screen: Rect,
}

impl Pen<'_> {
    /// Text with a dark edge, readable on snow and at night.
    pub fn text(&self, at: Pos2, align: Align2, text: &str, size: f32, color: Color32) -> Rect {
        self.write(at, align, text, FontId::proportional(size), color)
    }

    /// The same in the narrow bold letters of headings.
    pub fn heading(&self, at: Pos2, align: Align2, text: &str, size: f32, color: Color32) -> Rect {
        self.write(at, align, text, heading_font(size), color)
    }

    fn write(&self, at: Pos2, align: Align2, text: &str, font: FontId, color: Color32) -> Rect {
        let shade = Color32::from_black_alpha((u32::from(color.a()) * 190 / 255) as u8);
        self.painter
            .text(at + vec2(1.0, 1.4), align, text, font.clone(), shade);
        self.painter.text(at, align, text, font, color)
    }

    /// The width that a text would have.
    pub fn width(&self, text: &str, size: f32) -> f32 {
        self.measure(text, FontId::proportional(size))
    }

    pub fn heading_width(&self, text: &str, size: f32) -> f32 {
        self.measure(text, heading_font(size))
    }

    fn measure(&self, text: &str, font: FontId) -> f32 {
        let layout = self.painter.layout_no_wrap(text.to_owned(), font, TEXT);
        layout.size().x
    }

    pub fn board(&self, rect: Rect, edge: Color32) {
        skin::board(self.painter, rect, edge);
    }

    /// A red board for whatever is urgent.
    pub fn alarm(&self, rect: Rect) {
        skin::alarm(self.painter, rect);
    }

    pub fn bar(&self, rect: Rect, share: f32, color: Color32) {
        skin::bar(self.painter, rect, share, color);
    }

    /// A round gauge that empties clockwise.
    pub fn gauge(&self, center: Pos2, radius: f32, share: f32, color: Color32) {
        skin::gauge(self.painter, center, radius, share, color);
    }

    /// A picture that is `size` points wide and high.
    pub fn picture(&self, center: Pos2, size: f32, name: &str, tint: Color32) {
        let rect = Rect::from_center_size(center, vec2(size, size));
        skin::picture(self.painter, name, rect, tint);
    }

    pub fn icon(&self, center: Pos2, size: f32, icon: Icon, fade: f32) {
        let rect = Rect::from_center_size(center, vec2(size, size));
        icons::draw(self.painter, rect, icon, fade);
    }

    /// Key caps with what they do, in a row around `center`. Returns the board behind them.
    pub fn legend(&self, center: Pos2, keys: &[(&str, &str)], size: f32) -> Rect {
        let cap = |key: &str| (self.heading_width(key, size * 0.86) + size * 0.7).max(size * 1.35);
        let gap = size * 0.45;
        let between = size * 1.1;
        let width: f32 = (keys.iter())
            .map(|(key, text)| cap(key) + gap + self.heading_width(text, size))
            .sum::<f32>()
            + between * keys.len().saturating_sub(1) as f32;
        let rect = Rect::from_center_size(center, vec2(width + size * 1.3, size * 1.9));
        self.board(rect, EDGE);
        let mut x = center.x - width / 2.0;
        for (key, text) in keys {
            let wide = cap(key);
            let middle = pos2(x + wide / 2.0, center.y);
            let square = Rect::from_center_size(middle, vec2(wide, size * 1.35));
            skin::put(self.painter, skin::KEY, square, Color32::WHITE);
            self.heading(
                middle - vec2(0.0, 1.0),
                Align2::CENTER_CENTER,
                key,
                size * 0.86,
                ACCENT,
            );
            x += wide + gap;
            let at = pos2(x, center.y);
            x = self
                .heading(at, Align2::LEFT_CENTER, text, size, TEXT)
                .right()
                + between;
        }
        rect
    }

    /// A line from something in the world to the board that tells about it.
    pub fn leader(&self, from: Pos2, to: Pos2) {
        let stroke = Stroke::new(1.5, Color32::from_white_alpha(200));
        self.painter.line_segment([from, to], stroke);
        self.painter
            .circle_filled(from, 4.5, Color32::from_black_alpha(150));
        self.painter.circle_filled(from, 3.2, Color32::WHITE);
    }
}
