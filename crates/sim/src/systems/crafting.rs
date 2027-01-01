//! Recipes: what they cost, which station they need, and what comes of them.
//!
//! The materials come from three places. Wood, stone and salvage lie on the island or are
//! harvested; bones and glands are left by the creatures of the night (see
//! [`EnemyKind::remains`](crate::model::EnemyKind::remains)); the rest is made at a better
//! station from both.

use glam::Vec3Swizzles;

use super::departure;
use crate::{
    config::{self, Cost},
    model::{
        Condition, GameEvent, GameState, Gear, NoteId, PlayerAction, Recipe, RecipeSpec, Rejection,
        ResourceKind, RunState, ShipPart, ShipUpgrade, Station, SupplyKind, ToolKind, ToolTier,
    },
};

impl Recipe {
    /// `None` for combinations that nobody can make, such as a wooden crossbow.
    pub const fn spec(self) -> Option<RecipeSpec> {
        use ResourceKind::*;
        use Station::*;
        const fn at(station: Station, amount: u32, cost: Cost) -> Option<RecipeSpec> {
            Some(RecipeSpec {
                station,
                part: None,
                note: None,
                cost,
                amount,
            })
        }
        const fn secret(note: NoteId, amount: u32, cost: Cost) -> Option<RecipeSpec> {
            Some(RecipeSpec {
                station: Campfire,
                part: None,
                note: Some(note),
                cost,
                amount,
            })
        }
        const fn with(part: ShipPart, station: Station, cost: Cost) -> Option<RecipeSpec> {
            Some(RecipeSpec {
                station,
                part: Some(part),
                note: None,
                cost,
                amount: 1,
            })
        }
        match self {
            Self::Tool(tool, tier) => match (tool, tier) {
                (ToolKind::Torch, ToolTier::Wood) => {
                    at(Campfire, 1, &[(Wood, 1), (Fiber, 1), (Resin, 1)])
                }
                (ToolKind::PhosphorTorch, ToolTier::Wood) => {
                    at(Campfire, 1, &[(Wood, 1), (Resin, 1), (PhosphorGland, 2)])
                }
                (ToolKind::Hammer, ToolTier::Wood) => at(Bench, 1, &[(Wood, 5), (Fiber, 3)]),
                (ToolKind::Spear | ToolKind::Axe | ToolKind::Pickaxe, ToolTier::Wood) => {
                    at(Campfire, 1, &[(Wood, 5), (Fiber, 3)])
                }
                (
                    ToolKind::Spear | ToolKind::Axe | ToolKind::Pickaxe | ToolKind::Hammer,
                    ToolTier::Stone,
                ) => at(Bench, 1, &[(Wood, 4), (Stone, 6), (Rope, 1)]),
                (
                    ToolKind::Spear | ToolKind::Axe | ToolKind::Pickaxe | ToolKind::Hammer,
                    ToolTier::Metal,
                ) => at(Forge, 1, &[(Wood, 4), (Iron, 3), (Rope, 1)]),
                (ToolKind::Crossbow, ToolTier::Metal) => {
                    at(Forge, 1, &[(Plank, 3), (Iron, 2), (Rope, 2), (Pulley, 1)])
                }
                (ToolKind::Club, ToolTier::Wood) => {
                    at(Campfire, 1, &[(Wood, 6), (Stone, 2), (Fiber, 2)])
                }
                (ToolKind::Knife, ToolTier::Stone) => {
                    at(Campfire, 1, &[(Wood, 1), (Stone, 2), (Fiber, 2)])
                }
                (ToolKind::Bow, ToolTier::Wood) => {
                    at(Bench, 1, &[(Wood, 4), (Rope, 2), (Resin, 1)])
                }
                (ToolKind::Machete, ToolTier::Metal) => {
                    at(Forge, 1, &[(Wood, 1), (Iron, 2), (Rope, 1)])
                }
                (ToolKind::Cutlass, ToolTier::Metal) => {
                    at(Forge, 1, &[(Plank, 1), (Iron, 4), (Canvas, 1)])
                }
                (
                    ToolKind::Crossbow | ToolKind::Machete | ToolKind::Cutlass,
                    ToolTier::Wood | ToolTier::Stone,
                )
                | (ToolKind::Club | ToolKind::Bow, ToolTier::Stone | ToolTier::Metal)
                | (ToolKind::Knife, ToolTier::Wood | ToolTier::Metal)
                | (ToolKind::Torch | ToolKind::PhosphorTorch, ToolTier::Stone | ToolTier::Metal) => {
                    None
                }
            },
            Self::Material(kind) => match kind {
                Plank => at(Bench, 2, &[(Wood, 3)]),
                Rope => at(Bench, 1, &[(Fiber, 4)]),
                Pulley => at(Bench, 1, &[(Plank, 1), (Rope, 1), (Scrap, 1)]),
                Iron => at(Forge, 1, &[(Scrap, 3), (Wood, 1)]),
                Nails => at(Forge, 8, &[(Iron, 1)]),
                Wood | Stone | Fiber | Scrap | Canvas | Resin | Coconut | Herb | Bone
                | VenomGland | PhosphorGland | IronOre | Coal | Meat | Fish => None,
            },
            Self::Smelt => at(Forge, 2, &[(IronOre, 2), (Coal, 1)]),
            Self::Supply(kind) => match kind {
                SupplyKind::Meal => at(Campfire, 1, &[(Coconut, 1)]),
                SupplyKind::Roast => at(Campfire, 1, &[(Meat, 1)]),
                SupplyKind::GrilledFish => at(Campfire, 1, &[(Fish, 1)]),
                SupplyKind::SmokedMeat => at(Campfire, 3, &[(Meat, 2), (Wood, 2)]),
                SupplyKind::FishSoup => at(Campfire, 1, &[(Fish, 2), (Coconut, 1)]),
                SupplyKind::Stew => at(Campfire, 1, &[(Meat, 2), (Herb, 1), (Coconut, 1)]),
                SupplyKind::Bandage => at(Campfire, 1, &[(Fiber, 4)]),
                SupplyKind::Water => at(Campfire, 2, &[(Coconut, 1)]),
                SupplyKind::Antidote => at(Campfire, 1, &[(Herb, 2)]),
                SupplyKind::Flare => secret(NoteId::LastWatch, 2, &[(Wood, 1), (Resin, 2)]),
                SupplyKind::Tonic => secret(NoteId::Surgeon, 1, &[(Herb, 1), (Coconut, 1)]),
                SupplyKind::Marker => at(Campfire, 2, &[(Wood, 2), (Fiber, 2)]),
                SupplyKind::Arrow => at(Bench, 6, &[(Wood, 2), (Stone, 1), (Fiber, 1)]),
                SupplyKind::Bolt => at(Forge, 6, &[(Wood, 2), (Scrap, 1)]),
                SupplyKind::VenomBolt => at(Forge, 6, &[(Wood, 2), (Scrap, 1), (VenomGland, 1)]),
            },
            Self::Gear(gear) => match gear {
                Gear::Crowbar => at(Bench, 1, &[(Scrap, 5), (Wood, 1)]),
                Gear::ClimbingRope => at(Bench, 1, &[(Rope, 3), (Scrap, 2)]),
                Gear::Compass => with(
                    ShipPart::Rudder,
                    CartographyTable,
                    &[(Iron, 1), (PhosphorGland, 1)],
                ),
                Gear::Chart => with(
                    ShipPart::Rudder,
                    CartographyTable,
                    &[(Canvas, 1), (Resin, 2), (Bone, 2)],
                ),
                Gear::WaterBag => with(ShipPart::Sail, Bench, &[(Canvas, 2), (Resin, 2)]),
                Gear::WarmCoat => with(ShipPart::Sail, Bench, &[(Canvas, 2), (Rope, 1), (Bone, 3)]),
            },
            Self::Upgrade(upgrade) => match upgrade {
                ShipUpgrade::Plating => at(Slipway, 1, &[(Plank, 6), (Iron, 3), (Nails, 8)]),
                ShipUpgrade::Windlass => at(Slipway, 1, &[(Plank, 2), (Rope, 3), (Pulley, 2)]),
            },
        }
    }
}

