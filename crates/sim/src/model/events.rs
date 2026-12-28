use serde::{Deserialize, Serialize};

use super::{
    BossKind, BuildingKind, DayPhase, EnemyKind, EntityId, Loot, ShipPart, ToolKind, ToolTier,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    Player,
    Enemy(EntityId),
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
    BuildingRepaired {
        id: EntityId,
    },
    CommandRejected(Rejection),
    EnemyDefeated {
        id: EntityId,
        kind: EnemyKind,
    },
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
    Escaped,
}
