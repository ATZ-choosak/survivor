//! The closed places where the stolen parts of the ship are hidden: their plans, and how far the
//! player has come in each. The rules are in `systems/cave_env.rs` and `systems/puzzles.rs`.

use glam::Vec3;
use serde::{Deserialize, Serialize};

use super::{BossKind, Gear, ShipPart, Zone};

/// The mechanism that holds the part, step by step. Each lair has its own steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Puzzle {
    /// Wreck: a lock with three dials, whose code is written down somewhere.
    Dials { set: [u8; 3] },
    /// Wreck: the hold is open, and the rudder lies under wreckage. The hoist needs parts.
    Hoist,
    /// Wreck: the hoist is at work, and loud.
    Hoisting { ticks_left: u32 },
    /// Cave: so many valves have been turned in the right order.
    Valves { turned: u8 },
    /// Cave: the water runs off, and the mast comes up.
    Draining { ticks_left: u32 },
    /// Temple: the switches that hold the seal.
    Switches { on: [bool; 3] },
    /// Temple: the seal is open, and the engine is there to be taken.
    Unsealed,
    /// Temple: it comes down, with everybody who is still inside at the end.
    Collapsing { ticks_left: u32 },
    /// The part can be taken, or has been.
    Solved,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Lair {
    pub zone: Zone,
    /// Where it is entered, on the island.
    pub entrance: Vec3,
    /// Whether the way in has been cleared.
    pub open: bool,
    /// Whether the cracked wall inside still stands.
    pub cracked: bool,
    pub puzzle: Puzzle,
}

impl Lair {
    pub const fn new(zone: Zone, entrance: Vec3) -> Self {
        Self {
            zone,
            entrance,
            open: false,
            cracked: true,
            puzzle: match zone {
                Zone::Beach | Zone::Caverns | Zone::Forest => Puzzle::Dials { set: [1; 3] },
                Zone::TidalCave => Puzzle::Valves { turned: 0 },
                Zone::Ruins => Puzzle::Switches { on: [false; 3] },
            },
        }
    }
}

impl Zone {
    /// The zones with a lair, in the order of `GameState::lairs`.
    pub const LAIRS: [Self; 3] = [Self::Forest, Self::TidalCave, Self::Ruins];

    /// Its place in [`Self::LAIRS`].
    pub const fn lair(self) -> Option<usize> {
        match self {
            Self::Beach | Self::Caverns => None,
            Self::Forest => Some(0),
            Self::TidalCave => Some(1),
            Self::Ruins => Some(2),
        }
    }

    /// What it takes to clear the way in.
    pub const fn gear(self) -> Option<Gear> {
        match self {
            Self::Beach | Self::Caverns => None,
            Self::Forest | Self::TidalCave => Some(Gear::Crowbar),
            Self::Ruins => Some(Gear::ClimbingRope),
        }
    }

    pub const fn part(self) -> Option<ShipPart> {
        match self {
            Self::Beach | Self::Caverns => None,
            Self::Forest => Some(ShipPart::Rudder),
            Self::TidalCave => Some(ShipPart::Sail),
            Self::Ruins => Some(ShipPart::Engine),
        }
    }
}

impl BossKind {
    pub const fn zone(self) -> Zone {
        match self {
            Self::WreckWarden => Zone::Forest,
            Self::CoralGolem => Zone::TidalCave,
            Self::IslandLord => Zone::Ruins,
        }
    }
}

/// Rocks on their way down from the ceiling.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rockfall {
    pub at: Vec3,
    /// They hit the ground at 0.
    pub ticks_left: u32,
}

/// Pages left behind by the sailors who were stranded here before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum NoteId {
    /// Beach: what the nights are like, and how to make a flare.
    LastWatch,
    /// Beach: which tools the three places take.
    Carpenter,
    /// Forest, inside the wreck: the code of the hold, and what the warden hates.
    Purser,
    /// Cave: the order of the valves, and when the golem is weak.
    Diver,
    /// Cave: how to calm the mind.
    Surgeon,
    /// Ruins: the seal, the engine, and running.
    Scholar,
}

impl NoteId {
    pub const ALL: [Self; 6] = [
        Self::LastWatch,
        Self::Carpenter,
        Self::Purser,
        Self::Diver,
        Self::Surgeon,
        Self::Scholar,
    ];

    pub const fn zone(self) -> Zone {
        match self {
            Self::LastWatch | Self::Carpenter => Zone::Beach,
            Self::Purser => Zone::Forest,
            Self::Diver | Self::Surgeon => Zone::TidalCave,
            Self::Scholar => Zone::Ruins,
        }
    }
}
