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
use crate::{
    book::Chapter,
    language::{self, Language, say, tr},
    storage::Broken,
};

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
    // Thai letters, for which the others have none. They come last, so that they never replace any.
    for (name, family, bytes) in [
        (
            "thai",
            FontFamily::Proportional,
            &include_bytes!("../../assets/fonts/NotoSansThai-Regular.ttf")[..],
        ),
        (
            "thai bold",
            FontFamily::Name("heading".into()),
            &include_bytes!("../../assets/fonts/NotoSansThai-SemiBold.ttf")[..],
        ),
    ] {
        (fonts.font_data).insert(name.into(), Arc::new(FontData::from_static(bytes)));
        if let Some(family) = fonts.families.get_mut(&family) {
            family.push(name.into());
        }
    }
    context.set_fonts(fonts);
}

pub fn resource(kind: ResourceKind) -> &'static str {
    match kind {
        ResourceKind::Wood => tr("Wood"),
        ResourceKind::Stone => tr("Stone"),
        ResourceKind::Fiber => tr("Fiber"),
        ResourceKind::Scrap => tr("Scrap"),
        ResourceKind::Rope => tr("Rope"),
        ResourceKind::Canvas => tr("Canvas"),
        ResourceKind::Resin => tr("Resin"),
        ResourceKind::Coconut => tr("Coconut"),
        ResourceKind::Bone => tr("Bone"),
        ResourceKind::VenomGland => tr("Venom gland"),
        ResourceKind::PhosphorGland => tr("Phosphor gland"),
        ResourceKind::Plank => tr("Plank"),
        ResourceKind::Iron => tr("Iron"),
        ResourceKind::Nails => tr("Nails"),
        ResourceKind::Pulley => tr("Pulley"),
        ResourceKind::IronOre => tr("Iron ore"),
        ResourceKind::Coal => tr("Coal"),
        ResourceKind::Meat => tr("Raw meat"),
        ResourceKind::Fish => tr("Raw fish"),
        ResourceKind::Herb => tr("Herb"),
    }
}

pub fn building(kind: BuildingKind) -> &'static str {
    match kind {
        BuildingKind::Fence => tr("Fence"),
        BuildingKind::SpikeTrap => tr("Spike trap"),
        BuildingKind::Torch => tr("Standing torch"),
        BuildingKind::Campfire => tr("Campfire"),
        BuildingKind::Bench => tr("Shipwright bench"),
        BuildingKind::Forge => tr("Scrap forge"),
        BuildingKind::CartographyTable => tr("Cartography table"),
        BuildingKind::ThornFence => tr("Spiked barricade"),
        BuildingKind::Tripwire => tr("Splinter tripwire"),
        BuildingKind::SteelTrap => tr("Iron trap"),
        BuildingKind::PitchMoat => tr("Pitch moat"),
        BuildingKind::NoiseAlarm => tr("Noise alarm"),
        BuildingKind::Bait => tr("Lure"),
        BuildingKind::Tent => tr("Canvas tent"),
        BuildingKind::Hammock => tr("Hammock"),
        BuildingKind::Generator => tr("Generator"),
        BuildingKind::Spotlight => tr("Spotlight"),
        BuildingKind::Foundation => tr("Foundation"),
        BuildingKind::Floor => tr("Floor"),
        BuildingKind::Wall => tr("Wall"),
        BuildingKind::WindowWall => tr("Window wall"),
        BuildingKind::StoneWall => tr("Stone wall"),
        BuildingKind::HalfWall => tr("Low wall"),
        BuildingKind::Doorway => tr("Doorway"),
        BuildingKind::Door => tr("Door"),
        BuildingKind::Stairs => tr("Stairs"),
        BuildingKind::Roof => tr("Roof"),
        BuildingKind::Gable => tr("Gable"),
        BuildingKind::Pillar => tr("Pillar"),
        BuildingKind::Bed => tr("Bed"),
    }
}

