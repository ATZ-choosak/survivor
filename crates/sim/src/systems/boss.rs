//! Boss behaviour: patrol, chase, then telegraph, attack and stagger in turn.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, Vec3Swizzles};
use rand_chacha::ChaCha8Rng;

use super::{Ground, cave_env, combat, movement::Surroundings, random, stalker};
use crate::{
    config::{self, TICK_SECONDS},
    model::{Boss, BossAttack, BossState, GameEvent, GameState, Player},
};

/// Below this share of the wanted distance, a boss counts as stopped.
const STUCK_PROGRESS: f32 = 0.2;

pub fn step(state: &mut GameState, ground: &impl Ground, events: &mut Vec<GameEvent>) {
    for index in 0..state.bosses.len() {
        let mut boss = state.bosses[index].clone();
        // Beaten in this very tick, or long ago.
        if boss.hp <= 0.0 {
            continue;
        }
        if let Some(plan) = cave_env::lair_at(boss.home).and_then(cave_env::plan) {
            let at_ease = match boss.state {
                BossState::Patrol { .. }
                | BossState::Chase
                | BossState::Stalk { .. }
                | BossState::Search { .. }
                | BossState::Flee { .. } => true,
                BossState::Telegraph { .. }
                | BossState::Attack { .. }
                | BossState::Stagger { .. }
                | BossState::Defeated => false,
            };
            if at_ease {
                boss.state = stalker::step(&mut boss, plan, state, ground, events);
                state.bosses[index] = boss;
                continue;
            }
        }
        boss.state = match boss.state {
            BossState::Patrol { .. } | BossState::Chase | BossState::Telegraph { .. }
                if stalker::is_dazzled(&boss, state) =>
            {
                events.push(GameEvent::BossFlees(boss.kind));
                BossState::Flee {
                    ticks_left: config::FLEE_TICKS,
                }
            }
            BossState::Flee { ticks_left } if ticks_left > 1 => {
                let around = surroundings(state, ground);
                let (home, speed) = (boss.home.xz(), boss.kind.spec().speed);
                walk(&mut boss, home, speed * 1.6, &around);
                BossState::Flee {
                    ticks_left: ticks_left - 1,
                }
            }
            BossState::Flee { .. } => BossState::Patrol {
                waypoint: boss.home,
            },
            // Only in lairs.
            BossState::Stalk { .. } | BossState::Search { .. } => BossState::Chase,
            BossState::Patrol { waypoint } => patrol(&mut boss, waypoint, state, ground),
            BossState::Chase => chase(&mut boss, state, ground),
            BossState::Telegraph { attack, ticks_left } if ticks_left > 1 => BossState::Telegraph {
                attack,
                ticks_left: ticks_left - 1,
            },
            BossState::Telegraph { attack, .. } => BossState::Attack {
                attack,
                ticks_left: attack.spec().attack_ticks,
            },
            BossState::Attack { attack, ticks_left } => {
                perform(&mut boss, attack, ticks_left, state, ground, events)
            }
            BossState::Stagger { ticks_left } if ticks_left > 1 => BossState::Stagger {
                ticks_left: ticks_left - 1,
            },
            BossState::Stagger { .. } => BossState::Chase,
            BossState::Defeated => BossState::Defeated,
        };
        state.bosses[index] = boss;
    }
}

/// Wanders around its home and recovers until it sees the player.
fn patrol(
    boss: &mut Boss,
    waypoint: Vec3,
    state: &mut GameState,
    ground: &impl Ground,
) -> BossState {
    let player = state.player.position.xz();
    if player.distance(boss.position.xz()) <= config::BOSS_SIGHT
        && player.distance(boss.home.xz()) <= config::BOSS_LEASH
    {
        return BossState::Chase;
    }
    let max_hp = boss.kind.spec().max_hp;
    let healed = max_hp * config::BOSS_HEAL_PER_SECOND * TICK_SECONDS;
    boss.hp = (boss.hp + healed).min(max_hp);

    let speed = boss.kind.spec().speed / 2.0;
    let around = surroundings(state, ground);
    let wanted = (waypoint - boss.position)
        .xz()
        .clamp_length_max(speed * TICK_SECONDS);
    let obstructed = around.obstacle(boss.position, wanted).is_some();
    let moving = walk(boss, waypoint.xz(), speed, &around);
    if !moving && obstructed {
        return telegraph(boss, BossAttack::Swipe);
    }
    if moving && boss.position.xz().distance(waypoint.xz()) > 0.5 {
        BossState::Patrol { waypoint }
    } else {
        BossState::Patrol {
            waypoint: random_waypoint(boss.home, &mut state.rng),
        }
    }
}

