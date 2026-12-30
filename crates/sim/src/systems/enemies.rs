//! What the enemies are after. They walk straight at a building or the ship and chew through
//! whatever solid thing stops them; how they hunt the player is in `tactics.rs`.

use glam::{Vec2, Vec3, Vec3Swizzles};

use super::{Ground, building_defense, combat, movement::Surroundings, structures::foot, tactics};
use crate::{
    config::{self, TICK_SECONDS},
    model::{
        Building, BuildingKind, Enemy, EnemyKind, EnemyTarget, GameEvent, GameState, RunState,
        Stance,
    },
};

/// Below this share of the wanted progress, an enemy counts as stopped.
const STUCK_PROGRESS: f32 = 0.2;

pub fn step(state: &mut GameState, ground: &impl Ground, events: &mut Vec<GameEvent>) {
    // Who is below the island cannot be found from above.
    let vanished = state.below().is_some();
    for index in 0..state.enemies.len() {
        let mut enemy = state.enemies[index].clone();
        // Killed earlier in this tick.
        if enemy.hp <= 0.0 {
            continue;
        }
        enemy.attack_cooldown_ticks = enemy.attack_cooldown_ticks.saturating_sub(1);
        let departing = matches!(state.run, RunState::Departing { .. });
        enemy.target = choose_target(&enemy, state.player.position, &state.buildings, departing);

        // What it does to the player ends before it thinks of anything else.
        let (goal, in_reach) = match enemy.target {
            EnemyTarget::Player => {
                if !vanished {
                    tactics::hunt(state, &mut enemy, ground, events);
                }
                state.enemies[index] = enemy;
                continue;
            }
            EnemyTarget::Building(id) => match find(&state.buildings, id) {
                Some(building) => {
                    let centre = building.centre();
                    let rise = foot(&building.spot, ground) - enemy.position.y;
                    let in_reach = building.distance(enemy.position.xz()) <= config::ENEMY_REACH
                        && rise.abs() <= config::MELEE_HEIGHT;
                    (centre, in_reach)
                }
                None => continue,
            },
            EnemyTarget::Ship => {
                let ship = state.shipyard.position;
                let reach = config::SHIP_RADIUS + config::ENEMY_REACH;
                let in_reach = combat::within_melee(enemy.position, ship, reach);
                (ship.xz(), in_reach)
            }
        };
        enemy.stance = Stance::Rush;
        enemy.facing = (goal - enemy.position.xz()).normalize_or(enemy.facing);
        if !in_reach {
            let around = surroundings(state, ground);
            let pace = building_defense::pace(state, &enemy);
            if pace > 0.0 {
                walk(&mut enemy, goal, pace, &state.enemies, &around);
            }
        } else if enemy.attack_cooldown_ticks == 0 {
            let damage = enemy.kind.spec().damage;
            enemy.attack_cooldown_ticks = enemy.kind.attack_ticks();
            match enemy.target {
                EnemyTarget::Player => {}
                EnemyTarget::Building(id) => {
                    if let Some(building) = state.buildings.iter_mut().find(|b| b.id == id) {
                        combat::hurt_building(building, damage, events);
                        if building.kind == BuildingKind::ThornFence {
                            combat::hurt_enemy(&mut enemy, config::THORN_DAMAGE, events);
                        }
                    }
                    // Look again: the player may have come out in the meantime.
                    enemy.target = EnemyTarget::Player;
                }
                EnemyTarget::Ship => combat::hurt_ship(&mut state.shipyard, damage, events),
            }
        }
        state.enemies[index] = enemy;
    }
}

/// What stops an enemy.
pub fn surroundings<'a, G: Ground>(state: &'a GameState, ground: &'a G) -> Surroundings<'a, G> {
    Surroundings {
        ground,
        buildings: &state.buildings,
        ship: state.shipyard.position.xz(),
        nodes: &state.nodes,
        grid: &state.grid,
        landmarks: &state.landmarks,
        deepest: config::MAX_WADE_DEPTH,
    }
}

/// Puts an enemy at a place, or lets it fall towards it.
pub fn put_down(enemy: &mut Enemy, to: Vec2, around: &Surroundings<impl Ground>) {
    /// In metres per second.
    const FALL: f32 = 9.0;
    let floor = around.floor_at(to, enemy.position.y);
    let y = floor.max(enemy.position.y - FALL * TICK_SECONDS);
    enemy.position = Vec3::new(to.x, y, to.y);
}

