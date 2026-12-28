//! The crafting panel: what every station makes, and what the player carries. The game goes on
//! behind it, because crafting takes a tick, and the chosen thing floats over its station.

use egui::{Color32, RichText, Sense, Stroke, StrokeKind, vec2};
use sim::{
    GameState, Inventory, Recipe, ResourceKind, Station, SupplyKind,
    config::{self, Cost},
};

use super::{
    ACCENT, BAD, Command, FAINT, GOOD, Lang, TEXT,
    icons::{self, Icon},
    panel, title, wide_button,
};

pub fn show(
    ui: &mut egui::Ui,
    lang: Lang,
    state: &GameState,
    station: Station,
    chosen: Option<Recipe>,
    commands: &mut Vec<Command>,
) {
    egui::Area::new(egui::Id::unique("crafting"))
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, -10.0))
        .show(ui.ctx(), |ui| {
            panel().show(ui, |ui| {
                ui.set_width(980.0);
                title(ui, lang.pick("คราฟต์และสัมภาระ", "Crafting and inventory"));
                stations(ui, lang, state, station, commands);
                ui.add_space(4.0);
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(600.0);
                        ui.set_min_height(330.0);
                        recipes(ui, state, station, chosen, commands);
                    });
                    ui.vertical(|ui| {
                        ui.set_width(360.0);
                        if let Some(recipe) = chosen {
                            details(ui, lang, state, recipe, commands);
                        } else {
                            let hint =
                                lang.pick("เลือกของที่จะทำทางซ้าย", "Choose something on the left");
                            ui.label(RichText::new(hint).color(FAINT));
                        }
                    });
                });
                ui.separator();
                belongings(ui, lang, state);
                if wide_button(ui, lang.pick("ปิด (I / Tab)", "Close (I / Tab)")) {
                    commands.push(Command::CloseCrafting);
                }
            });
        });
}

/// One tab per station. A dot tells which of them can be used from here.
fn stations(
    ui: &mut egui::Ui,
    lang: Lang,
    state: &GameState,
    current: Station,
    commands: &mut Vec<Command>,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for station in Station::ALL {
            let here = state.has_station(station, config::STATION_RANGE);
            let name = RichText::new(lang.station(station)).size(18.0);
            let name = name.color(if here { GOOD } else { FAINT });
            let button = egui::Button::selectable(station == current, name);
            if ui.add(button.frame_when_inactive(true)).clicked() {
                commands.push(Command::ShowStation(station));
            }
        }
    });
}

fn made_at(recipe: Recipe) -> Option<Station> {
    recipe.spec().map(|spec| spec.station)
}

fn recipes(
    ui: &mut egui::Ui,
    state: &GameState,
    station: Station,
    chosen: Option<Recipe>,
    commands: &mut Vec<Command>,
) {
    const SIDE: f32 = 88.0;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
        let offered = |recipe: &Recipe| made_at(*recipe) == Some(station);
        for recipe in Recipe::ALL.into_iter().filter(offered) {
            let (rect, response) = ui.allocate_exact_size(vec2(SIDE, SIDE), Sense::click());
            let ready = state.can_craft(recipe).is_ok();
            let back = if response.hovered() {
                Color32::from_rgb(58, 50, 38)
            } else {
                Color32::from_rgb(34, 32, 28)
            };
            let edge = if chosen == Some(recipe) {
                Stroke::new(3.0, ACCENT)
            } else if ready {
                Stroke::new(2.0, GOOD)
            } else {
                Stroke::new(1.0, Color32::from_gray(80))
            };
            let painter = ui.painter();
            painter.rect(rect, 8.0, back, edge, StrokeKind::Inside);
            let fade = if ready { 1.0 } else { 0.55 };
            icons::draw(painter, rect.shrink(14.0), Icon::of(recipe), fade);
            if let Recipe::Tool(tool, tier) = recipe
                && !tool.is_light()
            {
                // One dot per tier.
                for i in 0..=tier as u32 {
                    let at = rect.left_bottom() + vec2(12.0 + 10.0 * i as f32, -11.0);
                    painter.circle_filled(at, 3.5, ACCENT);
                }
            }
            if response.clicked() {
                commands.push(Command::Choose(recipe));
            }
            // For quick hands.
            if response.double_clicked() && ready {
                commands.push(Command::Craft(recipe));
            }
        }
    });
}

