//! The inventory window: what the player wears and carries, what every station makes, and how the
//! player is. The game goes on behind it, because crafting takes a tick.

use egui::{Align2, Color32, Pos2, Rect, RichText, Sense, UiBuilder, pos2, vec2};
use sim::{
    Ailment, GameState, Gear, Inventory, Recipe, ResourceKind, Station, ToolKind,
    config::{self, Cost},
};

use super::{
    ACCENT, BAD, Command, EDGE, FAINT, GOOD, TEXT, heading_font,
    icons::{self, Icon},
    skin, text,
};

pub fn show(
    ui: &mut egui::Ui,
    state: &GameState,
    station: Station,
    chosen: Option<Recipe>,
    commands: &mut Vec<Command>,
) {
    let screen = ui.max_rect();
    ui.painter()
        .rect_filled(screen, 0.0, Color32::from_black_alpha(120));
    let size = vec2((screen.width() - 40.0).min(1280.0), 720.0);
    egui::Area::new(egui::Id::unique("crafting"))
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            skin::board(ui.painter(), rect, EDGE);
            close_button(ui, rect, commands);
            let inside =
                Rect::from_min_max(rect.min + vec2(18.0, 52.0), rect.max - vec2(18.0, 18.0));
            let at = pos2(rect.left() + 22.0, rect.top() + 27.0);
            heading(
                ui,
                at,
                Align2::LEFT_CENTER,
                "INVENTORY & CRAFTING",
                24.0,
                TEXT,
            );
            let left = inside.with_max_x(inside.left() + 312.0);
            let right = inside.with_min_x(inside.right() - 284.0);
            let middle = inside
                .with_min_x(left.right() + 12.0)
                .with_max_x(right.left() - 12.0);
            for column in [left, middle, right] {
                skin::board(ui.painter(), column, EDGE);
            }
            character(ui, state, left);
            workshop(ui, state, station, chosen, middle, commands);
            condition(ui, state, right);
        });
}

fn heading(ui: &egui::Ui, at: Pos2, align: Align2, text: &str, size: f32, color: Color32) {
    ui.painter()
        .text(at, align, text, heading_font(size), color);
}

fn close_button(ui: &mut egui::Ui, rect: Rect, commands: &mut Vec<Command>) {
    let at = pos2(rect.right() - 30.0, rect.top() + 27.0);
    let square = Rect::from_center_size(at, vec2(32.0, 32.0));
    let response = ui.interact(square, ui.scope_id().with("close"), Sense::click());
    let color = if response.hovered() { ACCENT } else { TEXT };
    let picture = Rect::from_center_size(at, vec2(24.0, 24.0));
    skin::picture(ui.painter(), "close", picture, color);
    let hint = at - vec2(26.0, 0.0);
    heading(ui, hint, Align2::RIGHT_CENTER, "[I] CLOSE", 16.0, FAINT);
    if response.clicked() {
        commands.push(Command::ClosePanels);
    }
}

/// A child for widgets inside a part of the window.
fn inside(ui: &mut egui::Ui, rect: Rect, contents: impl FnOnce(&mut egui::Ui)) {
    ui.scope_builder(UiBuilder::new().max_rect(rect), contents);
}

/// The body with the gear at its sides, and everything the player carries below.
fn character(ui: &mut egui::Ui, state: &GameState, rect: Rect) {
    const SIDE: f32 = 58.0;
    let inventory = &state.player.inventory;
    let title = pos2(rect.center().x, rect.top() + 22.0);
    heading(ui, title, Align2::CENTER_CENTER, "CHARACTER", 19.0, ACCENT);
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
            format!("{name} (not made yet)")
        });
    }
    let line = rect.top() + 258.0;
    let across = rect.shrink(14.0).x_range();
    ui.painter().hline(across, line, (1.0, EDGE));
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
    painter.text(at, Align2::RIGHT_CENTER, amount, font, TEXT);
    response.on_hover_text(name);
}

