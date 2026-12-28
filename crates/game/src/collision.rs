//! Answers the collision questions of the simulation from the terrain.

use sim::{Depths, GameState, Ground};
use worldgen::Heightmap;

pub struct Terrain<'a>(pub &'a Heightmap);

impl Ground for Terrain<'_> {
    fn height_at(&self, x: f32, z: f32) -> f32 {
        self.0.height_at(x, z)
    }

    fn river_at(&self, x: f32, z: f32) -> Option<f32> {
        self.0.river_at(x, z)
    }
}

/// Height of the ground on the island and in its lairs.
pub fn height(map: &Heightmap, state: &GameState, x: f32, z: f32) -> f32 {
    Depths::new(&Terrain(map), &state.lairs).height_at(x, z)
}
