//! Words for everything the UI shows, in Thai or English.

use std::{env, fs, path::PathBuf, sync::Arc};

use crate::settings::{EffectQuality, PlantQuality, SurfaceQuality};
use egui::{FontData, FontDefinitions, FontFamily};
use sim::{
    Ailment, AnimalKind, BossKind, BuildingKind, DayPhase, GameEvent, Gear, Goal, Handle,
    LandmarkKind, Loot, NodeKind, Operation, Puzzle, Recipe, Rejection, ResourceKind, ShipPart,
    ShipUpgrade, ShipWork, Station, SupplyKind, ToolKind, ToolTier, Zone,
};

use super::{Problem, story};
use crate::storage::Broken;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Thai,
    English,
}

/// Fonts of Windows that have Thai letters, best first. They stay where they are.
const THAI_FONTS: [&str; 3] = ["LeelawUI.ttf", "leelawad.ttf", "tahoma.ttf"];

/// Sets up a system font with Thai letters. Without one the UI is in English.
pub fn install_fonts(context: &egui::Context) -> Lang {
    let windows = env::var_os("WINDIR").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    let folder = windows.join("Fonts");
    let found = THAI_FONTS.iter().find_map(|name| {
        let bytes = fs::read(folder.join(name)).ok()?;
        Some((*name, bytes))
    });
    let Some((name, bytes)) = found else {
        log::warn!("no Thai font in {}, the UI is in English", folder.display());
        return Lang::English;
    };
    log::info!("UI font: {name}");
    let mut fonts = FontDefinitions::default();
    fonts
        .font_data
        .insert("system".into(), Arc::new(FontData::from_owned(bytes)));
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        // The fonts of egui stay behind it for symbols that it lacks.
        let names = fonts.families.entry(family).or_default();
        names.insert(0, "system".into());
    }
    context.set_fonts(fonts);
    Lang::Thai
}

