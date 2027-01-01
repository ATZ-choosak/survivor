//! Damage, and what happens to whatever runs out of hit points.

use glam::{Vec2, Vec3, Vec3Swizzles};

use super::{Ground, harvest, random, survival, tactics, wildlife};
use crate::{
    config::{self, Attack},
    model::{
        Boss, BossState, Building, Enemy, EnemyKind, GameEvent, GameState, Loot, Player,
        PlayerAction, Rejection, RunState, ShipUpgrade, Shipyard, Stance, SupplyKind, Target,
        ToolKind, ToolTier,
    },
};

/// Lands the player's swing or bolt, on the one tick when it connects.
pub fn swing(state: &mut GameState, ground: &impl Ground, events: &mut Vec<GameEvent>) {
    let connects = PlayerAction::Attack {
        ticks_left: state.player.attack().hits_at,
    };
    if state.player.action != connects {
        return;
    }
    state.make_noise(state.player.position, config::BLOW_NOISE);
    let (sin, cos) = state.player.yaw.sin_cos();
    let facing = Vec2::new(-sin, -cos);
    let weapon = state.player.weapon();
    if let Some(tool) = weapon
        && tool.shoots()
    {
        shoot(state, tool, facing, ground, events);
        return;
    }
    let attack = state.player.attack();
    let player = &state.player;
    let inventory = &player.inventory;
    let tier = weapon.and_then(|tool| Some((tool, *inventory.tools.get(&tool)?)));
    let sharpness = weapon.map_or(1.0, |tool| inventory.sharpness(tool));
    let damage = tier.map_or(config::BARE_HANDS_DAMAGE, |(tool, tier)| {
        (tool.damage(tier) * sharpness).max(config::BARE_HANDS_DAMAGE)
    });
    let mut connected = false;
    for enemy in &mut state.enemies {
        if in_reach(&attack, player.position, facing, enemy.position, 0.0) {
            tactics::struck(enemy, player.position, damage, events);
            let falters = match enemy.kind {
                EnemyKind::Crawler => attack.staggers,
                EnemyKind::Brute => false,
            };
            // Whoever is down for longer stays down.
            let down = matches!(enemy.stance, Stance::Recover { ticks_left }
                if ticks_left > config::STAGGER_TICKS);
            if falters && !down {
                enemy.stance = Stance::Recover {
                    ticks_left: config::STAGGER_TICKS,
                };
            }
            connected = true;
        }
    }
    for animal in &mut state.animals {
        let radius = config::ANIMAL_RADIUS;
        if in_reach(&attack, player.position, facing, animal.position, radius) {
            wildlife::hurt(animal, damage, events);
            connected = true;
        }
    }
    let sea = state.sea_at(state.player.position);
    let player = &state.player;
    for boss in &mut state.bosses {
        let radius = config::BOSS_RADIUS;
        if in_reach(&attack, player.position, facing, boss.position, radius) {
            let factor = if boss.is_shielded(sea) {
                config::GOLEM_WET_FACTOR
            } else {
                1.0
            };
            connected |= hurt_boss(boss, damage * factor, events);
        }
    }
    if !connected && let Some(index) = state.node_ahead(facing) {
        let kind = state.nodes[index].kind;
        if weapon.is_none() {
            if !kind.yields_to_hands() {
                events.push(GameEvent::CommandRejected(Rejection::NeedsPickaxe));
                return;
            }
            if random(&mut state.rng) < config::BARE_HANDS_RISK {
                wound(&mut state.player, config::BARE_HANDS_INJURY, events);
            }
        }
        let damage = tier.map_or(config::BLUNT_HARVEST, |(tool, tier)| {
            tool.harvest(tier, kind) * sharpness
        });
        harvest::strike(state, index, damage, events);
        connected = true;
    }
    if connected && let Some(tool) = weapon {
        wear(state, tool, events);
    }
}

fn wear(state: &mut GameState, tool: ToolKind, events: &mut Vec<GameEvent>) {
    let inventory = &mut state.player.inventory;
    let before = inventory.condition(tool);
    inventory.wear_out(tool, 1);
    if before.is_some_and(|c| c > 0.0) && inventory.condition(tool) == Some(0.0) {
        events.push(GameEvent::ToolBroke(tool));
    }
}

