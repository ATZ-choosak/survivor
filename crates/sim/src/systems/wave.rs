//! Night waves. How far a wave has come follows from the time of night, so it needs no state.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, Vec3Swizzles};

use super::{Ground, departure, movement::slope, random};
use crate::{
    config,
    model::{DayPhase, Enemy, EnemyKind, GameEvent, GameState, RunState, Stance},
};

/// Places tried for each enemy.
const ATTEMPTS: u32 = 24;

pub fn step(state: &mut GameState, ground: &impl Ground, events: &mut Vec<GameEvent>) {
    let day = state.day_night.day;
    // Everything that lives on the island comes for a ship that is about to leave.
    if let RunState::Departing { ticks_left } = state.run {
        let elapsed = departure::duration(&state.shipyard).saturating_sub(ticks_left);
        let room = state.enemies.len() < config::WAVE_MAX as usize;
        if ticks_left > 0 && elapsed.is_multiple_of(config::DEPARTURE_SPAWN_TICKS) && room {
            let kind = kind(
                day.max(config::BRUTE_FIRST_DAY),
                elapsed / config::DEPARTURE_SPAWN_TICKS,
            );
            spawn(state, kind, state.shipyard.position, ground);
        }
        return;
    }
    let elapsed = state.day_night.elapsed_ticks;
    match state.day_night.phase {
        DayPhase::Day => {
            // The survivors of a wave do not outlast the night.
            if elapsed == 0 {
                state.enemies.clear();
            }
            return;
        }
        DayPhase::Night => {}
    }
    // Nothing on the surface smells who is below.
    if state.below().is_some() {
        return;
    }
    if elapsed == 0 {
        events.push(GameEvent::WaveStarted { day });
    }
    let index = elapsed / config::WAVE_SPAWN_TICKS;
    if elapsed.is_multiple_of(config::WAVE_SPAWN_TICKS) && index < size(day) {
        spawn(state, kind(day, index), state.player.position, ground);
    }
}

/// Adds one enemy around `centre`, unless there is no room for it.
fn spawn(state: &mut GameState, kind: EnemyKind, centre: Vec3, ground: &impl Ground) {
    let Some(position) = find_place(state, centre.xz(), ground) else {
        return;
    };
    let id = state.allocate_id();
    let mut enemy = Enemy::new(id, kind, position);
    let departing = matches!(state.run, RunState::Departing { .. });
    if !departing {
        // Nobody storms out of the forest at once.
        let (least, more) = config::LURK_TICKS;
        enemy.stance = Stance::Lurk {
            ticks_left: least + (random(&mut state.rng) * more as f32) as u32,
        };
    }
    state.enemies.push(enemy);
}

fn size(day: u32) -> u32 {
    config::WAVE_GROWTH
        .saturating_mul(day)
        .saturating_add(config::WAVE_BASE)
        .min(config::WAVE_MAX)
}

fn kind(day: u32, index: u32) -> EnemyKind {
    let brute = day >= config::BRUTE_FIRST_DAY && (index + 1).is_multiple_of(config::BRUTE_EVERY);
    if brute {
        EnemyKind::Brute
    } else {
        EnemyKind::Crawler
    }
}

/// A random place around `centre`: if possible dry and with a straight way to it, else at
/// least shallow enough to wade.
fn find_place(state: &mut GameState, centre: Vec2, ground: &impl Ground) -> Option<Vec3> {
    let mut fallback = None;
    for _ in 0..ATTEMPTS {
        let (sin, cos) = (random(&mut state.rng) * TAU).sin_cos();
        let distance = config::SPAWN_MIN_DISTANCE
            + random(&mut state.rng) * (config::SPAWN_MAX_DISTANCE - config::SPAWN_MIN_DISTANCE);
        let at = centre + Vec2::new(cos, sin) * distance;
        let place = Vec3::new(at.x, ground.height_at(at.x, at.y), at.y);
        if place.y < -config::MAX_WADE_DEPTH
            || slope(ground, place).length() > config::MAX_SLOPE
            || state
                .buildings
                .iter()
                .any(|building| building.distance(at) == 0.0)
        {
            continue;
        }
        let dry = place.y >= 0.0;
        if dry && is_open(ground, at, centre) {
            return Some(place);
        }
        if fallback.is_none_or(|other: Vec3| dry && other.y < 0.0) {
            fallback = Some(place);
        }
    }
    fallback
}

/// Whether the straight way is neither too steep to climb nor under deep water.
fn is_open(ground: &impl Ground, from: Vec2, to: Vec2) -> bool {
    let steps = from.distance(to).ceil().max(1.0);
    let stride = from.distance(to) / steps;
    let height = |i: u32| {
        let at = from.lerp(to, i as f32 / steps);
        ground.height_at(at.x, at.y)
    };
    (1..=steps as u32).all(|i| {
        let here = height(i);
        here - height(i - 1) <= config::MAX_SLOPE * stride && here > -config::MAX_WADE_DEPTH
    })
}
