//! Situations that take long to reach by playing, set up for captures and tests.

use std::f32::consts::FRAC_PI_8;

use glam::{Vec2, Vec3, Vec3Swizzles};
use sim::{
    BossAttack, BossKind, BossState, Building, BuildingKind, Enemy, EnemyKind, EnemyTarget,
    GameState, GridCell, Loot, ResourceKind, RunState, ShipPart, ToolKind, ToolTier, config,
};
use winit::keyboard::KeyCode;
use worldgen::Heightmap;

use crate::{camera::Camera, session::Session};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    /// A small camp under attack.
    Enemies,
    /// Choosing where to place a fence.
    Build,
    /// The same, where nothing can be built.
    BuildBlocked,
    /// All kinds of pickups in a row in front of the ship.
    Pickups,
    Swipe,
    Charge,
    Slam,
    Stagger,
    /// The ship about to leave.
    Departure,
    /// Up to the neck in water.
    Drowning,
}

impl Scene {
    pub const ALL: [Self; 10] = [
        Self::Enemies,
        Self::Build,
        Self::BuildBlocked,
        Self::Pickups,
        Self::Swipe,
        Self::Charge,
        Self::Slam,
        Self::Stagger,
        Self::Departure,
        Self::Drowning,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Enemies => "enemies",
            Self::Build => "build",
            Self::BuildBlocked => "build-blocked",
            Self::Pickups => "pickups",
            Self::Swipe => "swipe",
            Self::Charge => "charge",
            Self::Slam => "slam",
            Self::Stagger => "stagger",
            Self::Departure => "departure",
            Self::Drowning => "drowning",
        }
    }
}

pub fn arrange(session: &mut Session, map: &Heightmap, scene: Scene) {
    session.arrange(|state, look| {
        supplies(state);
        match scene {
            Scene::Enemies => camp(state, look, map),
            Scene::Build | Scene::BuildBlocked => {
                let facing = near_ship(state, look, map);
                look.pitch = -0.42;
                if scene == Scene::BuildBlocked {
                    let at = state.player.position.xz() + facing * 3.2;
                    add_building(state, BuildingKind::SpikeTrap, at);
                    state.player.inventory.resources.clear();
                }
            }
            Scene::Pickups => {
                let facing = near_ship(state, look, map);
                let side = Vec2::new(-facing.y, facing.x);
                look.pitch = -0.25;
                let loots = [
                    ResourceKind::Wood,
                    ResourceKind::Stone,
                    ResourceKind::Fiber,
                    ResourceKind::Scrap,
                ]
                .map(|kind| Loot::Resource { kind, amount: 1 })
                .into_iter()
                .chain([Loot::ShipPart(ShipPart::Sail)]);
                for (i, loot) in loots.enumerate() {
                    let across = side * ((i as f32 - 2.0) * 1.2);
                    let at = state.player.position.xz() + facing * 3.4 + across;
                    state.spawn_pickup(loot, ground(map, at));
                }
            }
            Scene::Swipe => boss(state, look, map, BossKind::WreckWarden, 6.0, |b| {
                *b = telegraph(BossAttack::Swipe, 12)
            }),
            Scene::Charge => boss(state, look, map, BossKind::WreckWarden, 11.0, |b| {
                *b = telegraph(BossAttack::Charge, 16)
            }),
            Scene::Slam => boss(state, look, map, BossKind::CoralGolem, 8.0, |b| {
                *b = telegraph(BossAttack::Slam, 20)
            }),
            Scene::Stagger => boss(state, look, map, BossKind::IslandLord, 6.0, |b| {
                *b = BossState::Stagger { ticks_left: 40 }
            }),
            Scene::Departure => {
                state.shipyard.installed.extend(ShipPart::ALL);
                state.shipyard.hp = config::SHIP_MAX_HP * 0.7;
                state.run = RunState::Departing {
                    ticks_left: config::DEPARTURE_TICKS / 2,
                };
                near_ship(state, look, map);
            }
            Scene::Drowning => {
                // Along the line out to sea until the water is deep enough.
                let out = state.shipyard.position.xz().normalize_or(Vec2::X);
                let mut at = state.shipyard.position.xz();
                while map.height_at(at.x, at.y) > -1.0 && at.length() < 900.0 {
                    at += out;
                }
                state.player.position = ground(map, at);
                state.player.breath_ticks = config::BREATH_TICKS / 3;
                // High tide.
                state.tick = u64::from(config::TIDE_PERIOD_TICKS / 4);
                state.day_night.elapsed_ticks = config::TIDE_PERIOD_TICKS / 4;
                *look = Camera::facing(state.player.position, state.shipyard.position);
            }
        }
    });
    if matches!(scene, Scene::Build | Scene::BuildBlocked) {
        session.key(KeyCode::KeyB, true, true);
    }
}

