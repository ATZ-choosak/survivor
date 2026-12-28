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
