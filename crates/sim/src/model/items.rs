use std::collections::{BTreeMap, BTreeSet};

use glam::Vec3;
use serde::{Deserialize, Serialize};

use super::{Gear, ShipUpgrade, SupplyKind};
use crate::config::{Cost, SHIP_FOUND_HP};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ResourceKind {
    Wood,
    Stone,
    Fiber,
    /// Metal salvaged from wrecks.
    Scrap,
    Rope,
    Canvas,
    /// Sap of the trees in the forest. Burns well.
    Resin,
    Coconut,
    /// Medicine that grows wild.
    Herb,
    Bone,
    VenomGland,
    PhosphorGland,
    Plank,
    Iron,
    Nails,
    Pulley,
    /// Dug out of the mountain, and smelted with coal.
    IronOre,
    Coal,
    Meat,
    /// Raw.
    Fish,
}

impl ResourceKind {
    pub const ALL: [Self; 20] = [
        Self::Wood,
        Self::Stone,
        Self::Fiber,
        Self::Scrap,
        Self::Rope,
        Self::Canvas,
        Self::Resin,
        Self::Coconut,
        Self::Herb,
        Self::Bone,
        Self::VenomGland,
        Self::PhosphorGland,
        Self::Plank,
        Self::Iron,
        Self::Nails,
        Self::Pulley,
        Self::IronOre,
        Self::Coal,
        Self::Meat,
        Self::Fish,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ToolKind {
    Axe,
    Pickaxe,
    Spear,
    Hammer,
    /// Shoots bolts instead of swinging.
    Crossbow,
    /// Carried in the other hand. Burns down while it is lit.
    Torch,
    /// Its cold light slows the creatures of the night.
    PhosphorTorch,
    /// Quick, but only for what is very near.
    Knife,
    /// Slow and heavy. Whoever it hits staggers.
    Club,
    /// Cuts in a wide arc, and cuts wood as well.
    Machete,
    /// The best blade.
    Cutlass,
    /// Shoots arrows. Weaker than the crossbow, and made without iron.
    Bow,
}

impl ToolKind {
    pub const ALL: [Self; 12] = [
        Self::Axe,
        Self::Pickaxe,
        Self::Spear,
        Self::Hammer,
        Self::Crossbow,
        Self::Torch,
        Self::PhosphorTorch,
        Self::Knife,
        Self::Club,
        Self::Machete,
        Self::Cutlass,
        Self::Bow,
    ];

    /// Whether it is carried in the left hand, next to a weapon.
    pub const fn is_light(self) -> bool {
        match self {
            Self::Torch | Self::PhosphorTorch => true,
            Self::Axe
            | Self::Pickaxe
            | Self::Spear
            | Self::Hammer
            | Self::Crossbow
            | Self::Knife
            | Self::Club
            | Self::Machete
            | Self::Cutlass
            | Self::Bow => false,
        }
    }

    /// What it shoots, the best first, or nothing if it is swung.
    pub const fn ammunition(self) -> &'static [SupplyKind] {
        match self {
            Self::Crossbow => &[SupplyKind::VenomBolt, SupplyKind::Bolt],
            Self::Bow => &[SupplyKind::Arrow],
            Self::Axe
            | Self::Pickaxe
            | Self::Spear
            | Self::Hammer
            | Self::Torch
            | Self::PhosphorTorch
            | Self::Knife
            | Self::Club
            | Self::Machete
            | Self::Cutlass => &[],
        }
    }

    pub const fn shoots(self) -> bool {
        !self.ammunition().is_empty()
    }

    /// The only tier that it is made in, for tools without others.
    pub const fn only_tier(self) -> Option<ToolTier> {
        match self {
            Self::Axe | Self::Pickaxe | Self::Spear | Self::Hammer => None,
            Self::Torch | Self::PhosphorTorch | Self::Club | Self::Bow => Some(ToolTier::Wood),
            Self::Knife => Some(ToolTier::Stone),
            Self::Crossbow | Self::Machete | Self::Cutlass => Some(ToolTier::Metal),
        }
    }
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

impl ToolTier {
    pub const ALL: [Self; 3] = [Self::Wood, Self::Stone, Self::Metal];
}

impl ShipPart {
    pub const ALL: [Self; 3] = [Self::Rudder, Self::Sail, Self::Engine];
}

/// Something lying in the world that the player can collect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Loot {
    Resource { kind: ResourceKind, amount: u32 },
    ShipPart(ShipPart),
    Supply { kind: SupplyKind, amount: u32 },
    Tool(ToolKind, ToolTier),
}

/// One owned tool per kind: crafting a higher tier replaces the lower one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Inventory {
    pub resources: BTreeMap<ResourceKind, u32>,
    pub tools: BTreeMap<ToolKind, ToolTier>,
    /// How much each tool has been used: hits, or lit ticks for torches. Missing means new.
    #[serde(default)]
    pub wear: BTreeMap<ToolKind, u32>,
    #[serde(default)]
    pub supplies: BTreeMap<SupplyKind, u32>,
    #[serde(default)]
    pub gear: BTreeSet<Gear>,
    /// Parts carried but not yet installed on the ship.
    pub ship_parts: BTreeSet<ShipPart>,
}

