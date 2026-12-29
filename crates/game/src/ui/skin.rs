//! Boards, slots, buttons and other pieces, put together from the pictures in `assets/ui`.

use egui::{Color32, Context, Painter, Rect, Shape, vec2};

use super::{
    ACCENT, EDGE, FAINT, TEXT, heading_font,
    pictures::{Nine, Pictures},
};

const fn nine(name: &'static str, margin: f32) -> Nine {
    Nine { name, margin }
}

const PANEL: Nine = nine("panel", 18.0);
const PANEL_EDGE: Nine = nine("panel_edge", 12.0);
const CHIP: Nine = nine("chip", 10.0);
const ALARM: Nine = nine("alarm", 11.0);
pub const LABEL: Nine = nine("label", 10.0);
pub const SLOT: Nine = nine("slot", 12.0);
pub const SLOT_HOVER: Nine = nine("slot_hover", 12.0);
pub const SLOT_READY: Nine = nine("slot_ready", 12.0);
pub const SLOT_LIT: Nine = nine("slot_lit", 12.0);
const BUTTON: Nine = nine("button", 12.0);
const BUTTON_HOVER: Nine = nine("button_hover", 12.0);
const BUTTON_DOWN: Nine = nine("button_down", 12.0);
pub const KEY: Nine = nine("key", 9.0);
const BAR: Nine = nine("bar", 5.0);
const BAR_FILL: Nine = nine("bar_fill", 3.0);

pub fn install(context: &Context) {
    Pictures::install(context);
}

/// White that leaves a picture as it is, or lets it fade.
pub fn faded(fade: f32) -> Color32 {
    Color32::WHITE.gamma_multiply(fade)
}

/// A piece of any size.
pub fn put(painter: &Painter, piece: Nine, rect: Rect, tint: Color32) {
    let context = painter.ctx();
    painter.add(Pictures::of(context).nine(context, piece, rect, tint));
}

pub fn picture(painter: &Painter, name: &str, rect: Rect, tint: Color32) {
    turned(painter, name, rect, 0.0, tint);
}

/// A picture that is turned clockwise around its middle.
pub fn turned(painter: &Painter, name: &str, rect: Rect, turn: f32, tint: Color32) {
    let context = painter.ctx();
    painter.add(Pictures::of(context).picture(context, name, rect, turn, tint));
}

/// The shapes of a board with a frame. `edge` colors it unless it is the usual `EDGE`.
pub fn slate(context: &Context, rect: Rect, edge: Color32) -> Shape {
    let pictures = Pictures::of(context);
    let mut shapes = Vec::with_capacity(3);
    // The brackets of the frame need some room.
    if rect.height() < 46.0 {
        shapes.push(pictures.nine(context, CHIP, rect, Color32::WHITE));
    } else {
        shapes.push(pictures.slate(rect.shrink(3.5)));
        shapes.push(pictures.nine(context, PANEL, rect, Color32::WHITE));
    }
    if edge != EDGE {
        shapes.push(pictures.nine(context, PANEL_EDGE, rect, edge));
    }
    Shape::Vec(shapes)
}

pub fn board(painter: &Painter, rect: Rect, edge: Color32) {
    painter.add(slate(painter.ctx(), rect, edge));
}

/// A red board for whatever is urgent.
pub fn alarm(painter: &Painter, rect: Rect) {
    put(painter, ALARM, rect, Color32::WHITE);
}

pub fn bar(painter: &Painter, rect: Rect, share: f32, color: Color32) {
    put(painter, BAR, rect.expand(1.0), Color32::WHITE);
    let mut filled = rect.shrink(1.0);
    filled.set_width(filled.width() * share.clamp(0.0, 1.0));
    if filled.width() >= 1.0 {
        // This piece has no shadow around it.
        put(painter, BAR_FILL, filled.shrink(1.5), color);
    }
}

/// A round gauge that empties clockwise. `radius` is that of the middle of its groove.
pub fn gauge(painter: &Painter, center: egui::Pos2, radius: f32, share: f32, color: Color32) {
    let size = 96.0 / 38.5 * radius;
    let rect = Rect::from_center_size(center, vec2(size, size));
    picture(painter, "gauge", rect, Color32::WHITE);
    painter.add(Pictures::of(painter.ctx()).sector("gauge_fill", rect, share, color));
}

/// Old paper around `rect`. The `page` decides which way round it lies.
pub fn paper(painter: &Painter, rect: Rect, page: usize) {
    let sides = [page % 2 == 1, page / 2 % 2 == 1];
    let sheet = rect.expand(18.0);
    painter.add(Pictures::of(painter.ctx()).paper(sheet, sides));
}

/// A button that lights up in gold. Returns whether it was clicked.
pub fn button(ui: &mut egui::Ui, text: &str, size: egui::Vec2) -> bool {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, text));
    let lit = ui.ctx().animate_bool_with_time(
        response.id,
        response.hovered() || response.has_focus(),
        0.12,
    );
    let painter = ui.painter();
    let fade = if enabled { 1.0 } else { 0.4 };
    if response.is_pointer_button_down_on() {
        put(painter, BUTTON_DOWN, rect, faded(fade));
    } else {
        put(painter, BUTTON, rect, faded(fade));
        if lit > 0.0 {
            put(painter, BUTTON_HOVER, rect, faded(fade * lit));
        }
    }
    let color = TEXT.lerp_to_gamma(ACCENT, lit).gamma_multiply(fade);
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text.to_uppercase(),
        heading_font(22.0),
        color,
    );
    response.clicked()
}

/// One of several values side by side. Returns whether it was clicked.
pub fn choice(ui: &mut egui::Ui, text: &str, size: f32, least: egui::Vec2, chosen: bool) -> bool {
    let font = egui::FontId::proportional(size);
    let words = (ui.painter()).layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER);
    let room = (words.size() + vec2(28.0, 12.0)).max(least);
    let (rect, response) = ui.allocate_exact_size(room, egui::Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, chosen, text));
    let near = response.hovered() || response.has_focus();
    let (piece, color) = match (chosen, near) {
        (true, _) => (SLOT_LIT, ACCENT),
        (false, true) => (SLOT_HOVER, TEXT),
        (false, false) => (SLOT, FAINT),
    };
    let fade = if enabled { 1.0 } else { 0.4 };
    put(ui.painter(), piece, rect, faded(fade));
    let at = rect.center() - words.size() / 2.0;
    ui.painter().galley(at, words, color.gamma_multiply(fade));
    response.clicked()
}

/// A box with a tick.
pub fn checkbox(ui: &mut egui::Ui, name: &str, on: &mut bool) {
    let (rect, response) = ui.allocate_exact_size(vec2(28.0, 28.0), egui::Sense::click());
    if response.clicked() {
        *on = !*on;
    }
    let (enabled, value) = (ui.is_enabled(), *on);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, value, name));
    let shape = if *on { "checkbox_on" } else { "checkbox" };
    picture(ui.painter(), shape, rect, Color32::WHITE);
    if response.hovered() || response.has_focus() {
        put(ui.painter(), PANEL_EDGE, rect, ACCENT.gamma_multiply(0.5));
    }
}
