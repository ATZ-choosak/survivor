//! Balance values. Specs use exhaustive `match`, so a new variant does not
//! compile until it has been balanced here.

use glam::Vec2;

use crate::model::{
    AnimalKind, BossAttack, BossKind, BuildingKind, EnemyKind, HerbKind, LandmarkKind, Loot,
    NodeKind, ResourceKind, ShipPart, Station, Strike, SupplyKind, ToolKind, ToolTier,
};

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

/// Nobody swims out to where the sea floor lies deeper than this: the current is too strong.
pub const SWIM_LIMIT: f32 = 17.0;
/// In water deeper than this the player swims.
pub const SWIM_DEPTH: f32 = 1.3;
/// How far below the surface the feet of a swimmer hang who keeps the head up.
pub const FLOAT_DEPTH: f32 = 1.5;
/// Of the walking or sprinting speed.
pub const SWIM_FACTOR: f32 = 0.6;
/// How fast a swimmer takes on the wanted speed, per tick.
pub const SWIM_GRIP: f32 = 0.07;
/// Share of the speed at which a diver at rest rises, and the most of it far below the surface.
pub const BUOYANCY: f32 = 0.10;
pub const BUOYANCY_MAX: f32 = 0.40;
/// Water up to the chest leaves this share of the speed on foot.
pub const WADE_FACTOR: f32 = 0.45;
/// Water over the ankles and no more holds nobody back.
pub const WADE_FROM: f32 = 0.25;
/// Below this depth of water a river pulls at nobody's legs.
pub const FLOW_DEPTH: f32 = 0.35;
/// This deep in the water, somebody has got into it.
pub const SPLASH_DEPTH: f32 = 0.45;
/// Looking down more steeply than this, a swimmer dives. In radians.
pub const DIVE_PITCH: f32 = 0.35;
/// Swimmers use up their breath this many times more slowly.
pub const DIVER_BREATH: u64 = 3;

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
/// How close the player has to be to bring something to a blueprint, beyond its edge.
pub const SUPPLY_RANGE: f32 = 3.5;
pub const BLUEPRINT_MAX: usize = 200;
/// Parts of a house are this wide, a storey is this high, and its floor this thick.
pub const MODULE: f32 = 3.0;
pub const STOREY: f32 = 2.6;
pub const SLAB: f32 = 0.15;
/// How far a foundation reaches above and below its underside.
pub const FOUNDATION: f32 = 0.3;
pub const FOUNDATION_DEPTH: f32 = 1.6;
/// How much higher the upper end of a roof is than the lower one.
pub const ROOF_RISE: f32 = 1.8;
/// Floors, stairs and roofs up to this height are stepped onto.
pub const STEP_HEIGHT: f32 = 0.45;
/// From the feet to the top of the head.
pub const BODY_HEIGHT: f32 = 1.75;
/// Largest height difference between a cell's middle and its corners.
pub const MAX_BUILD_RISE: f32 = 0.8;
/// How close a station has to be to craft at it, and to build what needs it.
pub const STATION_RANGE: f32 = 5.0;
pub const BUILD_STATION_RANGE: f32 = 25.0;

/// A burning campfire keeps off the cold this far. At night it also heals.
pub const FIRE_RANGE: f32 = 7.0;
/// Factor on the recovery of stamina in the cold, and with a full water bag.
pub const COLD_FACTOR: f32 = 0.5;
pub const WATER_BAG_FACTOR: f32 = 1.5;
/// A tent shelters, and a hammock heals, this far from its middle.
pub const SHELTER_RANGE: f32 = 2.5;
pub const HAMMOCK_HEAL_PER_SECOND: f32 = 3.0;

/// Acid rain never falls before this, so that nobody meets it in the first hours.
pub const FIRST_STORM_TICKS: u32 = seconds(18 * 60);
pub const CLEAR_MIN_TICKS: u32 = seconds(9 * 60);
pub const CLEAR_MAX_TICKS: u32 = seconds(16 * 60);
pub const STORM_TICKS: u32 = seconds(70);
/// Harmless rain comes much more often.
pub const FIRST_SHOWER_TICKS: u32 = seconds(5 * 60);
pub const DRY_TICKS: (u32, u32) = (seconds(3 * 60), seconds(8 * 60));
pub const SHOWER_TICKS: (u32, u32) = (seconds(60), seconds(150));
/// Share of the usual cold that goes through wet clothes by day.
pub const RAIN_CHILL: f32 = 0.45;
/// Dealt once per second without shelter.
pub const ACID_DAMAGE: f32 = 0.4;

/// Damage of any unsuitable tool to a tree or rock.
pub const BLUNT_HARVEST: f32 = 2.0;
/// How far past its surface a tree or rock can be struck from.
pub const HARVEST_REACH: f32 = 2.0;
/// Days until something harvested is back.
pub const REGROW_DAYS: u32 = 3;
/// How often a blow with bare hands against wood hurts the player, and how much.
pub const BARE_HANDS_RISK: f32 = 0.10;
pub const BARE_HANDS_INJURY: f32 = 4.0;
/// Side of the squares that hold one small plant each.
pub const PATCH_SIZE: f32 = 16.0 / 12.0;
/// How far away a small plant can be picked.
pub const GATHER_REACH: f32 = 2.6;
/// Days until a small plant is back.
pub const HERB_DAYS: u32 = 2;

pub const CROSSBOW_RANGE: f32 = 32.0;
pub const BOW_RANGE: f32 = 24.0;
/// Bolts hit within this distance of their line.
pub const BOLT_RADIUS: f32 = 0.7;
pub const VENOM_TICKS: u32 = seconds(6);
/// Once per second.
pub const VENOM_DAMAGE: f32 = 6.0;
/// Against bosses, which venom does not poison.
pub const VENOM_BOSS_FACTOR: f32 = 1.4;

