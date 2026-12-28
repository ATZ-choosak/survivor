//! Damage, and what happens to whatever runs out of hit points.

use glam::{Vec2, Vec3, Vec3Swizzles};

use crate::{
    config,
    model::{
        Boss, BossState, Building, BuildingKind, Enemy, GameEvent, GameState, GridCell, Loot,
        Player, PlayerAction, RunState, Shipyard, Target, ToolKind,
    },
};

/// Lands the player's swing on every enemy and boss in front, on the one tick when it connects.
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
        if in_arc(
            player.position,
            facing,
            enemy.position,
            config::ATTACK_RANGE,
        ) {
            hurt_enemy(enemy, damage, events);
        }
    }
    let sea = state.tide_level();
    for boss in &mut state.bosses {
        let reach = config::ATTACK_RANGE + config::BOSS_RADIUS;
        if in_arc(player.position, facing, boss.position, reach) {
            let factor = if boss.is_shielded(sea) {
                config::GOLEM_WET_FACTOR
            } else {
                1.0
            };
            hurt_boss(boss, damage * factor, events);
        }
    }
}

/// Runs down the breath of a player whose head is under water, then their hit points.
pub fn drown(state: &mut GameState, events: &mut Vec<GameEvent>) {
    let sea = state.tide_level();
    let player = &mut state.player;
    if sea <= player.position.y + config::MOUTH_HEIGHT {
        player.breath_ticks =
            (player.breath_ticks + config::BREATH_RECOVERY).min(config::BREATH_TICKS);
        return;
    }
    player.breath_ticks = player.breath_ticks.saturating_sub(1);
    if player.breath_ticks == 0 && state.tick.is_multiple_of(config::TICK_HZ.into()) {
        // Dodging does not help against this.
        wound(player, config::DROWNING_DAMAGE, events);
    }
}

pub fn hurt_ship(ship: &mut Shipyard, amount: f32, events: &mut Vec<GameEvent>) {
    ship.hp = (ship.hp - amount).max(0.0);
    events.push(GameEvent::Damaged {
        target: Target::Ship,
        amount,
    });
}

/// Whether a melee attack from `at` towards `facing` connects with somebody at `other`.
pub fn in_arc(at: Vec3, facing: Vec2, other: Vec3, reach: f32) -> bool {
    let offset = (other - at).xz();
    let distance = offset.length();
    // Somebody standing in the attacker has no direction, and is always hit.
    let in_front =
        distance < config::BODY_RADIUS || offset.dot(facing) >= config::ATTACK_ARC_COS * distance;
    in_front && within_melee(at, other, reach)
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
    if !player.is_dodging() {
        wound(player, amount, events);
    }
}

fn wound(player: &mut Player, amount: f32, events: &mut Vec<GameEvent>) {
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

fn hurt_boss(boss: &mut Boss, amount: f32, events: &mut Vec<GameEvent>) {
    let amount = match boss.state {
        BossState::Defeated => return,
        BossState::Stagger { .. } => amount * config::STAGGER_BONUS,
        BossState::Patrol { .. } => {
            boss.state = BossState::Chase;
            amount
        }
        BossState::Chase | BossState::Telegraph { .. } | BossState::Attack { .. } => amount,
    };
    boss.hp -= amount;
    events.push(GameEvent::Damaged {
        target: Target::Boss(boss.kind),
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
    for index in 0..state.bosses.len() {
        let boss = &mut state.bosses[index];
        if boss.hp > 0.0 || boss.state == BossState::Defeated {
            continue;
        }
        boss.hp = 0.0;
        boss.state = BossState::Defeated;
        let (kind, position) = (boss.kind, boss.position);
        events.push(GameEvent::BossDefeated(kind));
        state.spawn_pickup(Loot::ShipPart(kind.drops()), position);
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
