//! How the creatures of the night hunt a player: they wait in the dark, climb trees, come from
//! the side, step back from a blow, and take turns.
//!
//! `enemies.rs` decides what an enemy is after. Whenever that is the player, [`hunt`] runs one tick
//! of its [`Stance`]. Every attack has a wind-up during which its direction is already fixed, so
//! that watching and stepping aside works.

use glam::{Vec2, Vec3, Vec3Swizzles};
use rand_chacha::ChaCha8Rng;

use super::{Ground, building_defense, combat, enemies, movement::slope, random, survival};
use crate::{
    config::{self, TICK_SECONDS},
    model::{
        Building, BuildingKind, Condition, Enemy, EnemyKind, GameEvent, GameState, NodeKind,
        PlayerAction, RunState, Spit, Stance, Strike,
    },
};

/// Everything that a stance needs to know besides the enemy itself.
struct Scene {
    player: Vec3,
    /// From the enemy to the player, along the ground.
    offset: Vec2,
    distance: f32,
    /// Whether another attack may begin now.
    turn: bool,
    /// Factor on every speed.
    pace: f32,
}

/// One tick of an enemy that is after the player.
pub fn hunt(
    state: &mut GameState,
    enemy: &mut Enemy,
    ground: &impl Ground,
    events: &mut Vec<GameEvent>,
) {
    let player = state.player.position;
    let offset = (player - enemy.position).xz();
    let striking = (state.enemies.iter())
        .filter(|other| other.id != enemy.id && other.hp > 0.0 && other.has_the_turn())
        .count();
    let scene = Scene {
        player,
        offset,
        distance: offset.length(),
        turn: striking < config::attackers(state.day_night.day),
        pace: building_defense::pace(state, enemy),
    };
    enemy.wary_ticks = enemy.wary_ticks.saturating_sub(1);
    if sees_a_blow_coming(state, enemy, &scene) {
        enemy.wary_ticks = config::WARY_TICKS;
        let lucky = match enemy.kind {
            EnemyKind::Crawler => config::EVADES,
            EnemyKind::Brute => config::GUARDS,
        };
        if random(&mut state.rng) < lucky && scene.pace > 0.0 {
            enemy.stance = match enemy.kind {
                EnemyKind::Crawler => {
                    events.push(GameEvent::EnemyEvaded { id: enemy.id });
                    Stance::Sidestep {
                        ticks_left: config::SIDESTEP_TICKS,
                        left: random(&mut state.rng) < 0.5,
                    }
                }
                EnemyKind::Brute => Stance::Guard {
                    ticks_left: config::GUARD_TICKS,
                },
            };
        }
    }
    enemy.stance = match enemy.stance {
        Stance::Rush => rush(state, enemy, &scene, ground, events),
        Stance::Lurk { ticks_left } => lurk(state, enemy, ticks_left, &scene, ground),
        Stance::Flank { ticks_left, left } => {
            let side = if left { 1.0 } else { -1.0 };
            // Round the player rather than through the light in front of them.
            let away = (-scene.offset).normalize_or(Vec2::X);
            let goal = player.xz()
                + away.rotate(Vec2::from_angle(side * 0.9)) * (config::CIRCLE_DISTANCE + 0.5);
            let there = go(state, enemy, goal, 1.1, &scene, ground);
            let close = scene.distance < config::CIRCLE_DISTANCE + 1.0;
            if ticks_left <= 1 || close || !there {
                circle(&mut state.rng)
            } else {
                Stance::Flank {
                    ticks_left: ticks_left - 1,
                    left,
                }
            }
        }
        Stance::Climb { node } => climb(state, enemy, node, &scene, ground),
        Stance::Perch { node, ticks_left } => {
            perch(state, enemy, node, ticks_left, &scene, ground, events)
        }
        Stance::Circle { ticks_left, left } => {
            let side = if left { 1.0 } else { -1.0 };
            let around = scene.offset.perp().normalize_or(Vec2::X) * side;
            let inwards = scene.offset.normalize_or_zero()
                * ((scene.distance - config::CIRCLE_DISTANCE) / 2.0).clamp(-1.0, 1.0);
            let goal = enemy.position.xz() + (around + inwards * 1.5).normalize_or_zero() * 2.0;
            let there = go(state, enemy, goal, 0.75, &scene, ground);
            face(enemy, scene.offset);
            if ticks_left > 1 {
                Stance::Circle {
                    ticks_left: ticks_left - 1,
                    left: left == there,
                }
            } else {
                attack_or_wait(state, enemy, &scene, ground, events)
            }
        }
        Stance::Windup { strike, ticks_left } => {
            if ticks_left > 1 {
                // Follows the player for the first half; after that the way is fixed.
                if ticks_left > strike.spec().windup_ticks / 2 {
                    face(enemy, scene.offset);
                }
                Stance::Windup {
                    strike,
                    ticks_left: ticks_left - 1,
                }
            } else {
                begin(state, enemy, strike, &scene, events)
            }
        }
        Stance::Strike {
            strike,
            ticks_left,
            landed,
        } => deliver(
            state, enemy, strike, ticks_left, landed, &scene, ground, events,
        ),
        Stance::Recover { ticks_left } if ticks_left > 1 => {
            // Whoever was up a tree falls down.
            slide(state, enemy, Vec2::ZERO, ground);
            Stance::Recover {
                ticks_left: ticks_left - 1,
            }
        }
        // There is no time for games while the ship is about to leave.
        Stance::Recover { .. } if matches!(state.run, RunState::Departing { .. }) => Stance::Rush,
        Stance::Recover { .. } => after_a_strike(&mut state.rng, enemy),
        Stance::Sidestep { ticks_left, left } => {
            let side = if left { 1.0 } else { -1.0 };
            let way = scene.offset.perp().normalize_or(Vec2::X) * side
                - scene.offset.normalize_or_zero() * 0.8;
            let speed = config::SIDESTEP_SPEED * scene.pace;
            slide(state, enemy, way.normalize_or_zero() * speed, ground);
            if ticks_left > 1 {
                Stance::Sidestep {
                    ticks_left: ticks_left - 1,
                    left,
                }
            } else {
                // The player has just missed: a good moment.
                attack_or_wait(state, enemy, &scene, ground, events)
            }
        }
        Stance::Guard { ticks_left } if ticks_left > 1 => {
            face(enemy, scene.offset);
            Stance::Guard {
                ticks_left: ticks_left - 1,
            }
        }
        Stance::Guard { .. } => attack_or_wait(state, enemy, &scene, ground, events),
        Stance::Retreat { ticks_left } => {
            let away = enemy.position.xz() - scene.offset.normalize_or(Vec2::X) * 6.0;
            let there = go(state, enemy, away, 1.45, &scene, ground);
            if ticks_left > 1 && there && scene.distance < config::LURK_DISTANCE {
                Stance::Retreat {
                    ticks_left: ticks_left - 1,
                }
            } else {
                wait(&mut state.rng)
            }
        }
    };
}

