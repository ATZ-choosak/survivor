//! Which picture stands for what. The files are in `assets/icons`.

use egui::{Painter, Rect};
use sim::{
    BuildingKind, Gear, Recipe, ResourceKind, ShipPart, ShipUpgrade, SupplyKind, ToolKind, ToolTier,
};

use super::skin;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Icon {
    Resource(ResourceKind),
    Tool(ToolKind, ToolTier),
    Supply(SupplyKind),
    Gear(Gear),
    Upgrade(ShipUpgrade),
    Part(ShipPart),
    Building(BuildingKind),
    Heart,
    Stamina,
    Breath,
    Warmth,
    Cold,
    Warning,
    Ship,
    Hunger,
    Thirst,
    Mind,
    Bleeding,
    Poison,
    Note,
}

impl Icon {
    pub fn of(recipe: Recipe) -> Self {
        match recipe {
            Recipe::Tool(tool, tier) => Self::Tool(tool, tier),
            Recipe::Material(kind) => Self::Resource(kind),
            Recipe::Smelt => Self::Resource(ResourceKind::Iron),
            Recipe::Supply(kind) => Self::Supply(kind),
            Recipe::Gear(gear) => Self::Gear(gear),
            Recipe::Upgrade(upgrade) => Self::Upgrade(upgrade),
        }
    }

