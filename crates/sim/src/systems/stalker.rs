//! How a boss hunts in its lair: it listens, follows from a distance, searches and runs from
//! bright light. Its attacks are the same as in the open, see `systems/boss.rs`.

use glam::{Vec2, Vec3Swizzles};

use super::{
    Ground, boss,
    cave_env::{self, Mark, Plan, TILES, Tile},
    random,
};
use crate::{
    config,
    model::{Boss, BossState, GameEvent, GameState, Puzzle},
};

/// One tick of a boss that is not in the middle of an attack.
pub fn step(
    boss: &mut Boss,
    plan: &Plan,
    state: &mut GameState,
    ground: &impl Ground,
    events: &mut Vec<GameEvent>,
) -> BossState {
    let zone = plan.zone;
    let Some(lair) = state.lair(zone).copied() else {
        return boss.state;
    };
    let doors = lair.doors();
    let player = state.player.position;
    let here = state.below() == Some(zone);
    let distance = player.xz().distance(boss.position.xz());
    let clear = here && plan.is_clear(boss.position.xz(), player.xz(), doors);
    let hidden = state.is_hidden();
    let heard_breath = distance < config::BREATHING_RANGE && !state.player.silent;
    let lit = state.player.light.is_some() || state.is_lit(player);
    let sight = if lit {
        config::LAIR_SIGHT_LIT
    } else {
        config::LAIR_SIGHT_DARK
    };
    let sees = clear
        && if hidden {
            heard_breath
        } else {
            distance < sight
        };
    let heard = state.sound.filter(|sound| {
        here && cave_env::lair_at(sound.at) == Some(zone)
            && sound.at.distance(boss.position) < sound.reach
    });
    let speed = boss.kind.spec().speed;

    if let BossState::Flee { ticks_left } = boss.state {
        if ticks_left > 1 {
            go(
                boss,
                plan,
                state,
                ground,
                plan.mark(Mark::Den).xz(),
                speed * 1.6,
            );
            return BossState::Flee {
                ticks_left: ticks_left - 1,
            };
        }
        return wander(plan, state);
    }
    if is_dazzled(boss, state) {
        events.push(GameEvent::BossFlees(boss.kind));
        return BossState::Flee {
            ticks_left: config::FLEE_TICKS,
        };
    }
    // Everybody knows where the thief is while the temple comes down.
    let hunted = here && matches!(lair.puzzle, Puzzle::Collapsing { .. }) && !hidden;
    let hunt = |events: &mut Vec<GameEvent>| {
        events.push(GameEvent::BossHunts(boss.kind));
        BossState::Chase
    };

    match boss.state {
        BossState::Patrol { waypoint } => {
            if hunted || (sees && distance < config::LAIR_SIGHT_DARK + 1.0) {
                return hunt(events);
            }
            if sees {
                events.push(GameEvent::BossStalks(boss.kind));
                return BossState::Stalk {
                    ticks_left: config::STALK_TICKS,
                };
            }
            if let Some(sound) = heard {
                return BossState::Search {
                    at: sound.at,
                    ticks_left: config::SEARCH_TICKS,
                };
            }
            let max_hp = boss.kind.spec().max_hp;
            let healed = max_hp * config::BOSS_HEAL_PER_SECOND * config::TICK_SECONDS * 0.2;
            boss.hp = (boss.hp + healed).min(max_hp);
            if go(boss, plan, state, ground, waypoint.xz(), speed * 0.5) {
                BossState::Patrol { waypoint }
            } else {
                wander(plan, state)
            }
        }
        BossState::Stalk { ticks_left } => {
            if !here {
                return wander(plan, state);
            }
            if hidden && !heard_breath {
                return BossState::Search {
                    at: player,
                    ticks_left: config::SEARCH_TICKS,
                };
            }
            if ticks_left <= 1 || distance < config::LAIR_SIGHT_DARK || hunted {
                return hunt(events);
            }
            if distance > config::STALK_DISTANCE {
                go(boss, plan, state, ground, player.xz(), speed * 0.8);
            } else {
                face(boss, player.xz());
            }
            BossState::Stalk {
                ticks_left: ticks_left - 1,
            }
        }
        BossState::Search { at, ticks_left } => {
            if hunted || sees {
                return hunt(events);
            }
            if let Some(sound) = heard {
                return BossState::Search {
                    at: sound.at,
                    ticks_left: config::SEARCH_TICKS,
                };
            }
            if go(boss, plan, state, ground, at.xz(), speed * 0.9) {
                return BossState::Search { at, ticks_left };
            }
            if ticks_left > 1 {
                // Looks around.
                let turn = config::TICK_SECONDS * (ticks_left as f32 * 0.02).sin() * 1.6;
                boss.facing = Vec2::from_angle(turn).rotate(boss.facing).normalize();
                return BossState::Search {
                    at,
                    ticks_left: ticks_left - 1,
                };
            }
            wander(plan, state)
        }
        BossState::Chase => {
            if !here {
                return wander(plan, state);
            }
            let lost = (hidden && !heard_breath) || (!clear && distance > 16.0 && !hunted);
            if lost {
                return BossState::Search {
                    at: player,
                    ticks_left: config::SEARCH_TICKS,
                };
            }
            let level = (player.y - boss.position.y).abs() <= config::MELEE_HEIGHT;
            if clear && level {
                face(boss, player.xz());
                if let Some(attack) = boss::choose_attack(boss, distance, &mut state.rng) {
                    return boss::telegraph(boss, attack);
                }
            }
            let rage = if boss.is_raging() {
                config::LORD_RAGE_SPEED
            } else {
                1.0
            };
            go(boss, plan, state, ground, player.xz(), speed * rage);
            BossState::Chase
        }
        BossState::Telegraph { .. }
        | BossState::Attack { .. }
        | BossState::Stagger { .. }
        | BossState::Flee { .. }
        | BossState::Defeated => boss.state,
    }
}