/// Whether the player has just begun a swing at somebody who could still do something about it.
fn sees_a_blow_coming(state: &GameState, enemy: &Enemy, scene: &Scene) -> bool {
    const NOTICED: u32 = config::ATTACK_TICKS - 3;
    let swings = matches!(state.player.action, PlayerAction::Attack { ticks_left }
        if ticks_left == NOTICED);
    let free = match enemy.stance {
        Stance::Rush | Stance::Flank { .. } | Stance::Circle { .. } => true,
        Stance::Lurk { .. }
        | Stance::Climb { .. }
        | Stance::Perch { .. }
        | Stance::Windup { .. }
        | Stance::Strike { .. }
        | Stance::Recover { .. }
        | Stance::Sidestep { .. }
        | Stance::Guard { .. }
        | Stance::Retreat { .. } => false,
    };
    let (sin, cos) = state.player.yaw.sin_cos();
    let towards = Vec2::new(-sin, -cos).dot(-scene.offset) > 0.4 * scene.distance;
    swings && free && towards && enemy.wary_ticks == 0 && scene.distance < 3.6
}

fn span(rng: &mut ChaCha8Rng, (least, more): (u32, u32)) -> u32 {
    least + (random(rng) * more as f32) as u32
}

fn wait(rng: &mut ChaCha8Rng) -> Stance {
    Stance::Lurk {
        ticks_left: span(rng, config::LURK_TICKS),
    }
}