impl Inventory {
    pub fn count(&self, kind: ResourceKind) -> u32 {
        self.resources.get(&kind).copied().unwrap_or(0)
    }

    pub fn supply(&self, kind: SupplyKind) -> u32 {
        self.supplies.get(&kind).copied().unwrap_or(0)
    }

    /// Condition of an owned tool, from 1 for new down to 0 for broken.
    pub fn condition(&self, tool: ToolKind) -> Option<f32> {
        let tier = *self.tools.get(&tool)?;
        let used = self.wear.get(&tool).copied().unwrap_or(0);
        Some(1.0 - (used as f32 / tool.max_uses(tier) as f32).min(1.0))
    }

    /// How well an owned tool still works: chipped edges and rust cost up to half, and a
    /// broken one is little better than bare hands.
    pub fn sharpness(&self, tool: ToolKind) -> f32 {
        match self.condition(tool) {
            Some(condition) if condition > 0.0 => 0.5 + 0.5 * (condition * 2.0).min(1.0),
            Some(_) | None => 0.25,
        }
    }

    pub(crate) fn wear_out(&mut self, tool: ToolKind, uses: u32) {
        if let Some(tier) = self.tools.get(&tool) {
            let worn = self.wear.entry(tool).or_default();
            *worn = worn.saturating_add(uses).min(tool.max_uses(*tier));
        }
    }

    /// Keeps the better one of two, and the less worn one of two equals.
    pub(crate) fn add_tool(&mut self, tool: ToolKind, tier: ToolTier) {
        if self.tools.get(&tool).is_none_or(|owned| *owned <= tier) {
            self.tools.insert(tool, tier);
            self.wear.remove(&tool);
        }
    }

    pub(crate) fn add(&mut self, kind: ResourceKind, amount: u32) {
        let owned = self.resources.entry(kind).or_default();
        *owned = owned.saturating_add(amount);
    }

    pub fn can_afford(&self, cost: Cost) -> bool {
        cost.iter()
            .all(|(kind, amount)| self.resources.get(kind).copied().unwrap_or(0) >= *amount)
    }

    /// Takes one of a kind that is there.
    pub(crate) fn pay_one(&mut self, kind: ResourceKind) {
        if let Some(owned) = self.resources.get_mut(&kind) {
            *owned = owned.saturating_sub(1);
        }
    }

    /// Takes the whole cost, or nothing if it is not covered. Returns whether it was paid.
    pub(crate) fn pay(&mut self, cost: Cost) -> bool {
        let affordable = self.can_afford(cost);
        if affordable {
            for (kind, amount) in cost {
                if let Some(owned) = self.resources.get_mut(kind) {
                    *owned -= amount;
                }
            }
        }
        affordable
    }
}

/// The ship under repair on the beach.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shipyard {
    pub position: Vec3,
    pub hp: f32,
    pub installed: BTreeSet<ShipPart>,
    /// Whether the scaffold stands that parts are installed from.
    #[serde(default)]
    pub slipway: bool,
    #[serde(default)]
    pub upgrades: BTreeSet<ShipUpgrade>,
}

impl Shipyard {
    pub fn new(position: Vec3) -> Self {
        Self {
            position,
            hp: SHIP_FOUND_HP,
            installed: BTreeSet::new(),
            slipway: false,
            upgrades: BTreeSet::new(),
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