pub fn chapter(chapter: Chapter) -> &'static str {
    match chapter {
        Chapter::Pack => tr("PACK"),
        Chapter::Tools => tr("TOOLS"),
        Chapter::Food => tr("FOOD & CURES"),
        Chapter::Materials => tr("MATERIALS"),
        Chapter::House => tr("HOUSE"),
        Chapter::Camp => tr("CAMP"),
        Chapter::Defence => tr("DEFENCE"),
        Chapter::Ship => tr("SHIP"),
    }
}

/// What a building is good for.
pub fn building_purpose(kind: BuildingKind) -> &'static str {
    match kind {
        BuildingKind::Fence => tr("Stops the small ones for a while. Lines up with other fences"),
        BuildingKind::ThornFence => tr("Holds longer, and hurts whoever bites it"),
        BuildingKind::SpikeTrap => tr("Hurts whatever walks over it"),
        BuildingKind::Tripwire => tr("Bursts into splinters when the wire is touched"),
        BuildingKind::SteelTrap => tr("Snaps shut and holds one creature"),
        BuildingKind::PitchMoat => tr("Slows creatures down, and burns once it is lit"),
        BuildingKind::NoiseAlarm => tr("Rattles when something sneaks up"),
        BuildingKind::Bait => tr("Draws creatures away from the camp"),
        BuildingKind::Torch => tr("Light that keeps the mind calm"),
        BuildingKind::Campfire => tr("Warmth, light, and a place to cook. Burns down in time"),
        BuildingKind::Bench => tr("For planks, ropes, and tools of stone"),
        BuildingKind::Forge => tr("Turns ore and scrap into iron, and iron into tools"),
        BuildingKind::CartographyTable => tr("For a compass and a storm chart"),
        BuildingKind::Tent => tr("Keeps the acid rain off"),
        BuildingKind::Hammock => tr("Resting beside it heals"),
        BuildingKind::Generator => tr("Powers spotlights. Burns resin"),
        BuildingKind::Spotlight => tr("Slows creatures in its light, near a running generator"),
        BuildingKind::Foundation => tr("Level ground for a house, even on a slope"),
        BuildingKind::Floor => tr("The next storey, or a flat roof. Lies on walls and pillars"),
        BuildingKind::Wall => tr("Snaps to the edge of a floor or onto another wall"),
        BuildingKind::WindowWall => tr("A wall to look out of. Nothing climbs through"),
        BuildingKind::StoneWall => tr("Holds several times longer than wood"),
        BuildingKind::HalfWall => tr("A railing for a porch, or cover to shoot over"),
        BuildingKind::Doorway => tr("An open way through a wall"),
        BuildingKind::Door => tr("Opens for you and for nobody else"),
        BuildingKind::Stairs => tr("Up to the next storey"),
        BuildingKind::Roof => tr("Keeps the rain off. Rests on a wall and rises inwards"),
        BuildingKind::Gable => tr("Closes the triangle below a roof"),
        BuildingKind::Pillar => tr("Carries a floor where no wall should be"),
        BuildingKind::Bed => tr("Resting beside it heals"),
    }
}

pub fn tool(kind: ToolKind) -> &'static str {
    match kind {
        ToolKind::Axe => tr("Axe"),
        ToolKind::Pickaxe => tr("Pickaxe"),
        ToolKind::Spear => tr("Spear"),
        ToolKind::Hammer => tr("Hammer"),
        ToolKind::Crossbow => tr("Crossbow"),
        ToolKind::Knife => tr("Knife"),
        ToolKind::Club => tr("Spiked club"),
        ToolKind::Machete => tr("Machete"),
        ToolKind::Cutlass => tr("Cutlass"),
        ToolKind::Bow => tr("Bow"),
        ToolKind::Torch => tr("Torch"),
        ToolKind::PhosphorTorch => tr("Phosphor torch"),
    }
}

