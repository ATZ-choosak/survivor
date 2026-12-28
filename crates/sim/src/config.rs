//! Balance values. Specs use exhaustive `match`, so a new variant does not
//! compile until it has been balanced here.

use crate::model::{BossAttack, BossKind, BuildingKind, EnemyKind, Loot, ResourceKind, ToolTier};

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

/// Wounds heal slowly by daylight.
pub const HEAL_PER_SECOND: f32 = 0.5;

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

/// Horizontal radius of the player and of every enemy, for collisions with buildings.
pub const BODY_RADIUS: f32 = 0.35;

pub const DODGE_SPEED: f32 = 12.0;
/// The player takes no damage for this long.
pub const DODGE_TICKS: u32 = 16;
pub const DODGE_STAMINA: f32 = 20.0;

pub const ATTACK_TICKS: u32 = 32;
/// The swing lands when this many ticks of the attack are left.
pub const ATTACK_HIT_TICKS_LEFT: u32 = 22;
pub const ATTACK_STAMINA: f32 = 8.0;
pub const ATTACK_RANGE: f32 = 2.6;
/// Cosine of the half angle of the swing: 60 degrees to each side.
pub const ATTACK_ARC_COS: f32 = 0.5;
pub const BARE_HANDS_DAMAGE: f32 = 6.0;

/// Reach for pickups, and for installing parts on the ship.
pub const PICKUP_RANGE: f32 = 2.5;
pub const SHIP_RANGE: f32 = 6.0;

/// Side of one square building cell, in metres.
pub const BUILDING_CELL: f32 = 2.0;
/// Furthest distance from the player to the middle of a cell to build on or repair.
pub const BUILD_RANGE: f32 = 5.0;
/// Largest height difference between a cell's middle and its corners.
pub const MAX_BUILD_RISE: f32 = 0.8;
/// Paid for every hammer blow that repairs something.
pub const REPAIR_COST: Cost = &[(ResourceKind::Wood, 1)];

/// An enemy on a trap is hurt, and the trap worn, once per interval.
pub const TRAP_INTERVAL_TICKS: u32 = 32;
pub const TRAP_DAMAGE: f32 = 10.0;
pub const TRAP_WEAR: f32 = 5.0;

/// A wave has `WAVE_BASE + WAVE_GROWTH * day` enemies, up to `WAVE_MAX`.
pub const WAVE_BASE: u32 = 4;
pub const WAVE_GROWTH: u32 = 2;
pub const WAVE_MAX: u32 = 40;
/// Time between two enemies of a wave. The largest wave must fit into one night.
pub const WAVE_SPAWN_TICKS: u32 = seconds(3);
const _: () = assert!(WAVE_MAX * WAVE_SPAWN_TICKS < NIGHT_TICKS);
/// From this day on, every `BRUTE_EVERY`th enemy is a brute.
pub const BRUTE_FIRST_DAY: u32 = 2;
pub const BRUTE_EVERY: u32 = 4;
/// Every morning, each kind of resource is filled up to this many pickups, of this amount each.
/// Counted by kind, so that wood keeps coming even if nobody collects the rest.
pub const FORAGE: [(ResourceKind, usize, u32); 4] = [
    (ResourceKind::Wood, 26, 4),
    (ResourceKind::Fiber, 16, 3),
    (ResourceKind::Stone, 9, 4),
    (ResourceKind::Scrap, 9, 3),
];
/// They appear between these distances from the ship.
pub const FORAGE_MIN_DISTANCE: f32 = 10.0;
pub const FORAGE_MAX_DISTANCE: f32 = 160.0;

/// Enemies appear between these distances from the player, or from a departing ship.
pub const SPAWN_MIN_DISTANCE: f32 = 25.0;
pub const SPAWN_MAX_DISTANCE: f32 = 35.0;

/// Horizontal reach of an enemy's bite, beyond its target's surface for buildings.
pub const ENEMY_REACH: f32 = 1.5;
/// Largest height difference that any melee attack bridges.
pub const MELEE_HEIGHT: f32 = 2.0;
/// Enemies closer together than this push each other apart.
pub const ENEMY_SPACING: f32 = 0.9;
/// How far a brute looks for buildings to smash before it goes for the player.
pub const BRUTE_SIGHT: f32 = 20.0;
/// A brute that is this close to the player ignores buildings.
pub const BRUTE_PLAYER_RANGE: f32 = 4.0;

/// The mouth is this far above the feet.
pub const MOUTH_HEIGHT: f32 = 1.6;
/// How long the player can stay under water.
pub const BREATH_TICKS: u32 = seconds(10);
/// Breath comes back this many times as fast as it runs out.
pub const BREATH_RECOVERY: u32 = 4;
/// Dealt once per second without breath.
pub const DROWNING_DAMAGE: f32 = 8.0;

pub const SHIP_MAX_HP: f32 = 600.0;
pub const SHIP_RADIUS: f32 = 3.0;
/// Nobody can walk closer to the middle of the ship than this plus their own radius.
pub const SHIP_HULL: f32 = 1.8;
/// One interaction with a damaged, complete ship costs this and restores `SHIP_REPAIR`.
pub const SHIP_REPAIR_COST: Cost = &[(ResourceKind::Wood, 5)];
pub const SHIP_REPAIR: f32 = 150.0;
/// How close the player must be to leave with the ship.
pub const BOARDING_RANGE: f32 = 12.0;
/// Time between two attackers during the departure.
pub const DEPARTURE_SPAWN_TICKS: u32 = seconds(6);
/// During the departure, a crawler goes for the player instead of the ship within this range.
pub const CRAWLER_DISTRACTION: f32 = 8.0;

