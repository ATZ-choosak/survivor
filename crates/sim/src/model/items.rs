use std::collections::{BTreeMap, BTreeSet};

use glam::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ResourceKind {
    Wood,
    Stone,
    Fiber,
    /// Metal salvaged from wrecks.
    Scrap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ToolKind {
    Axe,
    Pickaxe,
    Spear,
    Hammer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ToolTier {
    Wood,
    Stone,
    Metal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ShipPart {
    /// Rudder and compass.
    Rudder,
    /// Sail and mast.
    Sail,
    /// Engine and drive shaft.
    Engine,
}

impl ShipPart {
    pub const ALL: [Self; 3] = [Self::Rudder, Self::Sail, Self::Engine];
}

/// Something lying in the world that the player can collect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Loot {
    Resource { kind: ResourceKind, amount: u32 },
    ShipPart(ShipPart),
}

/// One owned tool per kind: crafting a higher tier replaces the lower one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Inventory {
    pub resources: BTreeMap<ResourceKind, u32>,
    pub tools: BTreeMap<ToolKind, ToolTier>,
    /// Parts carried but not yet installed on the ship.
    pub ship_parts: BTreeSet<ShipPart>,
}

/// The ship under repair on the beach.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shipyard {
    pub position: Vec3,
    pub installed: BTreeSet<ShipPart>,
}

impl Shipyard {
    pub fn new(position: Vec3) -> Self {
        Self {
            position,
            installed: BTreeSet::new(),
        }
    }

    /// Installed and required part counts, shown on the HUD as `0/3`.
    pub fn progress(&self) -> (usize, usize) {
        (self.installed.len(), ShipPart::ALL.len())
    }

    pub fn is_complete(&self) -> bool {
        self.installed.len() == ShipPart::ALL.len()
    }
}
