// Every test binary compiles this module and uses only part of it.
#![allow(dead_code)]

use std::sync::OnceLock;

use worldgen::{Heightmap, WorldConfig};

pub const SEEDS: [u32; 6] = [0, 1, 2, 3, 42, u32::MAX];

/// Full-size islands for every seed in [`SEEDS`], generated once per test binary.
pub fn maps() -> &'static [Heightmap] {
    static MAPS: OnceLock<Vec<Heightmap>> = OnceLock::new();
    MAPS.get_or_init(|| {
        SEEDS
            .iter()
            .map(|&seed| Heightmap::generate(&WorldConfig::with_seed(seed)).unwrap())
            .collect()
    })
}

/// Small maps with other chunk sizes and spacings: the widest chunks that fit `u16` indices,
/// and half-metre spacing.
pub fn small_maps() -> &'static [Heightmap] {
    static MAPS: OnceLock<Vec<Heightmap>> = OnceLock::new();
    MAPS.get_or_init(|| {
        let layouts = [(480, 240, 1.0), (512, 64, 0.5)];
        layouts
            .into_iter()
            .flat_map(|(cells, chunk_cells, spacing)| {
                [1, 42, u32::MAX].map(|seed| {
                    let config = WorldConfig {
                        cells,
                        chunk_cells,
                        spacing,
                        ..WorldConfig::with_seed(seed)
                    };
                    Heightmap::generate(&config).unwrap()
                })
            })
            .collect()
    })
}