/// An enemy on a trap is hurt, and the trap worn, once per interval.
pub const TRAP_INTERVAL_TICKS: u32 = 32;
pub const TRAP_DAMAGE: f32 = 10.0;
pub const TRAP_WEAR: f32 = 5.0;
pub const SPLINTER_RADIUS: f32 = 2.6;
pub const SPLINTER_DAMAGE: f32 = 35.0;
pub const STEEL_TRAP_DAMAGE: f32 = 45.0;
pub const STEEL_TRAP_TICKS: u32 = seconds(4);
/// Per interval, to everybody who stands in burning pitch.
pub const MOAT_DAMAGE: f32 = 9.0;
/// Lit pitch sets off more pitch this far away, from middle to middle, once it has burned for
/// this long.
pub const MOAT_SPREAD_RANGE: f32 = 2.9;
pub const MOAT_SPREAD_TICKS: u32 = 16;
pub const ALARM_RANGE: f32 = 9.0;
/// Enemies smell bait from this far.
pub const BAIT_RANGE: f32 = 16.0;
pub const THORN_DAMAGE: f32 = 6.0;
/// Spotlights need a running generator this close, and light this far.
pub const POWER_RANGE: f32 = 20.0;
pub const SPOTLIGHT_RANGE: f32 = 13.0;
pub const PHOSPHOR_RANGE: f32 = 6.0;
/// Factors on the speed of an enemy; the strongest one counts.
pub const PITCH_PACE: f32 = 0.45;
pub const LIGHT_PACE: f32 = 0.6;
pub const VENOM_PACE: f32 = 0.7;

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
pub const FORAGE: [(ResourceKind, usize, u32); 9] = [
    (ResourceKind::Wood, 26, 4),
    (ResourceKind::Fiber, 16, 3),
    (ResourceKind::Stone, 9, 4),
    (ResourceKind::Scrap, 9, 3),
    (ResourceKind::Rope, 6, 2),
    (ResourceKind::Canvas, 5, 1),
    (ResourceKind::Resin, 10, 2),
    (ResourceKind::Coconut, 8, 1),
    (ResourceKind::Herb, 8, 1),
];
/// What the storm threw out of the ship: lies around it when a game begins.
pub const WRECKAGE: [(Loot, usize); 17] = {
    use ResourceKind::*;
    const fn some(kind: ResourceKind, amount: u32) -> Loot {
        Loot::Resource { kind, amount }
    }
    const fn supply(kind: SupplyKind, amount: u32) -> Loot {
        Loot::Supply { kind, amount }
    }
    // From the nearest to the farthest.
    [
        (Loot::Tool(ToolKind::Knife, ToolTier::Stone), 1),
        (supply(SupplyKind::Water, 2), 1),
        (some(Canvas, 1), 3),
        (some(Wood, 3), 4),
        (Loot::Tool(ToolKind::Torch, ToolTier::Wood), 1),
        (supply(SupplyKind::Bandage, 2), 1),
        (some(Scrap, 2), 4),
        (some(Rope, 1), 3),
        (some(Plank, 2), 4),
        (supply(SupplyKind::SmokedMeat, 2), 1),
        (Loot::Tool(ToolKind::Axe, ToolTier::Wood), 1),
        (some(Coconut, 1), 3),
        (some(Fiber, 3), 3),
        (supply(SupplyKind::Flare, 1), 1),
        (some(Nails, 6), 1),
        (some(Wood, 3), 4),
        (some(Scrap, 2), 3),
    ]
};
/// It lies between these distances from the ship.
pub const WRECKAGE_DISTANCE: (f32, f32) = (6.5, 25.0);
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
/// The ship is found as a wreck.
pub const SHIP_FOUND_HP: f32 = 300.0;
pub const SLIPWAY_COST: Cost = &[
    (ResourceKind::Plank, 6),
    (ResourceKind::Nails, 6),
    (ResourceKind::Rope, 2),
    (ResourceKind::Pulley, 1),
];
/// With the plating, this share of the damage gets through.
pub const PLATING_FACTOR: f32 = 0.6;
/// With the windlass, the departure takes this long.
pub const WINDLASS_DEPARTURE_TICKS: u32 = seconds(2 * 60);
pub const SHIP_RADIUS: f32 = 3.0;
/// Nobody can walk closer to the keel of the ship than this plus their own radius.
pub const SHIP_HULL: f32 = 1.6;
/// Where the bow points, as x and z. A unit vector.
pub const SHIP_FACING: Vec2 = Vec2::new(0.6, -0.8);
/// Half the length of the keel.
pub const SHIP_KEEL: f32 = 2.2;
/// One interaction with a damaged ship costs this and restores `SHIP_REPAIR`.
pub const SHIP_REPAIR_COST: Cost = &[(ResourceKind::Wood, 4), (ResourceKind::Resin, 2)];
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
    /// Paid for every hammer blow that repairs it.
    pub repair: Cost,
    /// Has to stand within [`BUILD_STATION_RANGE`] of the player.
    pub station: Option<Station>,
    /// Has to be installed on the ship.
    pub part: Option<ShipPart>,
}

