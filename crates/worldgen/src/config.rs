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

/// Everything that determines the generated world. Lengths are in metres.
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
    /// How far the domain warp can push the coastline.
    pub warp_amplitude: f32,
    /// Chebyshev distance from the centre (fraction of half size) where the fade to seabed
    /// starts and ends. `edge_fade_end` must be below 1 so that the border is pure seabed.
    pub edge_fade_start: f32,
    pub edge_fade_end: f32,

    pub hills: NoiseLayer,
    pub mountains: NoiseLayer,
    pub warp: NoiseLayer,
}

impl Default for WorldConfig {
    fn default() -> Self {
        Self {
            seed: 1,
            cells: 1024,
            spacing: 1.0,
            chunk_cells: 64,
            seabed_depth: 24.0,
            shore_radius: 0.68,
            beach_slope: 0.05,
            hill_inland_width: 160.0,
            mountain_inland_width: 300.0,
            hill_height: 12.0,
            mountain_height: 100.0,
            warp_amplitude: 110.0,
            edge_fade_start: 0.84,
            edge_fade_end: 0.97,
            hills: NoiseLayer::new(170.0, 5),
            mountains: NoiseLayer {
                gain: 0.4,
                ..NoiseLayer::new(420.0, 4)
            },
            warp: NoiseLayer::new(330.0, 4),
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

    pub fn validate(&self) -> Result<(), ConfigError> {
        let fail = |message| Err(ConfigError(message));
        if !(8..=240).contains(&self.chunk_cells) || !self.chunk_cells.is_multiple_of(8) {
            // 240 keeps (n + 1)^2 grid vertices plus 4n skirt vertices within u16.
            return fail("chunk_cells must be a multiple of 8 in 8..=240");
        }
        if self.cells == 0 || self.cells > 8192 || !self.cells.is_multiple_of(self.chunk_cells) {
            return fail("cells must be a positive multiple of chunk_cells, at most 8192");
        }
        let positive = [
            self.spacing,
            self.seabed_depth,
            self.shore_radius,
            self.beach_slope,
            self.hill_inland_width,
            self.mountain_inland_width,
        ];
        if !positive.iter().all(|v| v.is_finite() && *v > 0.0) {
            return fail("sizes, depths, slopes and widths must be finite and positive");
        }
        let non_negative = [self.hill_height, self.mountain_height, self.warp_amplitude];
        if !non_negative.iter().all(|v| v.is_finite() && *v >= 0.0) {
            return fail("heights and warp_amplitude must be finite and not negative");
        }
        if !(0.0 <= self.edge_fade_start
            && self.edge_fade_start < self.edge_fade_end
            && self.edge_fade_end < 1.0)
        {
            return fail("edge fade must satisfy 0 <= start < end < 1");
        }
        for layer in [self.hills, self.mountains, self.warp] {
            let values = [layer.frequency, layer.lacunarity, layer.gain];
            if layer.octaves == 0 || !values.iter().all(|v| v.is_finite() && *v > 0.0) {
                return fail("noise layers need octaves and finite positive parameters");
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
