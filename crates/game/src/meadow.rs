//! Small plants that only decorate, spread over the island at load time. Plain data, no GPU.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use sim::{HerbKind, Patch, config::PATCH_SIZE};
use worldgen::Heightmap;

use crate::{flora::Plant, models::chance};

/// One plant; also the instance format, which must match shaders/plant.wgsl and
/// shaders/plant_shadow.wgsl.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Sprout {
    pub place: Vec3,
    pub scale: f32,
    /// Cosine and sine of its direction.
    pub turn: [f32; 2],
    /// Factor on the color.
    pub tint: f32,
    /// How far it leans over, as a slope. Something that shakes swings back and forth.
    pub lean: f32,
    /// How deep it is cut, from which side as a share of a full turn, how far it has fallen as a
    /// share of half a turn, and the share of its pixels that is left out. The last one is full
    /// for the small plants, which shrink with their distance instead.
    pub state: [u16; 4],
}

/// See [`Sprout::state`].
pub const SMALL: [u16; 4] = [0, 0, 0, u16::MAX];

/// The kinds that are spread, in the order they are stored in.
pub const KINDS: [Plant; 15] = [
    Plant::Grass,
    Plant::Fern,
    Plant::BroadLeaf,
    Plant::Bush,
    Plant::Creeper,
    Plant::Pebbles,
    Plant::Reed,
    Plant::Flowers,
    Plant::Hibiscus,
    Plant::Staghorn,
    Plant::BrainCoral,
    Plant::FanCoral,
    Plant::Sponge,
    Plant::Kelp,
    Plant::Seagrass,
];
/// Side of a cell in metres.
pub const CELL: f32 = 16.0;
/// Heights between which corals and sea grass grow.
const REEF: std::ops::Range<f32> = -15.0..-2.0;
/// Plants this close to a building make room for it, because leaves hang over the edge.
pub const MARGIN: f32 = 0.35;
/// Kept free around the ship.
const SHIPYARD: f32 = 7.0;

/// Everything that grows in one square.
#[derive(Debug, Clone)]
pub struct Cell {
    pub min: Vec3,
    pub max: Vec3,
    /// The first of its plants, then the end of each kind.
    pub ends: [u32; KINDS.len() + 1],
}

#[derive(Debug, Default)]
pub struct Meadow {
    /// By cell, then by kind, and in random order within a kind, so that drawing only the first
    /// part of a range thins it out evenly.
    pub sprouts: Vec<Sprout>,
    pub cells: Vec<Cell>,
    /// Where the ship lies, which keeps its surroundings free.
    pub ship: Vec3,
}

impl Meadow {
    /// Takes many milliseconds, so call it at load time only.
    pub fn grow(map: &Heightmap, ship: Vec3) -> Self {
        let side = (2.0 * map.config().half_size() / CELL) as u32;
        // Rows of cells on every core, then behind each other.
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get() as u32);
        let band = side.div_ceil(threads) * side;
        let parts: Vec<Self> = std::thread::scope(|scope| {
            let bands: Vec<_> = (0..side * side)
                .step_by(band as usize)
                .map(|first| {
                    let cells = first..(first + band).min(side * side);
                    scope.spawn(move || Self::grow_cells(map, ship, cells))
                })
                .collect();
            (bands.into_iter())
                .map(|band| band.join().expect("plants do not panic"))
                .collect()
        });
        let mut meadow = Self {
            sprouts: Vec::with_capacity(parts.iter().map(|part| part.sprouts.len()).sum()),
            cells: Vec::new(),
            ship,
        };
        for part in parts {
            let first = meadow.sprouts.len() as u32;
            meadow.sprouts.extend_from_slice(&part.sprouts);
            (meadow.cells).extend(part.cells.into_iter().map(|cell| Cell {
                ends: cell.ends.map(|end| end + first),
                ..cell
            }));
        }
        meadow
    }

    fn grow_cells(map: &Heightmap, ship: Vec3, cells: std::ops::Range<u32>) -> Self {
        let half = map.config().half_size();
        let side = (2.0 * half / CELL) as u32;
        let steps = (CELL / PATCH_SIZE).round() as u32;
        let mut meadow = Self {
            ship,
            ..Self::default()
        };
        let mut found: [Vec<Sprout>; KINDS.len()] = Default::default();
        for cell in cells {
            let corner = Vec3::new((cell % side) as f32, 0.0, (cell / side) as f32) * CELL
                - Vec3::new(half, 0.0, half);
            let middle = corner + Vec3::new(CELL / 2.0, 0.0, CELL / 2.0);
            // Too dark for anything to grow.
            if map.height_at(middle.x, middle.z) < REEF.start - 1.0 {
                continue;
            }
            for i in 0..steps * steps {
                // Goes through the places in a scattered order.
                let i = (i * 37) % (steps * steps);
                let patch = Patch {
                    x: ((cell % side) * steps + i % steps) as i32
                        - (half / PATCH_SIZE).round() as i32,
                    z: ((cell / side) * steps + i / steps) as i32
                        - (half / PATCH_SIZE).round() as i32,
                };
                if let Some((kind, sprout)) = plant_in(map, ship, patch) {
                    found[kind].push(sprout);
                }
            }
            let first = meadow.sprouts.len() as u32;
            let mut ends = [first; KINDS.len() + 1];
            let (mut low, mut high) = (f32::MAX, f32::MIN);
            for (kind, sprouts) in found.iter_mut().enumerate() {
                for sprout in sprouts.iter() {
                    low = low.min(sprout.place.y);
                    high = high.max(sprout.place.y);
                }
                meadow.sprouts.append(sprouts);
                ends[kind + 1] = meadow.sprouts.len() as u32;
            }
            if ends[KINDS.len()] > first {
                meadow.cells.push(Cell {
                    min: corner.with_y(low - 0.5),
                    // Kelp is the tallest.
                    max: (corner + Vec3::new(CELL, 0.0, CELL)).with_y(high + 4.2),
                    ends,
                });
            }
        }
        meadow
    }
}

