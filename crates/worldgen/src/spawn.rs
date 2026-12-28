use crate::config::SEA_LEVEL;
use crate::heightmap::Heightmap;

/// Allowed spawn height above sea level.
const MIN_HEIGHT: f32 = 1.0;
const MAX_HEIGHT: f32 = 6.0;
/// Minimum `normal.y`: at most about 10 degrees of slope.
const MIN_NORMAL_Y: f32 = 0.985;
/// Water must lie within this many metres along one of the eight compass directions.
const MAX_COAST_DISTANCE: f32 = 64.0;

impl Heightmap {
    /// A deterministic start position on the main landmass: dry, gently sloped and near the
    /// coast. The returned `y` is the terrain height. Which side of the island is picked
    /// depends on the seed. `None` if no sample qualifies.
    ///
    /// Scans the whole map, so call it at load time only.
    pub fn find_spawn_point(&self) -> Option<[f32; 3]> {
        let side = self.samples_per_side();
        let land = self.largest_landmass();
        let half = self.config().half_size();
        // A point on the map border; the qualifying sample nearest to it wins.
        let along = half * 0.5;
        let target = match self.config().seed % 4 {
            0 => [along, half],
            1 => [half, -along],
            2 => [-along, -half],
            _ => [-half, along],
        };

        let mut best: Option<(f32, [f32; 3])> = None;
        for iz in (0..side).step_by(2) {
            for ix in (0..side).step_by(2) {
                let height = self.samples()[iz * side + ix];
                if !land[iz * side + ix] || !(MIN_HEIGHT..=MAX_HEIGHT).contains(&height) {
                    continue;
                }
                let (x, z) = (self.world_coord(ix), self.world_coord(iz));
                let distance = (x - target[0]).powi(2) + (z - target[1]).powi(2);
                if best.is_some_and(|(d, _)| d <= distance) {
                    continue;
                }
                if self.is_gentle_around(x, z) && self.is_near_water(x, z) {
                    best = Some((distance, [x, height, z]));
                }
            }
        }
        best.map(|(_, position)| position)
    }

    fn is_gentle_around(&self, x: f32, z: f32) -> bool {
        let offsets = [-2.0, 0.0, 2.0];
        offsets.iter().all(|&dz| {
            offsets.iter().all(|&dx| {
                self.height_at(x + dx, z + dz) > SEA_LEVEL
                    && self.normal_at(x + dx, z + dz)[1] >= MIN_NORMAL_Y
            })
        })
    }

    fn is_near_water(&self, x: f32, z: f32) -> bool {
        const DIAGONAL: f32 = std::f32::consts::FRAC_1_SQRT_2;
        const DIRECTIONS: [[f32; 2]; 8] = [
            [1.0, 0.0],
            [-1.0, 0.0],
            [0.0, 1.0],
            [0.0, -1.0],
            [DIAGONAL, DIAGONAL],
            [DIAGONAL, -DIAGONAL],
            [-DIAGONAL, DIAGONAL],
            [-DIAGONAL, -DIAGONAL],
        ];
        DIRECTIONS.iter().any(|[dx, dz]| {
            (1..=8).any(|k| {
                let r = MAX_COAST_DISTANCE * k as f32 / 8.0;
                self.height_at(x + dx * r, z + dz * r) < SEA_LEVEL
            })
        })
    }

    /// Mask of the samples in the largest 4-connected region above sea level.
    fn largest_landmass(&self) -> Vec<bool> {
        let side = self.samples_per_side();
        let heights = self.samples();
        let mut label = vec![0u32; heights.len()];
        let mut stack = Vec::new();
        let (mut next, mut best, mut best_size) = (0u32, 0u32, 0usize);

        for start in 0..heights.len() {
            if label[start] != 0 || heights[start] <= SEA_LEVEL {
                continue;
            }
            next += 1;
            label[start] = next;
            stack.push(start);
            let mut size = 0;
            while let Some(at) = stack.pop() {
                size += 1;
                let (ix, iz) = (at % side, at / side);
                let neighbours = [
                    (ix > 0).then(|| at - 1),
                    (ix + 1 < side).then(|| at + 1),
                    (iz > 0).then(|| at - side),
                    (iz + 1 < side).then(|| at + side),
                ];
                for n in neighbours.into_iter().flatten() {
                    if label[n] == 0 && heights[n] > SEA_LEVEL {
                        label[n] = next;
                        stack.push(n);
                    }
                }
            }
            if size > best_size {
                (best, best_size) = (next, size);
            }
        }

        label.iter().map(|&l| best != 0 && l == best).collect()
    }
}
