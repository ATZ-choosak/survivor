use std::num::NonZeroUsize;
use std::thread;

use fastnoise_lite::{FastNoiseLite, FractalType, NoiseType};

use crate::{
    config::{ConfigError, NoiseLayer, WorldConfig},
    rivers::{self, Carved, River},
};

/// Terrain heights on a square grid, the single source of truth for the terrain shape.
#[derive(Debug, Clone)]
pub struct Heightmap {
    config: WorldConfig,
    /// Row-major: `heights[iz * side + ix]`.
    heights: Vec<f32>,
    rivers: Vec<River>,
    /// Height of the river water over each sample; negative infinity where there is none.
    water: Vec<f32>,
}

impl Heightmap {
    /// Generates the island using all available cores.
    pub fn generate(config: &WorldConfig) -> Result<Self, ConfigError> {
        let threads = thread::available_parallelism().unwrap_or(NonZeroUsize::MIN);
        Self::generate_with_threads(config, threads)
    }

    /// Generates with a chosen thread count. The result does not depend on it.
    pub fn generate_with_threads(
        config: &WorldConfig,
        threads: NonZeroUsize,
    ) -> Result<Self, ConfigError> {
        config.validate()?;
        let side = config.samples_per_side();
        let mut heights = vec![0.0; side * side];
        let shape = IslandShape::new(config);
        let rows_per_band = side.div_ceil(threads.get().min(side));

        thread::scope(|scope| {
            for (band, rows) in heights.chunks_mut(rows_per_band * side).enumerate() {
                let shape = &shape;
                scope.spawn(move || {
                    let first_row = band * rows_per_band;
                    for (offset, row) in rows.chunks_exact_mut(side).enumerate() {
                        let z = world_coord(config, first_row + offset);
                        for (ix, height) in row.iter_mut().enumerate() {
                            *height = shape.height(world_coord(config, ix), z);
                        }
                    }
                });
            }
        });

        let Carved { rivers, water } = rivers::carve(config, &mut heights);
        Ok(Self {
            config: config.clone(),
            heights,
            rivers,
            water,
        })
    }

    /// A map with hand-made heights, for tests of code that reads them.
    #[cfg(test)]
    pub(crate) fn from_fn(config: WorldConfig, height: impl Fn(f32, f32) -> f32) -> Self {
        let side = config.samples_per_side();
        let heights = (0..side * side)
            .map(|i| {
                height(
                    world_coord(&config, i % side),
                    world_coord(&config, i / side),
                )
            })
            .collect();
        Self {
            config,
            heights,
            rivers: Vec::new(),
            water: vec![f32::NEG_INFINITY; side * side],
        }
    }

    /// The rivers, each from its spring down to the sea or to the river it joins.
    pub fn rivers(&self) -> &[River] {
        &self.rivers
    }

    /// Height of the river surface over every sample, laid out like [`Self::samples`]. Negative
    /// infinity where there is none; also given a little way under the banks.
    pub fn river_levels(&self) -> &[f32] {
        &self.water
    }

    /// Height of the river surface at a world position, or `None` on land and in the sea. The
    /// sea itself is not a river: it is wherever the ground is below its level.
    pub fn river_at(&self, x: f32, z: f32) -> Option<f32> {
        let (ix, fx) = self.cell_coord(x);
        let (iz, fz) = self.cell_coord(z);
        let at = iz * self.samples_per_side() + ix;
        let near = usize::from(fx > 0.5) + usize::from(fz > 0.5) * self.samples_per_side();
        let level = self.water[at + near];
        (level > self.height_at(x, z)).then_some(level)
    }

    pub fn config(&self) -> &WorldConfig {
        &self.config
    }

    pub fn samples_per_side(&self) -> usize {
        self.config.samples_per_side()
    }

    /// All samples, row-major with rows along `z`: `samples()[iz * side + ix]`. This is the
    /// layout of an `R32Float` texture with `u` along `x` and `v` along `z`.
    pub fn samples(&self) -> &[f32] {
        &self.heights
    }

