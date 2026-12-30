//! Words for everything the UI shows.

use std::{env, fs, path::PathBuf, sync::Arc};

use crate::settings::{EffectQuality, PlantQuality, SurfaceQuality};
use egui::{FontData, FontDefinitions, FontFamily, FontTweak, epaint::text::VariationCoords};
use sim::{
    Ailment, AnimalKind, BossKind, BuildingKind, DayPhase, GameEvent, Gear, Goal, Handle, HerbKind,
    LandmarkKind, Loot, NodeKind, Operation, Puzzle, Recipe, Rejection, ResourceKind, ShipPart,
    ShipUpgrade, ShipWork, Station, SupplyKind, ToolKind, ToolTier, Zone,
};

use super::{Problem, story};
use crate::{book::Chapter, storage::Broken};

/// Sets up the letters: a narrow font of Windows, which stays where it is, before the ones that
/// come with the UI.
pub fn install_fonts(context: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let normal = fonts.families[&FontFamily::Proportional].clone();
    let heading = FontFamily::Name("heading".into());
    fonts.families.insert(heading.clone(), normal);
    let windows = env::var_os("WINDIR").map_or_else(|| "C:\\Windows".into(), PathBuf::from);
    match fs::read(windows.join("Fonts/bahnschrift.ttf")) {
        Ok(bytes) => {
            for (name, family, weight, width) in [
                ("narrow", FontFamily::Proportional, 400.0, 87.0),
                ("narrow bold", heading, 650.0, 76.0),
            ] {
                let tweak = FontTweak {
                    coords: VariationCoords::new([(b"wght", weight), (b"wdth", width)]),
                    ..Default::default()
                };
                let data = FontData::from_owned(bytes.clone()).tweak(tweak);
                fonts.font_data.insert(name.into(), Arc::new(data));
                if let Some(family) = fonts.families.get_mut(&family) {
                    family.insert(0, name.into());
                }
            }
        }
        Err(error) => log::warn!("using the built-in font: {error}"),
    }
    context.set_fonts(fonts);
}

pub fn resource(kind: ResourceKind) -> &'static str {
    match kind {
        ResourceKind::Wood => "Wood",
        ResourceKind::Stone => "Stone",
        ResourceKind::Fiber => "Fiber",
        ResourceKind::Scrap => "Scrap",
        ResourceKind::Rope => "Rope",
        ResourceKind::Canvas => "Canvas",
        ResourceKind::Resin => "Resin",
        ResourceKind::Coconut => "Coconut",
        ResourceKind::Bone => "Bone",
        ResourceKind::VenomGland => "Venom gland",
        ResourceKind::PhosphorGland => "Phosphor gland",
        ResourceKind::Plank => "Plank",
        ResourceKind::Iron => "Iron",
        ResourceKind::Nails => "Nails",
        ResourceKind::Pulley => "Pulley",
        ResourceKind::IronOre => "Iron ore",
        ResourceKind::Coal => "Coal",
        ResourceKind::Meat => "Raw meat",
        ResourceKind::Fish => "Raw fish",
        ResourceKind::Herb => "Herb",
    }
}

pub fn building(kind: BuildingKind) -> &'static str {
    match kind {
        BuildingKind::Fence => "Fence",
        BuildingKind::SpikeTrap => "Spike trap",
        BuildingKind::Torch => "Standing torch",
        BuildingKind::Campfire => "Campfire",
        BuildingKind::Bench => "Shipwright bench",
        BuildingKind::Forge => "Scrap forge",
        BuildingKind::CartographyTable => "Cartography table",
        BuildingKind::ThornFence => "Spiked barricade",
        BuildingKind::Tripwire => "Splinter tripwire",
        BuildingKind::SteelTrap => "Iron trap",
        BuildingKind::PitchMoat => "Pitch moat",
        BuildingKind::NoiseAlarm => "Noise alarm",
        BuildingKind::Bait => "Lure",
        BuildingKind::Tent => "Canvas tent",
        BuildingKind::Hammock => "Hammock",
        BuildingKind::Generator => "Generator",
        BuildingKind::Spotlight => "Spotlight",
        BuildingKind::Foundation => "Foundation",
        BuildingKind::Floor => "Floor",
        BuildingKind::Wall => "Wall",
        BuildingKind::WindowWall => "Window wall",
        BuildingKind::StoneWall => "Stone wall",
        BuildingKind::HalfWall => "Low wall",
        BuildingKind::Doorway => "Doorway",
        BuildingKind::Door => "Door",
        BuildingKind::Stairs => "Stairs",
        BuildingKind::Roof => "Roof",
        BuildingKind::Gable => "Gable",
        BuildingKind::Pillar => "Pillar",
        BuildingKind::Bed => "Bed",
    }
}