/// The plant that grows in a patch: its index in [`KINDS`] and how it stands.
fn plant_in(map: &Heightmap, ship: Vec3, patch: Patch) -> Option<(usize, Sprout)> {
    let steps = (CELL / PATCH_SIZE).round() as u32;
    let half = map.config().half_size();
    let side = (2.0 * half / CELL) as u32;
    let edge = (half / PATCH_SIZE).round() as i32;
    let [column, row] = [patch.x + edge, patch.z + edge].map(|i| u32::try_from(i).ok());
    let (column, row) = (column?, row?);
    if column >= side * steps || row >= side * steps {
        return None;
    }
    let cell = row / steps * side + column / steps;
    let id = (cell.wrapping_mul(steps * steps)).wrapping_add(row % steps * steps + column % steps);
    let seed = map.config().seed;
    let random = |k: u32| chance(seed.wrapping_add(k), id);
    // Never on the line between two patches, where rounding could count it to the other one.
    let within = |k: u32| random(k).clamp(0.001, 0.999);
    let x = (patch.x as f32 + within(1)) * PATCH_SIZE;
    let z = (patch.z as f32 + within(2)) * PATCH_SIZE;
    let place = Vec3::new(x, map.height_at(x, z), z);
    if place.distance(ship) < SHIPYARD {
        return None;
    }
    let rise = Vec3::new(
        map.height_at(x + 0.5, z) - place.y,
        0.0,
        map.height_at(x, z + 0.5) - place.y,
    );
    let steep = rise.length() * 2.0;
    if map.river_at(x, z).is_some() {
        return None;
    }
    let (kind, scale) = kind_at(place, steep, random(3))?;
    let (sin, cos) = (random(4) * std::f32::consts::TAU).sin_cos();
    let sprout = Sprout {
        place: place - Vec3::Y * (0.02 + 0.10 * steep * scale),
        scale: scale * (0.7 + 0.6 * random(5)),
        turn: [cos, sin],
        tint: 0.75 + 0.5 * random(6),
        lean: 0.0,
        state: SMALL,
    };
    Some((kind, sprout))
}

/// What can be picked in a patch, and where it stands.
pub fn herb_in(map: &Heightmap, ship: Vec3, patch: Patch) -> Option<(HerbKind, Vec3)> {
    let (kind, sprout) = plant_in(map, ship, patch)?;
    let herb = match KINDS[kind] {
        Plant::Grass => HerbKind::Grass,
        Plant::Reed => HerbKind::TallGrass,
        Plant::Fern => HerbKind::Fern,
        Plant::BroadLeaf => HerbKind::BroadLeaf,
        Plant::Creeper => HerbKind::Creeper,
        Plant::Bush => HerbKind::Bush,
        Plant::Flowers => HerbKind::Flowers,
        Plant::Hibiscus => HerbKind::Hibiscus,
        // Pebbles, and what grows in the sea.
        _ => return None,
    };
    Some((herb, sprout.place))
}

/// How thick the forest is, from about -1.5 to 1.5. The same waves decide in `sim` where trees
/// stand, so that ferns grow under them.
pub fn thicket(x: f32, z: f32) -> f32 {
    (x * 0.023 + 1.3).sin() * (z * 0.019 - 0.7).cos() + 0.5 * (x * 0.05 + z * 0.04).sin()
}