pub fn tier(tier: ToolTier) -> &'static str {
    match tier {
        ToolTier::Wood => tr("Wood"),
        ToolTier::Stone => tr("Stone"),
        ToolTier::Metal => tr("Metal"),
    }
}

pub fn part(part: ShipPart) -> &'static str {
    match part {
        ShipPart::Rudder => tr("Rudder"),
        ShipPart::Sail => tr("Sail"),
        ShipPart::Engine => tr("Engine"),
    }
}

pub fn boss(kind: BossKind) -> &'static str {
    match kind {
        BossKind::WreckWarden => tr("Wreck Warden"),
        BossKind::CoralGolem => tr("Coral Golem"),
        BossKind::IslandLord => tr("Island Lord"),
    }
}

pub fn zone(zone: Zone) -> &'static str {
    match zone {
        Zone::Beach => tr("Ship"),
        Zone::Forest => tr("Forest"),
        Zone::TidalCave => tr("Cave"),
        Zone::Ruins => tr("Ruins"),
        Zone::Caverns => tr("Ore cave"),
    }
}

pub fn landmark(kind: LandmarkKind) -> &'static str {
    match kind {
        LandmarkKind::Shrine => tr("Old shrine"),
        LandmarkKind::Tower => tr("Ruined tower"),
        LandmarkKind::Camp => tr("Lost camp"),
        LandmarkKind::StoneCircle => tr("Stone circle"),
        LandmarkKind::SunkenShip => tr("Sunken ship"),
        LandmarkKind::Village => tr("Village of masks"),
        LandmarkKind::Beacon => tr("Summit beacon"),
    }
}

pub fn animal(kind: AnimalKind) -> &'static str {
    match kind {
        AnimalKind::Deer => tr("Deer"),
        AnimalKind::Boar => tr("Boar"),
        AnimalKind::Shark => tr("Shark"),
        AnimalKind::Turtle => tr("Sea turtle"),
        AnimalKind::Goat => tr("Mountain goat"),
        AnimalKind::Bear => tr("Bear"),
        AnimalKind::Wolf => tr("Wolf"),
        AnimalKind::Alligator => tr("Alligator"),
        AnimalKind::Fox => tr("Fox"),
        AnimalKind::Rabbit => tr("Rabbit"),
        AnimalKind::Fish => tr("Fish"),
        AnimalKind::Masked => tr("Masked hunter"),
        AnimalKind::Shaman => tr("Masked shaman"),
        AnimalKind::Chief => tr("Masked chief"),
        AnimalKind::Frozen => tr("Frozen watcher"),
    }
}

pub fn loot(loot: Loot) -> String {
    match loot {
        Loot::Resource { kind, amount } => format!("{} ×{amount}", self::resource(kind)),
        Loot::ShipPart(part) => self::part(part).to_string(),
        Loot::Supply { kind, amount } => format!("{} ×{amount}", self::supply(kind)),
        Loot::Tool(tool, tier) => self::tiered(tool, tier),
    }
}

pub fn plants(plants: PlantQuality) -> &'static str {
    match plants {
        PlantQuality::Few => tr("Few"),
        PlantQuality::Some => tr("Some"),
        PlantQuality::Many => tr("Many"),
        PlantQuality::Lush => tr("Lush"),
    }
}

pub fn surfaces(surfaces: SurfaceQuality) -> &'static str {
    match surfaces {
        SurfaceQuality::Plain => tr("Plain"),
        SurfaceQuality::Detailed => tr("Detailed"),
    }
}

pub fn effects(effects: EffectQuality) -> &'static str {
    match effects {
        EffectQuality::Off => tr("Off"),
        EffectQuality::Bloom => tr("Glow"),
        EffectQuality::Lens => tr("Full"),
    }
}

