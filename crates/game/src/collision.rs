//! Answers the collision questions of the simulation from the terrain.

use sim::Ground;
use worldgen::Heightmap;

pub struct Terrain<'a>(pub &'a Heightmap);

impl Ground for Terrain<'_> {
    fn height_at(&self, x: f32, z: f32) -> f32 {
        self.0.height_at(x, z)
    }
}