fn details(
    ui: &mut egui::Ui,
    lang: Lang,
    state: &GameState,
    recipe: Recipe,
    commands: &mut Vec<Command>,
) {
    let Some(spec) = recipe.spec() else {
        return;
    };
    let mut name = lang.recipe(recipe);
    if spec.amount > 1 {
        name += &format!(" ×{}", spec.amount);
    }
    ui.label(RichText::new(name).size(24.0).color(ACCENT));
    ui.label(RichText::new(lang.purpose(recipe)).size(17.0).color(TEXT));
    ui.add_space(4.0);
    cost(ui, lang, &state.player.inventory, spec.cost);
    ui.add_space(6.0);
    let possible = state.can_craft(recipe);
    let make = egui::Button::new(lang.pick("ทำเลย", "Make it")).min_size(vec2(340.0, 46.0));
    if ui.add_enabled(possible.is_ok(), make).clicked() {
        commands.push(Command::Craft(recipe));
    }
    if let Err(reason) = possible {
        ui.label(RichText::new(lang.rejection(reason)).size(17.0).color(BAD));
    }
    if let Recipe::Tool(tool, _) = recipe
        && let Some(condition) = state.player.inventory.condition(tool)
        && condition < 1.0
        && !tool.is_light()
    {
        let mend = state.can_mend(tool);
        let text = match lang {
            Lang::Thai => format!("ซ่อมชิ้นที่มี (สภาพ {:.0}%)", condition * 100.0),
            Lang::English => format!("Mend yours ({:.0}% left)", condition * 100.0),
        };
        let button = egui::Button::new(text).min_size(vec2(340.0, 40.0));
        if ui.add_enabled(mend.is_ok(), button).clicked() {
            commands.push(Command::Mend(tool));
        }
        if let Some(tier) = state.player.inventory.tools.get(&tool) {
            cost(ui, lang, &state.player.inventory, sim::mend_cost(*tier));
        }
    }
}

/// Lists what something costs, with the missing resources in red.
pub fn cost(ui: &mut egui::Ui, lang: Lang, inventory: &Inventory, cost: Cost) {
    for (kind, amount) in cost {
        let owned = inventory.count(*kind);
        let color = if owned >= *amount { FAINT } else { BAD };
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
            icons::draw(ui.painter(), rect, Icon::Resource(*kind), 1.0);
            let text = format!("{} {owned}/{amount}", lang.resource(*kind));
            ui.label(RichText::new(text).size(18.0).color(color));
        });
    }
}

fn belongings(ui: &mut egui::Ui, lang: Lang, state: &GameState) {
    let inventory = &state.player.inventory;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        let mut entry = |icon: Icon, text: String, faint: bool| {
            let color = if faint { Color32::from_gray(110) } else { TEXT };
            ui.allocate_ui(vec2(182.0, 28.0), |ui| {
                ui.horizontal(|ui| {
                    ui.set_min_width(180.0);
                    let (rect, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
                    icons::draw(ui.painter(), rect, icon, if faint { 0.35 } else { 1.0 });
                    ui.label(RichText::new(text).size(16.0).color(color));
                });
            });
        };
        for kind in ResourceKind::ALL {
            let amount = inventory.count(kind);
            let text = format!("{} {amount}", lang.resource(kind));
            entry(Icon::Resource(kind), text, amount == 0);
        }
        for kind in [SupplyKind::Bolt, SupplyKind::VenomBolt] {
            let amount = inventory.supply(kind);
            if amount > 0 {
                let text = format!("{} {amount}", lang.supply(kind));
                entry(Icon::Supply(kind), text, false);
            }
        }
        for gear in &inventory.gear {
            entry(Icon::Gear(*gear), lang.gear(*gear).to_string(), false);
        }
    });
}
