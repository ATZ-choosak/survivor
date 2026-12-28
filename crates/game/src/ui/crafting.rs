//! The crafting panel. The game goes on behind it, because crafting takes a tick.

use egui::RichText;
use sim::{GameState, Inventory, ToolKind, ToolTier, config::Cost};

use super::{ACCENT, BAD, Command, FAINT, GOOD, Lang, panel, title, wide_button};

const TOOLS: [ToolKind; 4] = [
    ToolKind::Spear,
    ToolKind::Hammer,
    ToolKind::Axe,
    ToolKind::Pickaxe,
];

/// What a tool is good for, or `None` while the rules give it no use.
fn purpose(lang: Lang, tool: ToolKind) -> Option<&'static str> {
    match tool {
        ToolKind::Spear => Some(lang.pick("โจมตีแรงขึ้น", "Hits harder")),
        ToolKind::Hammer => Some(lang.pick("ซ่อมสิ่งก่อสร้าง (H)", "Repairs buildings (H)")),
        ToolKind::Axe | ToolKind::Pickaxe => None,
    }
}

pub fn show(ui: &mut egui::Ui, lang: Lang, state: &GameState, commands: &mut Vec<Command>) {
    let inventory = &state.player.inventory;
    egui::Area::new(egui::Id::unique("crafting"))
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ui.ctx(), |ui| {
            panel().show(ui, |ui| {
                ui.set_width(720.0);
                title(ui, lang.pick("คราฟต์", "Crafting"));
                for tool in TOOLS {
                    let Some(purpose) = purpose(lang, tool) else {
                        continue;
                    };
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(lang.tool(tool)).color(ACCENT));
                        ui.label(RichText::new(purpose).small().color(FAINT));
                    });
                    ui.horizontal_top(|ui| {
                        for tier in ToolTier::ALL {
                            ui.vertical(|ui| {
                                ui.set_width(226.0);
                                offer(ui, lang, inventory, tool, tier, commands);
                            });
                        }
                    });
                    ui.add_space(8.0);
                }
                if wide_button(ui, lang.pick("ปิด (Tab)", "Close (Tab)")) {
                    commands.push(Command::CloseCrafting);
                }
            });
        });
}

fn offer(
    ui: &mut egui::Ui,
    lang: Lang,
    inventory: &Inventory,
    tool: ToolKind,
    tier: ToolTier,
    commands: &mut Vec<Command>,
) {
    let owned = inventory.tools.get(&tool);
    let upgrade = owned.is_none_or(|owned| tier > *owned);
    let possible = upgrade && inventory.can_afford(tier.cost());
    let name = match lang {
        Lang::Thai => format!("{}{}", lang.tool(tool), lang.tier(tier)),
        Lang::English => format!("{} {}", lang.tier(tier), lang.tool(tool)),
    };
    let button = egui::Button::new(name).min_size(egui::vec2(210.0, 40.0));
    if ui.add_enabled(possible, button).clicked() {
        commands.push(Command::Craft(tool, tier));
    }
    if upgrade {
        cost(ui, lang, inventory, tier.cost());
    } else {
        let text = if owned == Some(&tier) {
            lang.pick("มีแล้ว", "Owned")
        } else {
            lang.pick("มีชิ้นที่ดีกว่าแล้ว", "You have a better one")
        };
        ui.label(RichText::new(text).small().color(GOOD));
    }
}

/// Lists what something costs, with the missing resources in red.
pub fn cost(ui: &mut egui::Ui, lang: Lang, inventory: &Inventory, cost: Cost) {
    for (kind, amount) in cost {
        let owned = inventory.resources.get(kind).copied().unwrap_or(0);
        let color = if owned >= *amount { FAINT } else { BAD };
        let text = format!("{} {owned}/{amount}", lang.resource(*kind));
        ui.label(RichText::new(text).small().color(color));
    }
}
