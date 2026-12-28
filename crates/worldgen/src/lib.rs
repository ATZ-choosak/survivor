//! Deterministic island generation, independent of any game engine.
//!
//! The [`Heightmap`] is the only source of terrain height. World space is Y-up with sea level at
//! `y = 0` and the map centred on the origin in `x` and `z`.
//!
//! # Triangulation
//!
//! Every grid cell is split along the diagonal from `(min x, max z)` to `(max x, min z)`:
//!
//! ```text
//!   (x0,z0) +----+ (x1,z0)
//!           |   /|
//!           |  / |
//!           | /  |
//!   (x0,z1) +----+ (x1,z1)
//! ```
//!
//! This is the default split of parry3d 0.31.1 (`src/shape/heightfield3.rs`, `triangles_at`):
//! cell status is empty unless `ZIGZAG_SUBDIVISION` is set, giving the triangles
//! `(p00, p10, p01)` and `(p10, p11, p01)`, where `p10` is `(x0, z1)` and `p01` is `(x1, z0)`.
//! LOD meshes and [`Heightmap::height_at`] use the same split, so physics matches visuals.
//! This diagonal maps onto itself when `x` and `z` are swapped, but the heights do not: see
//! [`Heightmap::chunk_heights_xz`] for the axis order a parry3d heightfield expects.

/// Raise this whenever the same seed gives a different island, together with the golden test.
/// Saves hold only the seed, and refuse to load on another version.
pub const GENERATOR_VERSION: u32 = 2;

mod chunk_mesh;
mod config;
mod heightmap;
mod rivers;
mod sites;
mod spawn;

pub use chunk_mesh::{ChunkMesh, LOD_COUNT, build_chunk_mesh};
pub use config::{ConfigError, NoiseLayer, SEA_LEVEL, WorldConfig};
pub use heightmap::Heightmap;
pub use rivers::{River, RiverPoint};
pub use sites::Sites;