fn circle(rng: &mut ChaCha8Rng) -> Stance {
    Stance::Circle {
        ticks_left: span(rng, config::CIRCLE_TICKS),
        left: random(rng) < 0.5,
    }
}

fn windup(enemy: &Enemy, strike: Strike, events: &mut Vec<GameEvent>) -> Stance {
    events.push(GameEvent::EnemyThreatens {
        id: enemy.id,
        strike,
    });
    Stance::Windup {
        strike,
        ticks_left: strike.spec().windup_ticks,
    }
}

/// Straight at the player.
fn rush(
    state: &mut GameState,
    enemy: &mut Enemy,
    scene: &Scene,
    ground: &impl Ground,
    events: &mut Vec<GameEvent>,
) -> Stance {
    face(enemy, scene.offset);
    let strike = enemy.kind.plain_strike();
    if combat::within_melee(enemy.position, scene.player, strike.spec().to) {
        if scene.turn {
            return windup(enemy, strike, events);
        }
        return circle(&mut state.rng);
    }
    if scene.pace > 0.0 {
        let around = enemies::surroundings(state, ground);
        enemies::walk(
            enemy,
            scene.player.xz(),
            scene.pace,
            &state.enemies,
            &around,
        );
    }
    Stance::Rush
}

/// Waits behind a tree, then makes a plan.
fn lurk(
    state: &mut GameState,
    enemy: &mut Enemy,
    ticks_left: u32,
    scene: &Scene,
    ground: &impl Ground,
) -> Stance {
    let place = hiding_place(state, enemy, scene);
    let left = place.distance(enemy.position.xz());
    if left > 0.4 {
        go(state, enemy, place, 0.8, scene, ground);
    }
    if left <= 1.5 {
        face(enemy, scene.offset);
    }
    if ticks_left > 1 {
        return Stance::Lurk {
            ticks_left: ticks_left - 1,
        };
    }
    let roll = random(&mut state.rng);
    // Walls have to be broken, and only going straight does that.
    let behind_walls = state.is_roofed(scene.player);
    match enemy.kind {
        EnemyKind::Brute => Stance::Rush,
        EnemyKind::Crawler if behind_walls && roll < 0.7 => Stance::Rush,
        EnemyKind::Crawler => {
            if roll < 0.45
                && let Some(node) = tree_to_climb(state, enemy, scene, ground)
            {
                return Stance::Climb { node };
            }
            if roll < 0.8 {
                Stance::Flank {
                    ticks_left: config::FLANK_TICKS,
                    left: random(&mut state.rng) < 0.5,
                }
            } else {
                Stance::Rush
            }
        }
    }
}

/// The far side of the best tree, or somewhere on a ring around the player.
fn hiding_place(state: &GameState, enemy: &Enemy, scene: &Scene) -> Vec2 {
    let at = enemy.position.xz();
    let player = scene.player.xz();
    let cover = (state.nodes_near(at, 8.0))
        .filter(|node| matches!(node.kind, NodeKind::Tree | NodeKind::Rock))
        .map(|node| (node.position.xz(), node.kind.radius()))
        .filter(|(middle, _)| {
            (config::LURK_DISTANCE * 0.7..config::LURK_DISTANCE * 1.6)
                .contains(&middle.distance(player))
                && !is_bright(state, *middle)
        })
        .min_by(|a, b| (a.0.distance_squared(at)).total_cmp(&b.0.distance_squared(at)));
    if let Some((middle, radius)) = cover {
        let behind = (middle - player).normalize_or(Vec2::X);
        return middle + behind * (radius + config::BODY_RADIUS + 0.15);
    }
    let away = (at - player).normalize_or(Vec2::from_angle(enemy.id.0 as f32 * 2.4));
    player + away * config::LURK_DISTANCE
}