impl Lang {
    pub fn pick(self, thai: &'static str, english: &'static str) -> &'static str {
        match self {
            Self::Thai => thai,
            Self::English => english,
        }
    }

    pub fn resource(self, kind: ResourceKind) -> &'static str {
        match kind {
            ResourceKind::Wood => self.pick("ไม้", "Wood"),
            ResourceKind::Stone => self.pick("หิน", "Stone"),
            ResourceKind::Fiber => self.pick("เส้นใย", "Fiber"),
            ResourceKind::Scrap => self.pick("เศษเหล็ก", "Scrap"),
            ResourceKind::Rope => self.pick("เชือก", "Rope"),
            ResourceKind::Canvas => self.pick("ผ้าใบ", "Canvas"),
            ResourceKind::Resin => self.pick("ยางไม้", "Resin"),
            ResourceKind::Coconut => self.pick("มะพร้าว", "Coconut"),
            ResourceKind::Bone => self.pick("กระดูก", "Bone"),
            ResourceKind::VenomGland => self.pick("ต่อมพิษ", "Venom gland"),
            ResourceKind::PhosphorGland => self.pick("ต่อมเรืองแสง", "Phosphor gland"),
            ResourceKind::Plank => self.pick("ไม้กระดาน", "Plank"),
            ResourceKind::Iron => self.pick("เหล็กแท่ง", "Iron"),
            ResourceKind::Nails => self.pick("ตะปู", "Nails"),
            ResourceKind::Pulley => self.pick("รอก", "Pulley"),
            ResourceKind::IronOre => self.pick("แร่เหล็ก", "Iron ore"),
            ResourceKind::Coal => self.pick("ถ่านหิน", "Coal"),
            ResourceKind::Meat => self.pick("เนื้อดิบ", "Raw meat"),
            ResourceKind::Herb => self.pick("สมุนไพร", "Herb"),
        }
    }

    pub fn building(self, kind: BuildingKind) -> &'static str {
        match kind {
            BuildingKind::Fence => self.pick("รั้ว", "Fence"),
            BuildingKind::SpikeTrap => self.pick("กับดักหนาม", "Spike trap"),
            BuildingKind::Torch => self.pick("เสาคบไฟ", "Standing torch"),
            BuildingKind::Campfire => self.pick("กองไฟ", "Campfire"),
            BuildingKind::Bench => self.pick("โต๊ะช่างต่อเรือ", "Shipwright bench"),
            BuildingKind::Forge => self.pick("เตาหลอมเศษเหล็ก", "Scrap forge"),
            BuildingKind::CartographyTable => self.pick("โต๊ะแผนที่", "Cartography table"),
            BuildingKind::ThornFence => self.pick("รั้วเสี้ยม", "Spiked barricade"),
            BuildingKind::Tripwire => self.pick("ลวดสะดุดเสี้ยน", "Splinter tripwire"),
            BuildingKind::SteelTrap => self.pick("กับดักเหล็ก", "Iron trap"),
            BuildingKind::PitchMoat => self.pick("คูน้ำมันดิน", "Pitch moat"),
            BuildingKind::NoiseAlarm => self.pick("กระป๋องเตือนภัย", "Noise alarm"),
            BuildingKind::Bait => self.pick("เหยื่อล่อ", "Lure"),
            BuildingKind::Tent => self.pick("เต็นท์ผ้าใบ", "Canvas tent"),
            BuildingKind::Hammock => self.pick("เปลพักฟื้น", "Hammock"),
            BuildingKind::Generator => self.pick("เครื่องปั่นไฟ", "Generator"),
            BuildingKind::Spotlight => self.pick("ไฟส่อง", "Spotlight"),
        }
    }

    pub fn tool(self, kind: ToolKind) -> &'static str {
        match kind {
            ToolKind::Axe => self.pick("ขวาน", "Axe"),
            ToolKind::Pickaxe => self.pick("อีเต้อ", "Pickaxe"),
            ToolKind::Spear => self.pick("หอก", "Spear"),
            ToolKind::Hammer => self.pick("ค้อน", "Hammer"),
            ToolKind::Crossbow => self.pick("หน้าไม้", "Crossbow"),
            ToolKind::Torch => self.pick("คบเพลิง", "Torch"),
            ToolKind::PhosphorTorch => self.pick("คบเรืองแสง", "Phosphor torch"),
        }
    }

    pub fn tier(self, tier: ToolTier) -> &'static str {
        match tier {
            ToolTier::Wood => self.pick("ไม้", "Wood"),
            ToolTier::Stone => self.pick("หิน", "Stone"),
            ToolTier::Metal => self.pick("โลหะ", "Metal"),
        }
    }

    pub fn part(self, part: ShipPart) -> &'static str {
        match part {
            ShipPart::Rudder => self.pick("หางเสือ", "Rudder"),
            ShipPart::Sail => self.pick("ใบเรือ", "Sail"),
            ShipPart::Engine => self.pick("เครื่องยนต์", "Engine"),
        }
    }

    pub fn boss(self, kind: BossKind) -> &'static str {
        match kind {
            BossKind::WreckWarden => self.pick("ผู้พิทักษ์ซากเรือ", "Wreck Warden"),
            BossKind::CoralGolem => self.pick("โกเลมปะการัง", "Coral Golem"),
            BossKind::IslandLord => self.pick("เจ้าแห่งเกาะ", "Island Lord"),
        }
    }

    pub fn zone(self, zone: Zone) -> &'static str {
        match zone {
            Zone::Beach => self.pick("เรือ", "Ship"),
            Zone::Forest => self.pick("ป่า", "Forest"),
            Zone::TidalCave => self.pick("ถ้ำ", "Cave"),
            Zone::Ruins => self.pick("วิหาร", "Ruins"),
            Zone::Caverns => self.pick("ถ้ำแร่", "Ore cave"),
        }
    }

    pub fn landmark(self, kind: LandmarkKind) -> &'static str {
        match kind {
            LandmarkKind::Shrine => self.pick("ศาลเก่า", "Old shrine"),
            LandmarkKind::Tower => self.pick("หอคอยร้าง", "Ruined tower"),
            LandmarkKind::Camp => self.pick("แคมป์ร้าง", "Lost camp"),
            LandmarkKind::StoneCircle => self.pick("วงหินตั้ง", "Stone circle"),
            LandmarkKind::SunkenShip => self.pick("ซากเรือจม", "Sunken ship"),
        }
    }

    pub fn animal(self, kind: AnimalKind) -> &'static str {
        match kind {
            AnimalKind::Deer => self.pick("กวาง", "Deer"),
            AnimalKind::Boar => self.pick("หมูป่า", "Boar"),
            AnimalKind::Shark => self.pick("ฉลาม", "Shark"),
            AnimalKind::Turtle => self.pick("เต่าทะเล", "Sea turtle"),
        }
    }

    pub fn loot(self, loot: Loot) -> String {
        match loot {
            Loot::Resource { kind, amount } => format!("{} ×{amount}", self.resource(kind)),
            Loot::ShipPart(part) => self.part(part).to_string(),
        }
    }

    pub fn plants(self, plants: PlantQuality) -> &'static str {
        match plants {
            PlantQuality::Few => self.pick("น้อย", "Few"),
            PlantQuality::Some => self.pick("กลาง", "Some"),
            PlantQuality::Many => self.pick("มาก", "Many"),
            PlantQuality::Lush => self.pick("หนาแน่น", "Lush"),
        }
    }

    pub fn surfaces(self, surfaces: SurfaceQuality) -> &'static str {
        match surfaces {
            SurfaceQuality::Plain => self.pick("เรียบ", "Plain"),
            SurfaceQuality::Detailed => self.pick("ละเอียด", "Detailed"),
        }
    }

    pub fn effects(self, effects: EffectQuality) -> &'static str {
        match effects {
            EffectQuality::Off => self.pick("ปิด", "Off"),
            EffectQuality::Bloom => self.pick("แสงฟุ้ง", "Glow"),
            EffectQuality::Lens => self.pick("ครบ", "Full"),
        }
    }

    pub fn station(self, station: Station) -> &'static str {
        match station {
            Station::Campfire => self.pick("กองไฟ (T1)", "Campfire (T1)"),
            Station::Bench => self.pick("โต๊ะช่างเรือ (T2)", "Shipwright (T2)"),
            Station::Forge => self.pick("เตาหลอม (T3)", "Forge (T3)"),
            Station::Slipway => self.pick("นั่งร้านเรือ (T4)", "Slipway (T4)"),
            Station::CartographyTable => self.pick("โต๊ะแผนที่", "Cartography"),
        }
    }

    pub fn supply(self, kind: SupplyKind) -> &'static str {
        match kind {
            SupplyKind::Meal => self.pick("มะพร้าวเผา", "Roasted coconut"),
            SupplyKind::Roast => self.pick("เนื้อย่าง", "Roast meat"),
            SupplyKind::Bandage => self.pick("ผ้าพันแผล", "Bandage"),
            SupplyKind::Bolt => self.pick("ลูกดอก", "Bolt"),
            SupplyKind::VenomBolt => self.pick("ลูกดอกอาบพิษ", "Venom bolt"),
            SupplyKind::Water => self.pick("น้ำต้มสุก", "Boiled water"),
            SupplyKind::Antidote => self.pick("ยาสมุนไพร", "Herbal medicine"),
            SupplyKind::Tonic => self.pick("ยาสงบใจ", "Calming tonic"),
            SupplyKind::Flare => self.pick("พลุไฟ", "Flare"),
        }
    }

    pub fn gear(self, gear: Gear) -> &'static str {
        match gear {
            Gear::Compass => self.pick("เข็มทิศ", "Compass"),
            Gear::Chart => self.pick("แผนที่พยากรณ์", "Storm chart"),
            Gear::WaterBag => self.pick("ถุงน้ำใบใหญ่", "Large waterskin"),
            Gear::WarmCoat => self.pick("เสื้อคลุมกันหนาว", "Warm coat"),
            Gear::Crowbar => self.pick("ชะแลง", "Crowbar"),
            Gear::ClimbingRope => self.pick("เชือกปีน", "Climbing rope"),
        }
    }

    pub fn recipe(self, recipe: Recipe) -> String {
        match recipe {
            Recipe::Tool(tool, tier) => self.tiered(tool, tier),
            Recipe::Material(kind) => self.resource(kind).to_string(),
            Recipe::Smelt => self
                .pick("เหล็กแท่ง (ถลุงแร่)", "Iron (smelted ore)")
                .to_string(),
            Recipe::Supply(kind) => self.supply(kind).to_string(),
            Recipe::Gear(gear) => self.gear(gear).to_string(),
            Recipe::Upgrade(upgrade) => match upgrade {
                ShipUpgrade::Plating => self.pick("เกราะเหล็กตัวเรือ", "Iron plating"),
                ShipUpgrade::Windlass => self.pick("กว้านเรือ", "Windlass"),
            }
            .to_string(),
        }
    }

    /// The name of a tool with its tier, where there is more than one.
    pub fn tiered(self, tool: ToolKind, tier: ToolTier) -> String {
        match self {
            _ if tool.is_light() || tool == ToolKind::Crossbow => self.tool(tool).to_string(),
            Self::Thai => format!("{}{}", self.tool(tool), self.tier(tier)),
            Self::English => format!("{} {}", self.tier(tier), self.tool(tool)),
        }
    }

    /// What something is good for.
    pub fn purpose(self, recipe: Recipe) -> &'static str {
        match recipe {
            Recipe::Tool(tool, _) => match tool {
                ToolKind::Axe => self.pick("ตัดต้นไม้และรื้อซากเรือ", "Fells trees and strips wrecks"),
                ToolKind::Pickaxe => self.pick("ทุบหินและรื้อซากเรือ", "Breaks rocks and strips wrecks"),
                ToolKind::Spear => self.pick("อาวุธหลัก", "The main weapon"),
                ToolKind::Hammer => self.pick("ซ่อมสิ่งก่อสร้าง", "Repairs buildings"),
                ToolKind::Crossbow => self.pick("ยิงได้ไกล ใช้ลูกดอก", "Shoots bolts from afar"),
                ToolKind::Torch => self.pick(
                    "ถือมือซ้าย ให้แสงและความอุ่น",
                    "Light and warmth in the left hand",
                ),
                ToolKind::PhosphorTorch => self.pick(
                    "แสงเย็นทำให้อสูรเดินช้าลง",
                    "Its cold light slows creatures down",
                ),
            },
            Recipe::Smelt => self.pick(
                "ถลุงแร่เหล็กด้วยถ่านหิน ขุดด้วยอีเต้อ มีบนเนินเขาเล็กน้อย ส่วนใหญ่อยู่ในถ้ำแร่",
                "Smelts ore with coal. A pickaxe finds a little in the hills and most of it in ore caves",
            ),
            Recipe::Material(_) => self.pick("วัสดุสำหรับทำของชิ้นอื่น", "Used to make other things"),
            Recipe::Supply(kind) => match kind {
                SupplyKind::Meal => self.pick(
                    "แก้หิว ฟื้นเลือด 20 และอุ่นขึ้น",
                    "Food and warmth, restores 20 health",
                ),
                SupplyKind::Roast => self.pick(
                    "อิ่มกว่ามะพร้าวมาก ล่ากวางหรือหมูป่าเพื่อเอาเนื้อ",
                    "Fills you up far better than coconut. Hunt deer or boar for meat",
                ),
                SupplyKind::Bandage => {
                    self.pick("ห้ามเลือด และฟื้นเลือด 40", "Stops bleeding, restores 40 health")
                }
                SupplyKind::Bolt => self.pick("ลูกดอกของหน้าไม้", "For the crossbow"),
                SupplyKind::Water => self.pick("แก้กระหาย", "Quenches thirst"),
                SupplyKind::Antidote => self.pick("ถอนพิษ", "Cures poison"),
                SupplyKind::Tonic => {
                    self.pick("ทำให้ใจสงบ ภาพหลอนหายไป", "Calms the mind and its visions")
                }
                SupplyKind::Flare => self.pick(
                    "ขว้างให้แสง และไล่สิ่งที่อยู่ในความมืด",
                    "Thrown for light, drives off what lives in the dark",
                ),
                SupplyKind::VenomBolt => {
                    self.pick("ทำพิษต่อเนื่องและทำให้ช้าลง", "Poisons and slows whoever it hits")
                }
            },
            Recipe::Gear(gear) => match gear {
                Gear::Crowbar => self.pick(
                    "งัดทางเข้าซากเรือ ปากถ้ำ และกำแพงร้าว",
                    "Forces hatches, blocked mouths and cracked walls",
                ),
                Gear::ClimbingRope => {
                    self.pick("ใช้ปีนลงวิหารใต้ดิน", "The only way down into the temple")
                }
                Gear::Compass => self.pick("บอกระยะทางไปทุกพื้นที่", "Tells the distance to every zone"),
                Gear::Chart => self.pick(
                    "พยากรณ์พายุ และชี้วัสดุใกล้ตัว",
                    "Forecasts storms and marks resources",
                ),
                Gear::WaterBag => {
                    self.pick("ความอึดฟื้นเร็วขึ้นครึ่งหนึ่ง", "Stamina returns half again as fast")
                }
                Gear::WarmCoat => self.pick("ไม่หนาวตอนกลางคืน", "Keeps out the cold of the night"),
            },
            Recipe::Upgrade(upgrade) => match upgrade {
                ShipUpgrade::Plating => {
                    self.pick("เรือเสียหายน้อยลง 40%", "The hull takes 40% less damage")
                }
                ShipUpgrade::Windlass => self.pick(
                    "เตรียมออกเรือเร็วขึ้น 1 นาที",
                    "The ship is ready a minute sooner",
                ),
            },
        }
    }

    pub fn operation(self, kind: BuildingKind, operation: Operation) -> String {
        let what = match operation {
            Operation::Arm => self.pick("ตั้งกับดักใหม่", "Arm"),
            Operation::Ignite => self.pick("จุดไฟ", "Ignite"),
            Operation::Fill => self.pick("เติมเชื้อเพลิง", "Refuel"),
        };
        match self {
            Self::Thai => format!("{what} · {}", self.building(kind)),
            Self::English => format!("{what} the {}", self.building(kind).to_lowercase()),
        }
    }

    pub fn ship_work(self, work: ShipWork) -> &'static str {
        match work {
            ShipWork::InstallParts => self.pick("ติดตั้งชิ้นส่วนเรือ", "Install the ship part"),
            ShipWork::Repair => self.pick("ซ่อมลำเรือ", "Repair boat hull"),
            ShipWork::BuildSlipway => self.pick("สร้างนั่งร้านต่อเรือ", "Build the slipway"),
            ShipWork::Depart => self.pick("ออกเรือ", "Set off"),
        }
    }

    pub fn goal(self, goal: Goal) -> String {
        let make = self.pick("ทำ", "Make: ");
        match goal {
            Goal::Build(kind) => {
                format!("{}{}", self.pick("สร้าง", "Build: "), self.building(kind))
            }
            Goal::Rekindle => self.pick("จุดกองไฟอีกครั้ง", "Rekindle the campfire").into(),
            Goal::Craft(recipe) => format!("{make}{}", self.recipe(recipe)),
            Goal::RepairShip => self
                .pick("ซ่อมลำเรือที่ชายหาด", "Repair the boat on the beach")
                .into(),
            Goal::BuildSlipway => self.ship_work(ShipWork::BuildSlipway).into(),
            Goal::InstallParts => self.ship_work(ShipWork::InstallParts).into(),
            Goal::Defeat(kind) => match self {
                Self::Thai => format!("ล้ม{}เพื่อเอาชิ้นส่วนเรือ", self.boss(kind)),
                Self::English => format!("Defeat the {} for its ship part", self.boss(kind)),
            },
            Goal::Read(_) => self
                .pick("ตามหาบันทึกของกะลาสี", "Find the page of an earlier sailor")
                .into(),
            Goal::Enter(zone) => match self {
                Self::Thai => format!(
                    "เข้าไปค้นหา{}: {}",
                    self.zone(zone),
                    zone.part().map_or("", |p| self.part(p))
                ),
                Self::English => format!("Search the {}", self.zone(zone)),
            },
            Goal::Solve(zone) => match zone {
                Zone::Beach | Zone::Forest => self.pick(
                    "เปิดห้องเก็บของแล้วกว้านหางเสือ",
                    "Open the hold and hoist the rudder",
                ),
                Zone::TidalCave => self.pick("หมุนวาล์วระบายน้ำตามลำดับ", "Turn the valves in order"),
                Zone::Caverns => self.pick("ขุดแร่ในถ้ำ", "Mine the cave"),
                Zone::Ruins => self.pick("สับคันโยกทั้งสามเปิดผนึก", "Throw the three levers"),
            }
            .into(),
            Goal::Take(part) => match self {
                Self::Thai => format!("เก็บ{}", self.part(part)),
                Self::English => format!("Take the {}", self.part(part).to_lowercase()),
            },
            Goal::Leave(_) => self.pick("หาทางออกไปให้ได้", "Get out alive").into(),
            Goal::Depart => self.pick("ออกเรือหนีจากเกาะ", "Set sail").into(),
            Goal::HoldOut => self
                .pick("ป้องกันเรือจนกว่าจะพร้อม", "Defend the ship until it is ready")
                .into(),
        }
    }

    pub fn node(self, kind: NodeKind) -> &'static str {
        match kind {
            NodeKind::Palm => self.pick("ต้นมะพร้าว", "Palm"),
            NodeKind::Tree => self.pick("ต้นไม้", "Tree"),
            NodeKind::Rock => self.pick("ก้อนหิน", "Rock"),
            NodeKind::IronVein => self.pick("สายแร่เหล็ก", "Iron vein"),
            NodeKind::CoalSeam => self.pick("สายถ่านหิน", "Coal seam"),
            NodeKind::Wreck => self.pick("ซากเรือ", "Wreck"),
        }
    }

    pub fn rejection(self, reason: Rejection) -> &'static str {
        match reason {
            Rejection::NotEnoughResources => self.pick("ทรัพยากรไม่พอ", "Not enough resources"),
            Rejection::OutOfReach => self.pick("ไกลเกินไป", "Too far away"),
            Rejection::Occupied => self.pick("ตรงนี้มีของขวางอยู่", "Something is in the way"),
            Rejection::BadGround => self.pick("พื้นไม่เรียบพอ", "The ground is not level enough"),
            Rejection::NotAnUpgrade => self.pick("มีชิ้นที่ดีเท่ากันอยู่แล้ว", "You already have one as good"),
            Rejection::NeedsHammer => self.pick("ต้องมีค้อนก่อน", "You need a hammer"),
            Rejection::NothingToRepair => self.pick("ไม่มีอะไรต้องซ่อม", "Nothing to repair"),
            Rejection::NeedsStation(station) => match station {
                Station::Campfire => {
                    self.pick("ต้องอยู่ใกล้กองไฟที่ติดอยู่", "Needs a burning campfire close by")
                }
                Station::Bench => {
                    self.pick("ต้องอยู่ใกล้โต๊ะช่างต่อเรือ", "Needs a shipwright bench close by")
                }
                Station::Forge => self.pick("ต้องอยู่ใกล้เตาหลอม", "Needs a scrap forge close by"),
                Station::Slipway => self.pick("ต้องอยู่ที่นั่งร้านข้างเรือ", "Needs the slipway at the ship"),
                Station::CartographyTable => {
                    self.pick("ต้องอยู่ใกล้โต๊ะแผนที่", "Needs a cartography table close by")
                }
            },
            Rejection::NeedsPart(part) => match part {
                ShipPart::Rudder => self.pick("ต้องติดตั้งหางเสือก่อน", "Install the rudder first"),
                ShipPart::Sail => self.pick("ต้องติดตั้งใบเรือก่อน", "Install the sail first"),
                ShipPart::Engine => self.pick("ต้องติดตั้งเครื่องยนต์ก่อน", "Install the engine first"),
            },
            Rejection::NeedsSlipway => self.pick("ต้องสร้างนั่งร้านก่อน", "Build the slipway first"),
            Rejection::NoAmmunition => self.pick("ไม่มีลูกดอก", "No bolts left"),
            Rejection::NothingToDo => self.pick("ไม่มีอะไรต้องทำ", "Nothing to do"),
            Rejection::NeedsNote(_) => self.pick(
                "ยังไม่รู้วิธีทำ ต้องหาบันทึกก่อน",
                "You do not know how. Find the page first",
            ),
            Rejection::NeedsGear(gear) => match gear {
                Gear::Crowbar => self.pick("ต้องมีชะแลง", "Needs a crowbar"),
                Gear::ClimbingRope => self.pick("ต้องมีเชือกปีน", "Needs a climbing rope"),
                Gear::Compass | Gear::Chart | Gear::WaterBag | Gear::WarmCoat => {
                    self.pick("ยังขาดอุปกรณ์", "Needs other gear")
                }
            },
            Rejection::TideTooHigh => self.pick(
                "น้ำท่วมปากถ้ำ รอน้ำลง",
                "The mouth is flooded. Wait for low tide",
            ),
            Rejection::NotUsable => self.pick("ใช้ตอนนี้ไม่ได้", "Cannot be used now"),
        }
    }

    /// A short message, or `None` for events that show in other ways.
    pub fn event(self, event: &GameEvent) -> Option<String> {
        Some(match *event {
            GameEvent::Damaged { .. }
            | GameEvent::BuildingPlaced { .. }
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
            | GameEvent::Harvested(_) => return None,
            GameEvent::AnimalKilled { kind, .. } => match self {
                Self::Thai => format!("ล่า{}ได้แล้ว", self.animal(kind)),
                Self::English => format!("{} brought down", self.animal(kind)),
            },
            GameEvent::LandmarkSearched(kind) => match self {
                Self::Thai => format!("ค้น{}แล้ว", self.landmark(kind)),
                Self::English => format!("{} searched", self.landmark(kind)),
            },
            GameEvent::Drank => self.pick("ดื่มน้ำจากลำธาร", "You drink from the river").into(),
            GameEvent::Ailing(ailment) => match ailment {
                Ailment::Bleeding => {
                    self.pick("แผลเปิด เลือดไหลไม่หยุด", "A deep wound. You are bleeding")
                }
                Ailment::Poisoned => self.pick("พิษเข้าแผล", "Poison is in the wound"),
            }
            .into(),
            GameEvent::Cured(ailment) => match ailment {
                Ailment::Bleeding => self.pick("เลือดหยุดแล้ว", "The bleeding has stopped"),
                Ailment::Poisoned => self.pick("พิษหายแล้ว", "The poison is gone"),
            }
            .into(),
            GameEvent::NoteFound(note) => match self {
                Self::Thai => format!("พบบันทึก: {}", story::note_title(self, note)),
                Self::English => format!("Page found: {}", story::note_title(self, note)),
            },
            GameEvent::LairOpened(_) => self.pick("ทางเข้าเปิดแล้ว", "The way in is clear").into(),
            GameEvent::WallBroken(_) => self.pick("กำแพงพังลงมา", "The wall gives way").into(),
            GameEvent::PuzzleFailed(_) => self
                .pick("ผิดลำดับ! วาล์วดีดกลับหมด", "Wrong order! The valves spring back")
                .into(),
            GameEvent::BossFlees(kind) => match self {
                Self::Thai => format!("{}หนีแสง", self.boss(kind)),
                Self::English => format!("The {} flees from the light", self.boss(kind)),
            },
            GameEvent::Whisper => self
                .pick("มีใครเรียกชื่อคุณ…", "Somebody whispers your name…")
                .into(),
            GameEvent::Crafted(recipe) => match self {
                Self::Thai => format!("ทำ{}แล้ว", self.recipe(recipe)),
                Self::English => format!("Made: {}", self.recipe(recipe)),
            },
            GameEvent::ToolMended(tool) => match self {
                Self::Thai => format!("ซ่อม{}จนเหมือนใหม่", self.tool(tool)),
                Self::English => format!("{} is as good as new", self.tool(tool)),
            },
            GameEvent::ToolBroke(tool) if tool.is_light() => match self {
                Self::Thai => format!("{}มอดหมดแล้ว", self.tool(tool)),
                Self::English => format!("The {} burnt out", self.tool(tool).to_lowercase()),
            },
            GameEvent::ToolBroke(tool) => match self {
                Self::Thai => format!("{}บิ่นจนใช้แทบไม่ได้ ซ่อมที่โต๊ะงาน", self.tool(tool)),
                Self::English => format!("{} is worn out. Mend it at a station", self.tool(tool)),
            },
            GameEvent::SupplyUsed(kind) => match self {
                Self::Thai => format!("ใช้{}แล้ว", self.supply(kind)),
                Self::English => format!("Used: {}", self.supply(kind)),
            },
            GameEvent::BuildingTended { kind, .. } => match self {
                Self::Thai => format!("{}พร้อมใช้แล้ว", self.building(kind)),
                Self::English => format!("{} is ready", self.building(kind)),
            },
            GameEvent::TrapSprung { kind, .. } => match self {
                Self::Thai => format!("{}ทำงานแล้ว!", self.building(kind)),
                Self::English => format!("{} went off!", self.building(kind)),
            },
            GameEvent::AlarmRaised { .. } => self
                .pick(
                    "เสียงกระป๋องดัง! มีบางอย่างเข้ามา",
                    "The cans rattle! Something is coming",
                )
                .into(),
            GameEvent::StormStarted => self
                .pick("ฝนกรดมาแล้ว หาที่กำบัง!", "Acid rain! Find shelter")
                .into(),
            GameEvent::StormEnded => self.pick("ฝนกรดหยุดแล้ว", "The acid rain has passed").into(),
            GameEvent::SlipwayBuilt => self.pick("นั่งร้านต่อเรือเสร็จแล้ว", "The slipway stands").into(),
            // The death and escape screens tell these.
            GameEvent::PlayerDied | GameEvent::Escaped => return None,
            GameEvent::LootPickedUp(loot) => format!("+ {}", self.loot(loot)),
            GameEvent::PhaseChanged { day, phase } => match phase {
                DayPhase::Day => match self {
                    Self::Thai => format!("เช้าวันที่ {day}"),
                    Self::English => format!("Morning of day {day}"),
                },
                DayPhase::Night => self.pick("ค่ำแล้ว", "Night falls").into(),
            },
            GameEvent::WaveStarted { .. } => self
                .pick(
                    "ศัตรูกำลังมา! ป้องกันตัวให้ถึงเช้า",
                    "Enemies are coming! Hold out until morning",
                )
                .into(),
            GameEvent::ToolCrafted { tool, tier } => match self {
                Self::Thai => format!("ได้{}แล้ว", self.tiered(tool, tier)),
                Self::English => format!("Crafted: {}", self.tiered(tool, tier)),
            },
            GameEvent::BuildingRepaired { .. } => self.pick("ซ่อมแล้ว", "Repaired").into(),
            GameEvent::CommandRejected(reason) => self.rejection(reason).into(),
            GameEvent::EnemyDefeated { .. } => self.pick("กำจัดศัตรูแล้ว", "Enemy defeated").into(),
            GameEvent::BuildingDestroyed { kind, .. } => match self {
                Self::Thai => format!("{}พังแล้ว", self.building(kind)),
                Self::English => format!("{} destroyed", self.building(kind)),
            },
            GameEvent::BossDefeated(kind) => match self {
                Self::Thai => format!("ล้ม{}ได้แล้ว!", self.boss(kind)),
                Self::English => format!("{} defeated!", self.boss(kind)),
            },
            GameEvent::ShipPartInstalled(part) => match self {
                Self::Thai => format!("ติดตั้ง{}แล้ว", self.part(part)),
                Self::English => format!("{} installed", self.part(part)),
            },
            GameEvent::ShipRepaired => self.pick("ซ่อมเรือแล้ว", "Ship repaired").into(),
            GameEvent::DepartureStarted => self
                .pick(
                    "เริ่มเตรียมออกเรือ! ป้องกันเรือไว้",
                    "Preparing to leave! Defend the ship",
                )
                .into(),
            GameEvent::DepartureFailed => self
                .pick(
                    "เรือพัง ต้องซ่อมแล้วเริ่มใหม่",
                    "The ship broke down. Repair it and try again",
                )
                .into(),
        })
    }

    /// What the use key does with something in the lairs or at their doors.
    pub fn handle(self, handle: Handle, state: &sim::GameState) -> String {
        match handle {
            Handle::Note(_) => self.pick("อ่านบันทึก", "READ THE PAGE").into(),
            Handle::Entrance(zone) => {
                let open = state.lair(zone).is_some_and(|lair| lair.open);
                match zone {
                    Zone::Beach | Zone::Forest if open => {
                        self.pick("ลงไปในซากเรือ", "CLIMB INTO THE WRECK")
                    }
                    Zone::TidalCave if open => self.pick("มุดเข้าไปในถ้ำ", "CRAWL INTO THE CAVE"),
                    Zone::Ruins if open => self.pick("ปีนลงวิหาร", "CLIMB DOWN INTO THE TEMPLE"),
                    Zone::Beach | Zone::Forest => {
                        self.pick("งัดประตูซากเรือ", "FORCE THE HATCH OF THE WRECK")
                    }
                    Zone::TidalCave => self.pick("งัดไม้ที่ขวางปากถ้ำ", "CLEAR THE MOUTH OF THE CAVE"),
                    Zone::Ruins => self.pick("ผูกเชือกหย่อนลงปล่อง", "FIX THE ROPE TO THE SHAFT"),
                    Zone::Caverns => self.pick("เข้าถ้ำแร่", "ENTER THE ORE CAVE"),
                }
                .into()
            }
            Handle::Cavern(_) => self.pick("เข้าถ้ำแร่", "ENTER THE ORE CAVE").into(),
            Handle::WayOut(_) => self.pick("กลับออกไปข้างนอก", "GO BACK OUTSIDE").into(),
            Handle::Chest(_) => self.pick("เปิดหีบ", "OPEN THE CHEST").into(),
            Handle::Drink => self.pick("ดื่มน้ำ", "DRINK").into(),
            Handle::Exit(_) => self.pick("กลับขึ้นไปข้างนอก", "GO BACK OUTSIDE").into(),
            Handle::Crack(_) => self.pick("งัดกำแพงร้าว", "BREAK THE CRACKED WALL").into(),
            Handle::Device(zone, index) => match state.lair(zone).map(|lair| lair.puzzle) {
                Some(Puzzle::Dials { set }) => {
                    let what = self.pick("หมุนหน้าปัด", "TURN THE DIAL");
                    format!("{what}: {}", set[index])
                }
                Some(Puzzle::Switches { .. }) => self.pick("สับคันโยก", "THROW THE LEVER").into(),
                Some(_) | None => self.pick("หมุนวาล์ว", "TURN THE VALVE").into(),
            },
            Handle::Hoist => self
                .pick("ติดรอกแล้วกว้านขึ้น (เสียงดัง)", "RIG THE HOIST (LOUD)")
                .into(),
        }
    }

    pub fn problem(self, problem: &Problem) -> String {
        let fate = |broken: &Broken| match (&broken.moved_to, self) {
            (Some(name), Self::Thai) => format!("เก็บไฟล์เดิมไว้ในชื่อ {name}"),
            (Some(name), Self::English) => format!("The old file was kept as {name}"),
            (None, Self::Thai) => "ไฟล์เดิมยังอยู่ที่เดิม และเกมจะไม่เขียนทับ".to_string(),
            (None, Self::English) => {
                "The file is still in place and will not be overwritten".to_string()
            }
        };
        match problem {
            Problem::SaveUnreadable(broken) => format!(
                "{} {}",
                self.pick("เปิดเซฟไม่ได้", "The saved game cannot be read."),
                fate(broken)
            ),
            Problem::SettingsUnreadable(broken) => format!(
                "{} {}",
                self.pick(
                    "เปิดไฟล์ตั้งค่าไม่ได้ จึงใช้ค่าเริ่มต้น",
                    "The settings cannot be read, so the defaults are used."
                ),
                fate(broken)
            ),
            Problem::SaveFailed(reason) => {
                format!("{}: {reason}", self.pick("บันทึกไม่สำเร็จ", "Saving failed"))
            }
            Problem::IslandFailed(reason) => {
                let what = self.pick("สร้างเกาะไม่สำเร็จ", "The island could not be made");
                format!("{what}: {reason}")
            }
            Problem::NoFolder => self
                .pick(
                    "ไม่พบโฟลเดอร์ผู้ใช้ เกมนี้จะไม่ถูกบันทึก",
                    "There is no user folder, so nothing will be saved",
                )
                .into(),
        }
    }
}
