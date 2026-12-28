use glam::{Vec2, Vec3};

use super::Ground;
use crate::{
    config::{self, TICK_SECONDS},
    model::{Player, PlayerInput},
};

/// Distance over which the steepness of the ground is measured, in metres.
const SLOPE_STEP: f32 = 0.25;

pub fn step(player: &mut Player, input: &PlayerInput, ground: &impl Ground) {
    if input.yaw.is_finite() {
        player.yaw = input.yaw;
    }
    let direction = world_direction(input.movement, player.yaw);
    let speed = spend_stamina(player, input.sprint && direction != Vec2::ZERO);

    let start = player.position;
    let motion = allowed_motion(start, direction * speed * TICK_SECONDS, ground);
    let (x, z) = (start.x + motion.x, start.z + motion.y);
    let floor = ground.height_at(x, z);

    if player.grounded && input.jump && has_footing(ground, start) {
        player.grounded = false;
        // Never add the climb of the ground: that launches a sprinting player over cliffs.
        player.velocity.y = config::JUMP_SPEED;
    }
    let y = if player.grounded && start.y - floor <= config::MAX_SLOPE * motion.length() {
        // Follow gentle ground downhill instead of hopping off every bump.
        floor
    } else {
        player.velocity.y -= config::GRAVITY * TICK_SECONDS;
        start.y + player.velocity.y * TICK_SECONDS
    };
    player.grounded = y <= floor;
    if player.grounded {
        player.velocity.y = 0.0;
    }
    player.position = Vec3::new(x, y.max(floor), z);
    player.velocity.x = motion.x / TICK_SECONDS;
    player.velocity.z = motion.y / TICK_SECONDS;
}

/// Turns local input into a world `(x, z)` direction no longer than 1.
fn world_direction(movement: Vec2, yaw: f32) -> Vec2 {
    if !movement.is_finite() {
        return Vec2::ZERO;
    }
    let (sin, cos) = yaw.sin_cos();
    let right = Vec2::new(cos, -sin);
    let forward = Vec2::new(-sin, -cos);
    let movement = movement.clamp_length_max(1.0);
    right * movement.x + forward * movement.y
}

/// Drains or restores stamina and returns the speed it allows.
///
/// Stamina recovers only while sprint is released, so an exhausted player who
/// keeps holding it walks steadily instead of stuttering between speeds.
fn spend_stamina(player: &mut Player, sprinting: bool) -> f32 {
    if !sprinting {
        player.stamina = (player.stamina + config::STAMINA_REGEN_PER_SECOND * TICK_SECONDS)
            .min(config::PLAYER_MAX_STAMINA);
        return config::WALK_SPEED;
    }
    let cost = config::SPRINT_STAMINA_PER_SECOND * TICK_SECONDS;
    if player.stamina < cost {
        return config::WALK_SPEED;
    }
    player.stamina -= cost;
    config::SPRINT_SPEED
}

#[derive(Clone, Copy)]
enum Blocked {
    Steep,
    Deep,
}

/// `motion` if nothing blocks it, else its part along the obstacle, else zero.
fn allowed_motion(start: Vec3, motion: Vec2, ground: &impl Ground) -> Vec2 {
    let blocked = |motion| blocked_by(start, motion, ground);
    let Some(reason) = blocked(motion) else {
        return motion;
    };
    let uphill = slope(ground, start + Vec3::new(motion.x, 0.0, motion.y)).normalize_or_zero();
    let along = motion - uphill * motion.dot(uphill);
    // A straight step along a curved edge can end just past it, so also try leaning away.
    let away = match reason {
        Blocked::Steep => -uphill,
        Blocked::Deep => uphill,
    };
    let leaning = along + away * along.length() * 0.2;
    [along, leaning.clamp_length_max(along.length())]
        .into_iter()
        .find(|&motion| blocked(motion).is_none())
        .unwrap_or(Vec2::ZERO)
}

fn blocked_by(start: Vec3, motion: Vec2, ground: &impl Ground) -> Option<Blocked> {
    // Absorbs rounding when walking level along a slope.
    const LEVEL: f32 = 1e-4;
    let end = start + Vec3::new(motion.x, 0.0, motion.y);
    let here = ground.height_at(start.x, start.z);
    let there = ground.height_at(end.x, end.z);

    // Judge the ground itself, not the rise of this step: crossing a cliff at an angle rises gently.
    if there - start.y > LEVEL && slope(ground, end).length() > config::MAX_SLOPE + 1e-3 {
        return Some(Blocked::Steep);
    }
    // Fixed to the mean sea level: a limit that rose with the tide would trap anyone who waded
    // out earlier behind every small dip in the seabed.
    let too_deep = there < -config::MAX_WADE_DEPTH && there < here;
    too_deep.then_some(Blocked::Deep)
}

/// Whether the ground is flat enough to push off from.
///
/// Uses the gentler side of each axis, so the foot of a cliff and the crest of a ridge count as
/// footing while the face between them does not.
fn has_footing(ground: &impl Ground, at: Vec3) -> bool {
    let here = ground.height_at(at.x, at.z);
    let axis = |dx: f32, dz: f32| {
        let ahead = ground.height_at(at.x + dx, at.z + dz) - here;
        let behind = here - ground.height_at(at.x - dx, at.z - dz);
        if ahead * behind <= 0.0 {
            0.0
        } else {
            ahead.abs().min(behind.abs()) / SLOPE_STEP
        }
    };
    Vec2::new(axis(SLOPE_STEP, 0.0), axis(0.0, SLOPE_STEP)).length() <= config::MAX_SLOPE + 1e-3
}

/// Uphill direction in `(x, z)`, with the rise over run as its length.
fn slope(ground: &impl Ground, at: Vec3) -> Vec2 {
    let rise = |dx: f32, dz: f32| {
        ground.height_at(at.x + dx, at.z + dz) - ground.height_at(at.x - dx, at.z - dz)
    };
    Vec2::new(rise(SLOPE_STEP, 0.0), rise(0.0, SLOPE_STEP)) / (2.0 * SLOPE_STEP)
}
