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
        DayPhase::Day if state.day_night.elapsed_ticks == 0 => {
            state.scatter_resources(ground);
            state.regrow_nodes();
        }
        DayPhase::Day | DayPhase::Night => {}
    }
}

impl GameState {
    /// Brings the resources around the ship to their usual numbers. Happens every morning by
    /// itself; call it once for a new game.
    pub fn scatter_resources(&mut self, ground: &impl Ground) {
        self.grow_nodes(ground);
        for (kind, count, amount) in config::FORAGE {
            let is_kind = |loot: Loot| matches!(loot, Loot::Resource { kind: k, .. } if k == kind);
            let present = self.pickups.iter().filter(|p| is_kind(p.loot)).count();
            // What enemies dropped long ago rots away. The oldest come first.
            let mut excess = present.saturating_sub(count);
            self.pickups.retain(|pickup| {
                let rots = excess > 0 && is_kind(pickup.loot);
                excess -= usize::from(rots);
                !rots
            });
            let mut missing = count.saturating_sub(present);
            // Places in the sea or on a cliff are skipped, so allow for some misses.
            for _ in 0..missing * 8 {
                if missing == 0 {
                    break;
                }
                if let Some(place) = self.find_forage(ground) {
                    self.spawn_pickup(Loot::Resource { kind, amount }, place);
                    missing -= 1;
                }
            }
        }
    }

    /// One random place around the ship, if things can lie there.
    fn find_forage(&mut self, ground: &impl Ground) -> Option<Vec3> {
        let (sin, cos) = (random(&mut self.rng) * TAU).sin_cos();
        let range = config::FORAGE_MAX_DISTANCE - config::FORAGE_MIN_DISTANCE;
        let distance = config::FORAGE_MIN_DISTANCE + random(&mut self.rng) * range;
        let ship = self.shipyard.position;
        let (x, z) = (ship.x + cos * distance, ship.z + sin * distance);
        let place = Vec3::new(x, ground.height_at(x, z), z);
        let lies =
            place.y > config::TIDE_AMPLITUDE && slope(ground, place).length() < config::MAX_SLOPE;
        lies.then_some(place)
    }
}
