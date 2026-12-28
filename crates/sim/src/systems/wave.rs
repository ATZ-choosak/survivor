//! Night waves. How far a wave has come follows from the time of night, so it needs no state.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, Vec3Swizzles};
use rand_chacha::{ChaCha8Rng, rand_core::Rng};

use super::{Ground, movement::slope};
use crate::{
    config,
    model::{DayPhase, Enemy, EnemyKind, EnemyTarget, GameEvent, GameState, GridCell},
};

/// Places tried for each enemy.
const ATTEMPTS: u32 = 24;

pub fn step(state: &mut GameState, ground: &impl Ground, events: &mut Vec<GameEvent>) {
    let day = state.day_night.day;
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
    if elapsed == 0 {
        events.push(GameEvent::WaveStarted { day });
    }
    let index = elapsed / config::WAVE_SPAWN_TICKS;
    if !elapsed.is_multiple_of(config::WAVE_SPAWN_TICKS) || index >= size(day) {
        return;
    }
    let Some(position) = find_place(state, ground) else {
        return;
    };
    let kind = kind(day, index);
    let id = state.allocate_id();
    state.enemies.push(Enemy {
        id,
        kind,
        position,
        hp: kind.spec().max_hp,
        target: EnemyTarget::Player,
        attack_cooldown_ticks: 0,
    });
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

/// A random place around the player: if possible dry and with a straight way to them, else at
/// least shallow enough to wade.
fn find_place(state: &mut GameState, ground: &impl Ground) -> Option<Vec3> {
    let player = state.player.position.xz();
    let mut fallback = None;
    for _ in 0..ATTEMPTS {
        let (sin, cos) = (random(&mut state.rng) * TAU).sin_cos();
        let distance = config::SPAWN_MIN_DISTANCE
            + random(&mut state.rng) * (config::SPAWN_MAX_DISTANCE - config::SPAWN_MIN_DISTANCE);
        let at = player + Vec2::new(cos, sin) * distance;
        let place = Vec3::new(at.x, ground.height_at(at.x, at.y), at.y);
        let cell = GridCell::containing(at.x, at.y);
        if place.y < -config::MAX_WADE_DEPTH
            || slope(ground, place).length() > config::MAX_SLOPE
            || state.buildings.iter().any(|building| building.cell == cell)
        {
            continue;
        }
        let dry = place.y >= 0.0;
        if dry && is_open(ground, at, player) {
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

/// Uniform from 0 to 1.
fn random(rng: &mut ChaCha8Rng) -> f32 {
    rng.next_u32() as f32 / u32::MAX as f32
}