pub fn chapter(chapter: Chapter) -> &'static str {
    match chapter {
        Chapter::Pack => "PACK",
        Chapter::Tools => "TOOLS",
        Chapter::Food => "FOOD & CURES",
        Chapter::Materials => "MATERIALS",
        Chapter::House => "HOUSE",
        Chapter::Camp => "CAMP",
        Chapter::Defence => "DEFENCE",
        Chapter::Ship => "SHIP",
    }
}

/// What a building is good for.
pub fn building_purpose(kind: BuildingKind) -> &'static str {
    match kind {
        BuildingKind::Fence => "Stops the small ones for a while. Lines up with other fences",
        BuildingKind::ThornFence => "Holds longer, and hurts whoever bites it",
        BuildingKind::SpikeTrap => "Hurts whatever walks over it",
        BuildingKind::Tripwire => "Bursts into splinters when the wire is touched",
        BuildingKind::SteelTrap => "Snaps shut and holds one creature",
        BuildingKind::PitchMoat => "Slows creatures down, and burns once it is lit",
        BuildingKind::NoiseAlarm => "Rattles when something sneaks up",
        BuildingKind::Bait => "Draws creatures away from the camp",
        BuildingKind::Torch => "Light that keeps the mind calm",
        BuildingKind::Campfire => "Warmth, light, and a place to cook. Burns down in time",
        BuildingKind::Bench => "For planks, ropes, and tools of stone",
        BuildingKind::Forge => "Turns ore and scrap into iron, and iron into tools",
        BuildingKind::CartographyTable => "For a compass and a storm chart",
        BuildingKind::Tent => "Keeps the acid rain off",
        BuildingKind::Hammock => "Resting beside it heals",
        BuildingKind::Generator => "Powers spotlights. Burns resin",
        BuildingKind::Spotlight => "Slows creatures in its light, near a running generator",
        BuildingKind::Foundation => "Level ground for a house, even on a slope",
        BuildingKind::Floor => "The next storey, or a flat roof. Lies on walls and pillars",
        BuildingKind::Wall => "Snaps to the edge of a floor or onto another wall",
        BuildingKind::WindowWall => "A wall to look out of. Nothing climbs through",
        BuildingKind::StoneWall => "Holds several times longer than wood",
        BuildingKind::HalfWall => "A railing for a porch, or cover to shoot over",
        BuildingKind::Doorway => "An open way through a wall",
        BuildingKind::Door => "Opens for you and for nobody else",
        BuildingKind::Stairs => "Up to the next storey",
        BuildingKind::Roof => "Keeps the rain off. Rests on a wall and rises inwards",
        BuildingKind::Gable => "Closes the triangle below a roof",
        BuildingKind::Pillar => "Carries a floor where no wall should be",
        BuildingKind::Bed => "Resting beside it heals",
    }
}

pub fn tool(kind: ToolKind) -> &'static str {
    match kind {
        ToolKind::Axe => "Axe",
        ToolKind::Pickaxe => "Pickaxe",
        ToolKind::Spear => "Spear",
        ToolKind::Hammer => "Hammer",
        ToolKind::Crossbow => "Crossbow",
        ToolKind::Torch => "Torch",
        ToolKind::PhosphorTorch => "Phosphor torch",
    }
}

pub fn tier(tier: ToolTier) -> &'static str {
    match tier {
        ToolTier::Wood => "Wood",
        ToolTier::Stone => "Stone",
        ToolTier::Metal => "Metal",
    }
}

pub fn part(part: ShipPart) -> &'static str {
    match part {
        ShipPart::Rudder => "Rudder",
        ShipPart::Sail => "Sail",
        ShipPart::Engine => "Engine",
    }
}

