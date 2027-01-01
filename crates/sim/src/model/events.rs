use glam::Vec3;
use serde::{Deserialize, Serialize};

use super::{
    Ailment, AnimalKind, BossKind, BuildingKind, DayPhase, EnemyKind, EntityId, Gear, HerbKind,
    LandmarkKind, Loot, NodeKind, NoteId, Puzzle, Recipe, ResourceKind, ShipPart, Station, Strike,
    SupplyKind, ToolKind, ToolTier, Zone,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    Player,
    Enemy(EntityId),
    Animal(EntityId),
    Boss(BossKind),
    Building(EntityId),
    Ship,
}

/// Why a [`super::PlayerCommand`] had no effect. Nothing is paid for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejection {
    NotEnoughResources,
    OutOfReach,
    /// The cell is taken, or somebody stands in it.
    Occupied,
    /// Too steep, or under water.
    BadGround,
    /// The player already owns this tier or a better one.
    NotAnUpgrade,
    /// Repairing takes a hammer.
    NeedsHammer,
    NothingToRepair,
    /// This station has to be close, and burning if it is a fire.
    NeedsStation(Station),
    /// This part has to be installed on the ship first.
    NeedsPart(ShipPart),
    /// The scaffold around the ship comes first.
    NeedsSlipway,
    NoAmmunition,
    /// Nothing there to arm, light or fill up.
    NothingToDo,
    /// It would have no effect, or there is none left.
    NotUsable,
    /// This page has to be found first.
    NeedsNote(NoteId),
    NeedsGear(Gear),
    /// The way in is under water.
    TideTooHigh,
    /// None left to plant.
    NoMarkers,
    /// One has to be pulled out first.
    TooManyMarkers,
    /// Stone does not give way to bare hands.
    NeedsPickaxe,
    /// It would hang in the air.
    NeedsSupport,
    TooManyBlueprints,
    /// Nobody finds the way out without the fire on the summit.
    BeaconDark,
}

/// What happened during a tick. The renderer, audio and HUD react to these;
/// they are output only and never saved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GameEvent {
    Damaged {
        target: Target,
        amount: f32,
    },
    LootPickedUp(Loot),
    /// The player has got into water, falling at this speed.
    Splashed {
        speed: f32,
    },
    PhaseChanged {
        day: u32,
        phase: DayPhase,
    },
    WaveStarted {
        day: u32,
    },
    ToolCrafted {
        tool: ToolKind,
        tier: ToolTier,
    },
    BuildingPlaced {
        id: EntityId,
        kind: BuildingKind,
    },
    BlueprintPlaced {
        id: EntityId,
        kind: BuildingKind,
    },
    /// One piece of material was brought to a blueprint.
    Supplied {
        id: EntityId,
        material: ResourceKind,
    },
    /// A blueprint or a building was taken away.
    Dismantled {
        id: EntityId,
        kind: BuildingKind,
    },
    /// Anything but a tool.
    Crafted(Recipe),
    ToolMended(ToolKind),
    /// Its last bit of edge is gone.
    ToolBroke(ToolKind),
    SupplyUsed(SupplyKind),
    BuildingRepaired {
        id: EntityId,
    },
    /// A trap was armed again, or a fire lit or fuelled.
    BuildingTended {
        id: EntityId,
        kind: BuildingKind,
    },
    TrapSprung {
        id: EntityId,
        kind: BuildingKind,
    },
    AlarmRaised {
        id: EntityId,
    },
    NodeStruck {
        index: usize,
    },
    Harvested(NodeKind),
    AnimalKilled {
        id: EntityId,
        kind: AnimalKind,
    },
    /// The chest of an old place is empty now.
    LandmarkSearched(LandmarkKind),
    /// The fire on the summit burns.
    BeaconLit,
    /// Somebody warns the player to go away.
    FolkWarn {
        id: EntityId,
        kind: AnimalKind,
    },
    /// One of them raises its weapon.
    FolkStrike {
        id: EntityId,
        kind: AnimalKind,
    },
    /// From a river.
    Drank,
    StormStarted,
    StormEnded,
    SlipwayBuilt,
    CommandRejected(Rejection),
    /// It winds up for this attack.
    EnemyThreatens {
        id: EntityId,
        strike: Strike,
    },
    /// The attack itself begins.
    EnemyStrikes {
        id: EntityId,
        strike: Strike,
    },
    /// A blow met its raised arms.
    EnemyGuarded {
        id: EntityId,
    },
    EnemyEvaded {
        id: EntityId,
    },
    /// Venom hit something.
    SpitBurst(Vec3),
    EnemyDefeated {
        id: EntityId,
        kind: EnemyKind,
    },
    /// A small plant was picked. What it gave follows as loot.
    Gathered(HerbKind),
    BuildingDestroyed {
        id: EntityId,
        kind: BuildingKind,
    },
    BossDefeated(BossKind),
    ShipPartInstalled(ShipPart),
    ShipRepaired,
    DepartureStarted,
    /// The ship was wrecked. It has to be repaired before the next attempt.
    DepartureFailed,
    PlayerDied,
    Ailing(Ailment),
    Cured(Ailment),
    NoteFound(NoteId),
    FlareThrown,
    MarkerPlanted(u32),
    MarkerTaken(u32),
    LairOpened(Zone),
    LairEntered(Zone),
    LairLeft(Zone),
    WallBroken(Zone),
    /// Somebody turned a dial, a valve or a switch of this lair.
    DeviceUsed(Zone),
    /// A valve in the wrong order: all of them spring back.
    PuzzleFailed(Zone),
    /// The mechanism has come one step further.
    PuzzleAdvanced(Zone, Puzzle),
    RocksFell,
    /// The temple is gone.
    TempleFell,
    /// The boss has noticed the player and follows.
    BossStalks(BossKind),
    BossHunts(BossKind),
    BossFlees(BossKind),
    /// The mind plays tricks.
    Whisper,
    Escaped,
}
