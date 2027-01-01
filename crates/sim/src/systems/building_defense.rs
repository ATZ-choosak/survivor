//! Repairing and tending what defends the camp, and what traps do.
//!
//! Every trap is a [`Condition`] away from its next use: a sprung wire is `Spent` until it is
//! tended, pitch is `Active` while it burns. [`Building::operation`] says what tending means.

use glam::Vec3Swizzles;

use super::combat;
use crate::{
    config::{self, Cost},
    model::{
        Building, BuildingKind, Condition, Enemy, EntityId, GameEvent, GameState, Rejection,
        ResourceKind, ToolKind,
    },
};

/// How a new building of this kind stands there.
pub const fn first_condition(kind: BuildingKind) -> Condition {
    match kind {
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
        | BuildingKind::Spotlight
        | BuildingKind::Foundation
        | BuildingKind::Floor
        | BuildingKind::Wall
        | BuildingKind::WindowWall
        | BuildingKind::StoneWall
        | BuildingKind::HalfWall
        | BuildingKind::Doorway
        | BuildingKind::Door
        | BuildingKind::Stairs
        | BuildingKind::Roof
        | BuildingKind::Gable
        | BuildingKind::Pillar
        | BuildingKind::Bed => Condition::Ready,
    }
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
    if building.distance(player.position.xz()) > config::BUILD_RANGE {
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
    Open,
    Shut,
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
            (BuildingKind::Door, Condition::Ready) => Some((Operation::Open, &[])),
            (BuildingKind::Door, Condition::Open) => Some((Operation::Shut, &[])),
            (
                _,
                Condition::Ready | Condition::Active { .. } | Condition::Spent | Condition::Open,
            ) => None,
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
    if building.distance(player.position.xz()) > config::BUILD_RANGE {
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
        Operation::Open => Condition::Open,
        Operation::Shut => Condition::Ready,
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
                    if building.hp > 0.0 && steps_on(enemy, building) {
                        combat::hurt_enemy(enemy, config::TRAP_DAMAGE, events);
                        combat::hurt_building(building, config::TRAP_WEAR, events);
                    }
                }
            }
            (BuildingKind::Tripwire, Condition::Ready) => {
                let Some(victim) = state.enemies.iter().find(|e| steps_on(e, building)) else {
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
                let victim = state.enemies.iter_mut().find(|e| steps_on(e, building));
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
                let building = building.clone();
                if on_interval {
                    for enemy in &mut state.enemies {
                        if steps_on(enemy, &building) {
                            combat::hurt_enemy(enemy, config::MOAT_DAMAGE, events);
                        }
                    }
                    let player = &mut state.player;
                    if building.covers(player.position) {
                        combat::hurt_player(player, config::MOAT_DAMAGE, events);
                    }
                }
                if kind.active_ticks() - ticks_left == config::MOAT_SPREAD_TICKS {
                    for other in &mut state.buildings {
                        let near =
                            other.centre().distance(building.centre()) <= config::MOAT_SPREAD_RANGE;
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
                let at = building.centre();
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
                | BuildingKind::Spotlight
                | BuildingKind::Foundation
                | BuildingKind::Floor
                | BuildingKind::Wall
                | BuildingKind::WindowWall
                | BuildingKind::StoneWall
                | BuildingKind::HalfWall
                | BuildingKind::Doorway
                | BuildingKind::Door
                | BuildingKind::Stairs
                | BuildingKind::Roof
                | BuildingKind::Gable
                | BuildingKind::Pillar
                | BuildingKind::Bed,
                Condition::Ready | Condition::Active { .. } | Condition::Spent | Condition::Open,
            ) => {}
        }
    }
}

fn steps_on(enemy: &Enemy, building: &Building) -> bool {
    enemy.hp > 0.0 && building.covers(enemy.position)
}

impl GameState {
    /// Whether this building gives light or power right now.
    pub fn is_powered(&self, building: &Building) -> bool {
        let at = building.centre();
        self.buildings.iter().any(|other| {
            other.kind == BuildingKind::Generator
                && other.is_active()
                && other.centre().distance(at) <= config::POWER_RANGE
        })
    }

    /// Whether a building of this kind is within `range` of the player.
    pub fn is_near(&self, kind: BuildingKind, range: f32) -> bool {
        let at = self.player.position.xz();
        (self.buildings.iter())
            .any(|b| b.kind == kind && b.hp > 0.0 && b.centre().distance(at) <= range)
    }

    /// Whether the player sits by a burning fire.
    pub fn is_by_fire(&self) -> bool {
        self.has_station(crate::model::Station::Campfire, config::FIRE_RANGE) || self.is_by_beacon()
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
                if sticky && steps_on(enemy, building) {
                    pace = pace.min(config::PITCH_PACE);
                }
            }
            BuildingKind::Spotlight => {
                let lit = building.centre().distance(at) <= config::SPOTLIGHT_RANGE;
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
            | BuildingKind::Generator
            | BuildingKind::Foundation
            | BuildingKind::Floor
            | BuildingKind::Wall
            | BuildingKind::WindowWall
            | BuildingKind::StoneWall
            | BuildingKind::HalfWall
            | BuildingKind::Doorway
            | BuildingKind::Door
            | BuildingKind::Stairs
            | BuildingKind::Roof
            | BuildingKind::Gable
            | BuildingKind::Pillar
            | BuildingKind::Bed => {}
        }
    }
    pace
}