pub fn boss(kind: BossKind) -> &'static str {
    match kind {
        BossKind::WreckWarden => "Wreck Warden",
        BossKind::CoralGolem => "Coral Golem",
        BossKind::IslandLord => "Island Lord",
    }
}

pub fn zone(zone: Zone) -> &'static str {
    match zone {
        Zone::Beach => "Ship",
        Zone::Forest => "Forest",
        Zone::TidalCave => "Cave",
        Zone::Ruins => "Ruins",
        Zone::Caverns => "Ore cave",
    }
}

pub fn landmark(kind: LandmarkKind) -> &'static str {
    match kind {
        LandmarkKind::Shrine => "Old shrine",
        LandmarkKind::Tower => "Ruined tower",
        LandmarkKind::Camp => "Lost camp",
        LandmarkKind::StoneCircle => "Stone circle",
        LandmarkKind::SunkenShip => "Sunken ship",
    }
}

pub fn animal(kind: AnimalKind) -> &'static str {
    match kind {
        AnimalKind::Deer => "Deer",
        AnimalKind::Boar => "Boar",
        AnimalKind::Shark => "Shark",
        AnimalKind::Turtle => "Sea turtle",
        AnimalKind::Goat => "Mountain goat",
        AnimalKind::Bear => "Bear",
        AnimalKind::Wolf => "Wolf",
        AnimalKind::Alligator => "Alligator",
        AnimalKind::Fox => "Fox",
        AnimalKind::Rabbit => "Rabbit",
        AnimalKind::Fish => "Fish",
    }
}

pub fn loot(loot: Loot) -> String {
    match loot {
        Loot::Resource { kind, amount } => format!("{} ×{amount}", self::resource(kind)),
        Loot::ShipPart(part) => self::part(part).to_string(),
    }
}

pub fn plants(plants: PlantQuality) -> &'static str {
    match plants {
        PlantQuality::Few => "Few",
        PlantQuality::Some => "Some",
        PlantQuality::Many => "Many",
        PlantQuality::Lush => "Lush",
    }
}

pub fn surfaces(surfaces: SurfaceQuality) -> &'static str {
    match surfaces {
        SurfaceQuality::Plain => "Plain",
        SurfaceQuality::Detailed => "Detailed",
    }
}

pub fn effects(effects: EffectQuality) -> &'static str {
    match effects {
        EffectQuality::Off => "Off",
        EffectQuality::Bloom => "Glow",
        EffectQuality::Lens => "Full",
    }
}

pub fn station(station: Station) -> &'static str {
    match station {
        Station::Campfire => "Campfire (T1)",
        Station::Bench => "Shipwright (T2)",
        Station::Forge => "Forge (T3)",
        Station::Slipway => "Slipway (T4)",
        Station::CartographyTable => "Cartography",
    }
}

pub fn supply(kind: SupplyKind) -> &'static str {
    match kind {
        SupplyKind::Meal => "Roasted coconut",
        SupplyKind::Roast => "Roast meat",
        SupplyKind::GrilledFish => "Grilled fish",
        SupplyKind::SmokedMeat => "Smoked meat",
        SupplyKind::FishSoup => "Fish soup",
        SupplyKind::Stew => "Hunter's stew",
        SupplyKind::Bandage => "Bandage",
        SupplyKind::Bolt => "Bolt",
        SupplyKind::VenomBolt => "Venom bolt",
        SupplyKind::Water => "Boiled water",
        SupplyKind::Antidote => "Herbal medicine",
        SupplyKind::Tonic => "Calming tonic",
        SupplyKind::Flare => "Flare",
        SupplyKind::Marker => "Marker",
    }
}

pub fn gear(gear: Gear) -> &'static str {
    match gear {
        Gear::Compass => "Compass",
        Gear::Chart => "Storm chart",
        Gear::WaterBag => "Large waterskin",
        Gear::WarmCoat => "Warm coat",
        Gear::Crowbar => "Crowbar",
        Gear::ClimbingRope => "Climbing rope",
    }
}

