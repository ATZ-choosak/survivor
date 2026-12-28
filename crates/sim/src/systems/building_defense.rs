//! Placing, repairing and tending what defends the camp, and what traps do.
//!
//! Every trap is a [`Condition`] away from its next use: a sprung wire is `Spent` until it is
//! tended, pitch is `Active` while it burns. [`Building::operation`] says what tending means.

use glam::{Vec2, Vec3Swizzles};

use super::{Ground, combat};
use crate::{
    config::{self, Cost},
    model::{
        BossState, Building, BuildingKind, Condition, Enemy, EntityId, GameEvent, GameState,
        GridCell, Rejection, ResourceKind, ToolKind,
    },
};

impl GameState {
    /// Whether the player could place this building now, and if not, why.
    pub fn can_build(
        &self,
        kind: BuildingKind,
        cell: GridCell,
        ground: &impl Ground,
    ) -> Result<(), Rejection> {
        let player = self.player.position.xz();
        let spec = kind.spec();
        if self.below().is_some() {
            return Err(Rejection::BadGround);
        }
        self.has_part(spec.part)?;
        if let Some(station) = spec.station
            && !self.has_station(station, config::BUILD_STATION_RANGE)
        {
            return Err(Rejection::NeedsStation(station));
        }
        if cell.centre().distance(player) > config::BUILD_RANGE {
            return Err(Rejection::OutOfReach);
        }
        if !is_buildable(cell, ground) {
            return Err(Rejection::BadGround);
        }
        let in_the_way = |at: Vec2| cell.distance(at) < config::BODY_RADIUS;
        let taken = self.buildings.iter().any(|b| b.cell == cell)
            || cell.distance(crate::keel(self.shipyard.position.xz(), cell.centre()))
                < config::SHIP_HULL
            || (self.nodes_near(cell.centre(), config::NODE_RADIUS + config::BUILDING_CELL))
                .any(|node| cell.distance(node.position.xz()) < node.kind.radius())
            || spec.solid_height.is_some()
                && (in_the_way(player)
                    || self.enemies.iter().any(|e| in_the_way(e.position.xz()))
                    || (self.bosses.iter())
                        .filter(|boss| boss.state != BossState::Defeated)
                        .any(|boss| cell.distance(boss.position.xz()) < config::BOSS_RADIUS));
        if taken {
            return Err(Rejection::Occupied);
        }
        if !self.player.inventory.can_afford(spec.cost) {
            return Err(Rejection::NotEnoughResources);
        }
        Ok(())
    }
}

pub fn build(
    state: &mut GameState,
    kind: BuildingKind,
    cell: GridCell,
    rotation: u8,
    ground: &impl Ground,
    events: &mut Vec<GameEvent>,
) -> Result<(), Rejection> {
    state.can_build(kind, cell, ground)?;
    let spec = kind.spec();
    if !state.player.inventory.pay(spec.cost) {
        return Err(Rejection::NotEnoughResources);
    }
    let id = state.allocate_id();
    state.buildings.push(Building {
        id,
        kind,
        cell,
        rotation: rotation % 4,
        hp: spec.max_hp,
        condition: match kind {
            // Lit as it is made.
            BuildingKind::Campfire | BuildingKind::Generator => Condition::Active {
                ticks_left: kind.active_ticks(),
            },
            BuildingKind::Fence
            | BuildingKind::ThornFence
            | BuildingKind::SpikeTrap
            | BuildingKind::Torch
            | BuildingKind::Bench
            | BuildingKind::Forge
            | BuildingKind::CartographyTable
            | BuildingKind::Tripwire
            | BuildingKind::SteelTrap
            | BuildingKind::PitchMoat
            | BuildingKind::NoiseAlarm
            | BuildingKind::Bait
            | BuildingKind::Tent
            | BuildingKind::Hammock
            | BuildingKind::Spotlight => Condition::Ready,
        },
    });
    events.push(GameEvent::BuildingPlaced { id, kind });
    Ok(())
}