/// Tabs with a line under the open one, cards, and the details of the chosen one.
fn workshop(
    ui: &mut egui::Ui,
    state: &GameState,
    station: Station,
    chosen: Option<Recipe>,
    rect: Rect,
    commands: &mut Vec<Command>,
) {
    let tabs = rect.with_max_y(rect.top() + 48.0);
    let wide = tabs.width() / Station::ALL.len() as f32;
    for (i, other) in Station::ALL.into_iter().enumerate() {
        let corner = tabs.min + vec2(wide * i as f32, 0.0);
        let tab = Rect::from_min_size(corner, vec2(wide, 48.0));
        let response = ui.interact(tab, ui.scope_id().with(("tab", i)), Sense::click());
        let here = state.has_station(other, config::STATION_RANGE);
        let color = match (other == station, response.hovered()) {
            (true, _) => ACCENT,
            (false, true) => TEXT,
            (false, false) => FAINT,
        };
        let painter = ui.painter();
        let name = text::station(other);
        let font = heading_font(17.0);
        let words = painter.layout(name.into(), font, color, wide - 26.0);
        let at = tab.center() - words.size() / 2.0 + vec2(6.0, 0.0);
        let dot = pos2(at.x - 9.0, tab.center().y);
        painter.galley(at, words, color);
        // Which of them can be used from here.
        let light = if here { GOOD } else { EDGE };
        let lamp = Rect::from_center_size(dot, vec2(12.0, 12.0));
        skin::picture(painter, "light", lamp, light);
        if other == station {
            let line = tab.shrink2(vec2(8.0, 0.0)).x_range();
            painter.hline(line, tab.bottom() - 2.0, (3.0, ACCENT));
        }
        if response.clicked() {
            commands.push(Command::ShowStation(other));
        }
    }
    ui.painter()
        .hline(rect.x_range(), tabs.bottom(), (1.0, EDGE));

    let foot = rect.bottom() - 178.0;
    let cards = Rect::from_min_max(
        pos2(rect.left() + 14.0, tabs.bottom() + 14.0),
        pos2(rect.right() - 6.0, foot - 8.0),
    );
    inside(ui, cards, |ui| {
        egui::ScrollArea::vertical()
            .id_salt(station)
            .auto_shrink(false)
            .show(ui, |ui| {
                let wide = (cards.width() - 28.0) / 2.0;
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
                    let offered = |recipe: &Recipe| {
                        (recipe.spec()).is_some_and(|spec| spec.station == station)
                    };
                    for recipe in Recipe::ALL.into_iter().filter(offered) {
                        card(ui, state, recipe, chosen == Some(recipe), wide, commands);
                    }
                });
            });
    });
    ui.painter()
        .hline(rect.shrink(14.0).x_range(), foot, (1.0, EDGE));
    let details_at = Rect::from_min_max(pos2(rect.left() + 18.0, foot + 10.0), rect.max)
        .with_max_x(rect.right() - 18.0);
    if let Some(recipe) = chosen {
        inside(ui, details_at, |ui| details(ui, state, recipe, commands));
    }
}

fn card(
    ui: &mut egui::Ui,
    state: &GameState,
    recipe: Recipe,
    chosen: bool,
    wide: f32,
    commands: &mut Vec<Command>,
) {
    let Some(spec) = recipe.spec() else {
        return;
    };
    let (rect, response) = ui.allocate_exact_size(vec2(wide, 106.0), Sense::click());
    let ready = state.can_craft(recipe).is_ok();
    let piece = match (chosen, response.hovered(), ready) {
        (true, _, _) => skin::SLOT_LIT,
        (false, true, _) => skin::SLOT_HOVER,
        (false, false, true) => skin::SLOT_READY,
        (false, false, false) => skin::SLOT,
    };
    let painter = ui.painter();
    skin::put(painter, piece, rect, Color32::WHITE);
    let fade = if ready { 1.0 } else { 0.6 };
    let at = pos2(rect.left() + 40.0, rect.center().y);
    let picture = Rect::from_center_size(at, vec2(64.0, 64.0));
    icons::draw(painter, picture, Icon::of(recipe), fade);
    let mut name = text::recipe(recipe).to_uppercase();
    if spec.amount > 1 {
        name += &format!(" ×{}", spec.amount);
    }
    let left = rect.left() + 80.0;
    let room = rect.right() - left - 10.0;
    let color = TEXT.gamma_multiply(fade);
    let long = painter.layout_no_wrap(name.clone(), heading_font(18.0), color);
    let size = (18.0 * room / long.size().x.max(1.0)).min(18.0);
    let at = pos2(left, rect.top() + 20.0);
    painter.text(at, Align2::LEFT_CENTER, name, heading_font(size), color);
    // Up to three lines, and two columns for the few that need more.
    for (i, (kind, amount)) in spec.cost.iter().enumerate() {
        let column = (i / 3) as f32 * room / 2.0;
        let at = pos2(
            left + 9.0 + column,
            rect.top() + 44.0 + 21.0 * (i % 3) as f32,
        );
        let picture = Rect::from_center_size(at, vec2(18.0, 18.0));
        icons::draw(painter, picture, Icon::Resource(*kind), 1.0);
        let enough = state.player.inventory.count(*kind) >= *amount;
        let color = if enough { TEXT } else { FAINT };
        let words = format!("{amount}x {}", text::resource(*kind));
        let at = at + vec2(15.0, 0.0);
        let font = egui::FontId::proportional(15.0);
        painter.text(at, Align2::LEFT_CENTER, words, font, color);
    }
    if response.clicked() {
        commands.push(Command::Choose(recipe));
    }
    // For quick hands.
    if response.double_clicked() && ready {
        commands.push(Command::Craft(recipe));
    }
}

