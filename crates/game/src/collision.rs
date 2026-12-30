//! Answers the collision questions of the simulation from the terrain.

use glam::Vec2;
use sim::{Depths, GameState, Ground};
use worldgen::{Heightmap, RiverPoint};

pub struct Terrain<'a>(pub &'a Heightmap);

/// How fast a river runs where it is level, and at most, in metres per second.
const RUN: f32 = 0.55;
const RUSH: f32 = 2.6;

impl Ground for Terrain<'_> {
    fn height_at(&self, x: f32, z: f32) -> f32 {
        self.0.height_at(x, z)
    }

    fn river_at(&self, x: f32, z: f32) -> Option<f32> {
        self.0.river_at(x, z)
    }

    fn flow_at(&self, x: f32, z: f32) -> Vec2 {
        if self.0.river_at(x, z).is_none() {
            return Vec2::ZERO;
        }
        let at = Vec2::new(x, z);
        let away = |point: &RiverPoint| Vec2::from(point.at).distance_squared(at);
        // The stretch between two points that is nearest. A few thousand at most, once a tick for
        // whoever stands in a river.
        let nearest = (self.0.rivers().iter())
            .flat_map(|river| river.points.windows(2))
            .min_by(|a, b| away(&a[0]).total_cmp(&away(&b[0])));
        let Some([from, to]) = nearest else {
            return Vec2::ZERO;
        };
        let way = Vec2::from(to.at) - Vec2::from(from.at);
        let steep = (from.level - to.level).max(0.0) / way.length().max(0.1);
        // Slower along the banks.
        let aside = away(from).sqrt() / from.half_width.max(0.5);
        let middle = 1.0 - 0.7 * aside.min(1.0).powi(2);
        way.normalize_or_zero() * (RUN + 9.0 * steep).min(RUSH) * middle
    }
}

/// Height of the ground on the island and in its lairs.
pub fn height(map: &Heightmap, state: &GameState, x: f32, z: f32) -> f32 {
    Depths::new(&Terrain(map), &state.lairs).height_at(x, z)
}

#[cfg(test)]
mod tests {
    use super::*;
    use worldgen::WorldConfig;

    #[test]
    fn rivers_carry_downhill_and_dry_land_does_not() {
        let map = Heightmap::generate(&WorldConfig::with_seed(1)).unwrap();
        let ground = Terrain(&map);
        let mut wet = 0;
        for pair in map
            .rivers()
            .iter()
            .flat_map(|river| river.points.windows(2))
        {
            let [x, z] = pair[0].at;
            if map.river_at(x, z).is_none() {
                continue;
            }
            let flow = ground.flow_at(x, z);
            assert!(flow.length() <= RUSH + 1e-3 && flow.length() > 0.1);
            wet += 1;
            if wet > 200 {
                break;
            }
        }
        assert!(wet > 50);
        assert_eq!(ground.flow_at(5000.0, 5000.0), Vec2::ZERO);
    }
}
