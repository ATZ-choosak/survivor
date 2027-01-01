//! What to do next on the way to leaving the island, for players who are lost.

use std::collections::BTreeMap;

use crate::{
    config::{self, Cost},
    model::{
        Ailment, BossKind, BossState, BuildingKind, Condition, GameState, Gear, Inventory, Loot,
        NoteId, Puzzle, Recipe, ResourceKind, RunState, ShipPart, Station, SupplyKind, ToolKind,
        ToolTier, Zone,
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
    Read(NoteId),
    /// Get into the lair of this zone.
    Enter(Zone),
    /// Work on the mechanism that holds its part.
    Solve(Zone),
    Take(ShipPart),
    /// Get out of there with the part.
    Leave(Zone),
    /// Light the fire on the summit, which shows the ship the way out.
    LightBeacon,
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
            Self::Solve(Zone::Forest) => config::HOIST_COST,
            Self::LightBeacon => config::BEACON_COST,
            Self::InstallParts
            | Self::Defeat(_)
            | Self::Read(_)
            | Self::Enter(_)
            | Self::Solve(_)
            | Self::Take(_)
            | Self::Leave(_)
            | Self::Depart
            | Self::HoldOut => &[],
        }
    }
}

const METAL_SPEAR: Recipe = Recipe::Tool(ToolKind::Spear, ToolTier::Metal);

impl GameState {
    pub fn goal(&self) -> Goal {
        let goal = self.next_goal();
        // The night may have taken the place where it is made.
        let Goal::Craft(recipe) = goal else {
            return goal;
        };
        let workplace = recipe.spec().and_then(|spec| match spec.station {
            Station::Bench => Some(BuildingKind::Bench),
            Station::Forge => Some(BuildingKind::Forge),
            Station::CartographyTable => Some(BuildingKind::CartographyTable),
            Station::Campfire | Station::Slipway => None,
        });
        let has = |kind| self.buildings.iter().any(|b| b.kind == kind);
        match workplace {
            Some(kind) if self.below().is_none() && !has(kind) => {
                if kind != BuildingKind::Bench && !has(BuildingKind::Bench) {
                    Goal::Build(BuildingKind::Bench)
                } else {
                    Goal::Build(kind)
                }
            }
            Some(_) | None => goal,
        }
    }