/// Whether light falls on a place that keeps the careful ones away.
fn is_bright(state: &GameState, at: Vec2) -> bool {
    let carried = state.player.light.is_some()
        && state.player.position.xz().distance(at) < config::TORCH_FEAR;
    carried
        || state.buildings.iter().any(|building| {
            let burns = building.kind == BuildingKind::Campfire
                && matches!(building.condition, Condition::Active { .. });
            burns && building.centre().distance(at) < config::FIRE_RANGE
        })
}

/// A tree between the enemy and the player, or not far beside.
fn tree_to_climb(
    state: &GameState,
    enemy: &Enemy,
    scene: &Scene,
    ground: &impl Ground,
) -> Option<u32> {
    let at = enemy.position.xz();
    let player = scene.player.xz();
    let taken = |index: usize| {
        (state.enemies.iter()).any(|other| match other.stance {
            Stance::Climb { node } | Stance::Perch { node, .. } => node as usize == index,
            Stance::Rush
            | Stance::Lurk { .. }
            | Stance::Flank { .. }
            | Stance::Circle { .. }
            | Stance::Windup { .. }
            | Stance::Strike { .. }
            | Stance::Recover { .. }
            | Stance::Sidestep { .. }
            | Stance::Guard { .. }
            | Stance::Retreat { .. } => false,
        })
    };
    (state.grid.near(at, config::CLIMB_RANGE, state.nodes.len()))
        .filter(|&index| {
            let node = &state.nodes[index];
            let place = node.position.xz();
            node.kind == NodeKind::Tree
                && node.stands()
                && place.distance(at) < config::CLIMB_RANGE
                && (3.5..config::POUNCE_RANGE + 3.0).contains(&place.distance(player))
                && !taken(index)
                && slope(ground, node.position).length() < config::MAX_SLOPE
        })
        .min_by(|a, b| {
            let far = |i: &usize| state.nodes[*i].position.xz().distance(player);
            far(a).total_cmp(&far(b))
        })
        .map(|index| index as u32)
}

/// Where an enemy clings to a trunk, on the side that `towards` points to.
fn on_the_trunk(state: &GameState, node: u32, towards: Vec2) -> Option<Vec3> {
    let node = (state.nodes.get(node as usize)).filter(|node| node.stands())?;
    let middle = node.position.xz();
    let side = (towards - middle).normalize_or(Vec2::X);
    let at = middle + side * (node.kind.radius() + config::BODY_RADIUS + 0.02);
    Some(Vec3::new(at.x, node.position.y, at.y))
}

fn climb(
    state: &mut GameState,
    enemy: &mut Enemy,
    node: u32,
    scene: &Scene,
    ground: &impl Ground,
) -> Stance {
    // Felled in the meantime.
    let Some(foot) = on_the_trunk(state, node, enemy.position.xz()) else {
        return Stance::Rush;
    };
    let left = foot.xz().distance(enemy.position.xz());
    let floor = ground.height_at(enemy.position.x, enemy.position.z);
    let climbing = enemy.position.y > floor + 0.05;
    if left > 0.6 && !climbing {
        // On the way.
        return if go(state, enemy, foot.xz(), 1.2, scene, ground) || left < 1.6 {
            Stance::Climb { node }
        } else {
            circle(&mut state.rng)
        };
    }
    face(enemy, scene.offset);
    let step = config::CLIMB_SPEED * TICK_SECONDS * scene.pace.max(0.3);
    enemy.position.x = foot.x;
    enemy.position.z = foot.z;
    enemy.position.y = enemy.position.y.max(foot.y) + step;
    if enemy.position.y < foot.y + config::PERCH_HEIGHT {
        Stance::Climb { node }
    } else {
        Stance::Perch {
            node,
            ticks_left: config::PERCH_TICKS,
        }
    }
}