pub fn station(station: Station) -> &'static str {
    match station {
        Station::Campfire => tr("Campfire (T1)"),
        Station::Bench => tr("Shipwright (T2)"),
        Station::Forge => tr("Forge (T3)"),
        Station::Slipway => tr("Slipway (T4)"),
        Station::CartographyTable => tr("Cartography"),
    }
}

pub fn supply(kind: SupplyKind) -> &'static str {
    match kind {
        SupplyKind::Meal => tr("Roasted coconut"),
        SupplyKind::Roast => tr("Roast meat"),
        SupplyKind::GrilledFish => tr("Grilled fish"),
        SupplyKind::SmokedMeat => tr("Smoked meat"),
        SupplyKind::FishSoup => tr("Fish soup"),
        SupplyKind::Stew => tr("Hunter's stew"),
        SupplyKind::Bandage => tr("Bandage"),
        SupplyKind::Bolt => tr("Bolt"),
        SupplyKind::Arrow => tr("Arrow"),
        SupplyKind::VenomBolt => tr("Venom bolt"),
        SupplyKind::Water => tr("Boiled water"),
        SupplyKind::Antidote => tr("Herbal medicine"),
        SupplyKind::Tonic => tr("Calming tonic"),
        SupplyKind::Flare => tr("Flare"),
        SupplyKind::Marker => tr("Marker"),
    }
}

pub fn gear(gear: Gear) -> &'static str {
    match gear {
        Gear::Compass => tr("Compass"),
        Gear::Chart => tr("Storm chart"),
        Gear::WaterBag => tr("Large waterskin"),
        Gear::WarmCoat => tr("Warm coat"),
        Gear::Crowbar => tr("Crowbar"),
        Gear::ClimbingRope => tr("Climbing rope"),
    }
}

pub fn recipe(recipe: Recipe) -> String {
    match recipe {
        Recipe::Tool(tool, tier) => self::tiered(tool, tier),
        Recipe::Material(kind) => self::resource(kind).to_string(),
        Recipe::Smelt => tr("Iron (smelted ore)").to_string(),
        Recipe::Supply(kind) => self::supply(kind).to_string(),
        Recipe::Gear(gear) => self::gear(gear).to_string(),
        Recipe::Upgrade(upgrade) => match upgrade {
            ShipUpgrade::Plating => tr("Iron plating"),
            ShipUpgrade::Windlass => tr("Windlass"),
        }
        .to_string(),
    }
}

/// The name of a tool with its tier, where there is more than one.
pub fn tiered(tool: ToolKind, tier: ToolTier) -> String {
    if tool.only_tier().is_some() {
        return self::tool(tool).to_string();
    }
    match language::spoken() {
        Language::English => format!("{} {}", self::tier(tier), self::tool(tool)),
        Language::Thai => format!("{}{}", self::tool(tool), self::tier(tier)),
    }
}