    /// Height of sample `(ix, iz)`.
    ///
    /// # Panics
    ///
    /// If either index is not below [`Self::samples_per_side`].
    pub fn sample(&self, ix: usize, iz: usize) -> f32 {
        let side = self.samples_per_side();
        assert!(ix < side && iz < side, "sample index out of range");
        self.heights[iz * side + ix]
    }

    /// World `x` (or `z`) coordinate of sample index `i`.
    pub fn world_coord(&self, i: usize) -> f32 {
        world_coord(&self.config, i)
    }

    /// Terrain height at a world position, on the same triangles as the LOD0 mesh.
    /// Positions outside the map are clamped to its border.
    pub fn height_at(&self, x: f32, z: f32) -> f32 {
        let (ix, fx) = self.cell_coord(x);
        let (iz, fz) = self.cell_coord(z);
        let side = self.samples_per_side();
        let at = iz * side + ix;
        let h00 = self.heights[at];
        let h_x1 = self.heights[at + 1];
        let h_z1 = self.heights[at + side];
        if fx + fz <= 1.0 {
            h00 + (h_x1 - h00) * fx + (h_z1 - h00) * fz
        } else {
            let h11 = self.heights[at + side + 1];
            h11 + (h_z1 - h11) * (1.0 - fx) + (h_x1 - h11) * (1.0 - fz)
        }
    }

    /// Unit surface normal at sample `(ix, iz)` by central difference (one-sided on the border).
    ///
    /// # Panics
    ///
    /// If either index is not below [`Self::samples_per_side`].
    pub fn sample_normal(&self, ix: usize, iz: usize) -> [f32; 3] {
        let last = self.config.cells as usize;
        let (x0, x1) = (ix.saturating_sub(1), (ix + 1).min(last));
        let (z0, z1) = (iz.saturating_sub(1), (iz + 1).min(last));
        let spacing = self.config.spacing;
        normal_from_slopes(
            (self.sample(x1, iz) - self.sample(x0, iz)) / ((x1 - x0) as f32 * spacing),
            (self.sample(ix, z1) - self.sample(ix, z0)) / ((z1 - z0) as f32 * spacing),
        )
    }

    /// Unit surface normal at a world position by central difference over one sample spacing.
    /// Equals [`Self::sample_normal`] on samples.
    pub fn normal_at(&self, x: f32, z: f32) -> [f32; 3] {
        let half = self.config.half_size();
        let step = self.config.spacing;
        let x = x.max(-half).min(half);
        let z = z.max(-half).min(half);
        let (x0, x1) = ((x - step).max(-half), (x + step).min(half));
        let (z0, z1) = ((z - step).max(-half), (z + step).min(half));
        normal_from_slopes(
            (self.height_at(x1, z) - self.height_at(x0, z)) / (x1 - x0),
            (self.height_at(x, z1) - self.height_at(x, z0)) / (z1 - z0),
        )
    }

    /// World `(x, z)` of the centre of chunk `(cx, cz)`.
    pub fn chunk_center(&self, cx: u32, cz: u32) -> [f32; 2] {
        let half_chunk = self.config.chunk_cells as usize / 2;
        let cells = self.config.chunk_cells as usize;
        [
            self.world_coord(cx as usize * cells + half_chunk),
            self.world_coord(cz as usize * cells + half_chunk),
        ]
    }

    /// Full-resolution heights of one chunk as `heights[x][z]`, the order taken by
    /// a parry3d heightfield. Pair it with a scale of the chunk side length in `x`
    /// and `z` (1 in `y`), placed at [`Self::chunk_center`] with `y = 0`.
    ///
    /// # Panics
    ///
    /// If the chunk is out of range.
    pub fn chunk_heights_xz(&self, cx: u32, cz: u32) -> Vec<Vec<f32>> {
        let chunks = self.config.chunks_per_side();
        assert!(cx < chunks && cz < chunks, "chunk out of range");
        let cells = self.config.chunk_cells as usize;
        let (x0, z0) = (cx as usize * cells, cz as usize * cells);
        (x0..=x0 + cells)
            .map(|ix| (z0..=z0 + cells).map(|iz| self.sample(ix, iz)).collect())
            .collect()
    }

