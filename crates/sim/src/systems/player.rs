use glam::{Vec2, Vec3};

use super::{
    Ground,
    movement::{SLOPE_STEP, Surroundings},
};
use crate::{
    config::{self, TICK_SECONDS},
    model::{Player, PlayerAction, PlayerInput, ShipPart, ToolKind},
};

/// Water that can be swum in.
#[derive(Debug, Clone, Copy)]
pub struct Water {
    /// Height of its surface.
    pub surface: f32,
    /// How it moves, in metres per second.
    pub flow: Vec2,
}

/// `recovery` is a factor on how fast stamina comes back.
pub fn step(
    player: &mut Player,
    input: &PlayerInput,
    recovery: f32,
    around: &Surroundings<impl Ground>,
    water: Option<Water>,
) {
    let ground = around.ground;
    if input.yaw.is_finite() {
        player.yaw = input.yaw;
    }
    let direction = world_direction(input.movement, player.yaw);
    advance_action(player, input, direction);
    let depth = water.map_or(0.0, |water| (water.surface - player.position.y).max(0.0));
    player.swimming = depth > config::SWIM_DEPTH;
    if let Some(water) = water
        && player.swimming
    {
        swim(player, input, recovery, around, water);
        return;
    }
    // Water holds back whoever wades, and the more of it there is, the more it takes them along.
    let share = (depth - config::WADE_FROM) / (config::SWIM_DEPTH - config::WADE_FROM);
    let share = share.clamp(0.0, 1.0);
    let drag = 1.0 - (1.0 - config::WADE_FACTOR) * share;
    let pull = ((depth - config::FLOW_DEPTH) / (config::SWIM_DEPTH - config::FLOW_DEPTH)).max(0.0);
    let drift = water.map_or(Vec2::ZERO, |water| water.flow * pull * pull);
    let velocity = match player.action {
        PlayerAction::Dodge { direction, .. } => direction * config::DODGE_SPEED,
        PlayerAction::Free | PlayerAction::Attack { .. } => {
            direction * spend_stamina(player, input.sprint && direction != Vec2::ZERO, recovery)
        }
    };

    let start = player.position;
    let motion = around.allowed_motion(start, (velocity * drag + drift) * TICK_SECONDS);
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
        // Whoever falls into water is slowed down by it.
        let resistance = 1.0 - 0.06 * share;
        player.velocity.y = player.velocity.y * resistance - config::GRAVITY * TICK_SECONDS;
        start.y + player.velocity.y * TICK_SECONDS
    };
    // No jump goes through a ceiling.
    let ceiling = around.ceiling_at(Vec2::new(x, z), start.y) - config::BODY_HEIGHT;
    let y = if y > ceiling.max(floor) {
        player.velocity.y = player.velocity.y.min(0.0);
        ceiling.max(floor)
    } else {
        y
    };
    player.grounded = y <= floor;
    if player.grounded {
        player.velocity.y = 0.0;
    }
    player.position = Vec3::new(x, y.max(floor), z);
    player.velocity.x = motion.x / TICK_SECONDS;
    player.velocity.z = motion.y / TICK_SECONDS;
}

/// Moves in the direction of the view, with the feet at most [`config::FLOAT_DEPTH`] below the
/// surface unless the player dives.
fn swim(
    player: &mut Player,
    input: &PlayerInput,
    recovery: f32,
    around: &Surroundings<impl Ground>,
    water: Water,
) {
    let Water {
        surface: water,
        flow,
    } = water;
    let start = player.position;
    let finite = |x: f32| if x.is_finite() { x } else { 0.0 };
    let pitch = finite(input.pitch).clamp(-1.5, 1.5);
    let below = water - start.y > config::MOUTH_HEIGHT;
    // At the surface, looking around does not dive.
    let pitch = if below || pitch < -config::DIVE_PITCH {
        pitch
    } else {
        0.0
    };
    let ahead = Vec2::new(input.movement.x, input.movement.y * pitch.cos());
    let direction = world_direction(ahead, player.yaw);
    let climb = finite(input.climb) + finite(input.movement.y).clamp(-1.0, 1.0) * pitch.sin();
    let moving = direction != Vec2::ZERO || climb != 0.0;
    let speed = spend_stamina(player, input.sprint && moving, recovery) * config::SWIM_FACTOR;
    let rise = if climb == 0.0 {
        // Air in the chest lifts more the further there is to go.
        let left = water - config::FLOAT_DEPTH - start.y;
        (left * 0.35).clamp(config::BUOYANCY, config::BUOYANCY_MAX)
    } else {
        climb
    };
    let wanted = Vec3::new(direction.x, rise.clamp(-1.0, 1.0), direction.y);
    let wanted = wanted.clamp_length_max(1.0) * speed + Vec3::new(flow.x, 0.0, flow.y);
    let velocity = player.velocity.lerp(wanted, config::SWIM_GRIP);

    let motion = around.allowed_motion(start, Vec2::new(velocity.x, velocity.z) * TICK_SECONDS);
    let (x, z) = (start.x + motion.x, start.z + motion.y);
    let floor = around.floor_at(Vec2::new(x, z), start.y);
    let mut y = start.y + velocity.y * TICK_SECONDS;
    let top = water - config::FLOAT_DEPTH;
    if y > top {
        // Whoever has just waded in sinks gently.
        y = top.max(start.y.min(y) - TICK_SECONDS);
    }
    let y = y.max(floor);
    player.velocity = Vec3::new(
        motion.x / TICK_SECONDS,
        (y - start.y) / TICK_SECONDS,
        motion.y / TICK_SECONDS,
    );
    player.position = Vec3::new(x, y, z);
    player.grounded = false;
    // No flame burns down there.
    if below && player.light == Some(ToolKind::Torch) {
        player.light = None;
    }
}

/// Counts down the current action, or starts the one that was pressed.
///
/// Presses during another action are dropped, and so is a dodge in the air.
fn advance_action(player: &mut Player, input: &PlayerInput, direction: Vec2) {
    let attack = player.attack();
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
            } else if input.attack && player.stamina >= attack.stamina {
                player.stamina -= attack.stamina;
                PlayerAction::Attack {
                    ticks_left: attack.ticks,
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
