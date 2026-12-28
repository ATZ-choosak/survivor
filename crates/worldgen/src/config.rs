use std::fmt;

/// World height of the water surface.
pub const SEA_LEVEL: f32 = 0.0;

/// Parameters of one fractal noise layer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoiseLayer {
    /// Base frequency in cycles per metre.
    pub frequency: f32,
    pub octaves: u8,
    pub lacunarity: f32,
    pub gain: f32,
}

impl NoiseLayer {
    const fn new(wavelength_m: f32, octaves: u8) -> Self {
        Self {
            frequency: 1.0 / wavelength_m,
            octaves,
            lacunarity: 2.0,
            gain: 0.5,
        }
    }
}

/// Largest frequency the finest octave of a layer may reach, in cycles per metre. It keeps
/// noise coordinates well inside `i32`, which `fastnoise-lite` needs to not overflow.
const MAX_OCTAVE_FREQUENCY: f32 = 1000.0;

/// Everything that determines the generated world and its spawn point. Lengths are in metres.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldConfig {
    pub seed: u32,
    /// Grid cells per map side. There are `cells + 1` samples per side.
    pub cells: u32,
    /// Distance between neighbouring samples.
    pub spacing: f32,
    /// Grid cells per chunk side. Must divide `cells` and be a multiple of 8.
    pub chunk_cells: u32,

    /// Depth of the sea floor at the map border.
    pub seabed_depth: f32,
    /// Coast radius before warping, as a fraction of half the map size.
    pub shore_radius: f32,
    /// Rise per metre of the coastal ramp above and below the water line.
    pub beach_slope: f32,
    /// Distance inland over which hills reach full height.
    pub hill_inland_width: f32,
    /// Distance inland over which mountains reach full height.
    pub mountain_inland_width: f32,
    pub hill_height: f32,
    pub mountain_height: f32,
    /// Rounds mountain crests over about this many metres. Below a few sample spacings, crests
    /// alias into sawteeth. Larger values also lower the peaks: about 5% at 6 m, 20% at 25 m.
    pub crest_radius: f32,
    /// How far the domain warp can push the coastline.
    pub warp_amplitude: f32,
    /// Chebyshev distance from the centre (fraction of half size) where the fade to seabed
    /// starts and ends. `edge_fade_end` must be below 1 so that the border is pure seabed.
    pub edge_fade_start: f32,
    pub edge_fade_end: f32,

    pub hills: NoiseLayer,
    pub mountains: NoiseLayer,
    pub warp: NoiseLayer,

    /// Rivers from the mountains to the sea, if there is room for so many.
    pub rivers: u8,

    /// Highest water level above [`SEA_LEVEL`] that the tide reaches. It does not change the
    /// terrain, only where [`Heightmap::find_spawn_point`](crate::Heightmap::find_spawn_point)
    /// may put the player. Pass the tide amplitude of the game rules.
    pub high_tide: f32,
}

impl Default for WorldConfig {
    fn default() -> Self {
        Self {
            seed: 1,
            cells: 2048,
            spacing: 1.0,
            chunk_cells: 64,
            seabed_depth: 24.0,
            shore_radius: 0.68,
            beach_slope: 0.05,
            hill_inland_width: 160.0,
            mountain_inland_width: 620.0,
            hill_height: 15.0,
            mountain_height: 230.0,
            crest_radius: 6.0,
            warp_amplitude: 210.0,
            edge_fade_start: 0.84,
            edge_fade_end: 0.97,
            hills: NoiseLayer::new(170.0, 5),
            mountains: NoiseLayer {
                gain: 0.4,
                ..NoiseLayer::new(640.0, 5)
            },
            warp: NoiseLayer::new(620.0, 5),
            rivers: 5,
            high_tide: 1.5,
        }
    }
}

impl WorldConfig {
    /// The default island with the given seed.
    pub fn with_seed(seed: u32) -> Self {
        Self {
            seed,
            ..Self::default()
        }
    }

    pub fn samples_per_side(&self) -> usize {
        self.cells as usize + 1
    }

    pub fn chunks_per_side(&self) -> u32 {
        self.cells / self.chunk_cells
    }

    /// Half the map side length; the map spans `-half_size..=half_size` in `x` and `z`.
    pub fn half_size(&self) -> f32 {
        self.cells as f32 * self.spacing * 0.5
    }

    /// Checks every value against its practical range. NaN and infinities are outside all
    /// ranges.
    pub fn validate(&self) -> Result<(), ConfigError> {
        let fail = |message| Err(ConfigError(message));
        if !(8..=240).contains(&self.chunk_cells) || !self.chunk_cells.is_multiple_of(8) {
            // 240 keeps (n + 1)^2 grid vertices plus 4n skirt vertices within u16.
            return fail("chunk_cells must be a multiple of 8 in 8..=240");
        }
        if self.cells == 0 || self.cells > 8192 || !self.cells.is_multiple_of(self.chunk_cells) {
            return fail("cells must be a positive multiple of chunk_cells, at most 8192");
        }
        #[rustfmt::skip]
        let ranges = [
            (self.spacing, 0.1, 16.0, "spacing must be in 0.1..=16"),
            (self.seabed_depth, 1.0, 500.0, "seabed_depth must be in 1..=500"),
            (self.shore_radius, 0.05, 1.0, "shore_radius must be in 0.05..=1"),
            (self.beach_slope, 0.001, 1.0, "beach_slope must be in 0.001..=1"),
            (self.hill_inland_width, 1.0, 10_000.0, "hill_inland_width must be in 1..=10000"),
            (self.mountain_inland_width, 1.0, 10_000.0, "mountain_inland_width must be in 1..=10000"),
            (self.hill_height, 0.0, 200.0, "hill_height must be in 0..=200"),
            (self.mountain_height, 0.0, 1000.0, "mountain_height must be in 0..=1000"),
            (self.crest_radius, 0.0, 25.0, "crest_radius must be in 0..=25"),
            (self.warp_amplitude, 0.0, 1000.0, "warp_amplitude must be in 0..=1000"),
            (self.high_tide, 0.0, 10.0, "high_tide must be in 0..=10"),
        ];
        for (value, min, max, message) in ranges {
            if !(min..=max).contains(&value) {
                return fail(message);
            }
        }
        if !(0.0 <= self.edge_fade_start
            && self.edge_fade_start < self.edge_fade_end
            && self.edge_fade_end < 1.0)
        {
            return fail("edge fade must satisfy 0 <= start < end < 1");
        }
        for layer in [self.hills, self.mountains, self.warp] {
            if !(1..=10).contains(&layer.octaves) {
                return fail("noise octaves must be in 1..=10");
            }
            if !(1e-5..=1.0).contains(&layer.frequency) {
                return fail("noise frequency must be in 0.00001..=1");
            }
            if !(1.0..=4.0).contains(&layer.lacunarity) {
                return fail("noise lacunarity must be in 1..=4");
            }
            if !(0.01..=1.0).contains(&layer.gain) {
                return fail("noise gain must be in 0.01..=1");
            }
            let finest = layer.frequency * layer.lacunarity.powi(i32::from(layer.octaves) - 1);
            if finest > MAX_OCTAVE_FREQUENCY {
                return fail("the finest noise octave must not exceed 1000 cycles per metre");
            }
        }
        Ok(())
    }
}

/// A [`WorldConfig`] that cannot be generated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError(&'static str);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid world config: {}", self.0)
    }
}

impl std::error::Error for ConfigError {}