    /// Cell index and fraction within it for a world coordinate, clamped to the map.
    fn cell_coord(&self, v: f32) -> (usize, f32) {
        let cells = self.config.cells;
        // `max` then `min` also maps NaN to the low border.
        let grid = ((v + self.config.half_size()) / self.config.spacing)
            .max(0.0)
            .min(cells as f32);
        let cell = (grid as usize).min(cells as usize - 1);
        (cell, grid - cell as f32)
    }
}

fn world_coord(config: &WorldConfig, i: usize) -> f32 {
    i as f32 * config.spacing - config.half_size()
}

fn normal_from_slopes(dx: f32, dz: f32) -> [f32; 3] {
    let inv = 1.0 / (dx * dx + 1.0 + dz * dz).sqrt();
    [-dx * inv, inv, -dz * inv]
}

fn smoothstep(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Noise generators plus the formula combining them into a height.
struct IslandShape<'a> {
    config: &'a WorldConfig,
    hills: Noise,
    mountains: Ridges,
    warp_x: Noise,
    warp_z: Noise,
}

/// A noise generator read at a seeded offset. Gradient noise is zero at the origin for every
/// seed, so without the offset all islands would share the same feature in their centre.
struct Noise {
    generator: FastNoiseLite,
    offset: [f32; 2],
}

impl Noise {
    fn get(&self, x: f32, z: f32) -> f32 {
        self.generator
            .get_noise_2d(x + self.offset[0], z + self.offset[1])
    }
}

/// Fractal ridged noise with rounded crests.
///
/// Plain ridged noise folds at zero, which makes knife-edge crests. No sampling grid can follow
/// those, so they turn into sawteeth on screen and get worse at every coarser LOD.
struct Ridges {
    octaves: Vec<RidgeOctave>,
    offset: [f32; 2],
}

struct RidgeOctave {
    generator: FastNoiseLite,
    amplitude: f32,
    /// Noise value below which the fold is rounded off.
    rounding: f32,
}

impl Ridges {
    fn new(config: &WorldConfig) -> Self {
        let layer = config.mountains;
        let hash = layer_hash(config.seed, 1);
        let seed = noise_seed(hash, layer.octaves);
        let total: f32 = (0..layer.octaves).map(|i| layer.gain.powi(i.into())).sum();
        let octaves = (0..layer.octaves)
            .map(|i| {
                let frequency = layer.frequency * layer.lacunarity.powi(i.into());
                let mut generator = FastNoiseLite::with_seed(seed + i32::from(i));
                generator.set_noise_type(Some(NoiseType::OpenSimplex2));
                generator.set_frequency(Some(frequency));
                RidgeOctave {
                    generator,
                    amplitude: layer.gain.powi(i.into()) / total,
                    // Noise climbs by roughly 3 per wavelength where it crosses zero.
                    rounding: 3.0 * frequency * config.crest_radius,
                }
            })
            .collect();
        Self {
            octaves,
            offset: noise_offset(hash),
        }
    }

    /// Close to 1 on crests, falling below 0 between them.
    fn get(&self, x: f32, z: f32) -> f32 {
        let (x, z) = (x + self.offset[0], z + self.offset[1]);
        self.octaves
            .iter()
            .map(|octave| {
                let fold = octave.generator.get_noise_2d(x, z);
                let rounded = (fold * fold + octave.rounding * octave.rounding).sqrt();
                octave.amplitude * (1.0 - rounded)
            })
            .sum()
    }
}

impl<'a> IslandShape<'a> {
    fn new(config: &'a WorldConfig) -> Self {
        let noise = |index, layer| make_noise(config.seed, index, layer);
        Self {
            config,
            hills: noise(0, config.hills),
            mountains: Ridges::new(config),
            warp_x: noise(2, config.warp),
            warp_z: noise(3, config.warp),
        }
    }