fn details(ui: &mut egui::Ui, state: &GameState, recipe: Recipe, commands: &mut Vec<Command>) {
    let Some(spec) = recipe.spec() else {
        return;
    };
    ui.spacing_mut().item_spacing.y = 6.0;
    ui.label(RichText::new(text::purpose(recipe)).size(17.0).color(TEXT));
    cost(ui, &state.player.inventory, spec.cost);
    let possible = state.can_craft(recipe);
    let mend = match recipe {
        Recipe::Tool(tool, _) => worn_tool(state, tool),
        _ => None,
    };
    if let Err(reason) = possible {
        ui.label(RichText::new(text::rejection(reason)).size(16.0).color(BAD));
    } else {
        ui.add_space(6.0);
    }
    ui.horizontal(|ui| {
        ui.add_enabled_ui(possible.is_ok(), |ui| {
            if skin::button(ui, "Craft", vec2(200.0, 44.0)) {
                commands.push(Command::Craft(recipe));
            }
        });
        if let Some((tool, condition, price)) = mend {
            ui.add_enabled_ui(state.can_mend(tool).is_ok(), |ui| {
                let words = format!("Mend ({:.0}%)", condition * 100.0);
                if skin::button(ui, &words, vec2(180.0, 44.0)) {
                    commands.push(Command::Mend(tool));
                }
            });
            cost(ui, &state.player.inventory, price);
        }
    });
}

/// The player's own tool of this kind if it can be mended, how good it still is, and what that
/// costs.
fn worn_tool(state: &GameState, tool: ToolKind) -> Option<(ToolKind, f32, Cost)> {
    let inventory = &state.player.inventory;
    let condition = inventory.condition(tool)?;
    let tier = inventory.tools.get(&tool)?;
    (condition < 1.0 && !tool.is_light()).then(|| (tool, condition, sim::mend_cost(*tier)))
}

/// Lists what something costs, with the missing resources in red.
fn cost(ui: &mut egui::Ui, inventory: &Inventory, cost: Cost) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        for (kind, amount) in cost {
            let owned = inventory.count(*kind);
            let color = if owned >= *amount { FAINT } else { BAD };
            let (rect, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
            icons::draw(ui.painter(), rect, Icon::Resource(*kind), 1.0);
            let text = format!("{owned}/{amount}");
            ui.label(RichText::new(text).size(16.0).color(color));
            ui.add_space(6.0);
        }
    });
}

/// Where it hurts, and what helps.
fn condition(ui: &mut egui::Ui, state: &GameState, rect: Rect) {
    let player = &state.player;
    let vitals = &player.vitals;
    let ailing = |ailment| vitals.ailments.contains_key(&ailment);
    let title = pos2(rect.center().x, rect.top() + 22.0);
    let name = "STATUS & INJURIES";
    heading(ui, title, Align2::CENTER_CENTER, name, 19.0, ACCENT);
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
    let color = |value: f32| if value < 45.0 { BAD } else { TEXT };
    let health = hp * 100.0;
    let advice = if health < 45.0 { "Apply a bandage" } else { "" };
    let line = format!("Health: {health:.0}%");
    lines.push((Icon::Heart, line, advice, color(health)));
    if ailing(Ailment::Bleeding) {
        let line = "Bleeding (leg)".into();
        lines.push((Icon::Bleeding, line, "Apply a bandage", BAD));
    }
    if ailing(Ailment::Poisoned) {
        let line = "Poisoned".into();
        lines.push((Icon::Poison, line, "Drink an antidote", BAD));
    }
    let warmth = share(vitals.warmth);
    if warmth < 45.0 {
        let line = "Hypothermia risk".into();
        lines.push((Icon::Cold, line, "Find a fire", BAD));
    } else {
        let line = format!("Warmth: {warmth:.0}%");
        lines.push((Icon::Warmth, line, "", TEXT));
    }
    for (icon, name, value, advice) in [
        (Icon::Thirst, "Water", vitals.thirst, "Drink something"),
        (Icon::Hunger, "Food", vitals.hunger, "Eat something"),
        (Icon::Mind, "Sanity", vitals.sanity, "Stay in the light"),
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
        painter.text(at, Align2::LEFT_CENTER, advice, font, FAINT);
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
    use sim::SupplyKind;

    #[test]
    fn every_supply_can_be_made_or_has_a_name() {
        for recipe in Recipe::ALL {
            if let Recipe::Supply(kind) = recipe {
                assert!(!text::supply(kind).is_empty());
            }
            assert!(text::purpose(recipe).len() > 5);
        }
        assert!(Recipe::ALL.contains(&Recipe::Supply(SupplyKind::Marker)));
    }
}