    fn next_goal(&self) -> Goal {
        match self.run {
            RunState::Departing { .. } => return Goal::HoldOut,
            RunState::Surviving | RunState::Escaped | RunState::Dead => {}
        }
        if let Some(zone) = self.below() {
            return self.goal_below(zone);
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
        if let Some(goal) = self.basic_need() {
            return missing_fire().unwrap_or(goal);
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
            if !self.is_beacon_dark() {
                return Goal::Depart;
            }
            let goal = self.goal_of_the_climb();
            return (missing_fire().filter(|_| goal != Goal::LightBeacon)).unwrap_or(goal);
        }
        if !inventory.ship_parts.is_empty() {
            return Goal::InstallParts;
        }
        if !self.lairs.is_empty() {
            return missing_fire()
                .filter(|_| !self.is_ready_for_the_dark())
                .unwrap_or_else(|| self.goal_of_the_search());
        }
        (self.bosses.iter())
            .find(|boss| boss.state != BossState::Defeated)
            .map_or(Goal::InstallParts, |boss| Goal::Defeat(boss.kind))
    }

    /// Food, water and what the first pages teach.
    fn basic_need(&self) -> Option<Goal> {
        const SOON: f32 = 40.0;
        let vitals = &self.player.vitals;
        let supply = |kind| self.player.inventory.supply(kind);
        if vitals.thirst < SOON && supply(SupplyKind::Water) == 0 {
            return Some(Goal::Craft(Recipe::Supply(SupplyKind::Water)));
        }
        if vitals.hunger < SOON && supply(SupplyKind::Meal) == 0 {
            return Some(Goal::Craft(Recipe::Supply(SupplyKind::Meal)));
        }
        // Never into the dark without something against wounds.
        let climbs = self.shipyard.is_complete() && !self.is_at_the_ship();
        if self.day_night.day > 1
            && !self.lairs.is_empty()
            && !climbs
            && supply(SupplyKind::Bandage) < 2
        {
            return Some(Goal::Craft(Recipe::Supply(SupplyKind::Bandage)));
        }
        let poisoned = vitals.ailments.contains_key(&Ailment::Poisoned);
        if poisoned && supply(SupplyKind::Antidote) == 0 {
            return Some(Goal::Craft(Recipe::Supply(SupplyKind::Antidote)));
        }
        [NoteId::LastWatch, NoteId::Carpenter]
            .into_iter()
            .find(|note| !self.lairs.is_empty() && !self.notes.contains(note))
            .map(Goal::Read)
    }

    fn is_at_the_ship(&self) -> bool {
        let ship = self.shipyard.position;
        self.player.position.distance(ship) < config::CAMP_RANGE
    }

    /// Something warm, food and water first: the way to the summit takes half a day.
    fn goal_of_the_climb(&self) -> Goal {
        let inventory = &self.player.inventory;
        if !self.is_at_the_ship() {
            return Goal::LightBeacon;
        }
        if !inventory.gear.contains(&Gear::WarmCoat) {
            let coat = Goal::Craft(Recipe::Gear(Gear::WarmCoat));
            return first_part(inventory, coat.cost()).unwrap_or(coat);
        }
        let pack = [
            (SupplyKind::Meal, 2),
            (SupplyKind::Water, 2),
            (SupplyKind::Bandage, 3),
        ];
        (pack.into_iter())
            .find(|&(kind, amount)| inventory.supply(kind) < amount)
            .map(|(kind, _)| Goal::Craft(Recipe::Supply(kind)))
            .or_else(|| first_part(inventory, config::BEACON_COST))
            .unwrap_or(Goal::LightBeacon)
    }

    fn has_torch(&self) -> bool {
        self.player
            .inventory
            .tools
            .keys()
            .any(|tool| tool.is_light())
    }

    fn is_ready_for_the_dark(&self) -> bool {
        self.has_torch() && self.player.inventory.supply(SupplyKind::Flare) >= 2
    }

    /// Getting ready for the next lair, and going there.
    fn goal_of_the_search(&self) -> Goal {
        let inventory = &self.player.inventory;
        let installed =
            |zone: Zone| (zone.part()).is_some_and(|part| self.shipyard.installed.contains(&part));
        let Some(zone) = Zone::LAIRS.into_iter().find(|zone| !installed(*zone)) else {
            return Goal::InstallParts;
        };
        // Carried out of its lair and dropped somewhere.
        if let Some(part) = zone.part()
            && (self.pickups.iter())
                .any(|p| p.loot == Loot::ShipPart(part) && super::lair_at(p.position).is_none())
        {
            return Goal::Take(part);
        }
        let prepare = |cost: Cost, then: Goal| first_part(inventory, cost).unwrap_or(then);
        if let Some(gear) = zone.gear()
            && !inventory.gear.contains(&gear)
            && !self.lair(zone).is_some_and(|lair| lair.open)
        {
            let craft = Goal::Craft(Recipe::Gear(gear));
            return prepare(craft.cost(), craft);
        }
        if !self.has_torch() {
            return Goal::Craft(Recipe::Tool(ToolKind::Torch, ToolTier::Wood));
        }
        if inventory.supply(SupplyKind::Flare) < 2 {
            return Goal::Craft(Recipe::Supply(SupplyKind::Flare));
        }
        if zone == Zone::Forest
            && let Some(goal) = first_part(inventory, config::HOIST_COST)
        {
            return goal;
        }
        Goal::Enter(zone)
    }

    fn goal_below(&self, zone: Zone) -> Goal {
        let inventory = &self.player.inventory;
        let Some(part) = zone.part() else {
            return Goal::Leave(zone);
        };
        if self.shipyard.installed.contains(&part) || inventory.ship_parts.contains(&part) {
            return Goal::Leave(zone);
        }
        let hint = match zone {
            Zone::Beach | Zone::Caverns => None,
            Zone::Forest => Some(NoteId::Purser),
            Zone::TidalCave => Some(NoteId::Diver),
            Zone::Ruins => Some(NoteId::Scholar),
        };
        let puzzle = self.lair(zone).map_or(Puzzle::Solved, |lair| lair.puzzle);
        match puzzle {
            Puzzle::Hoist if !inventory.can_afford(config::HOIST_COST) => Goal::Leave(zone),
            Puzzle::Unsealed | Puzzle::Solved => Goal::Take(part),
            Puzzle::Dials { .. }
            | Puzzle::Valves { .. }
            | Puzzle::Switches { .. }
            | Puzzle::Hoist
            | Puzzle::Hoisting { .. }
            | Puzzle::Draining { .. }
            | Puzzle::Collapsing { .. } => (hint.filter(|note| !self.notes.contains(note)))
                .map_or(Goal::Solve(zone), Goal::Read),
        }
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