    fn height(&self, x: f32, z: f32) -> f32 {
        let c = self.config;
        let half = c.half_size();

        // Island mask: distance inland from a radial coastline bent by domain warp.
        let wx = x + self.warp_x.get(x, z) * c.warp_amplitude;
        let wz = z + self.warp_z.get(x, z) * c.warp_amplitude;
        let inland = c.shore_radius * half - (wx * wx + wz * wz).sqrt();

        let height = if inland > 0.0 {
            let hill = 0.5 + 0.5 * self.hills.get(x, z);
            let ridge = self.mountains.get(x, z).clamp(0.0, 1.0);
            let hill_weight = smoothstep(0.0, c.hill_inland_width, inland);
            // Rises late, which leaves a wide belt of low land around the mountains.
            let rise = smoothstep(0.0, c.mountain_inland_width, inland);
            let mountain_weight = rise * rise;
            inland * c.beach_slope
                + hill_weight * c.hill_height * hill
                + mountain_weight * c.mountain_height * (0.45 + 0.55 * ridge * ridge)
        } else {
            // Starts at twice the beach slope and levels off towards the seabed.
            let u = -inland * c.beach_slope * 2.0 / c.seabed_depth;
            -c.seabed_depth * u / (1.0 + u * u).sqrt()
        };

        // Forces every border sample to the seabed whatever the noise did.
        let edge = x.abs().max(z.abs()) / half;
        let fade = smoothstep(c.edge_fade_start, c.edge_fade_end, edge);
        height * (1.0 - fade) - c.seabed_depth * fade
    }
}

fn make_noise(seed: u32, index: u32, layer: NoiseLayer) -> Noise {
    let hash = layer_hash(seed, index);
    let mut noise = FastNoiseLite::with_seed(noise_seed(hash, layer.octaves));
    noise.set_noise_type(Some(NoiseType::OpenSimplex2));
    noise.set_frequency(Some(layer.frequency));
    noise.set_fractal_type(Some(FractalType::FBm));
    noise.set_fractal_octaves(Some(i32::from(layer.octaves)));
    noise.set_fractal_lacunarity(Some(layer.lacunarity));
    noise.set_fractal_gain(Some(layer.gain));
    Noise {
        generator: noise,
        offset: noise_offset(hash),
    }
}

/// Within a few kilometres, so that `f32` coordinates stay precise.
fn noise_offset(hash: u64) -> [f32; 2] {
    let offset = |bits: u64| (bits & 0x1FFF) as f32 - 4096.0 + 0.5;
    [offset(hash >> 32), offset(hash >> 45)]
}

/// The `i32` seed of a layer. `fastnoise-lite` 1.1.1 does an unchecked `seed += 1` after every
/// octave, so the seed is capped to leave room for `octaves` increments. Seeds up to the cap,
/// which is nearly all of them, are used unchanged.
fn noise_seed(hash: u64, octaves: u8) -> i32 {
    (hash as i32).min(i32::MAX - i32::from(octaves))
}

/// SplitMix64 finaliser: decorrelates layers and neighbouring seeds.
fn layer_hash(seed: u32, index: u32) -> u64 {
    let mut v = (u64::from(seed) << 32 | u64::from(index)).wrapping_add(0x9E37_79B9_7F4A_7C15);
    v = (v ^ (v >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    v = (v ^ (v >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    v ^ (v >> 31)
}

#[cfg(test)]
mod tests {
    use super::noise_seed;

    #[test]
    fn noise_seed_is_capped_only_where_octaves_would_overflow() {
        for octaves in 1..=10u8 {
            let cap = i32::MAX - i32::from(octaves);
            for seed in [i32::MIN, -1, 0, 1, cap - 1, cap] {
                assert_eq!(noise_seed(seed as u64, octaves), seed);
            }
            for seed in [cap + 1, i32::MAX] {
                assert_eq!(noise_seed(seed as u64, octaves), cap);
            }
        }
    }
}