/// Restores one building with one blow of the hammer.
pub fn repair(
    state: &mut GameState,
    id: EntityId,
    events: &mut Vec<GameEvent>,
) -> Result<(), Rejection> {
    let player = &mut state.player;
    let building = (state.buildings.iter_mut())
        .find(|building| building.id == id)
        .ok_or(Rejection::NothingToRepair)?;
    if building.cell.centre().distance(player.position.xz()) > config::BUILD_RANGE {
        return Err(Rejection::OutOfReach);
    }
    let hammer = (player.inventory.tools.get(&ToolKind::Hammer)).ok_or(Rejection::NeedsHammer)?;
    let restored = hammer.hammer_repair() * player.inventory.sharpness(ToolKind::Hammer);
    let spec = building.kind.spec();
    let max_hp = spec.max_hp;
    if building.hp >= max_hp {
        return Err(Rejection::NothingToRepair);
    }
    if !player.inventory.pay(spec.repair) {
        return Err(Rejection::NotEnoughResources);
    }
    player.inventory.wear_out(ToolKind::Hammer, 1);
    building.hp = (building.hp + restored).min(max_hp);
    events.push(GameEvent::BuildingRepaired { id });
    Ok(())
}

/// What tending a building does to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    /// Sets a sprung trap again.
    Arm,
    Ignite,
    /// Fresh pitch, fuel or firewood.
    Fill,
}

impl Building {
    /// What tending would do now, and its cost.
    pub const fn operation(&self) -> Option<(Operation, Cost)> {
        match (self.kind, self.condition) {
            (BuildingKind::Tripwire, Condition::Spent) => {
                Some((Operation::Arm, &[(ResourceKind::Wood, 1)]))
            }
            (BuildingKind::SteelTrap, Condition::Spent) => Some((Operation::Arm, &[])),
            (BuildingKind::PitchMoat, Condition::Ready) => Some((Operation::Ignite, &[])),
            (BuildingKind::PitchMoat, Condition::Spent) => {
                Some((Operation::Fill, &[(ResourceKind::Resin, 1)]))
            }
            (BuildingKind::Campfire, Condition::Spent) => {
                Some((Operation::Fill, &[(ResourceKind::Wood, 2)]))
            }
            // Before it goes out, once there is room for more.
            (BuildingKind::Campfire, Condition::Active { ticks_left })
                if ticks_left < self.kind.active_ticks() / 2 =>
            {
                Some((Operation::Fill, &[(ResourceKind::Wood, 2)]))
            }
            (BuildingKind::Generator, Condition::Spent) => {
                Some((Operation::Fill, &[(ResourceKind::Resin, 2)]))
            }
            (BuildingKind::Generator, Condition::Active { ticks_left })
                if ticks_left < self.kind.active_ticks() / 2 =>
            {
                Some((Operation::Fill, &[(ResourceKind::Resin, 2)]))
            }
            (_, Condition::Ready | Condition::Active { .. } | Condition::Spent) => None,
        }
    }

    pub const fn is_active(&self) -> bool {
        matches!(self.condition, Condition::Active { .. })
    }
}

pub fn tend(
    state: &mut GameState,
    id: EntityId,
    events: &mut Vec<GameEvent>,
) -> Result<(), Rejection> {
    let player = &mut state.player;
    let building = (state.buildings.iter_mut())
        .find(|building| building.id == id)
        .ok_or(Rejection::NothingToDo)?;
    let (operation, cost) = building.operation().ok_or(Rejection::NothingToDo)?;
    if building.cell.centre().distance(player.position.xz()) > config::BUILD_RANGE {
        return Err(Rejection::OutOfReach);
    }
    if !player.inventory.pay(cost) {
        return Err(Rejection::NotEnoughResources);
    }
    let kind = building.kind;
    let active = Condition::Active {
        ticks_left: kind.active_ticks(),
    };
    building.condition = match operation {
        Operation::Arm => Condition::Ready,
        Operation::Ignite => active,
        // Pitch waits to be lit; a fire burns at once.
        Operation::Fill if kind == BuildingKind::PitchMoat => Condition::Ready,
        Operation::Fill => active,
    };
    events.push(GameEvent::BuildingTended { id, kind });
    Ok(())
}