impl BuildingKind {
    pub const fn spec(self) -> BuildingSpec {
        use ResourceKind::*;
        const WOOD: Cost = &[(Wood, 1)];
        const IRON: Cost = &[(Scrap, 1)];
        let simple = BuildingSpec {
            max_hp: 0.0,
            cost: &[],
            repair: WOOD,
            station: None,
            part: None,
        };
        match self {
            Self::Fence => BuildingSpec {
                max_hp: 150.0,
                cost: &[(Wood, 4)],
                ..simple
            },
            Self::Torch => BuildingSpec {
                max_hp: 30.0,
                cost: &[(Wood, 1), (Fiber, 2)],
                ..simple
            },
            Self::Campfire => BuildingSpec {
                max_hp: 80.0,
                cost: &[(Wood, 4), (Stone, 2)],
                ..simple
            },
            Self::Bench => BuildingSpec {
                max_hp: 400.0,
                cost: &[(Wood, 8), (Fiber, 3)],
                station: Some(Station::Campfire),
                ..simple
            },
            Self::Forge => BuildingSpec {
                max_hp: 700.0,
                cost: &[(Stone, 10), (Wood, 4), (Scrap, 6)],
                repair: &[(Stone, 1)],
                station: Some(Station::Bench),
                ..simple
            },
            Self::CartographyTable => BuildingSpec {
                max_hp: 100.0,
                cost: &[(Plank, 4), (Canvas, 1)],
                station: Some(Station::Bench),
                part: Some(ShipPart::Rudder),
                ..simple
            },
            Self::ThornFence => BuildingSpec {
                max_hp: 240.0,
                cost: &[(Plank, 4), (Rope, 1)],
                station: Some(Station::Bench),
                ..simple
            },
            Self::SpikeTrap => BuildingSpec {
                max_hp: 60.0,
                cost: &[(Wood, 3), (Scrap, 2)],
                station: Some(Station::Bench),
                ..simple
            },
            Self::Tripwire => BuildingSpec {
                max_hp: 30.0,
                cost: &[(Wood, 2), (Rope, 1)],
                station: Some(Station::Bench),
                ..simple
            },
            Self::SteelTrap => BuildingSpec {
                max_hp: 120.0,
                cost: &[(Iron, 2), (Nails, 2)],
                repair: IRON,
                station: Some(Station::Forge),
                ..simple
            },
            Self::PitchMoat => BuildingSpec {
                max_hp: 100.0,
                cost: &[(Resin, 2), (Wood, 1)],
                station: Some(Station::Bench),
                ..simple
            },
            Self::NoiseAlarm => BuildingSpec {
                max_hp: 20.0,
                cost: &[(Scrap, 2), (Fiber, 2)],
                station: Some(Station::Bench),
                ..simple
            },
            Self::Bait => BuildingSpec {
                max_hp: 90.0,
                cost: &[(Bone, 2), (PhosphorGland, 1)],
                repair: &[(Bone, 1)],
                station: Some(Station::Campfire),
                ..simple
            },
            Self::Tent => BuildingSpec {
                max_hp: 100.0,
                cost: &[(Canvas, 3), (Rope, 2), (Wood, 4)],
                repair: &[(Fiber, 2)],
                station: Some(Station::Bench),
                part: Some(ShipPart::Sail),
            },
            Self::Hammock => BuildingSpec {
                max_hp: 50.0,
                cost: &[(Canvas, 2), (Rope, 2), (Wood, 2)],
                repair: &[(Fiber, 2)],
                station: Some(Station::Bench),
                part: Some(ShipPart::Sail),
            },
            Self::Generator => BuildingSpec {
                max_hp: 180.0,
                cost: &[(Iron, 4), (Scrap, 4), (Rope, 1)],
                repair: IRON,
                station: Some(Station::Forge),
                part: Some(ShipPart::Engine),
            },
            Self::Spotlight => BuildingSpec {
                max_hp: 60.0,
                cost: &[(Iron, 2), (Scrap, 2)],
                repair: IRON,
                station: Some(Station::Forge),
                part: Some(ShipPart::Engine),
            },
            Self::Foundation => BuildingSpec {
                max_hp: 600.0,
                cost: &[(Stone, 4), (Wood, 3)],
                repair: &[(Stone, 1)],
                ..simple
            },
            Self::Floor => BuildingSpec {
                max_hp: 200.0,
                cost: &[(Wood, 4)],
                ..simple
            },
            Self::Wall => BuildingSpec {
                max_hp: 260.0,
                cost: &[(Wood, 5)],
                ..simple
            },
            Self::WindowWall => BuildingSpec {
                max_hp: 220.0,
                cost: &[(Wood, 5), (Fiber, 1)],
                ..simple
            },
            Self::StoneWall => BuildingSpec {
                max_hp: 700.0,
                cost: &[(Stone, 8), (Wood, 2)],
                repair: &[(Stone, 1)],
                station: Some(Station::Bench),
                ..simple
            },
            Self::HalfWall => BuildingSpec {
                max_hp: 140.0,
                cost: &[(Wood, 2)],
                ..simple
            },
            Self::Doorway => BuildingSpec {
                max_hp: 220.0,
                cost: &[(Wood, 4)],
                ..simple
            },
            Self::Door => BuildingSpec {
                max_hp: 220.0,
                cost: &[(Wood, 6), (Fiber, 2)],
                ..simple
            },
            Self::Stairs => BuildingSpec {
                max_hp: 200.0,
                cost: &[(Wood, 6)],
                ..simple
            },
            Self::Roof => BuildingSpec {
                max_hp: 160.0,
                cost: &[(Wood, 3), (Fiber, 4)],
                repair: &[(Fiber, 2)],
                ..simple
            },
            Self::Gable => BuildingSpec {
                max_hp: 160.0,
                cost: &[(Wood, 3)],
                ..simple
            },
            Self::Pillar => BuildingSpec {
                max_hp: 240.0,
                cost: &[(Wood, 2)],
                ..simple
            },
            Self::Bed => BuildingSpec {
                max_hp: 80.0,
                cost: &[(Wood, 5), (Fiber, 8)],
                repair: &[(Fiber, 2)],
                ..simple
            },
        }
    }

    /// The station that it is, if any.
    pub const fn station(self) -> Option<Station> {
        match self {
            Self::Campfire => Some(Station::Campfire),
            Self::Bench => Some(Station::Bench),
            Self::Forge => Some(Station::Forge),
            Self::CartographyTable => Some(Station::CartographyTable),
            Self::Fence
            | Self::ThornFence
            | Self::SpikeTrap
            | Self::Torch
            | Self::Tripwire
            | Self::SteelTrap
            | Self::PitchMoat
            | Self::NoiseAlarm
            | Self::Bait
            | Self::Tent
            | Self::Hammock
            | Self::Generator
            | Self::Spotlight
            | Self::Foundation
            | Self::Floor
            | Self::Wall
            | Self::WindowWall
            | Self::StoneWall
            | Self::HalfWall
            | Self::Doorway
            | Self::Door
            | Self::Stairs
            | Self::Roof
            | Self::Gable
            | Self::Pillar
            | Self::Bed => None,
        }
    }

    /// How long it burns or runs on one filling, or rings.
    pub const fn active_ticks(self) -> u32 {
        match self {
            // From the afternoon through the whole night.
            Self::Campfire => seconds(8 * 60),
            Self::Generator => seconds(6 * 60),
            Self::PitchMoat => seconds(20),
            Self::NoiseAlarm => seconds(10),
            Self::Fence
            | Self::ThornFence
            | Self::SpikeTrap
            | Self::Torch
            | Self::Bench
            | Self::Forge
            | Self::CartographyTable
            | Self::Tripwire
            | Self::SteelTrap
            | Self::Bait
            | Self::Tent
            | Self::Hammock
            | Self::Spotlight
            | Self::Foundation
            | Self::Floor
            | Self::Wall
            | Self::WindowWall
            | Self::StoneWall
            | Self::HalfWall
            | Self::Doorway
            | Self::Door
            | Self::Stairs
            | Self::Roof
            | Self::Gable
            | Self::Pillar
            | Self::Bed => 0,
        }
    }
}

/// The largest radius of any [`NodeKind`].
pub const NODE_RADIUS: f32 = 1.0;
/// Trees grow up to this height, and snow lies from here on.
pub const TREE_LINE: f32 = 92.0;
pub const SNOW_LINE: f32 = 118.0;

/// How many ore veins are found under the open sky, and how many of them near the ship.
pub const SURFACE_ORE: (u32, u32) = (22, 7);
/// Ground without trees around the mouths of caves and around old places.
pub const PLACE_CLEARING: f32 = 8.5;

// Wildlife.

