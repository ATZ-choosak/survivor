//! Resources that appear on the island, so that no run ends for lack of wood.

use std::f32::consts::TAU;

use glam::Vec3;

use super::{Ground, movement::slope, random};
use crate::{
    config,
    model::{DayPhase, GameState, Loot},
};

pub fn step(state: &mut GameState, ground: &impl Ground) {
    match state.day_night.phase {
        DayPhase::Day if state.day_night.elapsed_ticks == 0 => state.scatter_resources(ground),
        DayPhase::Day | DayPhase::Night => {}
    }
}

impl GameState {
    /// Fills the surroundings of the ship up with resources. Happens every morning by itself;
    /// call it once for a new game.
    pub fn scatter_resources(&mut self, ground: &impl Ground) {
        let missing = config::FORAGE_COUNT.saturating_sub(self.pickups.len());
        // Places in the sea or on a cliff are skipped, so allow for some misses.
        for _ in 0..missing * 4 {
            if self.pickups.len() >= config::FORAGE_COUNT {
                break;
            }
            let (sin, cos) = (random(&mut self.rng) * TAU).sin_cos();
            let range = config::FORAGE_MAX_DISTANCE - config::FORAGE_MIN_DISTANCE;
            let distance = config::FORAGE_MIN_DISTANCE + random(&mut self.rng) * range;
            let pick = (random(&mut self.rng) * config::FORAGE.len() as f32) as usize;
            let (kind, amount) = config::FORAGE[pick.min(config::FORAGE.len() - 1)];

            let ship = self.shipyard.position;
            let (x, z) = (ship.x + cos * distance, ship.z + sin * distance);
            let place = Vec3::new(x, ground.height_at(x, z), z);
            if place.y > config::TIDE_AMPLITUDE && slope(ground, place).length() < config::MAX_SLOPE
            {
                self.spawn_pickup(Loot::Resource { kind, amount }, place);
            }
        }
    }
}
