//! The crafting book: what the player carries and how they are, and a page for everything that can
//! be made or built. The game goes on behind it, because crafting takes a tick.

use egui::{
    Align2, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, UiBuilder,
    pos2, vec2,
};
use sim::{
    Ailment, BuildingKind, GameState, Gear, Inventory, Recipe, ResourceKind, Station, ToolKind,
    config::{self, Cost},
};

use super::{
    Command, heading_font,
    icons::{self, Icon},
    skin, text,
};
use crate::book::{Chapter, Entry};
use crate::language::{say, tr};

/// What is written and drawn on the paper.
const INK: Color32 = Color32::from_rgb(52, 36, 24);
const PALE: Color32 = Color32::from_rgb(126, 100, 74);
const LINE: Color32 = Color32::from_rgb(158, 130, 98);
const GREEN: Color32 = Color32::from_rgb(38, 104, 46);
const RED: Color32 = Color32::from_rgb(162, 36, 24);
const LEATHER: Color32 = Color32::from_rgb(58, 34, 20);
const RIBBON: Color32 = Color32::from_rgb(104, 62, 34);

/// Height of the ribbons that stick out at the top.
const TAB: f32 = 46.0;

pub fn show(
    ui: &mut egui::Ui,
    state: &GameState,
    chapter: Chapter,
    chosen: Option<Entry>,
    commands: &mut Vec<Command>,
) {
    let screen = ui.max_rect();
    ui.painter()
        .rect_filled(screen, 0.0, Color32::from_black_alpha(130));
    let size = vec2((screen.width() - 60.0).min(1240.0), 760.0 + TAB);
    egui::Area::new(egui::Id::unique("book"))
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ui.ctx(), |ui| {
            let (whole, _) = ui.allocate_exact_size(size, Sense::hover());
            let cover = whole.with_min_y(whole.top() + TAB);
            tabs(ui, state, chapter, cover, commands);
            let painter = ui.painter();
            painter.rect_filled(cover, 10.0, LEATHER);
            let edge = Stroke::new(2.0, Color32::from_rgb(28, 16, 10));
            painter.rect_stroke(cover, 10.0, edge, StrokeKind::Inside);
            let pages = cover.shrink(16.0);
            let fold = pages.center().x;
            let left = pages.with_max_x(fold - 1.0);
            let right = pages.with_min_x(fold + 1.0);
            // The paper reaches past the rectangle that it is given.
            skin::paper(painter, left.shrink(16.0), chapter as usize);
            skin::paper(painter, right.shrink(16.0), chapter as usize + 1);
            crease(painter, pages, fold);
            let left = left.shrink2(vec2(34.0, 28.0));
            let right = right.shrink2(vec2(34.0, 28.0));
            if chapter == Chapter::Pack {
                character(ui, state, left);
                condition(ui, state, right);
            } else {
                contents(ui, state, chapter, chosen, left, commands);
                if let Some(entry) = chosen {
                    page(ui, state, entry, right, commands);
                }
            }
            let hint = pos2(cover.right() - 74.0, cover.bottom() - 9.0);
            let room = Rect::from_center_size(hint, vec2(140.0, 20.0));
            let response = ui.interact(room, ui.scope_id().with("close"), Sense::click());
            let lit = response.hovered();
            let color = if lit { super::ACCENT } else { super::FAINT };
            heading(
                ui,
                hint,
                Align2::CENTER_CENTER,
                tr("[B] CLOSE THE BOOK"),
                15.0,
                color,
            );
            if response.clicked() {
                commands.push(Command::ClosePanels);
            }
        });
}