/// Animals around the player at the same time.
pub const ANIMALS: usize = 12;
/// They appear between these distances from the player, and are forgotten beyond the last.
pub const ANIMAL_NEAR: f32 = 45.0;
pub const ANIMAL_FAR: f32 = 85.0;
pub const ANIMAL_GONE: f32 = 130.0;
/// They keep this far away from the ship.
pub const ANIMAL_SHY: f32 = 45.0;
/// Share of their speed when nothing is wrong.
pub const ANIMAL_WALK: f32 = 0.16;
pub const BOAR_WARNING_TICKS: u32 = seconds(2);
pub const BOAR_CHASE: f32 = 22.0;
/// Hunters leave less time to get away.
pub const HUNTER_WARNING_TICKS: u32 = seconds(1);
/// Wolves notice people from this far away at night.
pub const WOLF_NIGHT: f32 = 24.0;
pub const WOLF_CHASE: f32 = 40.0;
pub const ALLIGATOR_CHASE: f32 = 11.0;
/// Goats live from here up, and alligators no further than this from water.
pub const GOAT_HEIGHT: f32 = 45.0;
pub const ALLIGATOR_SHORE: f32 = 9.0;
/// An alligator swims with only its back above the water.
pub const ALLIGATOR_FLOATS: f32 = 0.38;
/// Sharks and turtles around a player near the sea, and how many of them are sharks.
pub const SEA_ANIMALS: usize = 5;
pub const SHARKS: usize = 2;
/// They need this much water.
pub const SEA_ANIMAL_DEPTH: f32 = 4.5;
/// How long a shark circles before it bites.
pub const SHARK_CIRCLES_TICKS: u32 = seconds(5);
pub const SHARK_CHASE_TICKS: u32 = seconds(9);
/// Fish around a player who is near water, how far from them they come and go, and the water that
/// they need.
pub const FISH: usize = 9;
pub const FISH_NEAR: f32 = 6.0;
pub const FISH_FAR: f32 = 26.0;
pub const FISH_GONE: f32 = 45.0;
pub const FISH_DEPTH: f32 = 0.5;
/// Fish bear somebody who stands still or wades slowly this close.
pub const FISH_CALM: f32 = 0.7;
/// How wide an animal is for a blow or a bolt.
pub const ANIMAL_RADIUS: f32 = 0.5;
/// Thirst that one mouthful from a river quenches.
pub const RIVER_DRINK: f32 = 25.0;

impl AnimalKind {
    pub const fn spec(self) -> CreatureSpec {
        match self {
            Self::Deer => CreatureSpec {
                max_hp: 32.0,
                speed: 8.6,
                damage: 0.0,
            },
            Self::Boar => CreatureSpec {
                max_hp: 60.0,
                speed: 7.0,
                damage: 14.0,
            },
            Self::Shark => CreatureSpec {
                max_hp: 90.0,
                speed: 5.4,
                damage: 18.0,
            },
            Self::Turtle => CreatureSpec {
                max_hp: 40.0,
                speed: 2.6,
                damage: 0.0,
            },
            Self::Goat => CreatureSpec {
                max_hp: 40.0,
                speed: 7.8,
                damage: 0.0,
            },
            Self::Bear => CreatureSpec {
                max_hp: 140.0,
                speed: 7.2,
                damage: 26.0,
            },
            Self::Wolf => CreatureSpec {
                max_hp: 42.0,
                speed: 7.8,
                damage: 10.0,
            },
            Self::Alligator => CreatureSpec {
                max_hp: 110.0,
                speed: 4.4,
                damage: 24.0,
            },
            Self::Fox => CreatureSpec {
                max_hp: 18.0,
                speed: 8.2,
                damage: 0.0,
            },
            Self::Rabbit => CreatureSpec {
                max_hp: 8.0,
                speed: 8.4,
                damage: 0.0,
            },
            Self::Fish => CreatureSpec {
                max_hp: 4.0,
                speed: 3.4,
                damage: 0.0,
            },
            Self::Masked => CreatureSpec {
                max_hp: 45.0,
                speed: 5.8,
                damage: 10.0,
            },
            // Its venom does the harm.
            Self::Shaman => CreatureSpec {
                max_hp: 36.0,
                speed: 4.6,
                damage: 0.0,
            },
            Self::Chief => CreatureSpec {
                max_hp: 130.0,
                speed: 4.7,
                damage: 20.0,
            },
            Self::Frozen => CreatureSpec {
                max_hp: 60.0,
                speed: 3.6,
                damage: 14.0,
            },
        }
    }

    /// How long it only threatens whoever is too close to its home.
    pub const fn warning_ticks(self) -> u32 {
        match self {
            Self::Masked | Self::Shaman | Self::Chief => seconds(5),
            Self::Frozen => seconds(2),
            Self::Deer
            | Self::Boar
            | Self::Shark
            | Self::Turtle
            | Self::Goat
            | Self::Bear
            | Self::Wolf
            | Self::Alligator
            | Self::Fox
            | Self::Rabbit
            | Self::Fish => BOAR_WARNING_TICKS,
        }
    }

    /// Nobody is warned who is this close.
    pub const fn patience(self) -> f32 {
        match self {
            Self::Masked | Self::Shaman | Self::Chief => 6.5,
            Self::Frozen => 2.5,
            Self::Deer
            | Self::Boar
            | Self::Shark
            | Self::Turtle
            | Self::Goat
            | Self::Bear
            | Self::Wolf
            | Self::Alligator
            | Self::Fox
            | Self::Rabbit
            | Self::Fish => 0.0,
        }
    }

    /// From one blow to the next, for those with a home.
    pub const fn recovery_ticks(self) -> u32 {
        match self {
            Self::Shaman => seconds(5),
            Self::Chief | Self::Frozen => seconds(3),
            Self::Masked => seconds(2),
            Self::Deer
            | Self::Boar
            | Self::Shark
            | Self::Turtle
            | Self::Goat
            | Self::Bear
            | Self::Wolf
            | Self::Alligator
            | Self::Fox
            | Self::Rabbit
            | Self::Fish => seconds(3) / 2,
        }
    }

    /// It minds whoever comes closer than this.
    pub const fn shyness(self) -> f32 {
        match self {
            Self::Deer => 15.0,
            Self::Boar => 5.5,
            Self::Shark => 17.0,
            Self::Turtle => 4.0,
            Self::Goat => 13.0,
            Self::Bear => 8.0,
            Self::Wolf => 7.0,
            Self::Alligator => 6.5,
            Self::Fox => 12.0,
            Self::Rabbit => 9.0,
            Self::Fish => 3.6,
            Self::Masked | Self::Shaman | Self::Chief => 21.0,
            Self::Frozen => 9.0,
        }
    }