pub fn recipe(recipe: Recipe) -> String {
    match recipe {
        Recipe::Tool(tool, tier) => self::tiered(tool, tier),
        Recipe::Material(kind) => self::resource(kind).to_string(),
        Recipe::Smelt => "Iron (smelted ore)".to_string(),
        Recipe::Supply(kind) => self::supply(kind).to_string(),
        Recipe::Gear(gear) => self::gear(gear).to_string(),
        Recipe::Upgrade(upgrade) => match upgrade {
            ShipUpgrade::Plating => "Iron plating",
            ShipUpgrade::Windlass => "Windlass",
        }
        .to_string(),
    }
}

/// The name of a tool with its tier, where there is more than one.
pub fn tiered(tool: ToolKind, tier: ToolTier) -> String {
    if tool.is_light() || tool == ToolKind::Crossbow {
        return self::tool(tool).to_string();
    }
    format!("{} {}", self::tier(tier), self::tool(tool))
}

/// What something is good for.
pub fn purpose(recipe: Recipe) -> &'static str {
    match recipe {
        Recipe::Tool(tool, _) => match tool {
            ToolKind::Axe => "Fells trees and strips wrecks",
            ToolKind::Pickaxe => "Breaks rocks and strips wrecks",
            ToolKind::Spear => "The main weapon",
            ToolKind::Hammer => "Repairs buildings",
            ToolKind::Crossbow => "Shoots bolts from afar",
            ToolKind::Torch => "Light and warmth in the left hand",
            ToolKind::PhosphorTorch => "Its cold light slows creatures down",
        },
        Recipe::Smelt => {
            "Smelts ore with coal. A pickaxe finds a little in the hills and most of it in ore caves"
        }
        Recipe::Material(_) => "Used to make other things",
        Recipe::Supply(kind) => match kind {
            SupplyKind::Meal => "Food and warmth, restores 20 health",
            SupplyKind::Roast => "Fills you up far better than coconut. Hunt deer or boar for meat",
            SupplyKind::GrilledFish => "A quick meal. Spear fish in the shallows or while diving",
            SupplyKind::SmokedMeat => "Two pieces of meat become three meals for the road",
            SupplyKind::FishSoup => "Food and drink in one bowl, and it warms",
            SupplyKind::Stew => "The best meal there is: fills, warms, heals and calms",
            SupplyKind::Bandage => "Stops bleeding, restores 40 health",
            SupplyKind::Bolt => "For the crossbow",
            SupplyKind::Water => "Quenches thirst",
            SupplyKind::Antidote => "Cures poison",
            SupplyKind::Tonic => "Calms the mind and its visions",
            SupplyKind::Marker => {
                "Plant it with M. It shows the way back from anywhere on the island"
            }
            SupplyKind::Flare => "Thrown for light, drives off what lives in the dark",
            SupplyKind::VenomBolt => "Poisons and slows whoever it hits",
        },
        Recipe::Gear(gear) => match gear {
            Gear::Crowbar => "Forces hatches, blocked mouths and cracked walls",
            Gear::ClimbingRope => "The only way down into the temple",
            Gear::Compass => "Tells which way you are facing",
            Gear::Chart => "Forecasts storms",
            Gear::WaterBag => "Stamina returns half again as fast",
            Gear::WarmCoat => "Keeps out the cold of the night",
        },
        Recipe::Upgrade(upgrade) => match upgrade {
            ShipUpgrade::Plating => "The hull takes 40% less damage",
            ShipUpgrade::Windlass => "The ship is ready a minute sooner",
        },
    }
}

pub fn operation(kind: BuildingKind, operation: Operation) -> String {
    let what = match operation {
        Operation::Arm => "Arm",
        Operation::Ignite => "Ignite",
        Operation::Fill => "Refuel",
        Operation::Open => "Open",
        Operation::Shut => "Shut",
    };
    format!("{what} the {}", self::building(kind).to_lowercase())
}

pub fn ship_work(work: ShipWork) -> &'static str {
    match work {
        ShipWork::InstallParts => "Install the ship part",
        ShipWork::Repair => "Repair the hull",
        ShipWork::BuildSlipway => "Build the slipway",
        ShipWork::Depart => "Set off",
    }
}

