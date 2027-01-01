//! Small plants that only decorate, spread over the island at load time. Plain data, no GPU.

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};
use sim::{
    HerbKind, Patch,
    config::{PATCH_SIZE, TREE_LINE},
};
use worldgen::Heightmap;

use crate::{
    flora::{Plant, SHORE},
    models::chance,
};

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

/// Largest factor on the distance at which small plants have shrunk to nothing. Must match
/// shaders/plant.wgsl.
pub const FURTHEST: f32 = 4.0;

/// The kinds that are spread, in the order they are stored in.
pub const KINDS: [Plant; 20] = [
    Plant::Sapling,
    Plant::Log,
    Plant::MossyStones,
    Plant::DryGrass,
    Plant::Lupine,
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
/// Between the places that are tried for the large things of [`Meadow::giants`].
const GIANT_SPACING: f32 = 6.5;
/// Ground steeper than this cannot be walked on, so nobody finds out that what stands there is
/// not solid.
const CLIFF: f32 = sim::config::MAX_SLOPE + 0.05;

/// How much further than most small plants this kind can be seen.
pub fn reach_of(plant: Plant) -> f32 {
    if plant == Plant::Sapling {
        2.7
    } else if matches!(plant, Plant::MossyStones | Plant::Log) {
        1.4
    } else {
        1.0
    }
}

/// How much forest is around a place, from 0 to 1. The mist hangs there, and it is dark and green.
/// Beaches and peaks have none.
pub fn forest_at(place: Vec3) -> f32 {
    let Vec3 { x, y, z } = place;
    let ease = |from: f32, to: f32, x: f32| {
        let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let height = ease(4.0, 11.0, y) * (1.0 - ease(TREE_LINE - 25.0, TREE_LINE + 8.0, y));
    height * (0.55 + 0.45 * ease(-1.1, -0.3, thicket(x, z)))
}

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
    /// Trees and outcrops on ground that is too steep to walk on. They are drawn like the trees
    /// and rocks of the rules, which know nothing about them.
    pub giants: Vec<(Plant, Sprout)>,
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
            giants: giants(map),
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
                    // Young trees are the tallest.
                    max: (corner + Vec3::new(CELL, 0.0, CELL)).with_y(high + 6.5),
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
    let (plant, scale) = kind_at(place, steep, random(3))?;
    let kind = KINDS.iter().position(|kind| *kind == plant)?;
    let (sin, cos) = (random(4) * std::f32::consts::TAU).sin_cos();
    let sprout = Sprout {
        place: place - Vec3::Y * (0.02 + 0.10 * steep * scale),
        scale: scale * (0.7 + 0.6 * random(5)),
        turn: [cos, sin],
        tint: 0.75 + 0.5 * random(6),
        lean: 0.0,
        state: [
            0,
            ((reach_of(plant) - 1.0) / (FURTHEST - 1.0) * f32::from(u16::MAX)) as u16,
            0,
            u16::MAX,
        ],
    };
    Some((kind, sprout))
}

/// What can be picked in a patch, and where it stands.
pub fn herb_in(map: &Heightmap, ship: Vec3, patch: Patch) -> Option<(HerbKind, Vec3)> {
    let (kind, sprout) = plant_in(map, ship, patch)?;
    let herb = match KINDS[kind] {
        Plant::Grass => HerbKind::Grass,
        Plant::Reed | Plant::DryGrass => HerbKind::TallGrass,
        Plant::Fern => HerbKind::Fern,
        Plant::BroadLeaf => HerbKind::BroadLeaf,
        Plant::Creeper => HerbKind::Creeper,
        Plant::Bush => HerbKind::Bush,
        Plant::Flowers | Plant::Lupine => HerbKind::Flowers,
        Plant::Hibiscus => HerbKind::Hibiscus,
        // Stones, wood, young trees, and what grows in the sea.
        _ => return None,
    };
    Some((herb, sprout.place))
}

/// How thick the forest is, from about -1.5 to 1.5. The same waves decide in `sim` where trees
/// stand, so that ferns grow under them.
pub fn thicket(x: f32, z: f32) -> f32 {
    (x * 0.023 + 1.3).sin() * (z * 0.019 - 0.7).cos() + 0.5 * (x * 0.05 + z * 0.04).sin()
}

/// What grows at a place, and its size.
fn kind_at(place: Vec3, steep: f32, choice: f32) -> Option<(Plant, f32)> {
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
        // Stones in the forest have moss on them.
        return Some(if y > SHORE {
            (Plant::MossyStones, 1.0)
        } else {
            (Plant::Pebbles, 1.0)
        });
    }
    if green < 0.5 {
        return match choice {
            c if c < 0.03 + 0.10 * green && patches > 0.1 => Some((Plant::Creeper, 1.0)),
            c if c > 0.97 - 0.30 * green => Some((Plant::Grass, 0.9)),
            _ => None,
        };
    }
    // Flowers and tall grass stand together, where no trees take the light.
    let beds = (x * 0.13 + (z * 0.09).cos() * 2.0).sin() * (z * 0.11 - x * 0.05).sin();
    let sunny = ((0.5 - wild) * 1.4).clamp(0.0, 1.0);
    let forest = ((wild + 0.4) * 1.2).clamp(0.0, 1.0);
    if y + 1.5 * patches < SHORE {
        // Between the palms.
        return match choice {
            c if c < 0.012 + 0.10 * forest => Some((Plant::Fern, 0.95)),
            c if c < 0.012 + 0.18 * forest => Some((Plant::BroadLeaf, 0.72)),
            c if c < 0.012 + 0.23 * forest => Some((Plant::Bush, 0.9)),
            c if c < 0.017 + 0.25 * forest => Some((Plant::Hibiscus, 0.8)),
            c if c > 1.0 - 0.30 * sunny * (beds - 0.25).max(0.0) => Some((Plant::Flowers, 1.0)),
            c if c > 1.0 - 0.55 * sunny * (-beds - 0.30).max(0.0) => Some((Plant::Reed, 1.0)),
            c if c < 0.10 + 0.40 * green * (0.5 + 0.5 * patches) => Some((Plant::Grass, 1.1)),
            _ => None,
        };
    }
    // Young trees stand in groups, and none where it is too high for old ones.
    let warm = ((TREE_LINE - y) / 25.0).clamp(0.0, 1.0);
    let groups = ((x * 0.19 + (z * 0.07).sin() * 2.0).sin() * (z * 0.16 - x * 0.06).cos()).max(0.0);
    let young = warm * (0.022 + 0.115 * groups * groups);
    let level = if steep < 0.22 { 0.0035 * warm } else { 0.0 };
    let spikes = (beds - 0.10).max(0.0) * (1.0 - 0.55 * forest);
    // The rest of the line from 0 to 1 is shared out in this order.
    let mut rest = choice - 0.012;
    for (share, plant, size) in [
        (level, Plant::Log, 1.0),
        (0.012, Plant::MossyStones, 1.25),
        (young, Plant::Sapling, 0.95),
        (0.030 + 0.110 * forest, Plant::Fern, 0.80),
        (0.030 * forest, Plant::Bush, 0.62),
        (0.012 + 0.42 * spikes, Plant::Lupine, 1.0),
        (
            green * (0.62 - 0.30 * forest + 0.12 * patches),
            Plant::DryGrass,
            0.95,
        ),
    ] {
        if rest < share {
            return Some((plant, size));
        }
        rest -= share;
    }
    None
}

