use crate::config::SEA_LEVEL;
use crate::heightmap::Heightmap;

/// Steepest ground, as rise over run, that a route between sites may cross. Stricter than the
/// climbing limit of the game rules, which leaves room for walking it at an angle.
const MAX_ROUTE_SLOPE: f32 = 0.8;
/// Routes and the cave may cross water this shallow. Must stay above the wading limit of the game.
const MAX_ROUTE_DEPTH: f32 = 0.9;
/// Only every this many samples is considered as the middle of a site.
const STRIDE: usize = 4;
/// Sites with a fight need this much room around them, in metres.
const ARENA_RADIUS: f32 = 10.0;
/// Largest height difference between the middle of an arena and its edge.
const ARENA_RELIEF: f32 = 3.5;
const MIN_SEPARATION: f32 = 100.0;
const FOREST_DISTANCE: f32 = 170.0;
const SHIP_DISTANCE: std::ops::RangeInclusive<f32> = 10.0..=30.0;

/// Where the places of the game lie. All can be reached on foot from `spawn`; `y` is the terrain
/// height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sites {
    pub spawn: [f32; 3],
    /// The ship under repair: just above high tide, a short walk from the spawn point.
    pub ship: [f32; 3],
    /// The wreck, a moderate walk inland or along the coast.
    pub forest: [f32; 3],
    /// Around the mean water line on the far side: dry at low tide and flooded at high tide.
    pub cave: [f32; 3],
    /// The temple ruins, as near to the middle of the island as there is room.
    pub ruins: [f32; 3],
}

impl Heightmap {
    /// Places every site, the same way each time. `None` if this terrain has no room for one of
    /// them. Scans the whole map, so call it at load time only.
    pub fn find_sites(&self) -> Option<Sites> {
        let spawn = self.find_spawn_point()?;
        let reachable = self.reachable_from(spawn);
        let high_water = SEA_LEVEL + self.config().high_tide;
        let apart = |at: [f32; 3], from: [f32; 3]| distance(at, from) >= MIN_SEPARATION;

        let ship = self.best_site(&reachable, |at| {
            let fits = SHIP_DISTANCE.contains(&distance(at, spawn))
                && at[1] >= high_water
                && self.normal_at(at[0], at[2])[1] > 0.97;
            // The lowest place is the nearest to the water.
            fits.then_some(at[1])
        })?;
        let ruins = self.best_site(&reachable, |at| {
            let fits = at[1] > high_water && apart(at, spawn) && self.is_arena(at);
            fits.then(|| at[0].hypot(at[2]))
        })?;
        let cave = self.best_site(&reachable, |at| {
            let fits = (-0.5..=0.2).contains(&(at[1] - SEA_LEVEL))
                && apart(at, spawn)
                && apart(at, ruins)
                && self.is_arena(at);
            fits.then(|| -distance(at, spawn))
        })?;
        let forest = self.best_site(&reachable, |at| {
            let fits = at[1] > high_water + 1.0
                && apart(at, spawn)
                && apart(at, ruins)
                && apart(at, cave)
                && self.is_arena(at);
            fits.then(|| (distance(at, spawn) - FOREST_DISTANCE).abs())
        })?;
        Some(Sites {
            spawn,
            ship,
            forest,
            cave,
            ruins,
        })
    }

    /// The reachable place with the lowest score; the first one wins a tie.
    fn best_site(
        &self,
        reachable: &[bool],
        score: impl Fn([f32; 3]) -> Option<f32>,
    ) -> Option<[f32; 3]> {
        let side = self.samples_per_side();
        let mut best: Option<(f32, [f32; 3])> = None;
        for iz in (0..side).step_by(STRIDE) {
            for ix in (0..side).step_by(STRIDE) {
                if !reachable[iz * side + ix] {
                    continue;
                }
                let at = [
                    self.world_coord(ix),
                    self.sample(ix, iz),
                    self.world_coord(iz),
                ];
                if let Some(score) = score(at)
                    && best.is_none_or(|(lowest, _)| score < lowest)
                {
                    best = Some((score, at));
                }
            }
        }
        best.map(|(_, at)| at)
    }

    /// Whether there is level, walkable room all around.
    fn is_arena(&self, [x, y, z]: [f32; 3]) -> bool {
        (0..16).all(|i| {
            let (sin, cos) = (i as f32 * std::f32::consts::TAU / 16.0).sin_cos();
            [0.5, 1.0].into_iter().all(|part| {
                let r = ARENA_RADIUS * part;
                let (x, z) = (x + cos * r, z + sin * r);
                (self.height_at(x, z) - y).abs() <= ARENA_RELIEF * part
                    && self.normal_at(x, z)[1] >= min_normal_y(MAX_ROUTE_SLOPE)
                    && self.height_at(x, z) > SEA_LEVEL - MAX_ROUTE_DEPTH
            })
        })
    }

    /// Mask of the samples connected to `start` by ground that is neither steep nor deep.
    fn reachable_from(&self, start: [f32; 3]) -> Vec<bool> {
        let side = self.samples_per_side();
        let index = |v: f32| ((v + self.config().half_size()) / self.config().spacing) as usize;
        let steepest = min_normal_y(MAX_ROUTE_SLOPE);
        let walkable = |ix: usize, iz: usize| {
            self.sample(ix, iz) > SEA_LEVEL - MAX_ROUTE_DEPTH
                && self.sample_normal(ix, iz)[1] >= steepest
        };
        let mut reached = vec![false; side * side];
        let first = (index(start[0]), index(start[2]));
        reached[first.1 * side + first.0] = true;
        let mut stack = vec![first];
        while let Some((ix, iz)) = stack.pop() {
            let neighbours = [
                (ix.wrapping_sub(1), iz),
                (ix + 1, iz),
                (ix, iz.wrapping_sub(1)),
                (ix, iz + 1),
            ];
            for (nx, nz) in neighbours {
                if nx < side && nz < side && !reached[nz * side + nx] && walkable(nx, nz) {
                    reached[nz * side + nx] = true;
                    stack.push((nx, nz));
                }
            }
        }
        reached
    }
}

/// The `y` of a unit normal on ground with this rise over run.
fn min_normal_y(slope: f32) -> f32 {
    1.0 / (1.0 + slope * slope).sqrt()
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}