/// Index into [`KINDS`] and size of what grows at a place.
fn kind_at(place: Vec3, steep: f32, choice: f32) -> Option<(usize, f32)> {
    let Vec3 { x, y, z } = place;
    if REEF.contains(&y) {
        return reef_at(place, steep, choice);
    }
    if y < 1.75 || y > 108.0 || steep > 0.95 {
        return None;
    }
    let patches = (x * 0.31 + (z * 0.17).sin() * 2.0).sin() * (z * 0.27 + 1.0).cos();
    let wild = thicket(x, z) + 0.5 * patches;
    // The first plants on the sand, then grass that thins out towards the peaks.
    let green = ((y - 2.5) / 1.4).clamp(0.0, 1.0) * ((112.0 - y) / 35.0).clamp(0.0, 1.0);
    if choice < 0.012 {
        return Some((5, 1.0));
    }
    if green < 0.5 {
        return match choice {
            c if c < 0.03 + 0.10 * green && patches > 0.1 => Some((4, 1.0)),
            c if c > 0.97 - 0.30 * green => Some((0, 0.9)),
            _ => None,
        };
    }
    // Flowers and tall grass stand together, where no trees take the light.
    let beds = (x * 0.13 + (z * 0.09).cos() * 2.0).sin() * (z * 0.11 - x * 0.05).sin();
    let sunny = ((0.5 - wild) * 1.4).clamp(0.0, 1.0);
    let forest = ((wild + 0.4) * 1.2).clamp(0.0, 1.0);
    match choice {
        c if c < 0.012 + 0.13 * forest => Some((1, 0.95)),
        c if c < 0.012 + 0.23 * forest => Some((2, 0.72)),
        c if c < 0.012 + 0.28 * forest => Some((3, 0.9)),
        c if c < 0.017 + 0.31 * forest => Some((8, 0.8)),
        c if c > 1.0 - 0.45 * sunny * (beds - 0.25).max(0.0) => Some((7, 1.0)),
        c if c > 1.0 - 0.55 * sunny * (-beds - 0.30).max(0.0) => Some((6, 1.0)),
        c if c < 0.10 + 0.40 * green * (0.5 + 0.5 * patches) => Some((0, 1.1)),
        _ => None,
    }
}

/// Corals stand where this is above 0.1.
fn reefs(x: f32, z: f32) -> f32 {
    (x * 0.061 + (z * 0.043).sin() * 1.7).sin() * (z * 0.057 - 0.4).cos()
        + 0.45 * (x * 0.21 + z * 0.16).sin()
}

/// Whether corals stand close together here.
pub fn on_reef(place: Vec3) -> bool {
    REEF.contains(&place.y) && reefs(place.x, place.z) > 0.5
}

/// The same for the sea floor: reefs with clear sand between them, and meadows of sea grass.
fn reef_at(place: Vec3, steep: f32, choice: f32) -> Option<(usize, f32)> {
    let Vec3 { x, y, z } = place;
    if steep > 1.5 {
        return None;
    }
    let reefs = reefs(x, z);
    let dense = ((reefs - 0.10) * 1.8).clamp(0.0, 1.0) * ((-1.9 - y) / 1.2).clamp(0.0, 1.0);
    if dense > 0.0 {
        // Kelp needs room to stand upright.
        let kelp = if y < -5.5 { 0.10 } else { 0.0 };
        return match choice / (0.08 + 0.82 * dense) {
            c if c < 0.34 => Some((9, 1.15)),
            c if c < 0.56 => Some((10, 1.0)),
            c if c < 0.74 => Some((11, 1.0)),
            c if c < 0.90 => Some((12, 1.0)),
            c if c < 0.90 + kelp => Some((13, 1.0)),
            _ => None,
        };
    }
    match choice {
        c if c < 0.006 => Some((5, 1.6)),
        c if c < 0.45 * (-0.35 - reefs).max(0.0) && y > -8.0 => Some((14, 1.0)),
        c if c > 0.985 && y < -6.0 => Some((13, 1.0)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Generated;
    use glam::Vec3Swizzles;

    #[test]
    fn plants_grow_inside_their_cells_and_out_of_the_surf() {
        let world = Generated::new(1).unwrap().world;
        let meadow = Meadow::grow(&world.map, world.sites.ship);
        assert!(
            (100_000..1_000_000).contains(&meadow.sprouts.len()),
            "{}",
            meadow.sprouts.len()
        );
        let mut next = 0;
        for cell in &meadow.cells {
            assert_eq!(cell.ends[0], next);
            assert!(cell.ends.is_sorted());
            next = cell.ends[KINDS.len()];
            for sprout in &meadow.sprouts[cell.ends[0] as usize..next as usize] {
                assert!(sprout.place.cmpge(cell.min).all() && sprout.place.cmple(cell.max).all());
                assert!(sprout.place.y > 1.4 || sprout.place.y < -1.9);
                assert!(sprout.scale > 0.0);
                let patch = Patch::containing(sprout.place.xz());
                let (_, found) = plant_in(&world.map, world.sites.ship, patch).unwrap();
                assert_eq!(found, *sprout);
            }
        }
        assert_eq!(next as usize, meadow.sprouts.len());
        for kind in 0..KINDS.len() {
            let count: u32 = (meadow.cells.iter())
                .map(|cell| cell.ends[kind + 1] - cell.ends[kind])
                .sum();
            assert!(count > 100, "{:?}: {count}", KINDS[kind]);
        }
        let again = Meadow::grow(&world.map, world.sites.ship);
        assert_eq!(again.sprouts, meadow.sprouts);
    }
}