/// The shade where the two pages meet.
fn crease(painter: &egui::Painter, pages: Rect, fold: f32) {
    let mut mesh = egui::Mesh::default();
    let dark = Color32::from_black_alpha(95);
    let none = Color32::TRANSPARENT;
    for (x, color) in [(-46.0, none), (0.0, dark), (46.0, none)] {
        mesh.colored_vertex(pos2(fold + x, pages.top()), color);
        mesh.colored_vertex(pos2(fold + x, pages.bottom()), color);
    }
    for i in [0, 2] {
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i + 2, i + 1, i + 3);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Ribbons of leather at the top, one for every part of the book.
fn tabs(
    ui: &mut egui::Ui,
    state: &GameState,
    open: Chapter,
    cover: Rect,
    commands: &mut Vec<Command>,
) {
    let wide = (cover.width() - 60.0) / Chapter::ALL.len() as f32;
    for (i, chapter) in Chapter::ALL.into_iter().enumerate() {
        let is_open = chapter == open;
        let top = cover.top() - if is_open { TAB } else { TAB - 9.0 };
        let left = cover.left() + 30.0 + wide * i as f32;
        let tab = Rect::from_min_max(
            pos2(left + 3.0, top),
            pos2(left + wide - 3.0, cover.top() + 8.0),
        );
        let response = ui.interact(tab, ui.scope_id().with(("tab", i)), Sense::click());
        let fill = match (is_open, response.hovered()) {
            (true, _) => LEATHER,
            (false, true) => RIBBON.lerp_to_gamma(Color32::WHITE, 0.12),
            (false, false) => RIBBON,
        };
        let round = CornerRadius {
            nw: 8,
            ne: 8,
            sw: 0,
            se: 0,
        };
        let painter = ui.painter();
        painter.rect_filled(tab, round, fill);
        let color = if is_open { super::ACCENT } else { super::TEXT };
        let at = pos2(tab.center().x, top + 20.0);
        let name = text::chapter(chapter);
        let written = painter.text(at, Align2::CENTER_CENTER, name, heading_font(18.0), color);
        // Something in there can be made right now.
        if chapter.entries().any(|entry| entry.is_ready(state).is_ok()) {
            let lamp = pos2(written.right() + 11.0, at.y);
            let lamp = Rect::from_center_size(lamp, vec2(12.0, 12.0));
            skin::picture(painter, "light", lamp, super::GOOD);
        }
        if response.clicked() {
            commands.push(Command::Turn(chapter));
        }
    }
}

fn heading(ui: &egui::Ui, at: Pos2, align: Align2, text: &str, size: f32, color: Color32) {
    ui.painter()
        .text(at, align, text, heading_font(size), color);
}

/// A child for widgets inside a part of the page.
fn inside(ui: &mut egui::Ui, rect: Rect, contents: impl FnOnce(&mut egui::Ui)) {
    ui.scope_builder(UiBuilder::new().max_rect(rect), contents);
}

fn icon_of(entry: Entry) -> Icon {
    match entry {
        Entry::Make(recipe) => Icon::of(recipe),
        Entry::Build(kind) => Icon::Building(kind),
    }
}

fn name_of(entry: Entry) -> String {
    match entry {
        Entry::Make(recipe) => text::recipe(recipe),
        Entry::Build(kind) => text::building(kind).to_string(),
    }
}

/// The left page: a line for everything in this part of the book.
fn contents(
    ui: &mut egui::Ui,
    state: &GameState,
    chapter: Chapter,
    chosen: Option<Entry>,
    rect: Rect,
    commands: &mut Vec<Command>,
) {
    let title = pos2(rect.left(), rect.top() + 14.0);
    let name = text::chapter(chapter);
    heading(ui, title, Align2::LEFT_CENTER, name, 30.0, INK);
    let line = rect.top() + 38.0;
    ui.painter().hline(rect.x_range(), line, (1.5, LINE));
    let ready = chapter
        .entries()
        .filter(|e| e.is_ready(state).is_ok())
        .count();
    let text = say!("{} of {} ready", ready, chapter.entries().count());
    let at = pos2(rect.right(), rect.top() + 18.0);
    let font = egui::FontId::proportional(17.0);
    let color = if ready > 0 { GREEN } else { PALE };
    ui.painter()
        .text(at, Align2::RIGHT_CENTER, text, font, color);
    let list = rect.with_min_y(line + 8.0);
    inside(ui, list, |ui| {
        egui::ScrollArea::vertical()
            .id_salt(chapter as usize)
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
                for entry in chapter.entries() {
                    row(ui, state, entry, chosen == Some(entry), commands);
                }
            });
    });
}