    /// Its teeth or claws reach this far from its middle.
    pub const fn reach(self) -> f32 {
        match self {
            Self::Deer
            | Self::Boar
            | Self::Goat
            | Self::Wolf
            | Self::Fox
            | Self::Rabbit
            | Self::Fish => ENEMY_REACH,
            // With clubs.
            Self::Masked | Self::Shaman | Self::Frozen => ENEMY_REACH + 0.4,
            Self::Chief => ENEMY_REACH + 0.9,
            Self::Shark | Self::Turtle => 1.7,
            Self::Bear => ENEMY_REACH + 0.4,
            Self::Alligator => ENEMY_REACH + 0.8,
        }
    }

    /// How many of a kind there are around a player at most.
    pub const fn most(self) -> usize {
        match self {
            Self::Deer => 5,
            Self::Boar | Self::Goat => 4,
            Self::Shark => SHARKS,
            Self::Turtle => SEA_ANIMALS,
            Self::Bear => 1,
            Self::Wolf => 3,
            Self::Alligator | Self::Fox => 2,
            Self::Rabbit => 4,
            Self::Fish => FISH,
            Self::Masked | Self::Shaman | Self::Chief | Self::Frozen => 0,
        }
    }

    pub const fn remains(self) -> Cost {
        match self {
            Self::Deer => &[(ResourceKind::Meat, 3), (ResourceKind::Bone, 1)],
            Self::Boar => &[(ResourceKind::Meat, 4), (ResourceKind::Bone, 2)],
            Self::Shark => &[(ResourceKind::Meat, 5), (ResourceKind::Bone, 3)],
            Self::Turtle => &[(ResourceKind::Meat, 2), (ResourceKind::Bone, 2)],
            Self::Goat => &[(ResourceKind::Meat, 3), (ResourceKind::Bone, 2)],
            Self::Bear => &[(ResourceKind::Meat, 6), (ResourceKind::Bone, 4)],
            Self::Wolf => &[(ResourceKind::Meat, 2), (ResourceKind::Bone, 2)],
            Self::Alligator => &[(ResourceKind::Meat, 5), (ResourceKind::Bone, 3)],
            Self::Fox => &[(ResourceKind::Meat, 1), (ResourceKind::Bone, 1)],
            Self::Rabbit => &[(ResourceKind::Meat, 1)],
            Self::Fish => &[(ResourceKind::Fish, 1)],
            Self::Masked => &[(ResourceKind::Rope, 1), (ResourceKind::Bone, 1)],
            Self::Shaman => &[(ResourceKind::VenomGland, 1), (ResourceKind::Herb, 2)],
            Self::Chief => &[(ResourceKind::Iron, 2), (ResourceKind::Bone, 3)],
            Self::Frozen => &[(ResourceKind::Canvas, 1), (ResourceKind::Nails, 2)],
        }
    }
}

/// People come into sight this far from the player.
pub const FOLK_NEAR: f32 = 95.0;
/// How far beyond its territory somebody is driven out.
pub const FOLK_LEASH: f32 = 14.0;
/// How many of a village attack at the same moment.
pub const FOLK_ATTACKERS: usize = 2;
/// How close they come to the player and to each other.
pub const FOLK_ROOM: f32 = 1.45;
/// How long a blow takes, and how much of that is left when it lands.
pub const FOLK_STRIKE_TICKS: u32 = seconds(1);
pub const FOLK_HIT_TICKS: u32 = 25;
/// The distance that a shaman keeps.
pub const SHAMAN_RANGE: (f32, f32) = (7.0, 15.0);
/// Warmth that the touch of the frozen takes, and how much a light in the hand slows them.
pub const FROZEN_CHILL: f32 = 10.0;
pub const FROZEN_DREAD: f32 = 0.55;
/// Who is this close to the ship can still get ready for a long way.
pub const CAMP_RANGE: f32 = 250.0;
/// What burns on the summit.
pub const BEACON_COST: Cost = &[(ResourceKind::Wood, 10), (ResourceKind::Resin, 3)];

impl LandmarkKind {
    /// How far around it its people suffer nobody. 0 if nobody lives there.
    pub const fn territory(self) -> f32 {
        match self {
            Self::Shrine | Self::Tower | Self::Camp | Self::StoneCircle | Self::SunkenShip => 0.0,
            Self::Village => 24.0,
            Self::Beacon => 14.0,
        }
    }

    /// How far from its middle its people stand.
    pub const fn ring(self) -> f32 {
        match self {
            Self::Shrine | Self::Tower | Self::Camp | Self::StoneCircle | Self::SunkenShip => 0.0,
            Self::Village => 3.2,
            Self::Beacon => 5.6,
        }
    }

    /// No trees stand closer to it than this.
    pub const fn clearing(self) -> f32 {
        match self {
            Self::Shrine | Self::Tower | Self::Camp | Self::StoneCircle | Self::SunkenShip => {
                PLACE_CLEARING
            }
            Self::Village | Self::Beacon => 12.0,
        }
    }

    /// What its chest holds.
    pub const fn treasure(self) -> (Cost, &'static [(SupplyKind, u32)]) {
        use ResourceKind::*;
        match self {
            Self::Shrine => (
                &[(PhosphorGland, 2), (Resin, 4)],
                &[(SupplyKind::Tonic, 1), (SupplyKind::Flare, 2)],
            ),
            Self::Tower => (&[(Iron, 2), (Nails, 6)], &[(SupplyKind::Bolt, 6)]),
            Self::Camp => (
                &[(Canvas, 2), (Rope, 2)],
                &[(SupplyKind::Bandage, 2), (SupplyKind::Water, 1)],
            ),
            Self::StoneCircle => (&[(VenomGland, 2), (Herb, 3)], &[(SupplyKind::Antidote, 1)]),
            Self::SunkenShip => (
                &[(Iron, 3), (Nails, 8), (Scrap, 4), (Canvas, 2)],
                &[(SupplyKind::Tonic, 1), (SupplyKind::Flare, 2)],
            ),
            Self::Village => (
                &[(Iron, 4), (Rope, 3), (VenomGland, 3), (PhosphorGland, 3)],
                &[(SupplyKind::Tonic, 2), (SupplyKind::Antidote, 2)],
            ),
            Self::Beacon => (&[], &[]),
        }
    }
}

impl HerbKind {
    /// Fiber that one plant gives.
    pub const fn fiber(self) -> u32 {
        match self {
            Self::Grass | Self::Fern | Self::BroadLeaf | Self::Flowers | Self::Hibiscus => 1,
            Self::TallGrass | Self::Creeper | Self::Bush => 2,
        }
    }
}

impl NodeKind {
    /// Whether bare hands can break it at all.
    pub const fn yields_to_hands(self) -> bool {
        match self {
            Self::Palm | Self::Tree | Self::Wreck => true,
            Self::Rock | Self::IronVein | Self::CoalSeam => false,
        }
    }