fn perch(
    state: &mut GameState,
    enemy: &mut Enemy,
    node: u32,
    ticks_left: u32,
    scene: &Scene,
    ground: &impl Ground,
    events: &mut Vec<GameEvent>,
) -> Stance {
    // Round the trunk, to the side of the player.
    let towards = enemy.position.xz() + scene.offset.normalize_or_zero() * 0.06;
    let Some(hold) = on_the_trunk(state, node, towards) else {
        return Stance::Recover {
            ticks_left: config::CRASH_TICKS,
        };
    };
    enemy.position.x = hold.x;
    enemy.position.z = hold.z;
    face(enemy, scene.offset);
    let settled = ticks_left + config::seconds(1) < config::PERCH_TICKS;
    if settled && scene.turn && !state.is_roofed(scene.player) {
        if scene.distance <= config::POUNCE_RANGE && scene.distance > 1.0 {
            return windup(enemy, Strike::Pounce, events);
        }
        if scene.distance <= Strike::Spit.spec().to && is_clear(state, enemy, scene, ground) {
            return windup(enemy, Strike::Spit, events);
        }
    }
    if ticks_left > 1 {
        Stance::Perch {
            node,
            ticks_left: ticks_left - 1,
        }
    } else {
        // Down again, and somewhere else.
        Stance::Flank {
            ticks_left: config::FLANK_TICKS,
            left: random(&mut state.rng) < 0.5,
        }
    }
}

/// Chooses an attack that fits the distance, if it is this one's turn.
fn attack_or_wait(
    state: &mut GameState,
    enemy: &mut Enemy,
    scene: &Scene,
    ground: &impl Ground,
    events: &mut Vec<GameEvent>,
) -> Stance {
    if !scene.turn {
        return circle(&mut state.rng);
    }
    let level = (enemy.position.y - scene.player.y).abs() <= config::MELEE_HEIGHT;
    let clear = is_clear(state, enemy, scene, ground);
    let roofed = state.is_roofed(scene.player);
    let suits = |strike: &Strike| {
        let spec = strike.spec();
        let near = (spec.from..=spec.to).contains(&scene.distance);
        let moves = scene.pace > 0.0;
        near && match strike {
            Strike::Bite | Strike::Sweep | Strike::Slam => level,
            Strike::Lunge | Strike::Charge => level && moves && clear,
            Strike::Pounce => moves && clear && !roofed,
            Strike::Spit => clear,
        }
    };
    let choices = enemy.kind.strikes();
    let fitting = choices.iter().filter(|strike| suits(strike)).count();
    if fitting == 0 {
        // Too far away, or something is in between.
        return if scene.distance > config::LURK_DISTANCE {
            wait(&mut state.rng)
        } else {
            Stance::Rush
        };
    }
    // Now and then it only pretends.
    if enemy.kind == EnemyKind::Crawler && random(&mut state.rng) < 0.18 {
        return Stance::Sidestep {
            ticks_left: config::SIDESTEP_TICKS / 2,
            left: random(&mut state.rng) < 0.5,
        };
    }
    let nth = (random(&mut state.rng) * fitting as f32) as usize;
    let mut left = nth.min(fitting - 1);
    for strike in choices {
        if suits(strike) {
            if left == 0 {
                return windup(enemy, *strike, events);
            }
            left -= 1;
        }
    }
    Stance::Rush
}

/// Whether nothing solid is between the chests of the two.
fn is_clear(state: &GameState, enemy: &Enemy, scene: &Scene, ground: &impl Ground) -> bool {
    let from = enemy.position + Vec3::Y * 1.1;
    let to = scene.player + Vec3::Y * 1.2;
    let steps = (from.distance(to) / 0.4).ceil().max(1.0) as u32;
    (1..steps).all(|i| {
        let at = from.lerp(to, i as f32 / steps as f32);
        // The tree that it holds on to is beside it, not in front.
        let own = i < 3 && enemy.is_up_a_tree();
        own || !is_solid(state, at, ground)
    })
}