fn row(
    ui: &mut egui::Ui,
    state: &GameState,
    entry: Entry,
    chosen: bool,
    commands: &mut Vec<Command>,
) {
    let wide = ui.available_width() - 12.0;
    let (rect, response) = ui.allocate_exact_size(vec2(wide, 46.0), Sense::click());
    let painter = ui.painter();
    if chosen {
        painter.rect_filled(rect, 4.0, Color32::from_rgba_unmultiplied(120, 78, 30, 62));
    } else if response.hovered() {
        painter.rect_filled(rect, 4.0, Color32::from_rgba_unmultiplied(120, 78, 30, 30));
    }
    let ready = entry.is_ready(state).is_ok();
    let fade = if ready { 1.0 } else { 0.55 };
    let at = pos2(rect.left() + 26.0, rect.center().y);
    let slot = Rect::from_center_size(at, vec2(44.0, 44.0));
    let piece = if ready { skin::SLOT_READY } else { skin::SLOT };
    skin::put(painter, piece, slot, skin::faded(fade));
    icons::draw(painter, slot.shrink(5.0), icon_of(entry), fade);
    let at = pos2(rect.left() + 56.0, rect.center().y);
    let color = if ready { INK } else { PALE };
    let name = name_of(entry);
    painter.text(at, Align2::LEFT_CENTER, name, heading_font(19.0), color);
    // What it takes, the first thing at the left.
    let cost = entry.cost();
    let mut x = rect.right() - 12.0 - 54.0 * cost.len() as f32;
    for (kind, amount) in cost {
        let at = pos2(x + 12.0, rect.center().y);
        let picture = Rect::from_center_size(at, vec2(22.0, 22.0));
        icons::draw(painter, picture, Icon::Resource(*kind), 1.0);
        let enough = state.player.inventory.count(*kind) >= *amount;
        let color = if enough { GREEN } else { RED };
        let at = at + vec2(14.0, 0.0);
        let amount = amount.to_string();
        painter.text(at, Align2::LEFT_CENTER, amount, heading_font(17.0), color);
        x += 54.0;
    }
    if response.clicked() {
        commands.push(Command::Choose(entry));
    }
    // For quick hands.
    if response.double_clicked() {
        match entry {
            Entry::Make(recipe) if ready => commands.push(Command::Craft(recipe)),
            Entry::Make(_) => {}
            Entry::Build(kind) => commands.push(Command::Place(kind)),
        }
    }
}

/// The right page: a sketch, what it is for, what it takes and what is still missing.
fn page(
    ui: &mut egui::Ui,
    state: &GameState,
    entry: Entry,
    rect: Rect,
    commands: &mut Vec<Command>,
) {
    let mut name = name_of(entry).to_uppercase();
    let (purpose, amount) = match entry {
        Entry::Make(recipe) => {
            let amount = recipe.spec().map_or(1, |spec| spec.amount);
            (text::purpose(recipe), amount)
        }
        Entry::Build(kind) => (text::building_purpose(kind), 1),
    };
    if amount > 1 {
        name += &format!(" ×{amount}");
    }
    let at = pos2(rect.center().x, rect.top() + 14.0);
    heading(ui, at, Align2::CENTER_CENTER, &name, 30.0, INK);
    ui.painter()
        .hline(rect.x_range(), rect.top() + 38.0, (1.5, LINE));
    sketch(ui.painter(), entry, rect);
    let below = rect.with_min_y(rect.top() + 312.0);
    inside(ui, below, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(purpose).size(19.0).color(INK));
        });
        ui.add_space(6.0);
        materials(ui, &state.player.inventory, entry.cost());
        workplace(ui, state, entry);
        status(ui, state, entry);
    });
    let foot = rect.with_min_y(rect.bottom() - 52.0);
    inside(ui, foot, |ui| {
        ui.horizontal(|ui| match entry {
            Entry::Make(recipe) => make_buttons(ui, state, recipe, commands),
            Entry::Build(kind) => {
                let known = state.has_part(kind.spec().part).is_ok();
                ui.add_enabled_ui(known, |ui| {
                    if skin::button(ui, tr("Place it"), vec2(220.0, 48.0)) {
                        commands.push(Command::Place(kind));
                    }
                });
                ui.add_space(8.0);
                let words = tr("Mark it out first, then bring the materials to it");
                ui.label(RichText::new(words).size(16.0).color(PALE));
            }
        });
    });
}