/// What something is good for.
pub fn purpose(recipe: Recipe) -> &'static str {
    match recipe {
        Recipe::Tool(tool, _) => match tool {
            ToolKind::Axe => tr("Fells trees and strips wrecks"),
            ToolKind::Pickaxe => tr("Breaks rocks and strips wrecks"),
            ToolKind::Spear => tr("The main weapon"),
            ToolKind::Hammer => tr("Repairs buildings"),
            ToolKind::Crossbow => tr("Shoots bolts from afar"),
            ToolKind::Knife => tr("The quickest weapon, for what is very near"),
            ToolKind::Club => tr("Slow and heavy. Small creatures lose their balance"),
            ToolKind::Machete => tr("Cuts in a wide arc, and fells trees if it must"),
            ToolKind::Cutlass => tr("The best blade: fast, sharp and wide"),
            ToolKind::Bow => tr("Shoots arrows, and needs no iron"),
            ToolKind::Torch => tr("Light and warmth in the left hand"),
            ToolKind::PhosphorTorch => tr("Its cold light slows creatures down"),
        },
        Recipe::Smelt => tr(
            "Smelts ore with coal. A pickaxe finds a little in the hills and most of it in ore caves",
        ),
        Recipe::Material(_) => tr("Used to make other things"),
        Recipe::Supply(kind) => match kind {
            SupplyKind::Meal => tr("Food and warmth, restores 20 health"),
            SupplyKind::Roast => {
                tr("Fills you up far better than coconut. Hunt deer or boar for meat")
            }
            SupplyKind::GrilledFish => {
                tr("A quick meal. Spear fish in the shallows or while diving")
            }
            SupplyKind::SmokedMeat => tr("Two pieces of meat become three meals for the road"),
            SupplyKind::FishSoup => tr("Food and drink in one bowl, and it warms"),
            SupplyKind::Stew => tr("The best meal there is: fills, warms, heals and calms"),
            SupplyKind::Bandage => tr("Stops bleeding, restores 40 health"),
            SupplyKind::Bolt => tr("For the crossbow"),
            SupplyKind::Arrow => tr("For the bow"),
            SupplyKind::Water => tr("Quenches thirst"),
            SupplyKind::Antidote => tr("Cures poison"),
            SupplyKind::Tonic => tr("Calms the mind and its visions"),
            SupplyKind::Marker => {
                tr("Plant it with M. It shows the way back from anywhere on the island")
            }
            SupplyKind::Flare => tr("Thrown for light, drives off what lives in the dark"),
            SupplyKind::VenomBolt => tr("Poisons and slows whoever it hits"),
        },
        Recipe::Gear(gear) => match gear {
            Gear::Crowbar => tr("Forces hatches, blocked mouths and cracked walls"),
            Gear::ClimbingRope => tr("The only way down into the temple"),
            Gear::Compass => tr("Tells which way you are facing"),
            Gear::Chart => tr("Forecasts storms"),
            Gear::WaterBag => tr("Stamina returns half again as fast"),
            Gear::WarmCoat => tr("Keeps out the cold of the night"),
        },
        Recipe::Upgrade(upgrade) => match upgrade {
            ShipUpgrade::Plating => tr("The hull takes 40% less damage"),
            ShipUpgrade::Windlass => tr("The ship is ready a minute sooner"),
        },
    }
}

pub fn operation(kind: BuildingKind, operation: Operation) -> String {
    let what = match operation {
        Operation::Arm => tr("Arm"),
        Operation::Ignite => tr("Ignite"),
        Operation::Fill => tr("Refuel"),
        Operation::Open => tr("Open"),
        Operation::Shut => tr("Shut"),
    };
    say!("{} the {}", what, self::building(kind).to_lowercase())
}

pub fn ship_work(work: ShipWork) -> &'static str {
    match work {
        ShipWork::InstallParts => tr("Install the ship part"),
        ShipWork::Repair => tr("Repair the hull"),
        ShipWork::BuildSlipway => tr("Build the slipway"),
        ShipWork::Depart => tr("Set off"),
    }
}

pub fn goal(goal: Goal) -> String {
    let make = tr("Make: ");
    match goal {
        Goal::Build(kind) => {
            format!("{}{}", tr("Build: "), self::building(kind))
        }
        Goal::Rekindle => tr("Rekindle the campfire").into(),
        Goal::Craft(recipe) => format!("{make}{}", self::recipe(recipe)),
        Goal::RepairShip => tr("Repair the boat on the beach").into(),
        Goal::BuildSlipway => self::ship_work(ShipWork::BuildSlipway).into(),
        Goal::InstallParts => self::ship_work(ShipWork::InstallParts).into(),
        Goal::Defeat(kind) => say!("Defeat the {} for its ship part", self::boss(kind)),
        Goal::Read(_) => tr("Find the page of an earlier sailor").into(),
        Goal::Enter(zone) => say!("Search the {}", self::zone(zone)),
        Goal::Solve(zone) => match zone {
            Zone::Beach | Zone::Forest => tr("Open the hold and hoist the rudder"),
            Zone::TidalCave => tr("Turn the valves in order"),
            Zone::Caverns => tr("Mine the cave"),
            Zone::Ruins => tr("Throw the three levers"),
        }
        .into(),
        Goal::Take(part) => say!("Take the {}", self::part(part).to_lowercase()),
        Goal::Leave(_) => tr("Get out alive").into(),
        Goal::LightBeacon => tr("Climb the highest peak and light the beacon").into(),
        Goal::Depart => tr("Set sail").into(),
        Goal::HoldOut => tr("Defend the ship until it is ready").into(),
    }
}