/// Whether a point is in the ground, a tree or a building.
fn is_solid(state: &GameState, at: Vec3, ground: &impl Ground) -> bool {
    at.y <= ground.height_at(at.x, at.z)
        || (state.nodes_near(at.xz(), config::NODE_RADIUS))
            .any(|node| node.position.xz().distance(at.xz()) < node.kind.radius() * 0.8)
        || state.buildings.iter().any(|b| holds(b, at, ground))
}

fn holds(building: &Building, at: Vec3, ground: &impl Ground) -> bool {
    if building.distance(at.xz()) > 0.0 {
        return false;
    }
    let foot = super::structures::foot(&building.spot, ground);
    let local = building.spot.local(at.xz());
    let up = at.y - foot;
    let flat = (building.kind.parts(building.condition).iter()).any(|part| {
        (part.min.x..=part.max.x).contains(&local.x)
            && (part.min.y..=part.max.y).contains(&up)
            && (part.min.z..=part.max.z).contains(&local.y)
    });
    let sloped = building.kind.slope(local.y);
    flat || sloped.is_some_and(|(height, thick)| (height - thick..=height).contains(&up))
}

/// The wind-up is over.
fn begin(
    state: &mut GameState,
    enemy: &mut Enemy,
    strike: Strike,
    scene: &Scene,
    events: &mut Vec<GameEvent>,
) -> Stance {
    events.push(GameEvent::EnemyStrikes {
        id: enemy.id,
        strike,
    });
    match strike {
        Strike::Pounce => {
            // In an arc to where the player stands, and a little ahead of somebody who runs in a
            // straight line. Walking aside is enough to be missed.
            let speed = 9.5;
            let time = (scene.distance / speed).clamp(0.35, 1.1);
            let lead = state.player.velocity.xz() * time * 0.1;
            let way = scene.offset + lead;
            let rise = scene.player.y - enemy.position.y;
            enemy.velocity = Vec3::new(
                way.x / time,
                rise / time + 0.5 * config::GRAVITY * time,
                way.y / time,
            );
            face(enemy, way);
        }
        Strike::Spit => {
            let from = enemy.position + Vec3::Y * 1.0 + enemy.facing.extend(0.0).xzy() * 0.5;
            let to = scene.player + Vec3::Y * 1.1;
            let time = from.distance(to) / config::SPIT_SPEED;
            // Aimed at where the player stands now: whoever keeps moving is missed.
            let velocity =
                (to - from) / time.max(0.05) + Vec3::Y * 0.5 * config::GRAVITY * SPIT_WEIGHT * time;
            state.spits.push(Spit {
                position: from,
                velocity,
                ticks_left: config::SPIT_TICKS,
            });
        }
        Strike::Bite | Strike::Lunge | Strike::Sweep | Strike::Charge | Strike::Slam => {}
    }
    Stance::Strike {
        strike,
        ticks_left: strike.spec().ticks,
        landed: false,
    }
}

/// Venom falls more slowly than a body.
const SPIT_WEIGHT: f32 = 0.35;

