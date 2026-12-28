use serde::{Deserialize, Serialize};

use super::{BossKind, BuildingKind, DayPhase, EntityId, Loot, ShipPart};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    Player,
    Enemy(EntityId),
    Boss(BossKind),
    Building(EntityId),
    Ship,
}

/// What happened during a tick. The renderer, audio and HUD react to these;
/// they are output only and never saved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GameEvent {
    Damaged { target: Target, amount: f32 },
    LootPickedUp(Loot),
    PhaseChanged { day: u32, phase: DayPhase },
    WaveStarted { day: u32 },
    BuildingDestroyed { id: EntityId, kind: BuildingKind },
    BossDefeated(BossKind),
    ShipPartInstalled(ShipPart),
    DepartureStarted,
    PlayerDied,
    Escaped,
}