/// The thing itself in a hand-drawn frame.
fn sketch(painter: &egui::Painter, entry: Entry, rect: Rect) {
    let frame = Rect::from_center_size(
        pos2(rect.center().x, rect.top() + 178.0),
        vec2(rect.width() - 30.0, 246.0),
    );
    painter.rect_filled(
        frame,
        3.0,
        Color32::from_rgba_unmultiplied(255, 246, 220, 60),
    );
    // Two lines that do not quite meet, as if drawn by hand.
    for (i, by) in [0.0, 5.0].into_iter().enumerate() {
        let edge = frame.shrink(by);
        let shift = if i == 0 { 1.5 } else { -1.0 };
        let corners = [
            edge.left_top() + vec2(-3.0, shift),
            edge.right_top() + vec2(4.0, -shift),
            edge.right_bottom() + vec2(-shift, 3.0),
            edge.left_bottom() + vec2(shift, -2.0),
        ];
        for j in 0..4 {
            painter.line_segment([corners[j], corners[(j + 1) % 4]], (1.2, LINE));
        }
    }
    let picture = Rect::from_center_size(frame.center(), vec2(212.0, 212.0));
    icons::draw(painter, picture, icon_of(entry), 1.0);
    if let Entry::Build(kind) = entry {
        // As a carpenter would note it down.
        let half = kind.half();
        let size = say!(
            "{} × {} m, {} m high",
            format_args!("{:.1}", half.x * 2.0),
            format_args!("{:.1}", half.y * 2.0),
            format_args!("{:.1}", kind.tall())
        );
        let at = frame.right_bottom() - vec2(12.0, 14.0);
        let font = egui::FontId::proportional(15.0);
        painter.text(at, Align2::RIGHT_CENTER, size, font, PALE);
    }
}

/// One line for every material: what is there of what is needed.
fn materials(ui: &mut egui::Ui, inventory: &Inventory, cost: Cost) {
    for (kind, amount) in cost {
        let owned = inventory.count(*kind);
        let enough = owned >= *amount;
        let color = if enough { GREEN } else { RED };
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 27.0), Sense::hover());
        let painter = ui.painter();
        let at = rect.left_center() + vec2(18.0, 0.0);
        let picture = Rect::from_center_size(at, vec2(27.0, 27.0));
        icons::draw(painter, picture, Icon::Resource(*kind), 1.0);
        let at = at + vec2(24.0, 0.0);
        let name = text::resource(*kind);
        painter.text(at, Align2::LEFT_CENTER, name, heading_font(19.0), INK);
        let bar = Rect::from_center_size(
            pos2(rect.left() + 280.0, rect.center().y),
            vec2(170.0, 10.0),
        );
        painter.rect_filled(bar, 3.0, Color32::from_rgba_unmultiplied(80, 54, 30, 60));
        let share = (owned as f32 / *amount as f32).min(1.0);
        let filled = bar.with_max_x(bar.left() + bar.width() * share);
        painter.rect_filled(filled, 3.0, color);
        let at = rect.right_center() - vec2(12.0, 0.0);
        let words = format!("{owned} / {amount}");
        painter.text(at, Align2::RIGHT_CENTER, words, heading_font(19.0), color);
    }
}