fn telegraph(attack: BossAttack, ticks_left: u32) -> BossState {
    BossState::Telegraph { attack, ticks_left }
}

/// Something of everything, as in the middle of a game.
fn supplies(state: &mut GameState) {
    let inventory = &mut state.player.inventory;
    for (kind, amount) in [
        (ResourceKind::Wood, 23),
        (ResourceKind::Stone, 9),
        (ResourceKind::Fiber, 14),
        (ResourceKind::Scrap, 6),
    ] {
        inventory.resources.insert(kind, amount);
    }
    inventory.tools.insert(ToolKind::Spear, ToolTier::Stone);
    inventory.tools.insert(ToolKind::Hammer, ToolTier::Wood);
}

fn ground(map: &Heightmap, at: Vec2) -> Vec3 {
    Vec3::new(at.x, map.height_at(at.x, at.y), at.y)
}

/// Stands the player inland of the ship with a view of it. Returns the direction of the view.
fn near_ship(state: &mut GameState, look: &mut Camera, map: &Heightmap) -> Vec2 {
    let ship = state.shipyard.position.xz();
    let inland = (-ship).normalize_or(Vec2::X);
    stand(state, look, map, ship + inland * 11.0, ship);
    -inland
}

fn stand(state: &mut GameState, look: &mut Camera, map: &Heightmap, at: Vec2, towards: Vec2) {
    state.player.position = ground(map, at);
    state.player.grounded = true;
    *look = Camera::facing(state.player.position, ground(map, towards));
}

/// Puts the player in front of a boss, which turns to the side so that its marks show.
fn boss(
    state: &mut GameState,
    look: &mut Camera,
    map: &Heightmap,
    kind: BossKind,
    distance: f32,
    change: impl FnOnce(&mut BossState),
) {
    state.shipyard.installed.insert(ShipPart::Rudder);
    let index = BossKind::ALL.iter().position(|k| *k == kind).unwrap();
    let home = state.bosses[index].position.xz();
    // From the side with the least difference in height, for a clear view.
    let flattest = (0..16)
        .map(|i| home + Vec2::from_angle(i as f32 * FRAC_PI_8) * distance)
        .min_by(|a, b| {
            let rise =
                |at: &Vec2| (map.height_at(at.x, at.y) - map.height_at(home.x, home.y)).abs();
            rise(a).total_cmp(&rise(b))
        })
        .unwrap();
    stand(state, look, map, flattest, home);
    look.pitch = -0.22;
    let towards = (flattest - home).normalize();
    let boss = &mut state.bosses[index];
    boss.facing = Vec2::from_angle(0.6).rotate(towards);
    boss.hp *= 0.4;
    change(&mut boss.state);
}

fn add_building(state: &mut GameState, kind: BuildingKind, at: Vec2) {
    let cell = GridCell::containing(at.x, at.y);
    let id = state.allocate_id();
    state.buildings.push(Building {
        id,
        kind,
        cell,
        rotation: (id.0 % 2) as u8,
        hp: kind.spec().max_hp,
    });
}

fn camp(state: &mut GameState, look: &mut Camera, map: &Heightmap) {
    let facing = near_ship(state, look, map);
    let side = Vec2::new(-facing.y, facing.x);
    look.pitch = -0.12;
    let player = state.player.position.xz();
    for (kind, ahead, across) in [
        (BuildingKind::Fence, 5.0, -3.0),
        (BuildingKind::Fence, 5.0, -1.0),
        (BuildingKind::Torch, 5.0, 3.2),
        (BuildingKind::Torch, 6.5, -5.0),
        (BuildingKind::SpikeTrap, 7.0, 1.0),
    ] {
        add_building(state, kind, player + facing * ahead + side * across);
    }
    for (i, (kind, ahead, across)) in [
        (EnemyKind::Crawler, 4.0, 1.4),
        (EnemyKind::Crawler, 7.0, -2.4),
        (EnemyKind::Brute, 8.0, 3.4),
        (EnemyKind::Crawler, 9.5, 0.4),
        (EnemyKind::Brute, 10.0, -4.0),
        (EnemyKind::Crawler, 13.0, 5.0),
    ]
    .into_iter()
    .enumerate()
    {
        let id = state.allocate_id();
        state.enemies.push(Enemy {
            id,
            kind,
            position: ground(map, player + facing * ahead + side * across),
            hp: kind.spec().max_hp,
            target: EnemyTarget::Player,
            attack_cooldown_ticks: if i == 0 { 60 } else { 0 },
        });
    }
    state.player.hp = 62.0;
    state.player.stamina = 45.0;
}
