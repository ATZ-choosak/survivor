//! What the body and the mind of the player go through. The rules are in `systems/survival.rs`.

use std::collections::BTreeMap;

use glam::Vec3;
use serde::{Deserialize, Serialize};

use crate::config::VITAL_MAX;

/// Something wrong with the body that goes on until it is treated or wears off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Ailment {
    Bleeding,
    Poisoned,
}

impl Ailment {
    pub const ALL: [Self; 2] = [Self::Bleeding, Self::Poisoned];
}

/// All from [`VITAL_MAX`] for perfect down to 0.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Vitals {
    pub hunger: f32,
    pub thirst: f32,
    pub warmth: f32,
    pub sanity: f32,
    /// Ticks left of each.
    pub ailments: BTreeMap<Ailment, u32>,
    /// Bites and blows so far. Every few of them have worse consequences.
    pub blows: u32,
}

impl Default for Vitals {
    fn default() -> Self {
        Self {
            hunger: VITAL_MAX,
            thirst: VITAL_MAX,
            warmth: VITAL_MAX,
            sanity: VITAL_MAX,
            ailments: BTreeMap::new(),
            blows: 0,
        }
    }
}

/// Something that only a troubled mind sees.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Phantom {
    pub position: Vec3,
    pub ticks_left: u32,
}

/// A burning flare, thrown by the player.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Flare {
    pub position: Vec3,
    pub velocity: Vec3,
    pub ticks_left: u32,
}

/// A stake that the player planted. The screen shows the way to it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Marker {
    /// Its name, from 1.
    pub number: u32,
    pub position: Vec3,
}

/// Something loud that happened in this tick.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Sound {
    pub at: Vec3,
    /// How far away it is heard.
    pub reach: f32,
}
