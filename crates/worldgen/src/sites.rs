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
const FOREST_DISTANCE: f32 = 190.0;
const CAVE_DISTANCE: f32 = 430.0;
const RUINS_DISTANCE: f32 = 520.0;
/// Between two of the places that are only there to be explored, and from the sites.
const PLACE_SEPARATION: f32 = 105.0;
const PLACE_RADIUS: f32 = 6.0;
/// Villages need more room, and lie far from the beach and from each other.
const VILLAGE_RADIUS: f32 = 9.0;
const VILLAGE_SPAWN_DISTANCE: f32 = 230.0;
const VILLAGE_SEPARATION: f32 = 350.0;
const VILLAGE_CLEARANCE: f32 = 80.0;
const VILLAGE_HEIGHTS: std::ops::Range<f32> = 5.0..70.0;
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
    /// Around the mean water line, a long walk along the coast: dry at low tide and flooded at
    /// high tide.
    pub cave: [f32; 3],
    /// The temple ruins, in the hills.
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
                && self.is_arena(at, 5.0)
                && self.normal_at(at[0], at[2])[1] > 0.97;
            // The lowest place is the nearest to the water.
            fits.then_some(at[1])
        })?;
        let ruins = self.best_site(&reachable, |at| {
            let fits = (12.0..60.0).contains(&at[1])
                && apart(at, spawn)
                && self.is_arena(at, ARENA_RADIUS);
            fits.then(|| (distance(at, spawn) - RUINS_DISTANCE).abs())
        })?;
        let cave = self.best_site(&reachable, |at| {
            let fits = (-0.5..=0.2).contains(&(at[1] - SEA_LEVEL))
                && apart(at, spawn)
                && apart(at, ruins)
                && self.is_arena(at, ARENA_RADIUS);
            fits.then(|| (distance(at, spawn) - CAVE_DISTANCE).abs())
        })?;
        let forest = self.best_site(&reachable, |at| {
            let fits = at[1] > high_water + 1.0
                && apart(at, spawn)
                && apart(at, ruins)
                && apart(at, cave)
                && self.is_arena(at, ARENA_RADIUS);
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

    /// Up to `count` places with room for something to explore, spread over the whole island and
    /// all within reach of the spawn point. The nearest to it come first.
    ///
    /// Scans the whole map, so call it at load time only.
    pub fn find_places(&self, sites: &Sites, count: usize) -> Vec<[f32; 3]> {
        let side = self.samples_per_side();
        let reachable = self.reachable_from(sites.spawn);
        let high_water = SEA_LEVEL + self.config().high_tide;
        let mut candidates: Vec<(u32, usize)> = (0..side)
            .step_by(STRIDE)
            .flat_map(|iz| (0..side).step_by(STRIDE).map(move |ix| iz * side + ix))
            .filter(|&i| reachable[i] && self.samples()[i] > high_water + 1.0)
            .map(|i| (scrambled(self.config().seed, i as u32), i))
            .collect();
        candidates.sort_unstable();
        let mut places: Vec<[f32; 3]> = Vec::with_capacity(count);
        let taken = [
            sites.spawn,
            sites.ship,
            sites.forest,
            sites.cave,
            sites.ruins,
        ];
        for (_, i) in candidates {
            if places.len() >= count {
                break;
            }
            let at = [
                self.world_coord(i % side),
                self.samples()[i],
                self.world_coord(i / side),
            ];
            let apart =
                (places.iter().chain(&taken)).all(|&other| distance(at, other) >= PLACE_SEPARATION);
            if apart && self.is_arena(at, PLACE_RADIUS) {
                places.push(at);
            }
        }
        places.sort_by(|&a, &b| distance(a, sites.spawn).total_cmp(&distance(b, sites.spawn)));
        places
    }

    /// The highest place that can be reached on foot and has room around it.
    ///
    /// Scans the whole map, so call it at load time only.
    pub fn find_summit(&self, sites: &Sites) -> Option<[f32; 3]> {
        let reachable = self.reachable_from(sites.spawn);
        self.best_site(&reachable, |at| {
            self.is_arena(at, PLACE_RADIUS).then_some(-at[1])
        })
    }

    /// Up to `count` places for villages, away from the sites and from `places`.
    ///
    /// Scans the whole map, so call it at load time only.
    pub fn find_villages(&self, sites: &Sites, places: &[[f32; 3]], count: usize) -> Vec<[f32; 3]> {
        let side = self.samples_per_side();
        let reachable = self.reachable_from(sites.spawn);
        let taken = [
            sites.spawn,
            sites.ship,
            sites.forest,
            sites.cave,
            sites.ruins,
        ];
        let mut candidates: Vec<(u32, usize)> = (0..side)
            .step_by(STRIDE)
            .flat_map(|iz| (0..side).step_by(STRIDE).map(move |ix| iz * side + ix))
            .filter(|&i| reachable[i] && VILLAGE_HEIGHTS.contains(&self.samples()[i]))
            .map(|i| (scrambled(self.config().seed ^ 0x5EED, i as u32), i))
            .collect();
        candidates.sort_unstable();
        let mut villages: Vec<[f32; 3]> = Vec::with_capacity(count);
        for (_, i) in candidates {
            if villages.len() >= count {
                break;
            }
            let at = [
                self.world_coord(i % side),
                self.samples()[i],
                self.world_coord(i / side),
            ];
            let fits = distance(at, sites.spawn) >= VILLAGE_SPAWN_DISTANCE
                && (villages.iter()).all(|&other| distance(at, other) >= VILLAGE_SEPARATION)
                && (places.iter().chain(&taken))
                    .all(|&other| distance(at, other) >= VILLAGE_CLEARANCE)
                && self.is_arena(at, VILLAGE_RADIUS);
            if fits {
                villages.push(at);
            }
        }
        villages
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
    fn is_arena(&self, [x, y, z]: [f32; 3], radius: f32) -> bool {
        (0..16).all(|i| {
            let (sin, cos) = (i as f32 * std::f32::consts::TAU / 16.0).sin_cos();
            [0.5, 1.0].into_iter().all(|part| {
                let r = radius * part;
                let (x, z) = (x + cos * r, z + sin * r);
                (self.height_at(x, z) - y).abs() <= ARENA_RELIEF * part
                    && self.normal_at(x, z)[1] >= min_normal_y(MAX_ROUTE_SLOPE)
                    && self.height_at(x, z) > SEA_LEVEL - MAX_ROUTE_DEPTH
                    && self.river_at(x, z).is_none()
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

/// Puts places in an order that has nothing to do with where they are.
fn scrambled(seed: u32, i: u32) -> u32 {
    let mut v = seed.wrapping_mul(0x9E37_79B9) ^ i;
    v = (v ^ (v >> 16)).wrapping_mul(0x45D9_F3B3);
    v = (v ^ (v >> 15)).wrapping_mul(0x2C1B_3C6D);
    v ^ (v >> 16)
}

/// The `y` of a unit normal on ground with this rise over run.
fn min_normal_y(slope: f32) -> f32 {
    1.0 / (1.0 + slope * slope).sqrt()
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}
