use glam::{Vec2, Vec3};

use super::Ground;
use crate::{
    config::{self, TICK_SECONDS},
    model::{Player, PlayerInput},
};

pub fn step(player: &mut Player, input: &PlayerInput, ground: &impl Ground, sea_level: f32) {
    if input.yaw.is_finite() {
        player.yaw = input.yaw;
    }
    let direction = world_direction(input.movement, player.yaw);
    let speed = spend_stamina(player, input.sprint && direction != Vec2::ZERO);

    let start = player.position;
    let motion = allowed_motion(start, direction * speed * TICK_SECONDS, ground, sea_level);
    let (x, z) = (start.x + motion.x, start.z + motion.y);
    let floor = ground.height_at(x, z);

    if player.grounded && input.jump && slope(ground, start).length() <= config::MAX_SLOPE {
        player.grounded = false;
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

/// `motion` if nothing blocks it, else its part along the slope, else zero.
fn allowed_motion(start: Vec3, motion: Vec2, ground: &impl Ground, sea_level: f32) -> Vec2 {
    if is_allowed(start, motion, ground, sea_level) {
        return motion;
    }
    let uphill = slope(ground, start + Vec3::new(motion.x, 0.0, motion.y)).normalize_or_zero();
    let along = motion - uphill * motion.dot(uphill);
    if is_allowed(start, along, ground, sea_level) {
        along
    } else {
        Vec2::ZERO
    }
}

fn is_allowed(start: Vec3, motion: Vec2, ground: &impl Ground, sea_level: f32) -> bool {
    let here = ground.height_at(start.x, start.z);
    let there = ground.height_at(start.x + motion.x, start.z + motion.y);
    let too_steep = there - start.y > config::MAX_SLOPE * motion.length();
    // Moving toward the shore stays possible when the tide has risen around the player.
    let too_deep = there < sea_level - config::MAX_WADE_DEPTH && there < here;
    !too_steep && !too_deep
}

/// Uphill direction in `(x, z)`, with the rise over run as its length.
fn slope(ground: &impl Ground, at: Vec3) -> Vec2 {
    const STEP: f32 = 0.25;
    let rise = |dx: f32, dz: f32| {
        ground.height_at(at.x + dx, at.z + dz) - ground.height_at(at.x - dx, at.z - dz)
    };
    Vec2::new(rise(STEP, 0.0), rise(0.0, STEP)) / (2.0 * STEP)
}