    pub const fn max_hp(self) -> f32 {
        match self {
            Self::Palm | Self::Wreck => 40.0,
            Self::Tree | Self::Rock => 60.0,
            Self::IronVein | Self::CoalSeam => 80.0,
        }
    }

    pub const fn yields(self) -> Cost {
        use ResourceKind::*;
        match self {
            Self::Palm => &[(Wood, 4), (Fiber, 2), (Coconut, 1)],
            Self::Tree => &[(Wood, 6), (Resin, 2)],
            Self::Rock => &[(Stone, 6)],
            Self::Wreck => &[(Scrap, 4), (Rope, 1), (Canvas, 1)],
            Self::IronVein => &[(IronOre, 4), (Stone, 2)],
            Self::CoalSeam => &[(Coal, 4), (Stone, 2)],
        }
    }

    /// Radius that blocks movement.
    pub const fn radius(self) -> f32 {
        match self {
            Self::Palm => 0.22,
            Self::Tree => 0.45,
            Self::Rock | Self::IronVein | Self::CoalSeam => 0.85,
            Self::Wreck => 1.0,
        }
    }
}

impl ToolKind {
    /// Hits that a new one lasts for, or lit ticks for a torch.
    pub const fn max_uses(self, tier: ToolTier) -> u32 {
        match self {
            Self::Torch => seconds(5 * 60),
            Self::PhosphorTorch => seconds(8 * 60),
            Self::Axe
            | Self::Pickaxe
            | Self::Spear
            | Self::Hammer
            | Self::Crossbow
            | Self::Knife
            | Self::Club
            | Self::Machete
            | Self::Cutlass
            | Self::Bow => match tier {
                ToolTier::Wood => 80,
                ToolTier::Stone => 140,
                ToolTier::Metal => 260,
            },
        }
    }

    /// Damage of one swing or bolt while the tool is sharp.
    pub const fn damage(self, tier: ToolTier) -> f32 {
        match self {
            Self::Spear => tier.spear_damage(),
            Self::Axe => tier.spear_damage() * 0.7,
            Self::Pickaxe | Self::Hammer => tier.spear_damage() * 0.5,
            Self::Crossbow => 45.0,
            Self::Bow => 30.0,
            Self::Knife => tier.spear_damage() * 0.6,
            Self::Club => tier.spear_damage() * 1.5,
            Self::Machete => tier.spear_damage() * 0.85,
            Self::Cutlass => tier.spear_damage(),
            Self::Torch | Self::PhosphorTorch => BARE_HANDS_DAMAGE,
        }
    }

    /// How one attack with it goes.
    pub const fn attack(self) -> Attack {
        let usual = Attack::USUAL;
        match self {
            Self::Axe
            | Self::Pickaxe
            | Self::Spear
            | Self::Hammer
            | Self::Torch
            | Self::PhosphorTorch => usual,
            Self::Crossbow => Attack {
                range: CROSSBOW_RANGE,
                ..usual
            },
            Self::Knife => Attack {
                ticks: 18,
                hits_at: 12,
                stamina: 4.0,
                range: 2.0,
                ..usual
            },
            Self::Club => Attack {
                ticks: 46,
                hits_at: 28,
                stamina: 14.0,
                staggers: true,
                ..usual
            },
            Self::Machete => Attack {
                arc_cos: 0.2,
                stamina: 7.0,
                ..usual
            },
            Self::Cutlass => Attack {
                ticks: 26,
                hits_at: 17,
                range: 2.5,
                arc_cos: 0.25,
                ..usual
            },
            Self::Bow => Attack {
                ticks: 40,
                hits_at: 20,
                range: BOW_RANGE,
                ..usual
            },
        }
    }

    /// Damage of one swing to something that can be harvested.
    pub const fn harvest(self, tier: ToolTier, node: NodeKind) -> f32 {
        let power = match tier {
            ToolTier::Wood => 10.0,
            ToolTier::Stone => 14.0,
            ToolTier::Metal => 21.0,
        };
        match (self, node) {
            (Self::Axe, NodeKind::Palm | NodeKind::Tree | NodeKind::Wreck)
            | (Self::Pickaxe, NodeKind::Rock | NodeKind::Wreck) => power,
            // Wood hardly scratches ore.
            (Self::Pickaxe, NodeKind::IronVein | NodeKind::CoalSeam) => match tier {
                ToolTier::Wood => 3.0,
                ToolTier::Stone | ToolTier::Metal => power,
            },
            (Self::Crossbow | Self::Bow, _) => 0.0,
            (Self::Machete, NodeKind::Palm | NodeKind::Tree) => power * 0.7,
            (
                Self::Knife
                | Self::Club
                | Self::Machete
                | Self::Cutlass
                | Self::Axe
                | Self::Pickaxe
                | Self::Spear
                | Self::Hammer
                | Self::Torch
                | Self::PhosphorTorch,
                NodeKind::Palm
                | NodeKind::Tree
                | NodeKind::Rock
                | NodeKind::Wreck
                | NodeKind::IronVein
                | NodeKind::CoalSeam,
            ) => BLUNT_HARVEST,
        }
    }
}

/// The time and the reach of one blow or shot.
#[derive(Debug, Clone, Copy)]
pub struct Attack {
    pub ticks: u32,
    /// It lands when this many ticks are left.
    pub hits_at: u32,
    pub stamina: f32,
    pub range: f32,
    /// Cosine of the half angle.
    pub arc_cos: f32,
    /// Whether smaller creatures lose their balance.
    pub staggers: bool,
}

impl Attack {
    /// With most tools, and with bare hands.
    pub const USUAL: Self = Self {
        ticks: ATTACK_TICKS,
        hits_at: ATTACK_HIT_TICKS_LEFT,
        stamina: ATTACK_STAMINA,
        range: ATTACK_RANGE,
        arc_cos: ATTACK_ARC_COS,
        staggers: false,
    };
}

/// The longest attack of all.
pub const ATTACK_MAX_TICKS: u32 = ToolKind::Club.attack().ticks;
/// Time without balance after a heavy blow.
pub const STAGGER_TICKS: u32 = 30;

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
pub struct StrikeSpec {
    /// Time to see it coming.
    pub windup_ticks: u32,
    /// At most.
    pub ticks: u32,
    pub recovery_ticks: u32,
    /// Distances to the player from which it is begun.
    pub from: f32,
    pub to: f32,
    /// How far teeth or arms reach while it lasts.
    pub reach: f32,
    /// Along the ground, while it lasts.
    pub speed: f32,
    /// Multiplies the damage of the enemy.
    pub damage_factor: f32,
}