fn find(buildings: &[Building], id: crate::model::EntityId) -> Option<&Building> {
    buildings.iter().find(|building| building.id == id)
}

/// Keeps to a standing building once chosen; otherwise crawlers hunt the player, and brutes
/// prefer to smash the nearest building in sight. During the departure, the ship is what they
/// come for. Nobody sees a trap coming.
fn choose_target(
    enemy: &Enemy,
    player: Vec3,
    buildings: &[Building],
    departing: bool,
) -> EnemyTarget {
    // Nobody lets go of a player in the middle of an attack, or of a tree.
    if enemy.is_striking() || enemy.is_up_a_tree() {
        return EnemyTarget::Player;
    }
    match enemy.target {
        EnemyTarget::Building(id) if find(buildings, id).is_some_and(|b| b.hp > 0.0) => {
            return enemy.target;
        }
        EnemyTarget::Building(_) | EnemyTarget::Player | EnemyTarget::Ship => {}
    }
    // Bait first: nothing smells better.
    let at = enemy.position.xz();
    let bait = (buildings.iter())
        .filter(|b| b.kind == BuildingKind::Bait && b.hp > 0.0)
        .map(|b| (b.id, b.distance(at)))
        .filter(|&(_, distance)| distance <= config::BAIT_RANGE)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((id, _)) = bait {
        return EnemyTarget::Building(id);
    }
    let prey = if departing {
        EnemyTarget::Ship
    } else {
        EnemyTarget::Player
    };
    match enemy.kind {
        EnemyKind::Crawler => {
            if combat::within_melee(enemy.position, player, config::CRAWLER_DISTRACTION) {
                EnemyTarget::Player
            } else {
                prey
            }
        }
        EnemyKind::Brute => {
            if combat::within_melee(enemy.position, player, config::BRUTE_PLAYER_RANGE) {
                return EnemyTarget::Player;
            }
            buildings
                .iter()
                .filter(|building| building.hp > 0.0 && is_worth_smashing(building.kind))
                .map(|building| (building.id, building.distance(at)))
                .filter(|&(_, distance)| distance <= config::BRUTE_SIGHT)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map_or(prey, |(id, _)| EnemyTarget::Building(id))
        }
    }
}

fn is_worth_smashing(kind: BuildingKind) -> bool {
    match kind {
        BuildingKind::Fence
        | BuildingKind::ThornFence
        | BuildingKind::Torch
        | BuildingKind::Campfire
        | BuildingKind::Tent
        | BuildingKind::Hammock
        | BuildingKind::Generator
        | BuildingKind::Spotlight
        | BuildingKind::Bait => true,
        // Workplaces are only smashed when they stand in the way: losing a forge every night
        // would undo a whole day.
        BuildingKind::Bench
        | BuildingKind::Forge
        | BuildingKind::CartographyTable
        | BuildingKind::SpikeTrap
        | BuildingKind::Tripwire
        | BuildingKind::SteelTrap
        | BuildingKind::PitchMoat
        | BuildingKind::NoiseAlarm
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
        | BuildingKind::Bed => false,
    }
}

pub fn walk(
    enemy: &mut Enemy,
    goal: Vec2,
    pace: f32,
    all: &[Enemy],
    around: &Surroundings<impl Ground>,
) {
    let at = enemy.position.xz();
    let ahead = (goal - at).normalize_or_zero();
    let direction = (ahead + separation(enemy, all)).clamp_length_max(1.0);
    let wanted = direction * enemy.kind.spec().speed * pace * TICK_SECONDS;
    let motion = around.allowed_motion(enemy.position, wanted);
    // Being pushed back by the pack is not being stuck.
    if motion != wanted && motion.dot(ahead) < wanted.dot(ahead) * STUCK_PROGRESS {
        // Stopped by the terrain, let go of a building that cannot be reached.
        enemy.target = around
            .obstacle(enemy.position, wanted)
            .map_or(EnemyTarget::Player, |b| EnemyTarget::Building(b.id));
    }
    put_down(enemy, at + motion, around);
}

/// Pushes away from enemies that are too close, so that a pack does not merge into one.
pub fn separation(enemy: &Enemy, all: &[Enemy]) -> Vec2 {
    all.iter()
        .filter(|other| other.id != enemy.id)
        .map(|other| (enemy.position - other.position).xz())
        .filter(|offset| offset.length_squared() < config::ENEMY_SPACING * config::ENEMY_SPACING)
        .map(|offset| offset.normalize_or_zero() * (1.0 - offset.length() / config::ENEMY_SPACING))
        .sum()
}