/// Where it has to be made, and whether that is close.
fn workplace(ui: &mut egui::Ui, state: &GameState, entry: Entry) {
    let Some(station) = entry.station() else {
        return;
    };
    let range = match entry {
        Entry::Make(_) => config::STATION_RANGE,
        Entry::Build(_) => config::BUILD_STATION_RANGE,
    };
    let here = state.has_station(station, range);
    let (mark, color) = if here {
        (tr("close by"), GREEN)
    } else {
        (tr("not here"), RED)
    };
    ui.horizontal(|ui| {
        let icon = match station {
            Station::Campfire => Icon::Building(BuildingKind::Campfire),
            Station::Bench => Icon::Building(BuildingKind::Bench),
            Station::Forge => Icon::Building(BuildingKind::Forge),
            Station::CartographyTable => Icon::Building(BuildingKind::CartographyTable),
            Station::Slipway => Icon::Ship,
        };
        ui.add_space(4.0);
        let (rect, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
        icons::draw(ui.painter(), rect, icon, 1.0);
        let words = format!("{}:", text::station(station));
        ui.label(RichText::new(words).size(18.0).color(INK));
        ui.label(RichText::new(mark).size(18.0).color(color));
    });
}

fn status(ui: &mut egui::Ui, state: &GameState, entry: Entry) {
    let (words, color) = match (entry.is_ready(state), entry) {
        (Ok(()), Entry::Make(_)) => (tr("You can make this now"), GREEN),
        (Ok(()), Entry::Build(_)) => (tr("You carry everything for this"), GREEN),
        (Err(reason), _) => (text::rejection(reason), RED),
    };
    ui.label(RichText::new(words).size(18.0).color(color));
}

fn make_buttons(ui: &mut egui::Ui, state: &GameState, recipe: Recipe, commands: &mut Vec<Command>) {
    ui.add_enabled_ui(state.can_craft(recipe).is_ok(), |ui| {
        if skin::button(ui, tr("Craft"), vec2(220.0, 48.0)) {
            commands.push(Command::Craft(recipe));
        }
    });
    let mend = match recipe {
        Recipe::Tool(tool, _) => worn_tool(state, tool),
        Recipe::Material(_)
        | Recipe::Smelt
        | Recipe::Supply(_)
        | Recipe::Gear(_)
        | Recipe::Upgrade(_) => None,
    };
    if let Some((tool, condition, price)) = mend {
        ui.add_enabled_ui(state.can_mend(tool).is_ok(), |ui| {
            let words = say!("Mend ({}%)", format_args!("{:.0}", condition * 100.0));
            if skin::button(ui, &words, vec2(180.0, 48.0)) {
                commands.push(Command::Mend(tool));
            }
        });
        for (kind, amount) in price {
            let owned = state.player.inventory.count(*kind);
            let color = if owned >= *amount { GREEN } else { RED };
            let (rect, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
            icons::draw(ui.painter(), rect, Icon::Resource(*kind), 1.0);
            let words = format!("{owned}/{amount}");
            ui.label(RichText::new(words).size(16.0).color(color));
        }
    }
}

/// The player's own tool of this kind if it can be mended, how good it still is, and what that
/// costs.
fn worn_tool(state: &GameState, tool: ToolKind) -> Option<(ToolKind, f32, Cost)> {
    let inventory = &state.player.inventory;
    let condition = inventory.condition(tool)?;
    let tier = inventory.tools.get(&tool)?;
    (condition < 1.0 && !tool.is_light()).then(|| (tool, condition, sim::mend_cost(*tier)))
}

/// The body with the gear at its sides, and everything the player carries below.
fn character(ui: &mut egui::Ui, state: &GameState, rect: Rect) {
    const SIDE: f32 = 58.0;
    let inventory = &state.player.inventory;
    let title = pos2(rect.center().x, rect.top() + 22.0);
    heading(ui, title, Align2::CENTER_CENTER, tr("CHARACTER"), 19.0, INK);
    let middle = pos2(rect.center().x, rect.top() + 142.0);
    body(ui.painter(), middle, 196.0);
    let worn = [
        Gear::WarmCoat,
        Gear::WaterBag,
        Gear::ClimbingRope,
        Gear::Compass,
        Gear::Chart,
        Gear::Crowbar,
    ];
    for (i, gear) in worn.into_iter().enumerate() {
        let x = if i < 3 {
            rect.left() + 18.0 + SIDE / 2.0
        } else {
            rect.right() - 18.0 - SIDE / 2.0
        };
        let at = pos2(x, rect.top() + 74.0 + (i % 3) as f32 * (SIDE + 9.0));
        let slot = Rect::from_center_size(at, vec2(SIDE, SIDE));
        let owned = inventory.gear.contains(&gear);
        let piece = if owned { skin::SLOT_LIT } else { skin::SLOT };
        let painter = ui.painter();
        skin::put(painter, piece, slot, Color32::WHITE);
        let fade = if owned { 1.0 } else { 0.18 };
        icons::draw(painter, slot.shrink(7.0), Icon::Gear(gear), fade);
        let response = ui.interact(slot, ui.scope_id().with(("gear", i)), Sense::hover());
        let name = text::gear(gear);
        response.on_hover_text(if owned {
            name.to_string()
        } else {
            say!("{} (not made yet)", name)
        });
    }
    let line = rect.top() + 258.0;
    let across = rect.shrink(14.0).x_range();
    ui.painter().hline(across, line, (1.0, LINE));
    let below = Rect::from_min_max(pos2(rect.left() + 14.0, line + 12.0), rect.max)
        .with_max_x(rect.right() - 8.0)
        .with_max_y(rect.bottom() - 10.0);
    inside(ui, below, |ui| {
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| belongings(ui, inventory));
    });
}

fn belongings(ui: &mut egui::Ui, inventory: &Inventory) {
    /// So that there is always a grid to look at.
    const LEAST: usize = 20;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        let mut count = 0;
        let resources = (ResourceKind::ALL.into_iter()).map(|kind| {
            let amount = inventory.count(kind);
            (Icon::Resource(kind), text::resource(kind), amount)
        });
        let supplies = (inventory.supplies.iter())
            .map(|(kind, amount)| (Icon::Supply(*kind), text::supply(*kind), *amount));
        for (icon, name, amount) in resources.chain(supplies) {
            if amount > 0 {
                item(ui, icon, name, &amount.to_string());
                count += 1;
            }
        }
        for (tool, tier) in &inventory.tools {
            let share = inventory.condition(*tool).unwrap_or(1.0) * 100.0;
            let name = text::tiered(*tool, *tier);
            item(ui, Icon::Tool(*tool, *tier), &name, &format!("{share:.0}%"));
            count += 1;
        }
        let whole = count.max(LEAST).next_multiple_of(4);
        for _ in count..whole {
            let (rect, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
            skin::put(ui.painter(), skin::SLOT, rect, skin::faded(0.5));
        }
    });
}