pub fn node(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::Palm => tr("Palm"),
        NodeKind::Tree => tr("Tree"),
        NodeKind::Rock => tr("Rock"),
        NodeKind::IronVein => tr("Iron vein"),
        NodeKind::CoalSeam => tr("Coal seam"),
        NodeKind::Wreck => tr("Wreck"),
    }
}

pub fn herb(kind: HerbKind) -> &'static str {
    match kind {
        HerbKind::Grass => tr("grass"),
        HerbKind::TallGrass => tr("tall grass"),
        HerbKind::Fern => tr("fern"),
        HerbKind::BroadLeaf => tr("leaves"),
        HerbKind::Creeper => tr("vines"),
        HerbKind::Bush => tr("bush"),
        HerbKind::Flowers => tr("flowers"),
        HerbKind::Hibiscus => tr("hibiscus"),
    }
}

pub fn rejection(reason: Rejection) -> &'static str {
    match reason {
        Rejection::NotEnoughResources => tr("Not enough resources"),
        Rejection::OutOfReach => tr("Too far away"),
        Rejection::Occupied => tr("Something is in the way"),
        Rejection::BadGround => tr("The ground is not level enough"),
        Rejection::NotAnUpgrade => tr("You already have one as good"),
        Rejection::NeedsHammer => tr("You need a hammer"),
        Rejection::NothingToRepair => tr("Nothing to repair"),
        Rejection::NeedsStation(station) => match station {
            Station::Campfire => tr("Needs a burning campfire close by"),
            Station::Bench => tr("Needs a shipwright bench close by"),
            Station::Forge => tr("Needs a scrap forge close by"),
            Station::Slipway => tr("Needs the slipway at the ship"),
            Station::CartographyTable => tr("Needs a cartography table close by"),
        },
        Rejection::NeedsPart(part) => match part {
            ShipPart::Rudder => tr("Install the rudder first"),
            ShipPart::Sail => tr("Install the sail first"),
            ShipPart::Engine => tr("Install the engine first"),
        },
        Rejection::NeedsSlipway => tr("Build the slipway first"),
        Rejection::NoAmmunition => tr("No ammunition left"),
        Rejection::NothingToDo => tr("Nothing to do"),
        Rejection::NeedsNote(_) => tr("You do not know how. Find the page first"),
        Rejection::NeedsGear(gear) => match gear {
            Gear::Crowbar => tr("Needs a crowbar"),
            Gear::ClimbingRope => tr("Needs a climbing rope"),
            Gear::Compass | Gear::Chart | Gear::WaterBag | Gear::WarmCoat => tr("Needs other gear"),
        },
        Rejection::TideTooHigh => tr("The mouth is flooded. Wait for low tide"),
        Rejection::NoMarkers => tr("No markers left. Make some at a campfire"),
        Rejection::TooManyMarkers => tr("Too many markers. Pull one out first"),
        Rejection::NeedsPickaxe => tr("Bare hands cannot break this. Use a pickaxe"),
        Rejection::NeedsSupport => tr("Needs something to rest on"),
        Rejection::TooManyBlueprints => tr("Too many plans. Finish or remove some first"),
        Rejection::BeaconDark => {
            tr("No way out through the fog. Light the beacon on the highest peak")
        }
        Rejection::NotUsable => tr("Cannot be used now"),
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
            | GameEvent::FolkStrike { .. }
            | GameEvent::Harvested(_) => return None,
            GameEvent::EnemyGuarded { .. } => tr("Its armor turns the blow. Strike from the side").into(),
            GameEvent::Dismantled { kind, .. } => say!("{} taken down", self::building(kind)),
            GameEvent::AnimalKilled { kind, .. } => say!("{} brought down", self::animal(kind)),
            GameEvent::LandmarkSearched(kind) => say!("{} searched", self::landmark(kind)),
            GameEvent::BeaconLit => tr("The beacon burns! The fog draws back from the sea").into(),
            GameEvent::FolkWarn { kind: AnimalKind::Frozen, .. } => tr("Something moves under the ice").into(),
            GameEvent::FolkWarn { .. } => tr("The masked people warn you. Back away").into(),
            GameEvent::MarkerPlanted(number) => say!("Marker {} planted", number),
            GameEvent::MarkerTaken(number) => say!("Marker {} pulled out", number),
            GameEvent::Drank => tr("You drink from the river").into(),
            GameEvent::Ailing(ailment) => match ailment {
                Ailment::Bleeding => {
                    tr("A deep wound. You are bleeding")
                }
                Ailment::Poisoned => tr("Poison is in the wound"),
            }
            .into(),
            GameEvent::Cured(ailment) => match ailment {
                Ailment::Bleeding => tr("The bleeding has stopped"),
                Ailment::Poisoned => tr("The poison is gone"),
            }
            .into(),
            GameEvent::NoteFound(note) => say!("Page found: {}", story::note_title(note)),
            GameEvent::LairOpened(_) => tr("The way in is clear").into(),
            GameEvent::WallBroken(_) => tr("The wall gives way").into(),
            GameEvent::PuzzleFailed(_) => tr("Wrong order! The valves spring back")
                .into(),
            GameEvent::BossFlees(kind) => say!("The {} flees from the light", self::boss(kind)),
            GameEvent::Whisper => tr("Somebody whispers your name…")
                .into(),
            GameEvent::Crafted(recipe) => say!("Made: {}", self::recipe(recipe)),
            GameEvent::ToolMended(tool) => say!("{} is as good as new", self::tool(tool)),
            GameEvent::ToolBroke(tool) if tool.is_light() => say!("The {} burnt out", self::tool(tool).to_lowercase()),
            GameEvent::ToolBroke(tool) => say!("{} is worn out. Mend it at a station", self::tool(tool)),
            GameEvent::SupplyUsed(kind) => say!("Used: {}", self::supply(kind)),
            GameEvent::BuildingTended { kind, .. } => say!("{} is ready", self::building(kind)),
            GameEvent::TrapSprung { kind, .. } => say!("{} went off!", self::building(kind)),
            GameEvent::AlarmRaised { .. } => tr("The cans rattle! Something is coming")
                .into(),
            GameEvent::BuildingPlaced { kind, .. } => say!("{} finished", self::building(kind)),
            GameEvent::StormStarted => tr("Acid rain! Find shelter")
                .into(),
            GameEvent::StormEnded => tr("The acid rain has passed").into(),
            GameEvent::SlipwayBuilt => tr("The slipway stands").into(),
            // The death and escape screens tell these.
            GameEvent::PlayerDied | GameEvent::Escaped => return None,
            // The loot tells it.
            GameEvent::Gathered(_) => return None,
            GameEvent::LootPickedUp(loot) => format!("+ {}", self::loot(loot)),
            GameEvent::PhaseChanged { day, phase } => match phase {
                DayPhase::Day => say!("Morning of day {}", day),
                DayPhase::Night => tr("Night falls").into(),
            },
            GameEvent::WaveStarted { .. } => tr("Enemies are coming! Hold out until morning")
                .into(),
            GameEvent::ToolCrafted { tool, tier } => say!("Crafted: {}", self::tiered(tool, tier)),
            GameEvent::BuildingRepaired { .. } => tr("Repaired").into(),
            GameEvent::CommandRejected(reason) => self::rejection(reason).into(),
            GameEvent::EnemyDefeated { .. } => tr("Enemy defeated").into(),
            GameEvent::BuildingDestroyed { kind, .. } => say!("{} destroyed", self::building(kind)),
            GameEvent::BossDefeated(kind) => say!("{} defeated!", self::boss(kind)),
            GameEvent::ShipPartInstalled(part) => say!("{} installed", self::part(part)),
            GameEvent::ShipRepaired => tr("Ship repaired").into(),
            GameEvent::DepartureStarted => tr("Preparing to leave! Defend the ship")
                .into(),
            GameEvent::DepartureFailed => tr("The ship broke down. Repair it and try again")
                .into(),
        })
}