#[allow(clippy::too_many_arguments)]
fn deliver(
    state: &mut GameState,
    enemy: &mut Enemy,
    strike: Strike,
    ticks_left: u32,
    mut landed: bool,
    scene: &Scene,
    ground: &impl Ground,
    events: &mut Vec<GameEvent>,
) -> Stance {
    let spec = strike.spec();
    let recover = |ticks_left| Stance::Recover { ticks_left };
    let mut over = ticks_left <= 1;
    match strike {
        Strike::Pounce => {
            let floor = |state: &GameState, at: Vec3| {
                enemies::surroundings(state, ground).floor_at(at.xz(), at.y)
            };
            enemy.velocity.y -= config::GRAVITY * TICK_SECONDS;
            let wanted = enemy.velocity.xz() * TICK_SECONDS;
            let motion =
                enemies::surroundings(state, ground).allowed_motion(enemy.position, wanted);
            let high = enemy.position.y > floor(state, enemy.position) + 2.5;
            // High up there is nothing in the way but walls.
            let motion = if high && !walled(state, enemy, wanted, ground) {
                wanted
            } else {
                motion
            };
            enemy.position += Vec3::new(motion.x, enemy.velocity.y * TICK_SECONDS, motion.y);
            let bottom = floor(state, enemy.position);
            if enemy.velocity.y <= 0.0 && enemy.position.y <= bottom {
                enemy.position.y = bottom;
                over = true;
            }
        }
        Strike::Bite | Strike::Lunge | Strike::Sweep | Strike::Charge => {
            let velocity = enemy.facing * spec.speed * scene.pace;
            let went = slide(state, enemy, velocity, ground);
            if strike == Strike::Charge && went < 0.2 && scene.pace > 0.0 {
                crash(state, enemy, ground, events);
                return recover(config::CRASH_TICKS);
            }
        }
        Strike::Spit | Strike::Slam => {}
    }
    let offset = (state.player.position - enemy.position).xz();
    let in_front = offset.length() < 0.6 || offset.normalize_or_zero().dot(enemy.facing) > 0.35;
    let near = combat::within_melee(enemy.position, state.player.position, spec.reach);
    let hits = match strike {
        Strike::Bite | Strike::Lunge | Strike::Sweep | Strike::Charge => near && in_front,
        Strike::Pounce => near && enemy.velocity.y < 0.0,
        Strike::Slam => near && state.player.grounded,
        Strike::Spit => false,
    };
    if hits && !landed {
        landed = true;
        let damage = enemy.kind.spec().damage * spec.damage_factor;
        combat::hurt_player(&mut state.player, damage, events);
    }
    if over {
        if strike == Strike::Pounce {
            enemy.velocity = Vec3::ZERO;
        }
        return recover(spec.recovery_ticks);
    }
    Stance::Strike {
        strike,
        ticks_left: ticks_left - 1,
        landed,
    }
}

/// Whether a wall is right in the way of somebody in the air.
fn walled(state: &GameState, enemy: &Enemy, motion: Vec2, ground: &impl Ground) -> bool {
    let ahead = enemy.position.xz() + motion + motion.normalize_or_zero() * config::BODY_RADIUS;
    let chest = Vec3::new(ahead.x, enemy.position.y + 0.8, ahead.y);
    state.buildings.iter().any(|b| holds(b, chest, ground))
}

/// A charge that ends at a wall shakes the wall.
fn crash(
    state: &mut GameState,
    enemy: &mut Enemy,
    ground: &impl Ground,
    events: &mut Vec<GameEvent>,
) {
    let ahead = enemy.facing * 0.5;
    let hit = (enemies::surroundings(state, ground).obstacle(enemy.position, ahead)).map(|b| b.id);
    if let Some(building) = state.buildings.iter_mut().find(|b| Some(b.id) == hit) {
        let damage = enemy.kind.spec().damage * config::CRASH_FACTOR;
        combat::hurt_building(building, damage, events);
    }
}

fn after_a_strike(rng: &mut ChaCha8Rng, enemy: &Enemy) -> Stance {
    let roll = random(rng);
    match enemy.kind {
        EnemyKind::Crawler if roll < 0.35 => Stance::Retreat {
            ticks_left: config::RETREAT_TICKS,
        },
        EnemyKind::Crawler => circle(rng),
        EnemyKind::Brute if roll < 0.4 => circle(rng),
        EnemyKind::Brute => Stance::Rush,
    }
}

fn face(enemy: &mut Enemy, towards: Vec2) {
    /// In radians per tick.
    const TURN: f32 = 0.2;
    let angle = enemy.facing.angle_to(towards.normalize_or(enemy.facing));
    let turn = Vec2::from_angle(angle.clamp(-TURN, TURN));
    enemy.facing = turn.rotate(enemy.facing).normalize_or(Vec2::Y);
}