/// Places all over the ground that an outcrop covers.
fn under_outcrop(x: f32, z: f32, along: f32, scale: f32) -> impl Iterator<Item = Vec2> {
    /// Half its length and width.
    const HALF: Vec2 = Vec2::new(8.0, 4.0);
    let way = Vec2::from_angle(along);
    (0..9 * 5).map(move |k| {
        let part = Vec2::new((k % 9) as f32 / 4.0 - 1.0, (k / 9) as f32 / 2.0 - 1.0);
        Vec2::new(x, z) + way.rotate(part * HALF * scale)
    })
}

/// What stands on the cliffs of the forest.
fn giants(map: &Heightmap) -> Vec<(Plant, Sprout)> {
    let half = map.config().half_size() - 20.0;
    let side = (2.0 * half / GIANT_SPACING) as u32;
    let seed = map.config().seed;
    let slope = |x: f32, z: f32| {
        let height = map.height_at(x, z);
        Vec3::new(
            map.height_at(x + 0.5, z) - height,
            0.0,
            map.height_at(x, z + 0.5) - height,
        ) * 2.0
    };
    let mut found: Vec<(Plant, Sprout)> = Vec::new();
    for i in 0..side * side {
        let random = |k: u32| chance(seed.wrapping_add(k), i);
        let x = ((i % side) as f32 + random(31)) * GIANT_SPACING - half;
        let z = ((i / side) as f32 + random(32)) * GIANT_SPACING - half;
        let y = map.height_at(x, z);
        if !(SHORE + 2.0..TREE_LINE).contains(&y) {
            continue;
        }
        let rise = slope(x, z);
        let steep = rise.length();
        let river = |away: f32| {
            let around = [
                (0.0, 0.0),
                (away, 0.0),
                (-away, 0.0),
                (0.0, away),
                (0.0, -away),
            ];
            (around.into_iter()).any(|(dx, dz)| map.river_at(x + dx, z + dz).is_some())
        };
        if steep < CLIFF || river(1.5) {
            continue;
        }
        let place = Vec3::new(x, y, z);
        let far_from = |others: &[(Plant, Sprout)], room: f32| {
            let near = |other: &(Plant, Sprout)| {
                other.0 == Plant::Outcrop && other.1.place.distance(place) < room
            };
            !others.iter().any(near)
        };
        let sprout = |down: f32, scale: f32, turn: f32| Sprout {
            place: place - Vec3::Y * down,
            scale,
            turn: [turn.cos(), turn.sin()],
            tint: 0.85 + 0.3 * random(35),
            lean: 0.0,
            state: [0; 4],
        };
        // Its long side follows the hill.
        let along = rise.z.atan2(rise.x) + std::f32::consts::FRAC_PI_2;
        let scale = 0.62 + 0.45 * random(34);
        let out_of_reach =
            || under_outcrop(x, z, along, scale).all(|at| slope(at.x, at.y).length() > CLIFF);
        if random(33) < 0.45 && !river(7.0) && far_from(&found, 13.0) && out_of_reach() {
            found.push((Plant::Outcrop, sprout(0.9 * scale, scale, along)));
        } else if random(33) > 0.62 && steep < 1.7 && far_from(&found, 7.0) {
            let turn = random(36) * std::f32::consts::TAU;
            let (plant, scale) = if random(37) < 0.7 {
                (Plant::Spruce, 0.55 + 0.4 * random(34))
            } else {
                (Plant::OldSpruce, 0.5 + 0.4 * random(34))
            };
            found.push((plant, sprout(0.35 * steep, scale, turn)));
        }
    }
    found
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
fn reef_at(place: Vec3, steep: f32, choice: f32) -> Option<(Plant, f32)> {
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
            c if c < 0.34 => Some((Plant::Staghorn, 1.15)),
            c if c < 0.56 => Some((Plant::BrainCoral, 1.0)),
            c if c < 0.74 => Some((Plant::FanCoral, 1.0)),
            c if c < 0.90 => Some((Plant::Sponge, 1.0)),
            c if c < 0.90 + kelp => Some((Plant::Kelp, 1.0)),
            _ => None,
        };
    }
    match choice {
        c if c < 0.006 => Some((Plant::Pebbles, 1.6)),
        c if c < 0.45 * (-0.35 - reefs).max(0.0) && y > -8.0 => Some((Plant::Seagrass, 1.0)),
        c if c > 0.985 && y < -6.0 => Some((Plant::Kelp, 1.0)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Generated;
    use glam::{Vec2, Vec3Swizzles};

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

    #[test]
    fn giants_stand_where_nobody_can_walk() {
        let world = Generated::new(2).unwrap().world;
        let giants = giants(&world.map);
        let outcrops = (giants.iter()).filter(|(plant, _)| *plant == Plant::Outcrop);
        let count = outcrops.count();
        assert!((20..2_000).contains(&count), "{count}");
        assert!(giants.len() < 12_000, "{}", giants.len());
        for (plant, sprout) in &giants {
            let Vec3 { x, y, z } = sprout.place;
            let ground = world.map.height_at(x, z);
            assert!(y <= ground && y > ground - 1.5, "{plant:?}");
            let rise = Vec2::new(
                world.map.height_at(x + 0.5, z) - ground,
                world.map.height_at(x, z + 0.5) - ground,
            ) * 2.0;
            assert!(rise.length() > sim::config::MAX_SLOPE);
            if *plant == Plant::Outcrop {
                let along = sprout.turn[1].atan2(sprout.turn[0]);
                for at in under_outcrop(x, z, along, sprout.scale) {
                    let ground = world.map.height_at(at.x, at.y);
                    let rise = Vec2::new(
                        world.map.height_at(at.x + 0.5, at.y) - ground,
                        world.map.height_at(at.x, at.y + 0.5) - ground,
                    ) * 2.0;
                    assert!(rise.length() > sim::config::MAX_SLOPE);
                }
            }
        }
    }

    #[test]
    fn forest_ends_at_the_beach_and_the_peaks() {
        for (x, z) in [(0.0, 0.0), (120.0, -80.0), (-300.0, 210.0)] {
            assert_eq!(forest_at(Vec3::new(x, 2.0, z)), 0.0);
            assert_eq!(forest_at(Vec3::new(x, TREE_LINE + 20.0, z)), 0.0);
            assert!(forest_at(Vec3::new(x, 30.0, z)) >= 0.5);
        }
    }
}
