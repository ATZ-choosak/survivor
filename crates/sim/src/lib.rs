//! Game rules and state, independent of any renderer or engine.
//!
//! The simulation advances in fixed ticks of [`config::TICK_SECONDS`]. Timers are
//! stored as whole ticks, so frame rate can never change how long anything lasts.

pub mod config;
pub mod model;
pub mod save;
pub mod systems;

pub use model::*;
pub use systems::{
    CAVERNS, Depths, Doors, Goal, Ground, Handle, Mark, Operation, Plan, ShipWork, TILE, TILES,
    Tile, keel, lair_at, mend_cost, plan, plan_at, plans,
};