fn chase(boss: &mut Boss, state: &mut GameState, ground: &impl Ground) -> BossState {
    let player = state.player.position;
    if gives_up(boss, player) {
        return BossState::Patrol {
            waypoint: boss.home,
        };
    }
    let offset = (player - boss.position).xz();
    if offset != Vec2::ZERO {
        boss.facing = offset.normalize();
    }
    if (player.y - boss.position.y).abs() <= config::MELEE_HEIGHT
        && let Some(attack) = choose_attack(boss, offset.length(), &mut state.rng)
    {
        return telegraph(boss, attack);
    }
    let around = surroundings(state, ground);
    let rage = if boss.is_raging() {
        config::LORD_RAGE_SPEED
    } else {
        1.0
    };
    let speed = boss.kind.spec().speed * rage;
    let wanted = boss.facing * speed * TICK_SECONDS;
    // Checked before moving: afterwards the boss may already have slid along it.
    let obstructed = around.obstacle(boss.position, wanted).is_some();
    if !walk(boss, player.xz(), speed, &around) && obstructed {
        return telegraph(boss, BossAttack::Swipe);
    }
    BossState::Chase
}

pub(super) fn telegraph(boss: &Boss, attack: BossAttack) -> BossState {
    let ticks = attack.spec().telegraph_ticks;
    let (part, whole) = config::LORD_RAGE_TELEGRAPH;
    BossState::Telegraph {
        attack,
        ticks_left: if boss.is_raging() {
            ticks * part / whole
        } else {
            ticks
        },
    }
}

/// One of the attacks that suit this distance, at random.
pub(super) fn choose_attack(
    boss: &Boss,
    distance: f32,
    rng: &mut ChaCha8Rng,
) -> Option<BossAttack> {
    let suitable = || {
        (boss.kind.attacks().iter())
            .filter(|attack| (attack.spec().from..=attack.spec().to).contains(&distance))
    };
    let count = suitable().count();
    // Draws nothing without a choice to make.
    let pick = if count > 1 {
        ((random(rng) * count as f32) as usize).min(count - 1)
    } else {
        0
    };
    suitable().nth(pick).copied()
}