pub fn goal(goal: Goal) -> String {
    let make = "Make: ";
    match goal {
        Goal::Build(kind) => {
            format!("{}{}", "Build: ", self::building(kind))
        }
        Goal::Rekindle => "Rekindle the campfire".into(),
        Goal::Craft(recipe) => format!("{make}{}", self::recipe(recipe)),
        Goal::RepairShip => "Repair the boat on the beach".into(),
        Goal::BuildSlipway => self::ship_work(ShipWork::BuildSlipway).into(),
        Goal::InstallParts => self::ship_work(ShipWork::InstallParts).into(),
        Goal::Defeat(kind) => format!("Defeat the {} for its ship part", self::boss(kind)),
        Goal::Read(_) => "Find the page of an earlier sailor".into(),
        Goal::Enter(zone) => format!("Search the {}", self::zone(zone)),
        Goal::Solve(zone) => match zone {
            Zone::Beach | Zone::Forest => "Open the hold and hoist the rudder",
            Zone::TidalCave => "Turn the valves in order",
            Zone::Caverns => "Mine the cave",
            Zone::Ruins => "Throw the three levers",
        }
        .into(),
        Goal::Take(part) => format!("Take the {}", self::part(part).to_lowercase()),
        Goal::Leave(_) => "Get out alive".into(),
        Goal::Depart => "Set sail".into(),
        Goal::HoldOut => "Defend the ship until it is ready".into(),
    }
}

pub fn node(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::Palm => "Palm",
        NodeKind::Tree => "Tree",
        NodeKind::Rock => "Rock",
        NodeKind::IronVein => "Iron vein",
        NodeKind::CoalSeam => "Coal seam",
        NodeKind::Wreck => "Wreck",
    }
}

pub fn herb(kind: HerbKind) -> &'static str {
    match kind {
        HerbKind::Grass => "grass",
        HerbKind::TallGrass => "tall grass",
        HerbKind::Fern => "fern",
        HerbKind::BroadLeaf => "leaves",
        HerbKind::Creeper => "vines",
        HerbKind::Bush => "bush",
        HerbKind::Flowers => "flowers",
        HerbKind::Hibiscus => "hibiscus",
    }
}

pub fn rejection(reason: Rejection) -> &'static str {
    match reason {
        Rejection::NotEnoughResources => "Not enough resources",
        Rejection::OutOfReach => "Too far away",
        Rejection::Occupied => "Something is in the way",
        Rejection::BadGround => "The ground is not level enough",
        Rejection::NotAnUpgrade => "You already have one as good",
        Rejection::NeedsHammer => "You need a hammer",
        Rejection::NothingToRepair => "Nothing to repair",
        Rejection::NeedsStation(station) => match station {
            Station::Campfire => "Needs a burning campfire close by",
            Station::Bench => "Needs a shipwright bench close by",
            Station::Forge => "Needs a scrap forge close by",
            Station::Slipway => "Needs the slipway at the ship",
            Station::CartographyTable => "Needs a cartography table close by",
        },
        Rejection::NeedsPart(part) => match part {
            ShipPart::Rudder => "Install the rudder first",
            ShipPart::Sail => "Install the sail first",
            ShipPart::Engine => "Install the engine first",
        },
        Rejection::NeedsSlipway => "Build the slipway first",
        Rejection::NoAmmunition => "No bolts left",
        Rejection::NothingToDo => "Nothing to do",
        Rejection::NeedsNote(_) => "You do not know how. Find the page first",
        Rejection::NeedsGear(gear) => match gear {
            Gear::Crowbar => "Needs a crowbar",
            Gear::ClimbingRope => "Needs a climbing rope",
            Gear::Compass | Gear::Chart | Gear::WaterBag | Gear::WarmCoat => "Needs other gear",
        },
        Rejection::TideTooHigh => "The mouth is flooded. Wait for low tide",
        Rejection::NoMarkers => "No markers left. Make some at a campfire",
        Rejection::TooManyMarkers => "Too many markers. Pull one out first",
        Rejection::NeedsPickaxe => "Bare hands cannot break this. Use a pickaxe",
        Rejection::NeedsSupport => "Needs something to rest on",
        Rejection::TooManyBlueprints => "Too many plans. Finish or remove some first",
        Rejection::NotUsable => "Cannot be used now",
    }
}