fn item(ui: &mut egui::Ui, icon: Icon, name: &str, amount: &str) {
    let (rect, response) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
    let piece = if response.hovered() {
        skin::SLOT_HOVER
    } else {
        skin::SLOT
    };
    let painter = ui.painter();
    skin::put(painter, piece, rect, Color32::WHITE);
    let middle = rect.center() - vec2(0.0, 5.0);
    let picture = Rect::from_center_size(middle, vec2(46.0, 46.0));
    icons::draw(painter, picture, icon, 1.0);
    let at = rect.right_bottom() - vec2(5.0, 10.0);
    let font = heading_font(16.0);
    let shade = Color32::from_black_alpha(220);
    painter.text(
        at + vec2(1.0, 1.4),
        Align2::RIGHT_CENTER,
        amount,
        font.clone(),
        shade,
    );
    painter.text(at, Align2::RIGHT_CENTER, amount, font, super::TEXT);
    response.on_hover_text(name);
}

/// Where it hurts, and what helps.
fn condition(ui: &mut egui::Ui, state: &GameState, rect: Rect) {
    let player = &state.player;
    let vitals = &player.vitals;
    let ailing = |ailment| vitals.ailments.contains_key(&ailment);
    let title = pos2(rect.center().x, rect.top() + 22.0);
    let name = tr("STATUS & INJURIES");
    heading(ui, title, Align2::CENTER_CENTER, name, 19.0, INK);
    let middle = pos2(rect.center().x, rect.top() + 182.0);
    let tall = 276.0;
    let painter = ui.painter();
    body(painter, middle, tall);
    let wound = |x: f32, y: f32, size: f32, color: Color32| {
        let at = middle + vec2(x, y) * tall;
        let rect = Rect::from_center_size(at, vec2(size, size) * 2.6);
        skin::picture(painter, "wound", rect, color);
    };
    let red = Color32::from_rgb(232, 44, 40);
    let hp = player.hp / config::PLAYER_MAX_HP;
    if hp < 0.8 {
        wound(0.05, -0.24, 15.0, red);
    }
    if hp < 0.5 {
        wound(-0.17, -0.02, 11.0, red);
    }
    if hp < 0.3 {
        wound(-0.03, -0.10, 17.0, red);
    }
    if ailing(Ailment::Bleeding) {
        wound(0.065, 0.24, 14.0, red);
        wound(0.07, 0.33, 9.0, red);
    }
    if ailing(Ailment::Poisoned) {
        wound(-0.06, 0.12, 15.0, Color32::from_rgb(96, 200, 60));
    }
    let mut lines: Vec<(Icon, String, &str, Color32)> = Vec::new();
    let share = |value: f32| value / config::VITAL_MAX * 100.0;
    let color = |value: f32| if value < 45.0 { RED } else { INK };
    let health = hp * 100.0;
    let advice = if health < 45.0 {
        tr("Apply a bandage")
    } else {
        ""
    };
    let line = say!("Health: {}%", format_args!("{:.0}", health));
    lines.push((Icon::Heart, line, advice, color(health)));
    if ailing(Ailment::Bleeding) {
        let line = tr("Bleeding (leg)").into();
        lines.push((Icon::Bleeding, line, tr("Apply a bandage"), RED));
    }
    if ailing(Ailment::Poisoned) {
        let line = tr("Poisoned").into();
        lines.push((Icon::Poison, line, tr("Drink an antidote"), RED));
    }
    let warmth = share(vitals.warmth);
    if warmth < 45.0 {
        let line = tr("Hypothermia risk").into();
        lines.push((Icon::Cold, line, tr("Find a fire"), RED));
    } else {
        let line = say!("Warmth: {}%", format_args!("{:.0}", warmth));
        lines.push((Icon::Warmth, line, "", INK));
    }
    for (icon, name, value, advice) in [
        (
            Icon::Thirst,
            tr("Water"),
            vitals.thirst,
            tr("Drink something"),
        ),
        (Icon::Hunger, tr("Food"), vitals.hunger, tr("Eat something")),
        (
            Icon::Mind,
            tr("Sanity"),
            vitals.sanity,
            tr("Stay in the light"),
        ),
    ] {
        let value = share(value);
        let advice = if value < 45.0 { advice } else { "" };
        let line = format!("{name}: {value:.0}%");
        lines.push((icon, line, advice, color(value)));
    }
    // Room for all of them at once.
    let step = (rect.height() - 350.0) / 7.0;
    for (i, (icon, line, advice, color)) in lines.into_iter().enumerate() {
        let at = pos2(rect.left() + 34.0, rect.top() + 356.0 + step * i as f32);
        let picture = Rect::from_center_size(at, vec2(26.0, 26.0));
        icons::draw(painter, picture, icon, 1.0);
        let up = if advice.is_empty() { 0.0 } else { 8.0 };
        let at = at + vec2(24.0, -up);
        let font = egui::FontId::proportional(18.0);
        painter.text(at, Align2::LEFT_CENTER, line, font, color);
        let font = egui::FontId::proportional(14.0);
        let at = at + vec2(0.0, 18.0);
        painter.text(at, Align2::LEFT_CENTER, advice, font, PALE);
    }
}

/// A standing figure, `tall` points high, around `middle`.
fn body(painter: &egui::Painter, middle: Pos2, tall: f32) {
    // The picture has a little room around the figure.
    let size = vec2(1.02 * 288.0 / 560.0, 1.02) * tall;
    let rect = Rect::from_center_size(middle, size);
    skin::picture(painter, "body", rect, Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_says_what_its_thing_is_for() {
        for entry in Chapter::ALL.into_iter().flat_map(Chapter::entries) {
            let purpose = match entry {
                Entry::Make(recipe) => text::purpose(recipe),
                Entry::Build(kind) => text::building_purpose(kind),
            };
            assert!(
                purpose.len() > 10 && !name_of(entry).is_empty(),
                "{entry:?}"
            );
            assert!(!entry.cost().is_empty(), "{entry:?}");
        }
    }
}