impl Strike {
    pub const fn spec(self) -> StrikeSpec {
        match self {
            Self::Bite => StrikeSpec {
                windup_ticks: 18,
                ticks: 8,
                recovery_ticks: 38,
                from: 0.0,
                to: 1.6,
                reach: ENEMY_REACH + 0.3,
                speed: 2.0,
                damage_factor: 1.0,
            },
            Self::Lunge => StrikeSpec {
                windup_ticks: 26,
                ticks: 26,
                recovery_ticks: 48,
                from: 2.6,
                to: 6.0,
                reach: 1.2,
                speed: 14.0,
                damage_factor: 1.3,
            },
            Self::Pounce => StrikeSpec {
                windup_ticks: 34,
                ticks: 90,
                recovery_ticks: 56,
                from: 4.0,
                to: 9.0,
                reach: 1.4,
                speed: 0.0,
                damage_factor: 1.4,
            },
            Self::Spit => StrikeSpec {
                windup_ticks: 38,
                ticks: 10,
                recovery_ticks: 40,
                from: 6.0,
                to: 15.0,
                reach: 0.0,
                speed: 0.0,
                damage_factor: 0.8,
            },
            Self::Sweep => StrikeSpec {
                windup_ticks: 36,
                ticks: 14,
                recovery_ticks: 78,
                from: 0.0,
                to: 2.1,
                reach: 2.6,
                speed: 1.5,
                damage_factor: 1.0,
            },
            Self::Charge => StrikeSpec {
                windup_ticks: 48,
                ticks: 72,
                recovery_ticks: 60,
                from: 5.0,
                to: 12.0,
                reach: 1.4,
                speed: 10.5,
                damage_factor: 1.3,
            },
            Self::Slam => StrikeSpec {
                windup_ticks: 52,
                ticks: 12,
                recovery_ticks: 64,
                from: 0.0,
                to: 3.2,
                reach: 3.8,
                speed: 0.0,
                damage_factor: 1.1,
            },
        }
    }
}

/// So many of a pack attack at once on this day. The others wait their turn, which comes when
/// one that attacked is ready again: in between, the player can strike back.
pub const fn attackers(day: u32) -> usize {
    match day {
        0..=2 => 1,
        3..=5 => 2,
        6.. => 3,
    }
}
/// How long a stance lasts at least, and how much longer it may last.
pub const LURK_TICKS: (u32, u32) = (seconds(2), seconds(5));
pub const CIRCLE_TICKS: (u32, u32) = (seconds(1), seconds(2));
pub const PERCH_TICKS: u32 = seconds(6);
pub const FLANK_TICKS: u32 = seconds(5);
pub const RETREAT_TICKS: u32 = seconds(3);
/// Distances from the player at which they wait, and go round.
pub const LURK_DISTANCE: f32 = 14.0;
pub const CIRCLE_DISTANCE: f32 = 5.2;
/// They climb trees this far from themselves, to this height.
pub const CLIMB_RANGE: f32 = 12.0;
pub const PERCH_HEIGHT: f32 = 4.6;
pub const CLIMB_SPEED: f32 = 3.5;
/// Nobody jumps down at a player further away than this.
pub const POUNCE_RANGE: f32 = 9.0;
/// How often a crawler sees a blow coming in time, and a brute.
pub const EVADES: f32 = 0.45;
pub const GUARDS: f32 = 0.55;
pub const SIDESTEP_TICKS: u32 = 16;
pub const SIDESTEP_SPEED: f32 = 8.0;
pub const GUARD_TICKS: u32 = 44;
/// Share of the damage that gets through raised arms.
pub const GUARD_FACTOR: f32 = 0.25;
/// Between two of these.
pub const WARY_TICKS: u32 = seconds(3);
/// Below this share of its hit points, a crawler runs when it is hit.
pub const COWARD_HP: f32 = 0.6;
/// Enemies that are not attacking keep out of the light of a torch in the hand.
pub const TORCH_FEAR: f32 = 4.5;
/// Poison from venom on the skin lasts this many times shorter than that of a bite.
pub const SPIT_POISON_SHARE: u32 = 5;
pub const SPIT_SPEED: f32 = 13.0;
pub const SPIT_TICKS: u32 = seconds(3);
pub const SPIT_RADIUS: f32 = 0.55;
/// Damage of a charging brute to the wall that stops it, as a factor.
pub const CRASH_FACTOR: f32 = 3.0;
pub const CRASH_TICKS: u32 = seconds(2);

impl EnemyKind {
    /// What it can do from a stand, by how much it likes to.
    pub const fn strikes(self) -> &'static [Strike] {
        match self {
            Self::Crawler => &[Strike::Bite, Strike::Lunge, Strike::Pounce, Strike::Spit],
            Self::Brute => &[Strike::Sweep, Strike::Slam, Strike::Charge],
        }
    }

    /// What it does when it has come straight to the player.
    pub const fn plain_strike(self) -> Strike {
        match self {
            Self::Crawler => Strike::Bite,
            Self::Brute => Strike::Sweep,
        }
    }
}

impl EnemyKind {
    /// What is found in the body besides [`Self::drops`]. Varies with the id, so that a wave has
    /// something of everything.
    pub const fn remains(self, id: u32) -> (ResourceKind, u32) {
        match (self, id % 3) {
            (Self::Crawler, 0) => (ResourceKind::VenomGland, 1),
            (Self::Crawler, 1) => (ResourceKind::PhosphorGland, 1),
            (Self::Crawler, _) => (ResourceKind::Bone, 1),
            (Self::Brute, _) => (ResourceKind::Bone, 3),
        }
    }
}