/// What it takes to mend a tool of this tier.
pub const fn mend_cost(tier: ToolTier) -> Cost {
    match tier {
        ToolTier::Wood => &[(ResourceKind::Wood, 2)],
        ToolTier::Stone => &[(ResourceKind::Stone, 3)],
        ToolTier::Metal => &[(ResourceKind::Iron, 1)],
    }
}

impl GameState {
    /// Whether this station is usable within `range` of the player.
    pub fn has_station(&self, station: Station, range: f32) -> bool {
        let at = self.player.position.xz();
        if station == Station::Slipway {
            let reach = range.max(config::SHIP_RANGE);
            return self.shipyard.slipway && self.shipyard.position.xz().distance(at) <= reach;
        }
        self.buildings.iter().any(|building| {
            // A cold hearth cooks nothing.
            let works = station != Station::Campfire
                || matches!(building.condition, Condition::Active { .. });
            building.kind.station() == Some(station)
                && works
                && building.centre().distance(at) <= range
        })
    }

    /// Whether the player could make this now, and if not, why.
    pub fn can_craft(&self, recipe: Recipe) -> Result<RecipeSpec, Rejection> {
        let inventory = &self.player.inventory;
        let spec = recipe.spec().ok_or(Rejection::NothingToDo)?;
        let needless = match recipe {
            Recipe::Tool(tool, tier) => {
                let worn = tool.is_light() && inventory.wear.get(&tool).is_some_and(|w| *w > 0);
                !worn && (inventory.tools.get(&tool)).is_some_and(|owned| *owned >= tier)
            }
            Recipe::Gear(gear) => inventory.gear.contains(&gear),
            Recipe::Upgrade(upgrade) => self.shipyard.upgrades.contains(&upgrade),
            Recipe::Material(_) | Recipe::Smelt | Recipe::Supply(_) => false,
        };
        if needless {
            return Err(Rejection::NotAnUpgrade);
        }
        if let Some(note) = spec.note
            && !self.notes.contains(&note)
        {
            return Err(Rejection::NeedsNote(note));
        }
        self.has_part(spec.part)?;
        if !self.has_station(spec.station, config::STATION_RANGE) {
            return Err(Rejection::NeedsStation(spec.station));
        }
        if !inventory.can_afford(spec.cost) {
            return Err(Rejection::NotEnoughResources);
        }
        Ok(spec)
    }