/// Sends a bolt or an arrow along `facing`, which hits the first creature near its line that no
/// hill hides. The best ones go first.
fn shoot(
    state: &mut GameState,
    tool: ToolKind,
    facing: Vec2,
    ground: &impl Ground,
    events: &mut Vec<GameEvent>,
) {
    let supplies = &mut state.player.inventory.supplies;
    let ammunition = (tool.ammunition().iter().copied())
        .find(|kind| supplies.get(kind).is_some_and(|left| *left > 0));
    let Some(ammunition) = ammunition else {
        events.push(GameEvent::CommandRejected(Rejection::NoAmmunition));
        return;
    };
    supplies.entry(ammunition).and_modify(|left| *left -= 1);
    let from = state.player.position;
    let inventory = &state.player.inventory;
    let tier = (inventory.tools.get(&tool).copied()).unwrap_or(ToolTier::Wood);
    let damage = tool.damage(tier) * inventory.sharpness(tool);
    let range = tool.attack().range;
    let venom = ammunition == SupplyKind::VenomBolt;
    let ahead = |at: Vec3, radius: f32| {
        let offset = (at - from).xz();
        let along = offset.dot(facing);
        let aside = offset.perp_dot(facing).abs();
        let hit = (0.0..=range).contains(&along)
            && aside <= config::BOLT_RADIUS + radius
            && is_in_sight(from, at, ground);
        hit.then_some(along)
    };
    let enemy = (state.enemies.iter().enumerate())
        .filter(|(_, enemy)| enemy.hp > 0.0)
        .filter_map(|(i, enemy)| Some((i, ahead(enemy.position, 0.0)?)))
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let boss = (state.bosses.iter().enumerate())
        .filter(|(_, boss)| boss.state != BossState::Defeated)
        .filter_map(|(i, boss)| Some((i, ahead(boss.position, config::BOSS_RADIUS)?)))
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let animal = (state.animals.iter().enumerate())
        .filter(|(_, animal)| animal.hp > 0.0)
        .filter_map(|(i, animal)| Some((i, ahead(animal.position, config::ANIMAL_RADIUS)?)))
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let first = [enemy, boss].into_iter().flatten().map(|(_, at)| at);
    let first = first.fold(f32::INFINITY, f32::min);
    if let Some((index, at)) = animal
        && at < first
    {
        wildlife::hurt(&mut state.animals[index], damage, events);
        wear(state, tool, events);
        return;
    }
    let sea = state.sea_at(from);
    match (enemy, boss) {
        (Some((index, near)), other) if other.is_none_or(|(_, far)| near <= far) => {
            let enemy = &mut state.enemies[index];
            if venom {
                enemy.venom_ticks = config::VENOM_TICKS;
            }
            tactics::struck(enemy, from, damage, events);
        }
        (_, Some((index, _))) => {
            let boss = &mut state.bosses[index];
            let shield = if boss.is_shielded(sea) {
                config::GOLEM_WET_FACTOR
            } else {
                1.0
            };
            let poison = if venom {
                config::VENOM_BOSS_FACTOR
            } else {
                1.0
            };
            hurt_boss(boss, damage * shield * poison, events);
        }
        (Some(_) | None, None) => {}
    }
    wear(state, tool, events);
}

/// Whether no ground rises above the line between the chests of two creatures.
fn is_in_sight(from: Vec3, to: Vec3, ground: &impl Ground) -> bool {
    const CHEST: f32 = 1.2;
    let steps = from.distance(to).ceil().max(1.0) as u32;
    (1..steps).all(|i| {
        let at = (from + Vec3::Y * CHEST).lerp(to + Vec3::Y * CHEST, i as f32 / steps as f32);
        ground.height_at(at.x, at.z) < at.y
    })
}

/// Venom and steel traps wear off, and venom hurts until then.
pub fn suffer(state: &mut GameState, events: &mut Vec<GameEvent>) {
    let second = state.tick.is_multiple_of(config::TICK_HZ.into());
    for enemy in &mut state.enemies {
        enemy.held_ticks = enemy.held_ticks.saturating_sub(1);
        if enemy.venom_ticks > 0 {
            enemy.venom_ticks -= 1;
            if second && enemy.hp > 0.0 {
                hurt_enemy(enemy, config::VENOM_DAMAGE, events);
            }
        }
    }
}

/// Runs down the breath of a player whose head is under water, then their hit points.
pub fn drown(state: &mut GameState, events: &mut Vec<GameEvent>) {
    let player = &mut state.player;
    let above = player.depth <= config::MOUTH_HEIGHT;
    if player.silent && above {
        player.breath_ticks = player.breath_ticks.saturating_sub(1);
        return;
    }
    if above {
        player.breath_ticks =
            (player.breath_ticks + config::BREATH_RECOVERY).min(config::BREATH_TICKS);
        return;
    }
    // Whoever dives has taken a deep breath.
    if !player.swimming || state.tick.is_multiple_of(config::DIVER_BREATH) {
        player.breath_ticks = player.breath_ticks.saturating_sub(1);
    }
    if player.breath_ticks == 0 && state.tick.is_multiple_of(config::TICK_HZ.into()) {
        // Dodging does not help against this.
        wound(player, config::DROWNING_DAMAGE, events);
    }
}