impl BossKind {
    /// Found besides its ship part.
    pub const fn remains(self) -> (ResourceKind, u32) {
        match self {
            Self::WreckWarden => (ResourceKind::Bone, 8),
            Self::CoralGolem => (ResourceKind::PhosphorGland, 6),
            Self::IslandLord => (ResourceKind::VenomGland, 6),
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

// Body and mind.

pub const VITAL_MAX: f32 = 100.0;
/// Below this a vital sign has consequences.
pub const VITAL_LOW: f32 = 25.0;
/// Below this the mind sees things.
pub const DREAD: f32 = 45.0;
const fn over(minutes: f32) -> f32 {
    VITAL_MAX / (minutes * 60.0)
}
/// All per second.
pub const HUNGER_RATE: f32 = over(26.0);
pub const THIRST_RATE: f32 = over(17.0);
/// Factor on both while sprinting.
pub const EXERTION: f32 = 1.6;
pub const CHILL_RATE: f32 = over(4.0);
/// With wet clothes.
pub const SOAKED_RATE: f32 = over(1.2);
pub const WARM_RATE: f32 = over(0.5);
pub const DARK_RATE: f32 = over(4.0);
/// With a boss close by, on top of the dark.
pub const TERROR_RATE: f32 = over(2.5);
pub const TERROR_RANGE: f32 = 12.0;
pub const CALM_RATE: f32 = over(3.0);
/// Share of the chill that a torch in the hand lets through.
pub const TORCH_CHILL: f32 = 0.35;
/// And that a roof over the head lets through.
pub const ROOF_CHILL: f32 = 0.45;
pub const STARVING_DAMAGE: f32 = 0.4;
pub const FREEZING_DAMAGE: f32 = 0.6;
/// Factor on the recovery of stamina with a low vital sign.
pub const WEAK_FACTOR: f32 = 0.6;
/// Every so many blows, one opens a wound or poisons.
pub const BLEEDING_EVERY: u32 = 4;
pub const POISON_EVERY: u32 = 5;
pub const PHANTOM_TICKS: u32 = seconds(5);
/// On average, a troubled mind sees something this often.
pub const PHANTOM_EVERY: u32 = seconds(18);

impl crate::model::Ailment {
    pub const fn ticks(self) -> u32 {
        match self {
            Self::Bleeding => seconds(40),
            Self::Poisoned => seconds(25),
        }
    }

    /// Once per second.
    pub const fn damage(self) -> f32 {
        match self {
            Self::Bleeding => 0.7,
            Self::Poisoned => 0.9,
        }
    }
}

/// What using up a supply does.
#[derive(Debug, Clone, Copy, Default)]
pub struct Remedy {
    pub hp: f32,
    pub hunger: f32,
    pub thirst: f32,
    pub warmth: f32,
    pub sanity: f32,
    pub cures: Option<crate::model::Ailment>,
}

impl SupplyKind {
    /// `None` for what is not eaten, drunk or applied.
    pub const fn remedy(self) -> Option<Remedy> {
        use crate::model::Ailment;
        const NOTHING: Remedy = Remedy {
            hp: 0.0,
            hunger: 0.0,
            thirst: 0.0,
            warmth: 0.0,
            sanity: 0.0,
            cures: None,
        };
        match self {
            Self::Meal => Some(Remedy {
                hp: 20.0,
                hunger: 50.0,
                thirst: 5.0,
                warmth: 15.0,
                ..NOTHING
            }),
            Self::Roast => Some(Remedy {
                hp: 25.0,
                hunger: 70.0,
                warmth: 20.0,
                ..NOTHING
            }),
            Self::GrilledFish => Some(Remedy {
                hp: 18.0,
                hunger: 45.0,
                warmth: 15.0,
                sanity: 5.0,
                ..NOTHING
            }),
            Self::SmokedMeat => Some(Remedy {
                hp: 12.0,
                hunger: 45.0,
                ..NOTHING
            }),
            Self::FishSoup => Some(Remedy {
                hp: 30.0,
                hunger: 65.0,
                thirst: 35.0,
                warmth: 40.0,
                sanity: 10.0,
                ..NOTHING
            }),
            Self::Stew => Some(Remedy {
                hp: 45.0,
                hunger: 100.0,
                thirst: 25.0,
                warmth: 45.0,
                sanity: 20.0,
                ..NOTHING
            }),
            Self::Bandage => Some(Remedy {
                hp: 40.0,
                cures: Some(Ailment::Bleeding),
                ..NOTHING
            }),
            Self::Water => Some(Remedy {
                thirst: 55.0,
                ..NOTHING
            }),
            Self::Antidote => Some(Remedy {
                hp: 10.0,
                cures: Some(Ailment::Poisoned),
                ..NOTHING
            }),
            Self::Tonic => Some(Remedy {
                sanity: 70.0,
                warmth: 20.0,
                ..NOTHING
            }),
            Self::Arrow | Self::Bolt | Self::VenomBolt | Self::Flare | Self::Marker => None,
        }
    }
}

/// Most markers that stand at the same time.
pub const MARKER_MAX: usize = 12;
/// How far in front of the player a marker is planted.
pub const MARKER_AHEAD: f32 = 1.2;
pub const MARKER_SPACING: f32 = 3.0;
pub const MARKER_REACH: f32 = 3.5;

// Flares, lairs and what lives in them.

pub const FLARE_TICKS: u32 = seconds(25);
pub const FLARE_SPEED: f32 = 11.0;
pub const FLARE_LIGHT: f32 = 12.0;
/// A boss that sees a flare this close runs.
pub const DAZZLE_RANGE: f32 = 7.0;
pub const FLEE_TICKS: u32 = seconds(9);
pub const LAMP_RANGE: f32 = 6.0;

/// Reach for doors, dials and pages.
pub const HANDLE_RANGE: f32 = 2.4;
pub const ENTRANCE_RANGE: f32 = 4.0;
/// The mouth of the cave can be entered up to this sea level.
pub const CAVE_TIDE: f32 = 0.5;
pub const HOIST_COST: Cost = &[(ResourceKind::Rope, 1), (ResourceKind::Pulley, 1)];
pub const HOIST_TICKS: u32 = seconds(12);
pub const DRAIN_TICKS: u32 = seconds(35);
pub const COLLAPSE_TICKS: u32 = seconds(70);
/// The highest number on a dial. They start at 1.
pub const DIAL_MAX: u8 = 6;
/// The water that stands in the cave until it is drained, and how far it goes down.
pub const CAVE_WATER: f32 = 0.7;
pub const DRAINED_WATER: f32 = -1.6;
pub const ROCKFALL_EVERY: u32 = seconds(1);
pub const ROCKFALL_TICKS: u32 = 72;
pub const ROCKFALL_RADIUS: f32 = 1.4;
pub const ROCKFALL_DAMAGE: f32 = 14.0;
/// Speed while carrying the engine.
pub const HEAVY_FACTOR: f32 = 0.85;

/// How far noises carry.
pub const SPRINT_NOISE: f32 = 13.0;
pub const WALK_NOISE: f32 = 4.0;
pub const BLOW_NOISE: f32 = 16.0;
pub const DEVICE_NOISE: f32 = 12.0;
pub const LOUD_NOISE: f32 = 100.0;
/// A boss sees a light in the dark from far, and anybody without one only up close.
pub const LAIR_SIGHT_LIT: f32 = 15.0;
pub const LAIR_SIGHT_DARK: f32 = 5.0;
/// It hears breathing from here, unless the player holds their breath.
pub const BREATHING_RANGE: f32 = 3.0;
pub const STALK_TICKS: u32 = seconds(14);
pub const STALK_DISTANCE: f32 = 9.0;
pub const SEARCH_TICKS: u32 = seconds(8);