/// Walks towards a place without caring for what is in the way. Returns whether it got on.
fn go(
    state: &GameState,
    enemy: &mut Enemy,
    goal: Vec2,
    share: f32,
    scene: &Scene,
    ground: &impl Ground,
) -> bool {
    let ahead = (goal - enemy.position.xz()).normalize_or_zero();
    let way = (ahead + enemies::separation(enemy, &state.enemies)).clamp_length_max(1.0);
    face(enemy, ahead);
    let speed = enemy.kind.spec().speed * share * scene.pace;
    let went = slide(state, enemy, way * speed, ground);
    went > 0.2 || scene.pace == 0.0
}

/// Moves along the ground, and falls down to it. Returns the share of the way that was free.
fn slide(state: &GameState, enemy: &mut Enemy, velocity: Vec2, ground: &impl Ground) -> f32 {
    let around = enemies::surroundings(state, ground);
    let wanted = velocity * TICK_SECONDS;
    let motion = around.allowed_motion(enemy.position, wanted);
    enemies::put_down(enemy, enemy.position.xz() + motion, &around);
    let length = wanted.length();
    if length > 0.0 {
        motion.length() / length
    } else {
        1.0
    }
}

/// A blow or a bolt from `from` hits an enemy, which reacts to it.
pub fn struck(enemy: &mut Enemy, from: Vec3, damage: f32, events: &mut Vec<GameEvent>) {
    let towards = (from - enemy.position).xz().normalize_or(enemy.facing);
    let guarded = matches!(enemy.stance, Stance::Guard { .. }) && towards.dot(enemy.facing) > 0.2;
    if guarded {
        events.push(GameEvent::EnemyGuarded { id: enemy.id });
        combat::hurt_enemy(enemy, damage * config::GUARD_FACTOR, events);
        return;
    }
    combat::hurt_enemy(enemy, damage, events);
    let hurt = enemy.hp < enemy.kind.spec().max_hp * config::COWARD_HP;
    enemy.stance = match (enemy.kind, enemy.stance) {
        // Down from the tree.
        (_, Stance::Climb { .. } | Stance::Perch { .. }) => Stance::Recover {
            ticks_left: config::CRASH_TICKS,
        },
        (EnemyKind::Crawler, Stance::Windup { .. }) => Stance::Recover { ticks_left: 24 },
        (EnemyKind::Crawler, Stance::Rush | Stance::Circle { .. } | Stance::Lurk { .. })
            if hurt && enemy.id.0.is_multiple_of(2) =>
        {
            Stance::Retreat {
                ticks_left: config::RETREAT_TICKS,
            }
        }
        (_, Stance::Lurk { .. }) => Stance::Rush,
        (EnemyKind::Crawler | EnemyKind::Brute, stance) => stance,
    };
}

/// Moves the venom in the air.
pub fn fly(state: &mut GameState, ground: &impl Ground, events: &mut Vec<GameEvent>) {
    let mut index = 0;
    while index < state.spits.len() {
        let spit = &mut state.spits[index];
        spit.velocity.y -= config::GRAVITY * SPIT_WEIGHT * TICK_SECONDS;
        spit.position += spit.velocity * TICK_SECONDS;
        spit.ticks_left -= 1;
        let spit = *spit;
        let chest = state.player.position + Vec3::Y * 1.0;
        let offset = spit.position - chest;
        let hit = offset.xz().length() < config::SPIT_RADIUS && offset.y.abs() < 0.95;
        if hit && !state.player.is_dodging() {
            let damage = EnemyKind::Crawler.spec().damage * Strike::Spit.spec().damage_factor;
            combat::wound(&mut state.player, damage, events);
            survival::poison(&mut state.player, events);
        }
        let gone = hit && !state.player.is_dodging()
            || spit.ticks_left == 0
            || is_solid(state, spit.position, ground);
        if gone {
            events.push(GameEvent::SpitBurst(spit.position));
            state.spits.swap_remove(index);
        } else {
            index += 1;
        }
    }
}
