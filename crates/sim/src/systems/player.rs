use glam::{Vec2, Vec3};

use super::{
    Ground,
    movement::{SLOPE_STEP, Surroundings},
};
use crate::{
    config::{self, TICK_SECONDS},
    model::{Player, PlayerAction, PlayerInput, ShipPart},
};

/// `recovery` is a factor on how fast stamina comes back.
pub fn step(
    player: &mut Player,
    input: &PlayerInput,
    recovery: f32,
    around: &Surroundings<impl Ground>,
) {
    let ground = around.ground;
    if input.yaw.is_finite() {
        player.yaw = input.yaw;
    }
    let direction = world_direction(input.movement, player.yaw);
    advance_action(player, input, direction);
    let velocity = match player.action {
        PlayerAction::Dodge { direction, .. } => direction * config::DODGE_SPEED,
        PlayerAction::Free | PlayerAction::Attack { .. } => {
            direction * spend_stamina(player, input.sprint && direction != Vec2::ZERO, recovery)
        }
    };

    let start = player.position;
    let motion = around.allowed_motion(start, velocity * TICK_SECONDS);
    let (x, z) = (start.x + motion.x, start.z + motion.y);
    let floor = around.floor_at(Vec2::new(x, z), start.y);

    let dodging = matches!(player.action, PlayerAction::Dodge { .. });
    // Whatever stands above the terrain is a building, and those have flat tops.
    let footing = || start.y > ground.height_at(start.x, start.z) || has_footing(ground, start);
    if player.grounded && input.jump && !dodging && footing() {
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

/// Counts down the current action, or starts the one that was pressed.
///
/// Presses during another action are dropped, and so is a dodge in the air.
fn advance_action(player: &mut Player, input: &PlayerInput, direction: Vec2) {
    player.action = match player.action {
        PlayerAction::Attack { ticks_left } if ticks_left > 1 => PlayerAction::Attack {
            ticks_left: ticks_left - 1,
        },
        PlayerAction::Dodge {
            ticks_left,
            direction,
        } if ticks_left > 1 => PlayerAction::Dodge {
            ticks_left: ticks_left - 1,
            direction,
        },
        PlayerAction::Free | PlayerAction::Attack { .. } | PlayerAction::Dodge { .. } => {
            if input.dodge && player.grounded && player.stamina >= config::DODGE_STAMINA {
                player.stamina -= config::DODGE_STAMINA;
                PlayerAction::Dodge {
                    ticks_left: config::DODGE_TICKS,
                    // Standing still, jump back from whatever is in front.
                    direction: if direction == Vec2::ZERO {
                        world_direction(Vec2::NEG_Y, player.yaw)
                    } else {
                        direction.normalize()
                    },
                }
            } else if input.attack && player.stamina >= config::ATTACK_STAMINA {
                player.stamina -= config::ATTACK_STAMINA;
                PlayerAction::Attack {
                    ticks_left: config::ATTACK_TICKS,
                }
            } else {
                PlayerAction::Free
            }
        }
    };
}

/// Turns local input into a world `(x, z)` direction no longer than 1.
fn world_direction(movement: Vec2, yaw: f32) -> Vec2 {
    // Below this a stick is at rest, and normalizing would lose all precision.
    const DEAD_ZONE: f32 = 1e-3;
    if !movement.is_finite() || movement.length() < DEAD_ZONE {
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
fn spend_stamina(player: &mut Player, sprinting: bool, recovery: f32) -> f32 {
    // The engine takes both arms.
    let heavy = player.inventory.ship_parts.contains(&ShipPart::Engine);
    let walk = if heavy {
        config::WALK_SPEED * config::HEAVY_FACTOR
    } else {
        config::WALK_SPEED
    };
    if !sprinting || heavy {
        player.stamina = (player.stamina
            + config::STAMINA_REGEN_PER_SECOND * recovery * TICK_SECONDS)
            .min(config::PLAYER_MAX_STAMINA);
        return walk;
    }
    let cost = config::SPRINT_STAMINA_PER_SECOND * TICK_SECONDS;
    if player.stamina < cost {
        return config::WALK_SPEED;
    }
    player.stamina -= cost;
    config::SPRINT_SPEED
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
