//! What to do next on the way to leaving the island, for players who are lost.

use std::collections::BTreeMap;

use crate::{
    config::{self, Cost},
    model::{
        BossKind, BossState, BuildingKind, Condition, GameState, Inventory, Recipe, ResourceKind,
        RunState, ToolKind, ToolTier,
    },
};

/// One step of the shortest way through the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goal {
    Build(BuildingKind),
    /// The only fire has gone out.
    Rekindle,
    Craft(Recipe),
    RepairShip,
    BuildSlipway,
    InstallParts,
    Defeat(BossKind),
    Depart,
    /// Until the ship leaves.
    HoldOut,
}

impl Goal {
    /// What has to be paid for it.
    pub fn cost(self) -> Cost {
        match self {
            Self::Build(kind) => kind.spec().cost,
            Self::Rekindle => &[(ResourceKind::Wood, 2)],
            Self::Craft(recipe) => recipe.spec().map_or(&[], |spec| spec.cost),
            Self::RepairShip => config::SHIP_REPAIR_COST,
            Self::BuildSlipway => config::SLIPWAY_COST,
            Self::InstallParts | Self::Defeat(_) | Self::Depart | Self::HoldOut => &[],
        }
    }
}

const METAL_SPEAR: Recipe = Recipe::Tool(ToolKind::Spear, ToolTier::Metal);

impl GameState {
    pub fn goal(&self) -> Goal {
        match self.run {
            RunState::Departing { .. } => return Goal::HoldOut,
            RunState::Surviving | RunState::Escaped | RunState::Dead => {}
        }
        let has = |kind| self.buildings.iter().any(|b| b.kind == kind);
        let ship = &self.shipyard;
        let inventory = &self.player.inventory;
        let spear = inventory.tools.get(&ToolKind::Spear).copied();
        let missing_fire = || {
            let mut fires = (self.buildings.iter())
                .filter(|b| b.kind == BuildingKind::Campfire)
                .peekable();
            if fires.peek().is_none() {
                Some(Goal::Build(BuildingKind::Campfire))
            } else if fires.all(|b| b.condition == Condition::Spent) {
                Some(Goal::Rekindle)
            } else {
                None
            }
        };
        if spear.is_none() {
            let weapon = Recipe::Tool(ToolKind::Spear, ToolTier::Wood);
            return missing_fire().unwrap_or(Goal::Craft(weapon));
        }
        if !inventory.tools.contains_key(&ToolKind::Axe) {
            let axe = Recipe::Tool(ToolKind::Axe, ToolTier::Wood);
            return missing_fire().unwrap_or(Goal::Craft(axe));
        }
        let forged = spear == Some(ToolTier::Metal);
        if !(ship.slipway && forged) {
            if !has(BuildingKind::Bench) {
                return missing_fire().unwrap_or(Goal::Build(BuildingKind::Bench));
            }
            if !has(BuildingKind::Forge) {
                return Goal::Build(BuildingKind::Forge);
            }
        }
        if !forged {
            let cost = Goal::Craft(METAL_SPEAR).cost();
            return first_part(inventory, cost).unwrap_or(Goal::Craft(METAL_SPEAR));
        }
        if !ship.slipway || ship.is_complete() {
            if ship.hp < config::SHIP_MAX_HP {
                return Goal::RepairShip;
            }
            if !ship.slipway {
                let cost = config::SLIPWAY_COST;
                return first_part(inventory, cost).unwrap_or(Goal::BuildSlipway);
            }
            return Goal::Depart;
        }
        if !inventory.ship_parts.is_empty() {
            return Goal::InstallParts;
        }
        (self.bosses.iter())
            .find(|boss| boss.state != BossState::Defeated)
            .map_or(Goal::InstallParts, |boss| Goal::Defeat(boss.kind))
    }

    /// How much is still missing for a goal of the things that nobody can make.
    pub fn shortage(&self, goal: Goal) -> BTreeMap<ResourceKind, u32> {
        let mut left = self.player.inventory.resources.clone();
        let mut missing = BTreeMap::new();
        for &(kind, amount) in goal.cost() {
            take(kind, amount, &mut left, &mut missing);
        }
        missing
    }
}

/// The first thing that has to be made before `cost` can be paid.
fn first_part(inventory: &Inventory, cost: Cost) -> Option<Goal> {
    cost.iter()
        .filter(|&&(kind, amount)| inventory.count(kind) < amount)
        .find_map(|&(kind, _)| {
            let recipe = Recipe::Material(kind);
            let spec = recipe.spec()?;
            Some(first_part(inventory, spec.cost).unwrap_or(Goal::Craft(recipe)))
        })
}

fn take(
    kind: ResourceKind,
    amount: u32,
    left: &mut BTreeMap<ResourceKind, u32>,
    missing: &mut BTreeMap<ResourceKind, u32>,
) {
    let owned = left.entry(kind).or_default();
    let used = amount.min(*owned);
    *owned -= used;
    let rest = amount - used;
    if rest == 0 {
        return;
    }
    let Some(spec) = Recipe::Material(kind).spec() else {
        *missing.entry(kind).or_default() += rest;
        return;
    };
    let times = rest.div_ceil(spec.amount);
    *left.entry(kind).or_default() += times * spec.amount - rest;
    for &(part, amount) in spec.cost {
        take(part, amount * times, left, missing);
    }
}
