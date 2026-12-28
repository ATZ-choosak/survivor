use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use super::{BossKind, Loot};
use crate::config::BUILDING_CELL;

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
}

impl Zone {
    pub const ALL: [Self; 4] = [Self::Beach, Self::Forest, Self::TidalCave, Self::Ruins];

    pub const fn boss(self) -> Option<BossKind> {
        match self {
            Self::Beach => None,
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
}

/// Position on the building grid, in cells of [`crate::config::BUILDING_CELL`].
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Building {
    pub id: EntityId,
    pub kind: BuildingKind,
    pub cell: GridCell,
    /// Clockwise quarter turns, 0 to 3.
    pub rotation: u8,
    pub hp: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pickup {
    pub id: EntityId,
    pub loot: Loot,
    pub position: Vec3,
}