/// A short message, or `None` for events that show in other ways.
pub fn event(event: &GameEvent) -> Option<String> {
    Some(match *event {
            GameEvent::Damaged { .. }
            | GameEvent::NodeStruck { .. }
            | GameEvent::FlareThrown
            | GameEvent::DeviceUsed(_)
            | GameEvent::RocksFell
            | GameEvent::LairLeft(_)
            // The alerts tell these.
            | GameEvent::LairEntered(_)
            | GameEvent::PuzzleAdvanced(..)
            | GameEvent::BossStalks(_)
            | GameEvent::BossHunts(_)
            | GameEvent::TempleFell
            // These show and sound for themselves.
            | GameEvent::BlueprintPlaced { .. }
            | GameEvent::Supplied { .. }
            | GameEvent::Splashed { .. }
            | GameEvent::EnemyThreatens { .. }
            | GameEvent::EnemyStrikes { .. }
            | GameEvent::EnemyEvaded { .. }
            | GameEvent::SpitBurst(_)
            | GameEvent::Harvested(_) => return None,
            GameEvent::EnemyGuarded { .. } => "Its armor turns the blow. Strike from the side".into(),
            GameEvent::Dismantled { kind, .. } => format!("{} taken down", self::building(kind)),
            GameEvent::AnimalKilled { kind, .. } => format!("{} brought down", self::animal(kind)),
            GameEvent::LandmarkSearched(kind) => format!("{} searched", self::landmark(kind)),
            GameEvent::MarkerPlanted(number) => format!("Marker {number} planted"),
            GameEvent::MarkerTaken(number) => format!("Marker {number} pulled out"),
            GameEvent::Drank => "You drink from the river".into(),
            GameEvent::Ailing(ailment) => match ailment {
                Ailment::Bleeding => {
                    "A deep wound. You are bleeding"
                }
                Ailment::Poisoned => "Poison is in the wound",
            }
            .into(),
            GameEvent::Cured(ailment) => match ailment {
                Ailment::Bleeding => "The bleeding has stopped",
                Ailment::Poisoned => "The poison is gone",
            }
            .into(),
            GameEvent::NoteFound(note) => format!("Page found: {}", story::note_title(note)),
            GameEvent::LairOpened(_) => "The way in is clear".into(),
            GameEvent::WallBroken(_) => "The wall gives way".into(),
            GameEvent::PuzzleFailed(_) => "Wrong order! The valves spring back"
                .into(),
            GameEvent::BossFlees(kind) => format!("The {} flees from the light", self::boss(kind)),
            GameEvent::Whisper => "Somebody whispers your name…"
                .into(),
            GameEvent::Crafted(recipe) => format!("Made: {}", self::recipe(recipe)),
            GameEvent::ToolMended(tool) => format!("{} is as good as new", self::tool(tool)),
            GameEvent::ToolBroke(tool) if tool.is_light() => format!("The {} burnt out", self::tool(tool).to_lowercase()),
            GameEvent::ToolBroke(tool) => format!("{} is worn out. Mend it at a station", self::tool(tool)),
            GameEvent::SupplyUsed(kind) => format!("Used: {}", self::supply(kind)),
            GameEvent::BuildingTended { kind, .. } => format!("{} is ready", self::building(kind)),
            GameEvent::TrapSprung { kind, .. } => format!("{} went off!", self::building(kind)),
            GameEvent::AlarmRaised { .. } => "The cans rattle! Something is coming"
                .into(),
            GameEvent::BuildingPlaced { kind, .. } => format!("{} finished", self::building(kind)),
            GameEvent::StormStarted => "Acid rain! Find shelter"
                .into(),
            GameEvent::StormEnded => "The acid rain has passed".into(),
            GameEvent::SlipwayBuilt => "The slipway stands".into(),
            // The death and escape screens tell these.
            GameEvent::PlayerDied | GameEvent::Escaped => return None,
            // The loot tells it.
            GameEvent::Gathered(_) => return None,
            GameEvent::LootPickedUp(loot) => format!("+ {}", self::loot(loot)),
            GameEvent::PhaseChanged { day, phase } => match phase {
                DayPhase::Day => format!("Morning of day {day}"),
                DayPhase::Night => "Night falls".into(),
            },
            GameEvent::WaveStarted { .. } => "Enemies are coming! Hold out until morning"
                .into(),
            GameEvent::ToolCrafted { tool, tier } => format!("Crafted: {}", self::tiered(tool, tier)),
            GameEvent::BuildingRepaired { .. } => "Repaired".into(),
            GameEvent::CommandRejected(reason) => self::rejection(reason).into(),
            GameEvent::EnemyDefeated { .. } => "Enemy defeated".into(),
            GameEvent::BuildingDestroyed { kind, .. } => format!("{} destroyed", self::building(kind)),
            GameEvent::BossDefeated(kind) => format!("{} defeated!", self::boss(kind)),
            GameEvent::ShipPartInstalled(part) => format!("{} installed", self::part(part)),
            GameEvent::ShipRepaired => "Ship repaired".into(),
            GameEvent::DepartureStarted => "Preparing to leave! Defend the ship"
                .into(),
            GameEvent::DepartureFailed => "The ship broke down. Repair it and try again"
                .into(),
        })
}

