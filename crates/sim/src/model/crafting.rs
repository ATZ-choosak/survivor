//! What can be made, and where. The recipes themselves are in `systems/crafting.rs`.

use serde::{Deserialize, Serialize};

use super::{NoteId, ResourceKind, ShipPart, ToolKind, ToolTier};

/// A place to craft at. Better ones need things made at the ones before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Station {
    /// Tier 1. Works only while it burns.
    Campfire,
    /// Tier 2: worked wood, rope and simple traps.
    Bench,
    /// Tier 3: iron.
    Forge,
    /// Tier 4: the scaffold around the ship.
    Slipway,
    /// Opened up by the rudder.
    CartographyTable,
}

impl Station {
    pub const ALL: [Self; 5] = [
        Self::Campfire,
        Self::Bench,
        Self::Forge,
        Self::Slipway,
        Self::CartographyTable,
    ];

    /// 1 to 4.
    pub const fn tier(self) -> u32 {
        match self {
            Self::Campfire => 1,
            Self::Bench | Self::CartographyTable => 2,
            Self::Forge => 3,
            Self::Slipway => 4,
        }
    }
}

/// Things that are used up from the hotbar or by a weapon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SupplyKind {
    /// Roasted coconut.
    Meal,
    Bandage,
    Bolt,
    /// Goes on hurting whoever it hits.
    VenomBolt,
    /// Boiled coconut water.
    Water,
    /// Herbs against poison.
    Antidote,
    /// Calms the mind.
    Tonic,
    /// Thrown to light the way, and to blind what lives in the dark.
    Flare,
    /// Meat from the fire: fills better than anything else.
    Roast,
    GrilledFish,
    /// Keeps, and two pieces make three.
    SmokedMeat,
    /// Food and drink in one.
    FishSoup,
    /// The best that a fire can do.
    Stew,
    /// A stake with a flag, planted to find the way back. See [`super::Marker`].
    Marker,
    /// For the bow.
    Arrow,
}

/// Things that work by being owned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Gear {
    /// Tells which way the player looks.
    Compass,
    /// Forecasts storms.
    Chart,
    /// Stamina comes back faster.
    WaterBag,
    /// The cold of the night does no harm.
    WarmCoat,
    /// Breaks boards and cracked walls.
    Crowbar,
    /// For the shaft of the temple.
    ClimbingRope,
}

/// Lasting improvements of the ship.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ShipUpgrade {
    /// Attacks on the hull do less damage.
    Plating,
    /// The ship is ready to leave sooner.
    Windlass,
}

/// Something to make. Buildings are not recipes: they are placed instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recipe {
    Tool(ToolKind, ToolTier),
    Material(ResourceKind),
    /// Iron from what was dug out of the mountain.
    Smelt,
    Supply(SupplyKind),
    Gear(Gear),
    Upgrade(ShipUpgrade),
}

impl Recipe {
    /// Everything that can be made, by station and then from simple to hard.
    pub const ALL: [Self; 49] = {
        use Recipe::*;
        [
            Tool(ToolKind::Torch, ToolTier::Wood),
            Tool(ToolKind::Spear, ToolTier::Wood),
            Tool(ToolKind::Axe, ToolTier::Wood),
            Tool(ToolKind::Pickaxe, ToolTier::Wood),
            Tool(ToolKind::PhosphorTorch, ToolTier::Wood),
            Tool(ToolKind::Club, ToolTier::Wood),
            Tool(ToolKind::Knife, ToolTier::Stone),
            Supply(SupplyKind::Meal),
            Supply(SupplyKind::Roast),
            Supply(SupplyKind::GrilledFish),
            Supply(SupplyKind::SmokedMeat),
            Supply(SupplyKind::FishSoup),
            Supply(SupplyKind::Stew),
            Supply(SupplyKind::Bandage),
            Supply(SupplyKind::Water),
            Supply(SupplyKind::Antidote),
            Supply(SupplyKind::Flare),
            Supply(SupplyKind::Tonic),
            Supply(SupplyKind::Marker),
            Material(ResourceKind::Plank),
            Material(ResourceKind::Rope),
            Material(ResourceKind::Pulley),
            Tool(ToolKind::Hammer, ToolTier::Wood),
            Tool(ToolKind::Spear, ToolTier::Stone),
            Tool(ToolKind::Axe, ToolTier::Stone),
            Tool(ToolKind::Pickaxe, ToolTier::Stone),
            Tool(ToolKind::Hammer, ToolTier::Stone),
            Tool(ToolKind::Bow, ToolTier::Wood),
            Supply(SupplyKind::Arrow),
            Gear(super::Gear::Crowbar),
            Gear(super::Gear::ClimbingRope),
            Gear(super::Gear::WaterBag),
            Gear(super::Gear::WarmCoat),
            Material(ResourceKind::Iron),
            Smelt,
            Material(ResourceKind::Nails),
            Tool(ToolKind::Spear, ToolTier::Metal),
            Tool(ToolKind::Axe, ToolTier::Metal),
            Tool(ToolKind::Pickaxe, ToolTier::Metal),
            Tool(ToolKind::Hammer, ToolTier::Metal),
            Tool(ToolKind::Machete, ToolTier::Metal),
            Tool(ToolKind::Cutlass, ToolTier::Metal),
            Tool(ToolKind::Crossbow, ToolTier::Metal),
            Supply(SupplyKind::Bolt),
            Supply(SupplyKind::VenomBolt),
            Upgrade(ShipUpgrade::Plating),
            Upgrade(ShipUpgrade::Windlass),
            Gear(super::Gear::Compass),
            Gear(super::Gear::Chart),
        ]
    };
}

/// What one use of a recipe takes and where.
#[derive(Debug, Clone, Copy)]
pub struct RecipeSpec {
    pub station: Station,
    /// Has to be installed on the ship first.
    pub part: Option<ShipPart>,
    /// The page that tells how, for secret recipes.
    pub note: Option<NoteId>,
    pub cost: crate::config::Cost,
    /// How many pieces come out.
    pub amount: u32,
}
