//! What there is to explore on the island besides the lairs, and the animals that live there.
//! The rules are in `systems/explore.rs` and `systems/wildlife.rs`.

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use super::EntityId;

/// What people left behind, long ago or not so long ago.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LandmarkKind {
    /// Pillars around an altar.
    Shrine,
    /// The stump of a watchtower.
    Tower,
    /// Tents of an expedition that never came home.
    Camp,
    /// A ring of standing stones.
    StoneCircle,
    /// On the sea floor, for those who dive.
    SunkenShip,
}

impl LandmarkKind {
    /// Those that stand on land.
    pub const ON_LAND: [Self; 4] = [Self::Shrine, Self::Tower, Self::Camp, Self::StoneCircle];

    /// What stands in the way: places as `(right, back)` with their radius.
    pub const fn solids(self) -> &'static [([f32; 2], f32)] {
        match self {
            Self::Shrine => &[
                ([-3.2, -3.2], 0.45),
                ([3.2, -3.2], 0.45),
                ([-3.2, 0.6], 0.45),
                ([3.2, 0.6], 0.45),
                ([-3.2, 4.4], 0.45),
                ([3.2, 4.4], 0.45),
                ([0.0, 4.2], 0.9),
            ],
            Self::Tower => &[
                ([-2.6, 0.6], 1.0),
                ([2.6, 0.6], 1.0),
                ([-2.6, 2.6], 1.0),
                ([2.6, 2.6], 1.0),
                ([-1.7, 4.2], 1.0),
                ([1.7, 4.2], 1.0),
                ([0.0, 4.6], 1.0),
            ],
            Self::Camp => &[([-3.0, 1.4], 1.0), ([3.1, 0.6], 1.0), ([0.4, 4.0], 0.7)],
            Self::StoneCircle => &[
                ([0.0, 5.0], 0.6),
                ([3.5, 3.5], 0.6),
                ([5.0, 0.0], 0.6),
                ([3.5, -3.5], 0.6),
                ([-3.5, -3.5], 0.6),
                ([-5.0, 0.0], 0.6),
                ([-3.5, 3.5], 0.6),
            ],
            // Its sides. The stern has broken off, so there is a way in.
            Self::SunkenShip => &[
                ([0.0, -4.0], 0.5),
                ([-0.9, -3.1], 0.5),
                ([0.9, -3.1], 0.5),
                ([-1.4, -2.0], 0.5),
                ([1.4, -2.0], 0.5),
                ([-1.6, -0.9], 0.5),
                ([1.6, -0.9], 0.5),
                ([-1.6, 0.2], 0.5),
                ([1.6, 0.2], 0.5),
                ([-1.6, 1.3], 0.5),
                ([1.6, 1.3], 0.5),
            ],
        }
    }

    /// Where its chest stands, as `(right, back)`.
    pub const fn chest(self) -> [f32; 2] {
        match self {
            Self::Shrine => [0.0, 2.9],
            Self::Tower => [0.0, 2.6],
            Self::Camp => [1.2, 2.2],
            Self::StoneCircle => [0.0, 0.0],
            Self::SunkenShip => [0.0, -0.6],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Landmark {
    pub kind: LandmarkKind,
    pub position: Vec3,
    /// Unit `(x, z)` direction that its front looks in.
    pub facing: Vec2,
    /// Whether its chest has been emptied.
    pub searched: bool,
}

impl Landmark {
    /// Nothing solid is further away from its middle.
    pub const REACH: f32 = 6.5;
    /// Whoever swims this high above it passes over it.
    pub const TOP: f32 = 4.0;

    /// World `(x, z)` of a place given as `(right, back)`.
    pub fn place(&self, [right, back]: [f32; 2]) -> Vec2 {
        let at = Vec2::new(self.position.x, self.position.z);
        at + self.facing.perp() * right - self.facing * back
    }

    pub fn chest(&self) -> Vec2 {
        self.place(self.kind.chest())
    }

    /// What stands in the way, as middles with their radius.
    pub fn solids(&self) -> impl Iterator<Item = (Vec2, f32)> {
        (self.kind.solids().iter()).map(|&(at, radius)| (self.place(at), radius))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AnimalKind {
    /// Runs from everybody.
    Deer,
    /// Left alone it leaves others alone.
    Boar,
    /// Circles whoever swims in deep water, and bites those who stay.
    Shark,
    Turtle,
    /// High up, where the trees end.
    Goat,
    /// Like the boar, but nobody survives many of its blows.
    Bear,
    /// Keeps to itself by day and hunts at night, never alone.
    Wolf,
    /// Lies at the water and waits for somebody to come close.
    Alligator,
    Fox,
    Rabbit,
    /// In rivers and along the shore, for whoever has patience.
    Fish,
}

/// How an animal treats people.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Manner {
    /// Runs away.
    Shy,
    /// Warns, and attacks who does not listen.
    Proud,
    /// Attacks whom it notices.
    Hunter,
}

impl AnimalKind {
    pub const ALL: [Self; 11] = [
        Self::Deer,
        Self::Boar,
        Self::Shark,
        Self::Turtle,
        Self::Goat,
        Self::Bear,
        Self::Wolf,
        Self::Alligator,
        Self::Fox,
        Self::Rabbit,
        Self::Fish,
    ];

    pub const fn manner(self) -> Manner {
        match self {
            Self::Deer | Self::Turtle | Self::Goat | Self::Fox | Self::Rabbit | Self::Fish => {
                Manner::Shy
            }
            Self::Boar | Self::Bear => Manner::Proud,
            Self::Shark | Self::Wolf | Self::Alligator => Manner::Hunter,
        }
    }

    /// Whether it lives in water.
    pub const fn swims(self) -> bool {
        match self {
            Self::Deer
            | Self::Boar
            | Self::Goat
            | Self::Bear
            | Self::Wolf
            | Self::Alligator
            | Self::Fox
            | Self::Rabbit => false,
            Self::Shark | Self::Turtle | Self::Fish => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Mood {
    /// Stands and eats.
    Graze {
        ticks_left: u32,
    },
    /// Walks to another place.
    Roam {
        to: Vec2,
        ticks_left: u32,
    },
    Flee {
        ticks_left: u32,
    },
    /// Paws the ground, as a warning.
    Threaten {
        ticks_left: u32,
    },
    Charge {
        ticks_left: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Animal {
    pub id: EntityId,
    pub kind: AnimalKind,
    pub position: Vec3,
    /// Unit `(x, z)` direction.
    pub facing: Vec2,
    pub hp: f32,
    pub mood: Mood,
}

/// Rain that does no harm. It falls as snow high up in the mountains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shower {
    Dry { ticks_left: u32 },
    Falling { ticks_left: u32 },
}

impl Default for Shower {
    fn default() -> Self {
        Self::Dry {
            ticks_left: crate::config::FIRST_SHOWER_TICKS,
        }
    }
}