pub fn hurt_ship(ship: &mut Shipyard, amount: f32, events: &mut Vec<GameEvent>) {
    let amount = if ship.upgrades.contains(&ShipUpgrade::Plating) {
        amount * config::PLATING_FACTOR
    } else {
        amount
    };
    ship.hp = (ship.hp - amount).max(0.0);
    events.push(GameEvent::Damaged {
        target: Target::Ship,
        amount,
    });
}

/// Whether a melee attack from `at` towards `facing` connects with somebody at `other`.
pub fn in_arc(at: Vec3, facing: Vec2, other: Vec3, reach: f32) -> bool {
    in_wedge(at, facing, other, reach, config::ATTACK_ARC_COS)
}

/// Whether an attack of the player reaches somebody of this size.
fn in_reach(attack: &Attack, at: Vec3, facing: Vec2, other: Vec3, radius: f32) -> bool {
    in_wedge(at, facing, other, attack.range + radius, attack.arc_cos)
}

fn in_wedge(at: Vec3, facing: Vec2, other: Vec3, reach: f32, arc_cos: f32) -> bool {
    let offset = (other - at).xz();
    let distance = offset.length();
    // Somebody standing in the attacker has no direction, and is always hit.
    let in_front = distance < config::BODY_RADIUS || offset.dot(facing) >= arc_cos * distance;
    in_front && within_melee(at, other, reach)
}

pub fn within_melee(a: Vec3, b: Vec3, reach: f32) -> bool {
    a.xz().distance_squared(b.xz()) <= reach * reach && (a.y - b.y).abs() <= config::MELEE_HEIGHT
}

pub fn hurt_player(player: &mut Player, amount: f32, events: &mut Vec<GameEvent>) {
    if !player.is_dodging() {
        wound(player, amount, events);
        survival::suffer_blow(player, events);
    }
}

/// Damage that dodging does not help against.
pub fn wound(player: &mut Player, amount: f32, events: &mut Vec<GameEvent>) {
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

pub fn hurt_enemy(enemy: &mut Enemy, amount: f32, events: &mut Vec<GameEvent>) {
    enemy.hp -= amount;
    events.push(GameEvent::Damaged {
        target: Target::Enemy(enemy.id),
        amount,
    });
}

/// Returns whether there was still something to hurt.
fn hurt_boss(boss: &mut Boss, amount: f32, events: &mut Vec<GameEvent>) -> bool {
    let amount = match boss.state {
        BossState::Defeated => return false,
        BossState::Stagger { .. } => amount * config::STAGGER_BONUS,
        BossState::Patrol { .. } | BossState::Stalk { .. } | BossState::Search { .. } => {
            boss.state = BossState::Chase;
            amount
        }
        BossState::Chase
        | BossState::Flee { .. }
        | BossState::Telegraph { .. }
        | BossState::Attack { .. } => amount,
    };
    boss.hp -= amount;
    events.push(GameEvent::Damaged {
        target: Target::Boss(boss.kind),
        amount,
    });
    true
}

/// Takes the dead and the destroyed out of the world. Runs last, so everything in a saved state
/// has hit points left. Returns whether a building fell.
pub fn remove_destroyed(state: &mut GameState, events: &mut Vec<GameEvent>) -> bool {
    while let Some(index) = state.enemies.iter().position(|enemy| enemy.hp <= 0.0) {
        let Enemy {
            id, kind, position, ..
        } = state.enemies.remove(index);
        events.push(GameEvent::EnemyDefeated { id, kind });
        state.spawn_pickup(kind.drops(), position);
        let (kind, amount) = kind.remains(id.0);
        let beside = position + Vec3::new(0.5, 0.0, 0.3);
        state.spawn_pickup(Loot::Resource { kind, amount }, beside);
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
        // In a lair the part is somewhere else, behind its mechanism.
        if state.lairs.is_empty() {
            state.spawn_pickup(Loot::ShipPart(kind.drops()), position);
        }
        let (kind, amount) = kind.remains();
        let beside = position + Vec3::new(1.0, 0.0, 0.6);
        state.spawn_pickup(Loot::Resource { kind, amount }, beside);
    }
    let before = state.buildings.len();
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
    state.buildings.len() < before
}
