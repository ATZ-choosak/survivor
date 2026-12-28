//! Balance values. Specs use exhaustive `match`, so a new variant does not
//! compile until it has been balanced here.

use crate::model::{BossKind, BuildingKind, EnemyKind, ResourceKind, ToolTier};

pub const TICK_HZ: u32 = 64;
pub const TICK_SECONDS: f32 = 1.0 / TICK_HZ as f32;

pub const fn seconds(s: u32) -> u32 {
    s * TICK_HZ
}

pub const DAY_TICKS: u32 = seconds(8 * 60);
pub const NIGHT_TICKS: u32 = seconds(4 * 60);
pub const DEPARTURE_TICKS: u32 = seconds(3 * 60);

/// One full high-to-high tide cycle, and how far the sea moves from its mean level.
pub const TIDE_PERIOD_TICKS: u32 = seconds(6 * 60);
pub const TIDE_AMPLITUDE: f32 = 1.5;

pub const PLAYER_MAX_HP: f32 = 100.0;
pub const PLAYER_MAX_STAMINA: f32 = 100.0;

pub const WALK_SPEED: f32 = 5.0;
pub const SPRINT_SPEED: f32 = 8.0;
pub const JUMP_SPEED: f32 = 7.0;
pub const GRAVITY: f32 = 20.0;
/// Steepest climbable ground, as rise over run (1.0 is 45 degrees).
pub const MAX_SLOPE: f32 = 1.0;
/// How far below the mean sea level the player can walk. The tide covers this ground more or
/// less deeply, but never changes where it is possible to walk.
pub const MAX_WADE_DEPTH: f32 = 1.2;

pub const SPRINT_STAMINA_PER_SECOND: f32 = 15.0;
pub const STAMINA_REGEN_PER_SECOND: f32 = 10.0;

/// Reach for pickups, and for installing parts on the ship.
pub const PICKUP_RANGE: f32 = 2.5;
pub const SHIP_RANGE: f32 = 6.0;

/// Side of one square building cell, in metres.
pub const BUILDING_CELL: f32 = 2.0;

pub type Cost = &'static [(ResourceKind, u32)];

#[derive(Debug, Clone, Copy)]
pub struct BuildingSpec {
    pub max_hp: f32,
    pub cost: Cost,
}

impl BuildingKind {
    pub const fn spec(self) -> BuildingSpec {
        use ResourceKind::*;
        match self {
            Self::Fence => BuildingSpec {
                max_hp: 150.0,
                cost: &[(Wood, 4)],
            },
            Self::SpikeTrap => BuildingSpec {
                max_hp: 60.0,
                cost: &[(Wood, 3), (Scrap, 2)],
            },
            Self::Torch => BuildingSpec {
                max_hp: 30.0,
                cost: &[(Wood, 1), (Fiber, 2)],
            },
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CreatureSpec {
    pub max_hp: f32,
    pub speed: f32,
    pub damage: f32,
}

impl EnemyKind {
    pub const fn spec(self) -> CreatureSpec {
        match self {
            Self::Crawler => CreatureSpec {
                max_hp: 30.0,
                speed: 4.0,
                damage: 8.0,
            },
            Self::Brute => CreatureSpec {
                max_hp: 120.0,
                speed: 2.5,
                damage: 25.0,
            },
        }
    }
}

impl BossKind {
    pub const fn spec(self) -> CreatureSpec {
        match self {
            Self::WreckWarden => CreatureSpec {
                max_hp: 800.0,
                speed: 3.5,
                damage: 20.0,
            },
            Self::CoralGolem => CreatureSpec {
                max_hp: 1200.0,
                speed: 2.5,
                damage: 30.0,
            },
            Self::IslandLord => CreatureSpec {
                max_hp: 1800.0,
                speed: 4.5,
                damage: 35.0,
            },
        }
    }
}

impl ToolTier {
    /// Cost to craft a tool at this tier.
    pub const fn cost(self) -> Cost {
        use ResourceKind::*;
        match self {
            Self::Wood => &[(Wood, 5), (Fiber, 3)],
            Self::Stone => &[(Wood, 5), (Stone, 8), (Fiber, 5)],
            Self::Metal => &[(Wood, 5), (Scrap, 12), (Fiber, 8)],
        }
    }
}
