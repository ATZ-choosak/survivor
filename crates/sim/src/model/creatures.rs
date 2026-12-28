use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use super::{EntityId, ShipPart};
use crate::config;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EnemyKind {
    Crawler,
    Brute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EnemyTarget {
    Player,
    Building(EntityId),
    Ship,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Enemy {
    pub id: EntityId,
    pub kind: EnemyKind,
    pub position: Vec3,
    pub hp: f32,
    pub target: EnemyTarget,
    pub attack_cooldown_ticks: u32,
    /// Poisoned for this long.
    #[serde(default)]
    pub venom_ticks: u32,
    /// Stuck in a steel trap for this long.
    #[serde(default)]
    pub held_ticks: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum BossKind {
    /// Guards the wreck in the forest.
    WreckWarden,
    /// Coral and rock beast of the tidal cave.
    CoralGolem,
    /// Lord of the island, in the temple ruins.
    IslandLord,
}

impl BossKind {
    pub const ALL: [Self; 3] = [Self::WreckWarden, Self::CoralGolem, Self::IslandLord];

    pub const fn drops(self) -> ShipPart {
        match self {
            Self::WreckWarden => ShipPart::Rudder,
            Self::CoralGolem => ShipPart::Sail,
            Self::IslandLord => ShipPart::Engine,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BossAttack {
    /// Hits everything in front.
    Swipe,
    /// A straight run that ends in a long stagger when something solid stops it.
    Charge,
    /// Shakes the ground all around. Misses whoever is in the air.
    Slam,
}

/// Each state carries only the data that is meaningful in it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum BossState {
    Patrol {
        waypoint: Vec3,
    },
    Chase,
    /// Follows the player at a distance, out of the light, until it dares to come.
    Stalk {
        ticks_left: u32,
    },
    /// Looks around where it last heard or saw something.
    Search {
        at: Vec3,
        ticks_left: u32,
    },
    /// Runs from a blinding light.
    Flee {
        ticks_left: u32,
    },
    /// Visible wind-up that gives the player time to dodge.
    Telegraph {
        attack: BossAttack,
        ticks_left: u32,
    },
    Attack {
        attack: BossAttack,
        ticks_left: u32,
    },
    /// Open to counterattacks, which hurt more.
    Stagger {
        ticks_left: u32,
    },
    Defeated,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Boss {
    pub kind: BossKind,
    pub position: Vec3,
    /// Middle of its territory.
    pub home: Vec3,
    /// Unit `(x, z)` direction of its attacks. Fixed from the start of a telegraph, so that
    /// stepping aside works.
    pub facing: Vec2,
    pub hp: f32,
    pub state: BossState,
}

impl Boss {
    /// The island lord fights harder once it is half beaten.
    pub fn is_raging(&self) -> bool {
        match self.kind {
            BossKind::WreckWarden | BossKind::CoralGolem => false,
            BossKind::IslandLord => self.hp < self.kind.spec().max_hp * config::LORD_RAGE_HP,
        }
    }

    /// Whether the sea at this level shields it. The golem has to be fought at low tide, also
    /// when it has been lured to higher ground.
    pub fn is_shielded(&self, sea: f32) -> bool {
        match self.kind {
            BossKind::WreckWarden | BossKind::IslandLord => false,
            BossKind::CoralGolem => sea > self.home.y,
        }
    }
}