/// Burns fuel down, spreads burning pitch and lets every trap act on who is near it.
pub fn step(state: &mut GameState, events: &mut Vec<GameEvent>) {
    let on_interval = (state.tick).is_multiple_of(config::TRAP_INTERVAL_TICKS.into());
    for index in 0..state.buildings.len() {
        let building = &mut state.buildings[index];
        if let Condition::Active { ticks_left } = building.condition {
            building.condition = if ticks_left > 1 {
                Condition::Active {
                    ticks_left: ticks_left - 1,
                }
            } else if building.kind == BuildingKind::NoiseAlarm {
                Condition::Ready
            } else {
                Condition::Spent
            };
        }
        let (kind, condition) = (building.kind, building.condition);
        match (kind, condition) {
            (BuildingKind::SpikeTrap, _) if on_interval => {
                for enemy in &mut state.enemies {
                    if building.hp > 0.0 && steps_on(enemy, building.cell) {
                        combat::hurt_enemy(enemy, config::TRAP_DAMAGE, events);
                        combat::hurt_building(building, config::TRAP_WEAR, events);
                    }
                }
            }
            (BuildingKind::Tripwire, Condition::Ready) => {
                let Some(victim) = state.enemies.iter().find(|e| steps_on(e, building.cell)) else {
                    continue;
                };
                let at = victim.position;
                building.condition = Condition::Spent;
                events.push(GameEvent::TrapSprung {
                    id: building.id,
                    kind,
                });
                for enemy in &mut state.enemies {
                    let hit = combat::within_melee(at, enemy.position, config::SPLINTER_RADIUS);
                    if hit && enemy.hp > 0.0 {
                        combat::hurt_enemy(enemy, config::SPLINTER_DAMAGE, events);
                    }
                }
            }
            (BuildingKind::SteelTrap, Condition::Ready) => {
                let victim = state
                    .enemies
                    .iter_mut()
                    .find(|e| steps_on(e, building.cell));
                if let Some(enemy) = victim {
                    enemy.held_ticks = config::STEEL_TRAP_TICKS;
                    combat::hurt_enemy(enemy, config::STEEL_TRAP_DAMAGE, events);
                    combat::hurt_building(building, config::TRAP_WEAR, events);
                    building.condition = Condition::Spent;
                    events.push(GameEvent::TrapSprung {
                        id: building.id,
                        kind,
                    });
                }
            }
            (BuildingKind::PitchMoat, Condition::Active { ticks_left }) => {
                let cell = building.cell;
                if on_interval {
                    for enemy in &mut state.enemies {
                        if steps_on(enemy, cell) {
                            combat::hurt_enemy(enemy, config::MOAT_DAMAGE, events);
                        }
                    }
                    let player = &mut state.player;
                    if cell == GridCell::containing(player.position.x, player.position.z) {
                        combat::hurt_player(player, config::MOAT_DAMAGE, events);
                    }
                }
                if kind.active_ticks() - ticks_left == config::MOAT_SPREAD_TICKS {
                    for other in &mut state.buildings {
                        let near = (other.cell.x - cell.x).abs() <= 1
                            && (other.cell.z - cell.z).abs() <= 1;
                        let ready = other.condition == Condition::Ready;
                        if near && ready && other.kind == BuildingKind::PitchMoat {
                            other.condition = Condition::Active {
                                ticks_left: kind.active_ticks(),
                            };
                        }
                    }
                }
            }
            (BuildingKind::NoiseAlarm, Condition::Ready) => {
                let at = building.cell.centre();
                let near = |e: &Enemy| e.position.xz().distance(at) <= config::ALARM_RANGE;
                if state.enemies.iter().any(near) {
                    building.condition = Condition::Active {
                        ticks_left: kind.active_ticks(),
                    };
                    events.push(GameEvent::AlarmRaised { id: building.id });
                }
            }
            // The other kinds only stand there or give light, or their trap is not set.
            (
                BuildingKind::Fence
                | BuildingKind::ThornFence
                | BuildingKind::SpikeTrap
                | BuildingKind::Torch
                | BuildingKind::Campfire
                | BuildingKind::Bench
                | BuildingKind::Forge
                | BuildingKind::CartographyTable
                | BuildingKind::Tripwire
                | BuildingKind::SteelTrap
                | BuildingKind::PitchMoat
                | BuildingKind::NoiseAlarm
                | BuildingKind::Bait
                | BuildingKind::Tent
                | BuildingKind::Hammock
                | BuildingKind::Generator
                | BuildingKind::Spotlight,
                Condition::Ready | Condition::Active { .. } | Condition::Spent,
            ) => {}
        }
    }
}

