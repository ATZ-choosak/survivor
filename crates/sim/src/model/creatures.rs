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

/// Ways in which the creatures of the night attack the player. Each has a wind-up that shows what
/// is coming.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Strike {
    Bite,
    /// A long leap along the ground.
    Lunge,
    /// Down from a tree, or high through the air.
    Pounce,
    /// Venom from a distance.
    Spit,
    /// Both arms, all across the front.
    Sweep,
    /// A straight run that ends at the first tree or wall.
    Charge,
    /// Shakes the ground. Misses whoever is in the air.
    Slam,
}

/// What an enemy is up to while it hunts the player.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum Stance {
    /// Goes straight at its target and chews through what stops it.
    #[default]
    Rush,
    /// Keeps out of the light, behind a tree if there is one, and waits.
    Lurk {
        ticks_left: u32,
    },
    /// Makes for the side or the back of the player.
    Flank {
        ticks_left: u32,
        left: bool,
    },
    /// Up the trunk of this node.
    Climb {
        node: u32,
    },
    /// Clings to the trunk and waits for somebody to come close.
    Perch {
        node: u32,
        ticks_left: u32,
    },
    /// Goes round the player just out of reach.
    Circle {
        ticks_left: u32,
        left: bool,
    },
    Windup {
        strike: Strike,
        ticks_left: u32,
    },
    Strike {
        strike: Strike,
        ticks_left: u32,
        /// Whether it has already hurt somebody.
        landed: bool,
    },
    /// Open to a blow.
    Recover {
        ticks_left: u32,
    },
    /// Jumps out of the way of a blow.
    Sidestep {
        ticks_left: u32,
        left: bool,
    },
    /// Arms before the chest: blows from the front do little.
    Guard {
        ticks_left: u32,
    },
    /// Runs for cover.
    Retreat {
        ticks_left: u32,
    },
}

fn ahead() -> Vec2 {
    Vec2::NEG_Y
}

/// A gob of venom in the air.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Spit {
    pub position: Vec3,
    pub velocity: Vec3,
    pub ticks_left: u32,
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
    #[serde(default)]
    pub stance: Stance,
    /// Unit `(x, z)` direction that it looks in.
    #[serde(default = "ahead")]
    pub facing: Vec2,
    /// Of a leap or a fall.
    #[serde(default)]
    pub velocity: Vec3,
    /// Until it can sidestep or guard again.
    #[serde(default)]
    pub wary_ticks: u32,
}

impl Enemy {
    /// One that comes straight at the player.
    pub fn new(id: EntityId, kind: EnemyKind, position: Vec3) -> Self {
        Self {
            id,
            kind,
            position,
            hp: kind.spec().max_hp,
            target: EnemyTarget::Player,
            attack_cooldown_ticks: 0,
            venom_ticks: 0,
            held_ticks: 0,
            stance: Stance::Rush,
            facing: ahead(),
            velocity: Vec3::ZERO,
            wary_ticks: 0,
        }
    }

    /// Whether it is about to hurt somebody.
    pub fn is_striking(&self) -> bool {
        matches!(self.stance, Stance::Windup { .. } | Stance::Strike { .. })
    }

    /// Whether it takes up a turn of its pack: until it has recovered from its attack.
    pub fn has_the_turn(&self) -> bool {
        self.is_striking() || matches!(self.stance, Stance::Recover { .. })
    }

    /// Whether it holds on to a tree.
    pub fn is_up_a_tree(&self) -> bool {
        matches!(self.stance, Stance::Climb { .. } | Stance::Perch { .. })
    }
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
