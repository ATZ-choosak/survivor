//! Words for everything the UI shows, in Thai or English.

use std::{env, fs, path::PathBuf, sync::Arc};

use egui::{FontData, FontDefinitions, FontFamily};
use sim::{
    BossKind, BuildingKind, DayPhase, GameEvent, Loot, Rejection, ResourceKind, ShipPart, ToolKind,
    ToolTier, Zone,
};

use super::Problem;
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
        }
    }

    pub fn building(self, kind: BuildingKind) -> &'static str {
        match kind {
            BuildingKind::Fence => self.pick("รั้ว", "Fence"),
            BuildingKind::SpikeTrap => self.pick("กับดักหนาม", "Spike trap"),
            BuildingKind::Torch => self.pick("คบไฟ", "Torch"),
        }
    }

    pub fn tool(self, kind: ToolKind) -> &'static str {
        match kind {
            ToolKind::Axe => self.pick("ขวาน", "Axe"),
            ToolKind::Pickaxe => self.pick("อีเต้อ", "Pickaxe"),
            ToolKind::Spear => self.pick("หอก", "Spear"),
            ToolKind::Hammer => self.pick("ค้อน", "Hammer"),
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
        }
    }

    pub fn phase(self, phase: DayPhase) -> &'static str {
        match phase {
            DayPhase::Day => self.pick("กลางวัน", "Day"),
            DayPhase::Night => self.pick("กลางคืน", "Night"),
        }
    }

    pub fn loot(self, loot: Loot) -> String {
        match loot {
            Loot::Resource { kind, amount } => format!("{} ×{amount}", self.resource(kind)),
            Loot::ShipPart(part) => self.part(part).to_string(),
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
        }
    }

    /// A short message, or `None` for events that show in other ways.
    pub fn event(self, event: &GameEvent) -> Option<String> {
        Some(match *event {
            GameEvent::Damaged { .. } | GameEvent::BuildingPlaced { .. } => return None,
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
                Self::Thai => format!("ได้{}{}แล้ว", self.tool(tool), self.tier(tier)),
                Self::English => format!("Crafted: {} {}", self.tier(tier), self.tool(tool)),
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