/// What the use key does with something in the lairs or at their doors.
pub fn handle(handle: Handle, state: &sim::GameState) -> String {
    match handle {
        Handle::Note(_) => tr("READ THE PAGE").into(),
        Handle::Entrance(zone) => {
            let open = state.lair(zone).is_some_and(|lair| lair.open);
            match zone {
                Zone::Beach | Zone::Forest if open => tr("CLIMB INTO THE WRECK"),
                Zone::TidalCave if open => tr("CRAWL INTO THE CAVE"),
                Zone::Ruins if open => tr("CLIMB DOWN INTO THE TEMPLE"),
                Zone::Beach | Zone::Forest => tr("FORCE THE HATCH OF THE WRECK"),
                Zone::TidalCave => tr("CLEAR THE MOUTH OF THE CAVE"),
                Zone::Ruins => tr("FIX THE ROPE TO THE SHAFT"),
                Zone::Caverns => tr("ENTER THE ORE CAVE"),
            }
            .into()
        }
        Handle::Cavern(_) => tr("ENTER THE ORE CAVE").into(),
        Handle::WayOut(_) => tr("GO BACK OUTSIDE").into(),
        Handle::Chest(index) => match state.landmarks.get(index).map(|mark| mark.kind) {
            Some(LandmarkKind::Beacon) => tr("LIGHT THE BEACON"),
            Some(_) | None => tr("OPEN THE CHEST"),
        }
        .into(),
        Handle::Drink => tr("DRINK").into(),
        Handle::Exit(_) => tr("GO BACK OUTSIDE").into(),
        Handle::Crack(_) => tr("BREAK THE CRACKED WALL").into(),
        Handle::Device(zone, index) => match state.lair(zone).map(|lair| lair.puzzle) {
            Some(Puzzle::Dials { set }) => {
                let what = tr("TURN THE DIAL");
                format!("{what}: {}", set[index])
            }
            Some(Puzzle::Switches { .. }) => tr("THROW THE LEVER").into(),
            Some(_) | None => tr("TURN THE VALVE").into(),
        },
        Handle::Hoist => tr("RIG THE HOIST (LOUD)").into(),
    }
}

pub fn problem(problem: &Problem) -> String {
    let fate = |broken: &Broken| match &broken.moved_to {
        Some(name) => say!("The old file was kept as {}", name),
        None => tr("The file is still in place and will not be overwritten").to_string(),
    };
    match problem {
        Problem::SaveUnreadable(broken) => {
            format!("{} {}", tr("The saved game cannot be read."), fate(broken))
        }
        Problem::SettingsUnreadable(broken) => format!(
            "{} {}",
            tr("The settings cannot be read, so the defaults are used."),
            fate(broken)
        ),
        Problem::SaveFailed(reason) => {
            format!("{}: {reason}", tr("Saving failed"))
        }
        Problem::IslandFailed(reason) => {
            let what = tr("The island could not be made");
            format!("{what}: {reason}")
        }
        Problem::NoFolder => tr("There is no user folder, so nothing will be saved").into(),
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