fn face(boss: &mut Boss, at: Vec2) {
    let ahead = (at - boss.position.xz()).normalize_or_zero();
    if ahead != Vec2::ZERO {
        boss.facing = ahead;
    }
}

/// One step along the shortest way. Returns false once it is there, or cannot get there.
fn go(
    boss: &mut Boss,
    plan: &Plan,
    state: &GameState,
    ground: &impl Ground,
    to: Vec2,
    speed: f32,
) -> bool {
    let from = boss.position.xz();
    if from.distance(to) < 1.0 {
        return false;
    }
    let Some(doors) = state.lair(plan.zone).map(|lair| lair.doors()) else {
        return false;
    };
    match plan.next_step(from, to, doors) {
        Some(next) => boss::walk(boss, next, speed, &boss::surroundings(state, ground)),
        None => false,
    }
}

/// Another place to look at, never right at the way in.
fn wander(plan: &Plan, state: &mut GameState) -> BossState {
    let entry = plan.mark(Mark::Entry);
    let mut waypoint = plan.mark(Mark::Den);
    for _ in 0..12 {
        let mut pick = || (random(&mut state.rng) * (TILES - 1) as f32) as i32;
        let tile = (pick(), pick());
        let at = plan.centre(tile);
        if plan.tile(tile.0, tile.1) == Tile::Hall && at.distance(entry.xz()) > 14.0 {
            waypoint = at.extend(plan.floor_at(at)).xzy();
            break;
        }
    }
    BossState::Patrol { waypoint }
}

/// Whether a boss is blinded by a flare.
pub fn is_dazzled(boss: &Boss, state: &GameState) -> bool {
    (state.flares.iter())
        .filter(|flare| flare.position.distance(boss.position) < config::DAZZLE_RANGE)
        .any(|flare| {
            let doors = cave_env::lair_at(boss.position).and_then(|zone| state.lair(zone));
            let plan = cave_env::lair_at(boss.position).and_then(cave_env::plan);
            match (plan, doors) {
                (Some(plan), Some(lair)) => {
                    plan.is_clear(flare.position.xz(), boss.position.xz(), lair.doors())
                }
                (Some(_) | None, _) => true,
            }
        })
}
