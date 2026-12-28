//! Damage, and what happens to whatever runs out of hit points.

use glam::{Vec2, Vec3, Vec3Swizzles};

use crate::{
    config,
    model::{
        Building, BuildingKind, Enemy, GameEvent, GameState, GridCell, Player, PlayerAction,
        RunState, Target, ToolKind,
    },
};

/// Lands the player's swing on every enemy in front, on the one tick when it connects.
pub fn swing(state: &mut GameState, events: &mut Vec<GameEvent>) {
    let player = &state.player;
    let connects = PlayerAction::Attack {
        ticks_left: config::ATTACK_HIT_TICKS_LEFT,
    };
    if player.action != connects {
        return;
    }
    let damage = (player.inventory.tools.get(&ToolKind::Spear))
        .map_or(config::BARE_HANDS_DAMAGE, |tier| tier.spear_damage());
    let (sin, cos) = player.yaw.sin_cos();
    let facing = Vec2::new(-sin, -cos);
    for enemy in &mut state.enemies {
        let offset = (enemy.position - player.position).xz();
        let distance = offset.length();
        // Somebody standing in the player has no direction, and is always hit.
        let in_front = distance < config::BODY_RADIUS
            || offset.dot(facing) >= config::ATTACK_ARC_COS * distance;
        if in_front && within_melee(player.position, enemy.position, config::ATTACK_RANGE) {
            hurt_enemy(enemy, damage, events);
        }
    }
}

pub fn within_melee(a: Vec3, b: Vec3, reach: f32) -> bool {
    a.xz().distance_squared(b.xz()) <= reach * reach && (a.y - b.y).abs() <= config::MELEE_HEIGHT
}

/// Hurts enemies that stand on spike traps, which wears the traps.
pub fn spring_traps(state: &mut GameState, events: &mut Vec<GameEvent>) {
    if !state
        .tick
        .is_multiple_of(config::TRAP_INTERVAL_TICKS.into())
    {
        return;
    }
    for building in &mut state.buildings {
        match building.kind {
            BuildingKind::SpikeTrap => {}
            BuildingKind::Fence | BuildingKind::Torch => continue,
        }
        for enemy in &mut state.enemies {
            let cell = GridCell::containing(enemy.position.x, enemy.position.z);
            if cell == building.cell && building.hp > 0.0 && enemy.hp > 0.0 {
                hurt_enemy(enemy, config::TRAP_DAMAGE, events);
                hurt_building(building, config::TRAP_WEAR, events);
            }
        }
    }
}

pub fn hurt_player(player: &mut Player, amount: f32, events: &mut Vec<GameEvent>) {
    match player.action {
        PlayerAction::Dodge { .. } => return,
        PlayerAction::Free | PlayerAction::Attack { .. } => {}
    }
    player.hp = (player.hp - amount).max(0.0);
    events.push(GameEvent::Damaged {
        target: Target::Player,
        amount,
    });
}

pub fn hurt_building(building: &mut Building, amount: f32, events: &mut Vec<GameEvent>) {
    building.hp -= amount;
    events.push(GameEvent::Damaged {
        target: Target::Building(building.id),
        amount,
    });
}

fn hurt_enemy(enemy: &mut Enemy, amount: f32, events: &mut Vec<GameEvent>) {
    enemy.hp -= amount;
    events.push(GameEvent::Damaged {
        target: Target::Enemy(enemy.id),
        amount,
    });
}

/// Takes the dead and the destroyed out of the world. Runs last, so everything in a saved state
/// has hit points left.
pub fn remove_destroyed(state: &mut GameState, events: &mut Vec<GameEvent>) {
    while let Some(index) = state.enemies.iter().position(|enemy| enemy.hp <= 0.0) {
        let Enemy {
            id, kind, position, ..
        } = state.enemies.remove(index);
        events.push(GameEvent::EnemyDefeated { id, kind });
        state.spawn_pickup(kind.drops(), position);
    }
    state.buildings.retain(|building| {
        let stands = building.hp > 0.0;
        if !stands {
            events.push(GameEvent::BuildingDestroyed {
                id: building.id,
                kind: building.kind,
            });
        }
        stands
    });
    if state.player.hp <= 0.0 {
        state.run = RunState::Dead;
        events.push(GameEvent::PlayerDied);
    }
}