    /// Whether this part is on the ship, for what needs one.
    pub fn has_part(&self, part: Option<ShipPart>) -> Result<(), Rejection> {
        match part {
            Some(part) if !self.shipyard.installed.contains(&part) => {
                Err(Rejection::NeedsPart(part))
            }
            Some(_) | None => Ok(()),
        }
    }

    /// Whether this tool could be made as good as new here, and what it would cost.
    pub fn can_mend(&self, tool: ToolKind) -> Result<Cost, Rejection> {
        let inventory = &self.player.inventory;
        let tier = *inventory.tools.get(&tool).ok_or(Rejection::NotUsable)?;
        let worn = inventory.wear.get(&tool).is_some_and(|used| *used > 0);
        if tool.is_light() || !worn {
            return Err(Rejection::NothingToRepair);
        }
        let station = match tier {
            ToolTier::Wood => Station::Campfire,
            ToolTier::Stone => Station::Bench,
            ToolTier::Metal => Station::Forge,
        };
        if !self.has_station(station, config::STATION_RANGE) {
            return Err(Rejection::NeedsStation(station));
        }
        let cost = mend_cost(tier);
        if !inventory.can_afford(cost) {
            return Err(Rejection::NotEnoughResources);
        }
        Ok(cost)
    }
}

pub fn craft(
    state: &mut GameState,
    recipe: Recipe,
    events: &mut Vec<GameEvent>,
) -> Result<(), Rejection> {
    let spec = state.can_craft(recipe)?;
    let inventory = &mut state.player.inventory;
    inventory.pay(spec.cost);
    match recipe {
        Recipe::Tool(tool, tier) => {
            inventory.tools.insert(tool, tier);
            inventory.wear.remove(&tool);
            events.push(GameEvent::ToolCrafted { tool, tier });
            return Ok(());
        }
        Recipe::Material(kind) => inventory.add(kind, spec.amount),
        Recipe::Smelt => inventory.add(ResourceKind::Iron, spec.amount),
        Recipe::Supply(kind) => {
            let owned = inventory.supplies.entry(kind).or_default();
            *owned = owned.saturating_add(spec.amount);
        }
        Recipe::Gear(gear) => {
            inventory.gear.insert(gear);
        }
        Recipe::Upgrade(upgrade) => {
            state.shipyard.upgrades.insert(upgrade);
            // Made in the middle of the countdown, a windlass still shortens it.
            if let RunState::Departing { ticks_left } = &mut state.run {
                *ticks_left = (*ticks_left).min(departure::duration(&state.shipyard));
            }
        }
    }
    events.push(GameEvent::Crafted(recipe));
    Ok(())
}

pub fn mend(
    state: &mut GameState,
    tool: ToolKind,
    events: &mut Vec<GameEvent>,
) -> Result<(), Rejection> {
    let cost = state.can_mend(tool)?;
    let inventory = &mut state.player.inventory;
    inventory.pay(cost);
    inventory.wear.remove(&tool);
    events.push(GameEvent::ToolMended(tool));
    Ok(())
}

pub fn hold(state: &mut GameState, tool: ToolKind) -> Result<(), Rejection> {
    if tool.is_light() || !state.player.inventory.tools.contains_key(&tool) {
        return Err(Rejection::NotUsable);
    }
    // A swing that has begun is finished with the tool it began with.
    match state.player.action {
        PlayerAction::Attack { .. } => Err(Rejection::NotUsable),
        PlayerAction::Free | PlayerAction::Dodge { .. } => {
            state.player.held = Some(tool);
            Ok(())
        }
    }
}

pub fn light(state: &mut GameState, tool: ToolKind) -> Result<(), Rejection> {
    let player = &mut state.player;
    if !tool.is_light() || !player.inventory.tools.contains_key(&tool) {
        return Err(Rejection::NotUsable);
    }
    player.light = if player.light == Some(tool) {
        None
    } else {
        Some(tool)
    };
    Ok(())
}

/// Burns down the torch in the player's hand, and throws it away at its end.
pub fn burn(state: &mut GameState, events: &mut Vec<GameEvent>) {
    let player = &mut state.player;
    let Some(tool) = player.light else { return };
    player.inventory.wear_out(tool, 1);
    if player.inventory.condition(tool).is_none_or(|c| c <= 0.0) {
        player.inventory.tools.remove(&tool);
        player.inventory.wear.remove(&tool);
        player.light = None;
        events.push(GameEvent::ToolBroke(tool));
    }
}