/// Damage factor against the coral golem while the sea floods its cave.
pub const GOLEM_WET_FACTOR: f32 = 0.1;
/// Below this share of its hit points the island lord rages.
pub const LORD_RAGE_HP: f32 = 0.5;
pub const LORD_RAGE_SPEED: f32 = 1.25;
/// Its telegraphs shrink to 3/5.
pub const LORD_RAGE_TELEGRAPH: (u32, u32) = (3, 5);

/// Horizontal radius of a boss when something hits it, or when it runs into the player.
pub const BOSS_RADIUS: f32 = 1.0;
pub const BOSS_PATROL_RADIUS: f32 = 8.0;
/// A boss notices the player from this far.
pub const BOSS_SIGHT: f32 = 14.0;
/// A boss gives up when it is this far from its home, unless the player is right there.
pub const BOSS_LEASH: f32 = 40.0;
/// Share of its full hit points that a patrolling boss regains per second.
pub const BOSS_HEAL_PER_SECOND: f32 = 0.05;
pub const BOSS_CHARGE_SPEED: f32 = 14.0;
/// How long a boss is stunned after charging into something solid.
pub const BOSS_CRASH_TICKS: u32 = seconds(3);
/// Damage factor against a staggered boss.
pub const STAGGER_BONUS: f32 = 1.5;

pub type Cost = &'static [(ResourceKind, u32)];

#[derive(Debug, Clone, Copy)]
pub struct BuildingSpec {
    pub max_hp: f32,
    pub cost: Cost,
    /// Height of a kind that blocks movement; it fills its whole cell.
    pub solid_height: Option<f32>,
}

impl BuildingKind {
    pub const fn spec(self) -> BuildingSpec {
        use ResourceKind::*;
        match self {
            Self::Fence => BuildingSpec {
                max_hp: 150.0,
                cost: &[(Wood, 4)],
                // Low enough for the player to jump onto, so nobody can wall themselves in.
                solid_height: Some(1.0),
            },
            Self::SpikeTrap => BuildingSpec {
                max_hp: 60.0,
                cost: &[(Wood, 3), (Scrap, 2)],
                solid_height: None,
            },
            Self::Torch => BuildingSpec {
                max_hp: 30.0,
                cost: &[(Wood, 1), (Fiber, 2)],
                solid_height: None,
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

    /// Time between two bites.
    pub const fn attack_ticks(self) -> u32 {
        match self {
            Self::Crawler => seconds(1),
            Self::Brute => seconds(2),
        }
    }

    pub const fn drops(self) -> Loot {
        match self {
            Self::Crawler => Loot::Resource {
                kind: ResourceKind::Fiber,
                amount: 1,
            },
            Self::Brute => Loot::Resource {
                kind: ResourceKind::Scrap,
                amount: 3,
            },
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AttackSpec {
    pub telegraph_ticks: u32,
    pub attack_ticks: u32,
    pub recovery_ticks: u32,
    /// Distances to the player from which the attack is started.
    pub from: f32,
    pub to: f32,
    /// How far a swipe or slam reaches.
    pub reach: f32,
    /// Multiplies the damage of the boss.
    pub damage_factor: f32,
}

impl BossAttack {
    pub const fn spec(self) -> AttackSpec {
        match self {
            Self::Swipe => AttackSpec {
                telegraph_ticks: 32,
                attack_ticks: 16,
                recovery_ticks: 48,
                from: 0.0,
                // Beyond the reach of the player's spear, so that nobody can poke for free.
                to: ATTACK_RANGE + BOSS_RADIUS + 0.1,
                reach: 4.3,
                damage_factor: 1.0,
            },
            Self::Charge => AttackSpec {
                telegraph_ticks: 48,
                attack_ticks: 64,
                recovery_ticks: 48,
                from: 5.0,
                to: 12.0,
                reach: 0.0,
                damage_factor: 1.5,
            },
            Self::Slam => AttackSpec {
                telegraph_ticks: 56,
                attack_ticks: 24,
                recovery_ticks: 64,
                from: 0.0,
                to: 4.0,
                reach: 5.0,
                damage_factor: 1.25,
            },
        }
    }
}

impl BossKind {
    pub const fn attacks(self) -> &'static [BossAttack] {
        match self {
            Self::WreckWarden => &[BossAttack::Swipe, BossAttack::Charge],
            Self::CoralGolem => &[BossAttack::Swipe, BossAttack::Slam],
            Self::IslandLord => &[BossAttack::Swipe, BossAttack::Charge, BossAttack::Slam],
        }
    }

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

    /// Damage of one swing with a spear of this tier.
    pub const fn spear_damage(self) -> f32 {
        match self {
            Self::Wood => 15.0,
            Self::Stone => 24.0,
            Self::Metal => 40.0,
        }
    }

    /// Hit points restored by one blow with a hammer of this tier.
    pub const fn hammer_repair(self) -> f32 {
        match self {
            Self::Wood => 40.0,
            Self::Stone => 60.0,
            Self::Metal => 90.0,
        }
    }
}