/// What the use key does with something in the lairs or at their doors.
pub fn handle(handle: Handle, state: &sim::GameState) -> String {
    match handle {
        Handle::Note(_) => "READ THE PAGE".into(),
        Handle::Entrance(zone) => {
            let open = state.lair(zone).is_some_and(|lair| lair.open);
            match zone {
                Zone::Beach | Zone::Forest if open => "CLIMB INTO THE WRECK",
                Zone::TidalCave if open => "CRAWL INTO THE CAVE",
                Zone::Ruins if open => "CLIMB DOWN INTO THE TEMPLE",
                Zone::Beach | Zone::Forest => "FORCE THE HATCH OF THE WRECK",
                Zone::TidalCave => "CLEAR THE MOUTH OF THE CAVE",
                Zone::Ruins => "FIX THE ROPE TO THE SHAFT",
                Zone::Caverns => "ENTER THE ORE CAVE",
            }
            .into()
        }
        Handle::Cavern(_) => "ENTER THE ORE CAVE".into(),
        Handle::WayOut(_) => "GO BACK OUTSIDE".into(),
        Handle::Chest(_) => "OPEN THE CHEST".into(),
        Handle::Drink => "DRINK".into(),
        Handle::Exit(_) => "GO BACK OUTSIDE".into(),
        Handle::Crack(_) => "BREAK THE CRACKED WALL".into(),
        Handle::Device(zone, index) => match state.lair(zone).map(|lair| lair.puzzle) {
            Some(Puzzle::Dials { set }) => {
                let what = "TURN THE DIAL";
                format!("{what}: {}", set[index])
            }
            Some(Puzzle::Switches { .. }) => "THROW THE LEVER".into(),
            Some(_) | None => "TURN THE VALVE".into(),
        },
        Handle::Hoist => "RIG THE HOIST (LOUD)".into(),
    }
}

pub fn problem(problem: &Problem) -> String {
    let fate = |broken: &Broken| match &broken.moved_to {
        Some(name) => format!("The old file was kept as {name}"),
        None => "The file is still in place and will not be overwritten".to_string(),
    };
    match problem {
        Problem::SaveUnreadable(broken) => {
            format!("{} {}", "The saved game cannot be read.", fate(broken))
        }
        Problem::SettingsUnreadable(broken) => format!(
            "{} {}",
            "The settings cannot be read, so the defaults are used.",
            fate(broken)
        ),
        Problem::SaveFailed(reason) => {
            format!("{}: {reason}", "Saving failed")
        }
        Problem::IslandFailed(reason) => {
            let what = "The island could not be made";
            format!("{what}: {reason}")
        }
        Problem::NoFolder => "There is no user folder, so nothing will be saved".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_tools_that_come_in_tiers_name_one() {
        assert_eq!(tiered(ToolKind::Torch, ToolTier::Wood), "Torch");
        assert_eq!(
            tiered(ToolKind::Crossbow, ToolTier::Wood),
            tool(ToolKind::Crossbow)
        );
        assert!(tiered(ToolKind::Axe, ToolTier::Metal).ends_with(" Axe"));
    }
}