fn perform(
    boss: &mut Boss,
    attack: BossAttack,
    ticks_left: u32,
    state: &mut GameState,
    ground: &impl Ground,
    events: &mut Vec<GameEvent>,
) -> BossState {
    let spec = attack.spec();
    let damage = boss.kind.spec().damage * spec.damage_factor;
    let recover = BossState::Stagger {
        ticks_left: spec.recovery_ticks,
    };
    let first_tick = ticks_left == spec.attack_ticks;
    match attack {
        BossAttack::Swipe if first_tick => {
            if combat::in_arc(
                boss.position,
                boss.facing,
                state.player.position,
                spec.reach,
            ) {
                combat::hurt_player(&mut state.player, damage, events);
            }
            for building in &mut state.buildings {
                let centre = building.cell.centre();
                let offset = centre - boss.position.xz();
                let rise = ground.height_at(centre.x, centre.y) - boss.position.y;
                if building.cell.distance(boss.position.xz()) <= spec.reach
                    && offset.dot(boss.facing) > 0.0
                    && rise.abs() <= config::MELEE_HEIGHT
                {
                    combat::hurt_building(building, damage, events);
                }
            }
        }
        BossAttack::Slam if first_tick => {
            let player = &mut state.player;
            if player.grounded && combat::within_melee(boss.position, player.position, spec.reach) {
                combat::hurt_player(player, damage, events);
            }
        }
        BossAttack::Swipe | BossAttack::Slam => {}
        BossAttack::Charge => {
            let motion = boss.facing * config::BOSS_CHARGE_SPEED * TICK_SECONDS;
            let around = surroundings(state, ground);
            let hit_building = around
                .obstacle(boss.position, motion)
                .map(|building| building.id);
            let allowed = around.allowed_motion(boss.position, motion);
            if let Some(id) = hit_building {
                if let Some(building) = state.buildings.iter_mut().find(|b| b.id == id) {
                    combat::hurt_building(building, damage, events);
                }
                return crash();
            }
            if allowed.distance(motion) > motion.length() * 0.5 {
                let to = boss.position.xz() + motion;
                // It stops short of deep water by itself.
                let deep = ground.height_at(to.x, to.y) < -config::MAX_WADE_DEPTH;
                return if deep { recover } else { crash() };
            }
            shift(boss, allowed, ground);
            if touches(boss, &state.player) {
                combat::hurt_player(&mut state.player, damage, events);
                // A dodge lets the charge pass through.
                if !state.player.is_dodging() {
                    return recover;
                }
            }
        }
    }
    if ticks_left > 1 {
        BossState::Attack {
            attack,
            ticks_left: ticks_left - 1,
        }
    } else {
        recover
    }
}

fn crash() -> BossState {
    BossState::Stagger {
        ticks_left: config::BOSS_CRASH_TICKS,
    }
}

fn touches(boss: &Boss, player: &Player) -> bool {
    let reach = config::BOSS_RADIUS + config::BODY_RADIUS;
    combat::within_melee(boss.position, player.position, reach)
}

/// Judged by where the boss is, so that nobody can hit it from just outside without an answer.
fn gives_up(boss: &Boss, player: Vec3) -> bool {
    let home = boss.home.xz();
    let in_a_fight = combat::within_melee(boss.position, player, BossAttack::Swipe.spec().to);
    let strayed = boss.position.xz().distance(home) > config::BOSS_LEASH && !in_a_fight;
    strayed || player.xz().distance(home) > config::BOSS_LEASH + config::BOSS_SIGHT
}

pub(super) fn surroundings<'a, G: Ground>(
    state: &'a GameState,
    ground: &'a G,
) -> Surroundings<'a, G> {
    Surroundings {
        ground,
        buildings: &state.buildings,
        ship: state.shipyard.position.xz(),
        // Bosses break through any undergrowth.
        nodes: &[],
        grid: &state.grid,
        landmarks: &[],
        deepest: config::MAX_WADE_DEPTH,
    }
}

/// Moves towards `goal`. Returns false when something in the way allows hardly any progress.
pub(super) fn walk(
    boss: &mut Boss,
    goal: Vec2,
    speed: f32,
    around: &Surroundings<impl Ground>,
) -> bool {
    let offset = goal - boss.position.xz();
    let ahead = offset.normalize_or_zero();
    let wanted = offset.clamp_length_max(speed * TICK_SECONDS);
    if ahead != Vec2::ZERO {
        boss.facing = ahead;
    }
    let allowed = around.allowed_motion(boss.position, wanted);
    shift(boss, allowed, around.ground);
    allowed.dot(ahead) >= wanted.length() * STUCK_PROGRESS
}

fn shift(boss: &mut Boss, motion: Vec2, ground: &impl Ground) {
    let to = boss.position.xz() + motion;
    boss.position = Vec3::new(to.x, ground.height_at(to.x, to.y), to.y);
}

fn random_waypoint(home: Vec3, rng: &mut ChaCha8Rng) -> Vec3 {
    let (sin, cos) = (random(rng) * TAU).sin_cos();
    let distance = random(rng) * config::BOSS_PATROL_RADIUS;
    home + Vec3::new(cos, 0.0, sin) * distance
}
