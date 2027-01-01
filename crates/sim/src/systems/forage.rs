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

    /// Throws what was in the ship over the beach. Call it once for a new game.
    pub fn scatter_wreckage(&mut self, ground: &impl Ground) {
        let things = (config::WRECKAGE.iter()).flat_map(|&(loot, count)| vec![loot; count]);
        let all: usize = config::WRECKAGE.iter().map(|(_, count)| count).sum();
        let (near, far) = config::WRECKAGE_DISTANCE;
        let ship = self.shipyard.position;
        // Draws nothing from the random numbers of the game, so the rest of it stays the same.
        let first = self.world_seed as f32 * 0.37 % TAU;
        let mut tries = 0;
        for (index, loot) in things.enumerate() {
            let distance = near + (far - near) * (index as f32 / all as f32).sqrt();
            // Much of the circle is sea.
            for _ in 0..24 {
                tries += 1;
                let (sin, cos) = (first + tries as f32 * 2.4).sin_cos();
                let (x, z) = (ship.x + cos * distance, ship.z + sin * distance);
                let place = Vec3::new(x, ground.height_at(x, z), z);
                if lies(ground, place) {
                    self.spawn_pickup(loot, place);
                    break;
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
        lies(ground, place).then_some(place)
    }
}

/// Whether things stay where they are at `place`, whatever the tide does.
fn lies(ground: &impl Ground, place: Vec3) -> bool {
    place.y > config::TIDE_AMPLITUDE && slope(ground, place).length() < config::MAX_SLOPE
}