fn steps_on(enemy: &Enemy, cell: GridCell) -> bool {
    enemy.hp > 0.0 && cell == GridCell::containing(enemy.position.x, enemy.position.z)
}

impl GameState {
    /// Whether this building gives light or power right now.
    pub fn is_powered(&self, building: &Building) -> bool {
        let at = building.cell.centre();
        self.buildings.iter().any(|other| {
            other.kind == BuildingKind::Generator
                && other.is_active()
                && other.cell.centre().distance(at) <= config::POWER_RANGE
        })
    }

    /// Whether a building of this kind is within `range` of the player.
    pub fn is_near(&self, kind: BuildingKind, range: f32) -> bool {
        let at = self.player.position.xz();
        (self.buildings.iter())
            .any(|b| b.kind == kind && b.hp > 0.0 && b.cell.centre().distance(at) <= range)
    }

    /// Whether the player sits by a burning fire.
    pub fn is_by_fire(&self) -> bool {
        self.has_station(crate::model::Station::Campfire, config::FIRE_RANGE)
    }
}

/// How fast an enemy at this place can walk, from 0 to 1. The strongest effect counts.
pub fn pace(state: &GameState, enemy: &Enemy) -> f32 {
    if enemy.held_ticks > 0 {
        return 0.0;
    }
    let at = enemy.position.xz();
    let mut pace: f32 = 1.0;
    if enemy.venom_ticks > 0 {
        pace = pace.min(config::VENOM_PACE);
    }
    if state.player.light == Some(ToolKind::PhosphorTorch)
        && state.player.position.xz().distance(at) <= config::PHOSPHOR_RANGE
    {
        pace = pace.min(config::LIGHT_PACE);
    }
    for building in &state.buildings {
        match building.kind {
            BuildingKind::PitchMoat => {
                let sticky = building.condition != Condition::Spent;
                if sticky && steps_on(enemy, building.cell) {
                    pace = pace.min(config::PITCH_PACE);
                }
            }
            BuildingKind::Spotlight => {
                let lit = building.cell.centre().distance(at) <= config::SPOTLIGHT_RANGE;
                if lit && state.is_powered(building) {
                    pace = pace.min(config::LIGHT_PACE);
                }
            }
            BuildingKind::Fence
            | BuildingKind::ThornFence
            | BuildingKind::SpikeTrap
            | BuildingKind::Torch
            | BuildingKind::Campfire
            | BuildingKind::Bench
            | BuildingKind::Forge
            | BuildingKind::CartographyTable
            | BuildingKind::Tripwire
            | BuildingKind::SteelTrap
            | BuildingKind::NoiseAlarm
            | BuildingKind::Bait
            | BuildingKind::Tent
            | BuildingKind::Hammock
            | BuildingKind::Generator => {}
        }
    }
    pace
}

/// Above the mean sea level and roughly level.
fn is_buildable(cell: GridCell, ground: &impl Ground) -> bool {
    let centre = cell.centre();
    let height = ground.height_at(centre.x, centre.y);
    let half = config::BUILDING_CELL / 2.0;
    height > 0.0
        && [(-half, -half), (half, -half), (-half, half), (half, half)]
            .into_iter()
            .all(|(dx, dz)| {
                let corner = ground.height_at(centre.x + dx, centre.y + dz);
                (corner - height).abs() <= config::MAX_BUILD_RISE
            })
}
