use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use super::{BossKind, Loot, Spot};
use crate::config::{BUILDING_CELL, PATCH_SIZE};

/// Identifies one enemy, building or pickup for the lifetime of a save.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EntityId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Zone {
    /// Spawn point, shipyard and base.
    Beach,
    /// Dense forest around the beached wreck.
    Forest,
    /// Rocky shore whose cave floods at high tide.
    TidalCave,
    /// Temple ruins in the middle of the island.
    Ruins,
    /// The caves in the mountains, where the ore is.
    Caverns,
}

impl Zone {
    /// Those that the story leads to.
    pub const ALL: [Self; 4] = [Self::Beach, Self::Forest, Self::TidalCave, Self::Ruins];

    pub const fn boss(self) -> Option<BossKind> {
        match self {
            Self::Beach | Self::Caverns => None,
            Self::Forest => Some(BossKind::WreckWarden),
            Self::TidalCave => Some(BossKind::CoralGolem),
            Self::Ruins => Some(BossKind::IslandLord),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum BuildingKind {
    Fence,
    SpikeTrap,
    Torch,
    Campfire,
    Bench,
    Forge,
    CartographyTable,
    /// A stronger fence that hurts whoever bites it.
    ThornFence,
    /// Bursts into splinters around the first enemy that touches the wire.
    Tripwire,
    /// Holds one enemy.
    SteelTrap,
    /// Slows enemies down, and burns once it is lit.
    PitchMoat,
    /// Cans on a string that rattle when something comes close.
    NoiseAlarm,
    /// Draws enemies away.
    Bait,
    /// Keeps the acid rain off.
    Tent,
    /// Resting beside it heals.
    Hammock,
    Generator,
    /// Slows enemies in its light, near a running generator.
    Spotlight,
    /// Level ground for a house.
    Foundation,
    /// Also the ceiling of the storey below.
    Floor,
    Wall,
    WindowWall,
    /// Holds much longer than wood.
    StoneWall,
    HalfWall,
    Doorway,
    /// A wall with a door that opens and shuts.
    Door,
    Stairs,
    Roof,
    Gable,
    Pillar,
    /// Resting beside it heals, like a hammock.
    Bed,
}

impl BuildingKind {
    /// In the order of the build menu.
    pub const ALL: [Self; 30] = [
        Self::Campfire,
        Self::Bench,
        Self::Forge,
        Self::Fence,
        Self::ThornFence,
        Self::SpikeTrap,
        Self::Tripwire,
        Self::SteelTrap,
        Self::PitchMoat,
        Self::NoiseAlarm,
        Self::Bait,
        Self::Torch,
        Self::CartographyTable,
        Self::Tent,
        Self::Hammock,
        Self::Generator,
        Self::Spotlight,
        Self::Foundation,
        Self::Floor,
        Self::Wall,
        Self::WindowWall,
        Self::StoneWall,
        Self::HalfWall,
        Self::Doorway,
        Self::Door,
        Self::Stairs,
        Self::Roof,
        Self::Gable,
        Self::Pillar,
        Self::Bed,
    ];
}

/// What a building is doing. What each state means depends on the kind.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Condition {
    /// Armed, full, or simply there.
    #[default]
    Ready,
    /// Burning, running or ringing.
    Active { ticks_left: u32 },
    /// Sprung, burnt out or without fuel. Has to be seen to.
    Spent,
    /// Of a door.
    Open,
}

/// Something to harvest with an axe or a pickaxe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum NodeKind {
    Palm,
    Tree,
    Rock,
    /// Part of a stranded ship.
    Wreck,
    /// Rock with iron in it.
    IronVein,
    CoalSeam,
}

/// A tree, rock or wreck. Its index in the state never changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub kind: NodeKind,
    pub position: Vec3,
    /// 0 while it is felled.
    pub hp: f32,
    /// The day on which a felled one is back.
    pub back_on_day: u32,
}

impl NodeKind {
    pub const ALL: [Self; 6] = [
        Self::Palm,
        Self::Tree,
        Self::Rock,
        Self::Wreck,
        Self::IronVein,
        Self::CoalSeam,
    ];
}

impl Node {
    pub fn stands(&self) -> bool {
        self.hp > 0.0
    }
}

/// Position on a grid with cells of [`crate::config::BUILDING_CELL`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct GridCell {
    pub x: i32,
    pub z: i32,
}

impl GridCell {
    /// The cell that contains world `x`, `z`.
    pub fn containing(x: f32, z: f32) -> Self {
        Self {
            x: (x / BUILDING_CELL).floor() as i32,
            z: (z / BUILDING_CELL).floor() as i32,
        }
    }

    /// Middle of the cell as world `(x, z)`.
    pub fn centre(self) -> Vec2 {
        (Vec2::new(self.x as f32, self.z as f32) + 0.5) * BUILDING_CELL
    }

    /// Horizontal distance from world `(x, z)` to the nearest point of the cell; 0 inside it.
    pub fn distance(self, xz: Vec2) -> f32 {
        ((xz - self.centre()).abs() - BUILDING_CELL / 2.0)
            .max(Vec2::ZERO)
            .length()
    }
}

/// Small plants that can be picked by hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HerbKind {
    Grass,
    TallGrass,
    Fern,
    BroadLeaf,
    Creeper,
    Bush,
    Flowers,
    Hibiscus,
}

/// A square of [`crate::config::PATCH_SIZE`] on the ground, with room for one small plant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Patch {
    pub x: i32,
    pub z: i32,
}

impl Patch {
    pub fn containing(at: Vec2) -> Self {
        let at = (at / PATCH_SIZE).floor();
        Self {
            x: at.x as i32,
            z: at.y as i32,
        }
    }

    /// Horizontal distance from world `(x, z)` to the nearest point of the square.
    pub fn distance(self, xz: Vec2) -> f32 {
        let middle = (Vec2::new(self.x as f32, self.z as f32) + 0.5) * PATCH_SIZE;
        ((xz - middle).abs() - PATCH_SIZE / 2.0)
            .max(Vec2::ZERO)
            .length()
    }
}

/// A patch that was picked bare.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Picked {
    pub patch: Patch,
    pub back_on_day: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "super::structure::Stored")]
pub struct Building {
    pub id: EntityId,
    pub kind: BuildingKind,
    pub spot: Spot,
    pub hp: f32,
    pub condition: Condition,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pickup {
    pub id: EntityId,
    pub loot: Loot,
    pub position: Vec3,
}