    /// The name of its file.
    fn file(self) -> &'static str {
        let tiers = |tier: ToolTier, [wood, stone, metal]: [&'static str; 3]| match tier {
            ToolTier::Wood => wood,
            ToolTier::Stone => stone,
            ToolTier::Metal => metal,
        };
        match self {
            Self::Resource(kind) => match kind {
                ResourceKind::Wood => "wood",
                ResourceKind::Stone => "stone",
                ResourceKind::Fiber => "fiber",
                ResourceKind::Scrap => "scrap",
                ResourceKind::Rope => "rope",
                ResourceKind::Canvas => "canvas",
                ResourceKind::Resin => "resin",
                ResourceKind::Coconut => "coconut",
                ResourceKind::IronOre => "iron_ore",
                ResourceKind::Coal => "coal",
                ResourceKind::Bone => "bone",
                ResourceKind::VenomGland => "venom_gland",
                ResourceKind::PhosphorGland => "phosphor_gland",
                ResourceKind::Plank => "plank",
                ResourceKind::Iron => "iron",
                ResourceKind::Nails => "nails",
                ResourceKind::Meat => "meat",
                ResourceKind::Fish => "fish",
                ResourceKind::Herb => "herb",
                ResourceKind::Pulley => "pulley",
            },
            Self::Tool(kind, tier) => match kind {
                ToolKind::Axe => tiers(tier, ["wooden_axe", "stone_axe", "iron_axe"]),
                ToolKind::Pickaxe => {
                    tiers(tier, ["wooden_pickaxe", "stone_pickaxe", "iron_pickaxe"])
                }
                ToolKind::Spear => tiers(tier, ["wooden_spear", "stone_spear", "iron_spear"]),
                ToolKind::Hammer => tiers(tier, ["wooden_hammer", "stone_hammer", "iron_hammer"]),
                ToolKind::Crossbow => "crossbow",
                ToolKind::Knife => "knife",
                ToolKind::Club => "club",
                ToolKind::Machete => "machete",
                ToolKind::Cutlass => "cutlass",
                ToolKind::Bow => "bow",
                ToolKind::Torch => "torch",
                ToolKind::PhosphorTorch => "phosphor_torch",
            },
            Self::Supply(kind) => match kind {
                SupplyKind::Meal => "meal",
                SupplyKind::Bandage => "bandage",
                SupplyKind::Bolt => "bolt",
                SupplyKind::Arrow => "arrow",
                SupplyKind::VenomBolt => "venom_bolt",
                SupplyKind::Water => "water",
                SupplyKind::Antidote => "antidote",
                SupplyKind::Tonic => "tonic",
                SupplyKind::Flare => "flare",
                SupplyKind::Roast => "roast",
                SupplyKind::GrilledFish => "grilled_fish",
                SupplyKind::SmokedMeat => "smoked_meat",
                SupplyKind::FishSoup => "fish_soup",
                SupplyKind::Stew => "stew",
                SupplyKind::Marker => "marker",
            },
            Self::Gear(gear) => match gear {
                Gear::Compass => "compass",
                Gear::Chart => "chart",
                Gear::WaterBag => "water_bag",
                Gear::WarmCoat => "warm_coat",
                Gear::Crowbar => "crowbar",
                Gear::ClimbingRope => "climbing_rope",
            },
            Self::Upgrade(upgrade) => match upgrade {
                ShipUpgrade::Plating => "plating",
                ShipUpgrade::Windlass => "windlass",
            },
            Self::Part(part) => match part {
                ShipPart::Rudder => "rudder",
                ShipPart::Sail => "sail",
                ShipPart::Engine => "engine",
            },
            Self::Building(kind) => match kind {
                BuildingKind::Fence => "building_fence",
                BuildingKind::SpikeTrap => "building_spike_trap",
                BuildingKind::Torch => "building_torch",
                BuildingKind::Campfire => "building_campfire",
                BuildingKind::Bench => "building_bench",
                BuildingKind::Forge => "building_forge",
                BuildingKind::CartographyTable => "building_cartography_table",
                BuildingKind::ThornFence => "building_thorn_fence",
                BuildingKind::Tripwire => "building_tripwire",
                BuildingKind::SteelTrap => "building_steel_trap",
                BuildingKind::PitchMoat => "building_pitch_moat",
                BuildingKind::NoiseAlarm => "building_noise_alarm",
                BuildingKind::Bait => "building_bait",
                BuildingKind::Tent => "building_tent",
                BuildingKind::Hammock => "building_hammock",
                BuildingKind::Generator => "building_generator",
                BuildingKind::Spotlight => "building_spotlight",
                BuildingKind::Foundation => "building_foundation",
                BuildingKind::Floor => "building_floor",
                BuildingKind::Wall => "building_wall",
                BuildingKind::WindowWall => "building_window_wall",
                BuildingKind::StoneWall => "building_stone_wall",
                BuildingKind::HalfWall => "building_half_wall",
                BuildingKind::Doorway => "building_doorway",
                BuildingKind::Door => "building_door",
                BuildingKind::Stairs => "building_stairs",
                BuildingKind::Roof => "building_roof",
                BuildingKind::Gable => "building_gable",
                BuildingKind::Pillar => "building_pillar",
                BuildingKind::Bed => "building_bed",
            },
            Self::Heart => "heart",
            Self::Stamina => "stamina",
            Self::Breath => "breath",
            Self::Warmth => "warmth",
            Self::Cold => "cold",
            Self::Warning => "warning",
            Self::Ship => "ship",
            Self::Hunger => "hunger",
            Self::Thirst => "thirst",
            Self::Mind => "mind",
            Self::Bleeding => "bleeding",
            Self::Poison => "poison",
            Self::Note => "note",
        }
    }
}

pub fn draw(painter: &Painter, rect: Rect, icon: Icon, fade: f32) {
    skin::picture(painter, icon.file(), rect, skin::faded(fade));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::pictures;

    #[test]
    fn everything_has_a_picture() {
        let resources = ResourceKind::ALL.map(Icon::Resource);
        let buildings = BuildingKind::ALL.map(Icon::Building);
        let parts = ShipPart::ALL.map(Icon::Part);
        let recipes = Recipe::ALL.map(Icon::of);
        let signs = [
            Icon::Heart,
            Icon::Stamina,
            Icon::Breath,
            Icon::Warmth,
            Icon::Cold,
            Icon::Warning,
            Icon::Ship,
            Icon::Hunger,
            Icon::Thirst,
            Icon::Mind,
            Icon::Bleeding,
            Icon::Poison,
            Icon::Note,
        ];
        (resources.into_iter())
            .chain(buildings)
            .chain(parts)
            .chain(recipes)
            .chain(signs)
            .for_each(|icon| assert!(pictures::has(icon.file()), "{icon:?}"));
    }
}
