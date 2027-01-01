//! The closed places under the island: their ground, water, light, and the ways in and out.
//!
//! A lair is a grid of tiles far away from the island, so that nothing on the surface has to know
//! about it. Its walls are steep ground, which means that walking, sliding, sight and the
//! crossbow work in there by the same rules as outside.

use std::sync::LazyLock;

use glam::{Vec2, Vec3, Vec3Swizzles};
use rand_chacha::{ChaCha8Rng, rand_core::SeedableRng};

use super::{Ground, random};
use crate::{
    config,
    model::{
        BossState, BuildingKind, Condition, DayPhase, GameEvent, GameState, Lair, Loot, NoteId,
        PlayerAction, Puzzle, Rejection, Sound, Zone,
    },
};

/// Tiles along one side of a lair.
pub const TILES: usize = 24;
/// Side of a tile, in metres.
pub const TILE: f32 = 2.0;
/// How many ore caves there can be.
pub const CAVERNS: usize = 6;
/// World `x` of the first lair, and the distance to the next one.
const FIRST: f32 = 4096.0;
const APART: f32 = 256.0;
/// How far the steep foot of a wall reaches into a tile, and how high it climbs.
const FOOT: f32 = 0.45;
const RISE: f32 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tile {
    Rock,
    Hall,
    /// Below the water of the cave until it is drained.
    Low,
    /// A niche to hide in.
    Niche,
    /// Shut until the first part of the puzzle is solved.
    Gate,
    /// A cracked wall that a crowbar gets through.
    Crack,
}

/// Something in a lair with a place of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Entry,
    Device(usize),
    Hoist,
    Part,
    Den,
    Lamp,
    Note(NoteId),
}

/// Corners in tiles, both included.
type Room = (usize, usize, usize, usize);

/// How a lair is laid out. Never changes; what does is in [`Lair`].
pub struct Plan {
    pub zone: Zone,
    /// Its place among all plans, and in the world.
    index: usize,
    /// World height of its floor.
    pub base: f32,
    tiles: [[Tile; TILES]; TILES],
    floor: [[f32; TILES]; TILES],
    /// With their places in tiles.
    marks: Vec<(Mark, f32, f32)>,
}

/// Which walls of a lair are gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Doors {
    pub gate: bool,
    pub crack: bool,
}

impl Lair {
    pub fn doors(&self) -> Doors {
        let gate = match self.puzzle {
            Puzzle::Dials { .. } | Puzzle::Switches { .. } => false,
            Puzzle::Hoist
            | Puzzle::Hoisting { .. }
            | Puzzle::Valves { .. }
            | Puzzle::Draining { .. }
            | Puzzle::Unsealed
            | Puzzle::Collapsing { .. }
            | Puzzle::Solved => true,
        };
        Doors {
            gate,
            crack: !self.cracked,
        }
    }
}

/// Those of the lairs, in the order of [`Zone::LAIRS`], and then those of the ore caves.
static PLANS: LazyLock<Vec<Plan>> = LazyLock::new(|| {
    let mut plans = Vec::from(lairs());
    plans.extend((0..CAVERNS).map(Plan::dig));
    plans
});

fn lairs() -> [Plan; 3] {
    use Mark::*;
    [
        Plan::new(
            Zone::Forest,
            10.0,
            &[
                (
                    Tile::Hall,
                    &[
                        (1, 1, 5, 6),
                        (2, 6, 3, 12),
                        (2, 11, 13, 12),
                        (10, 1, 14, 12),
                        (14, 1, 22, 2),
                        (20, 1, 22, 12),
                        (14, 11, 16, 12),
                        (16, 10, 22, 16),
                        (18, 16, 19, 19),
                        (16, 18, 19, 19),
                        (4, 17, 14, 22),
                    ],
                ),
                (
                    Tile::Niche,
                    &[
                        (9, 5, 9, 5),
                        (15, 7, 15, 7),
                        (19, 6, 19, 6),
                        (20, 18, 20, 18),
                        (3, 20, 3, 20),
                    ],
                ),
                (Tile::Gate, &[(15, 18, 15, 19)]),
            ],
            &[
                (Entry, 2.0, 2.0),
                (Device(0), 16.4, 17.85),
                (Device(1), 17.2, 17.85),
                (Device(2), 18.0, 17.85),
                (Hoist, 12.5, 17.3),
                (Part, 8.5, 20.0),
                (Den, 19.5, 13.5),
                (Lamp, 5.6, 4.0),
                (Lamp, 12.5, 1.3),
                (Lamp, 17.0, 20.0),
                (Lamp, 14.6, 21.0),
                (Note(NoteId::Purser), 12.5, 6.5),
            ],
        ),
        Plan::new(
            Zone::TidalCave,
            0.3,
            &[
                (
                    Tile::Hall,
                    &[
                        (1, 9, 6, 14),
                        (11, 8, 16, 15),
                        (13, 3, 14, 8),
                        (10, 1, 17, 4),
                        (13, 15, 14, 19),
                        (10, 19, 17, 22),
                        (3, 4, 4, 9),
                        (3, 2, 9, 3),
                        (19, 5, 22, 18),
                    ],
                ),
                (
                    Tile::Low,
                    &[(7, 11, 10, 12), (17, 11, 18, 12), (20, 10, 21, 13)],
                ),
                (
                    Tile::Niche,
                    &[
                        (10, 10, 10, 10),
                        (15, 6, 15, 6),
                        (12, 17, 12, 17),
                        (23, 7, 23, 7),
                        (2, 7, 2, 7),
                    ],
                ),
                (Tile::Crack, &[(7, 2, 7, 3)]),
            ],
            &[
                (Entry, 2.0, 12.0),
                (Device(0), 10.7, 1.2),
                (Device(1), 10.7, 22.5),
                (Device(2), 16.6, 15.5),
                (Part, 21.0, 12.0),
                (Den, 14.0, 12.0),
                (Lamp, 1.4, 10.0),
                (Lamp, 14.0, 1.2),
                (Lamp, 14.0, 22.8),
                (Lamp, 11.3, 8.4),
                (Note(NoteId::Diver), 5.5, 13.5),
                (Note(NoteId::Surgeon), 16.5, 1.7),
            ],
        ),
        Plan::new(
            Zone::Ruins,
            10.0,
            &[
                (
                    Tile::Hall,
                    &[
                        (10, 1, 13, 4),
                        (10, 5, 13, 18),
                        (3, 9, 20, 12),
                        (1, 6, 5, 15),
                        (18, 6, 22, 15),
                        (6, 18, 17, 22),
                        (1, 18, 4, 22),
                    ],
                ),
                (
                    Tile::Niche,
                    &[
                        (9, 7, 9, 7),
                        (14, 15, 14, 15),
                        (6, 7, 6, 7),
                        (17, 14, 17, 14),
                        (18, 20, 18, 20),
                    ],
                ),
                (Tile::Gate, &[(5, 20, 5, 21)]),
            ],
            &[
                (Entry, 12.0, 2.5),
                (Device(0), 1.3, 7.0),
                (Device(1), 22.7, 14.5),
                (Device(2), 17.6, 22.6),
                (Part, 2.5, 20.5),
                (Den, 12.0, 20.5),
                (Lamp, 10.3, 4.6),
                (Lamp, 1.4, 14.6),
                (Lamp, 22.6, 6.4),
                (Lamp, 6.4, 18.4),
                (Note(NoteId::Scholar), 12.9, 8.0),
            ],
        ),
    ]
}

/// Everything there is below the island.
pub fn plans() -> &'static [Plan] {
    &PLANS
}

/// The plan of the place below the island that this one lies in.
pub fn plan_at(position: Vec3) -> Option<&'static Plan> {
    lair_index(position.x).map(|index| &PLANS[index])
}

/// The plan of an ore cave.
pub(super) fn cavern(index: usize) -> Option<&'static Plan> {
    PLANS.get(Zone::LAIRS.len() + index)
}

/// The plan of the lair in this zone.
pub fn plan(zone: Zone) -> Option<&'static Plan> {
    Some(&PLANS[zone.lair()?])
}

/// The lair that a place in the world lies in.
pub fn lair_at(position: Vec3) -> Option<Zone> {
    lair_index(position.x).map(|index| *Zone::LAIRS.get(index).unwrap_or(&Zone::Caverns))
}

fn lair_index(x: f32) -> Option<usize> {
    let index = (x - FIRST) / APART;
    (index >= 0.0 && index < (Zone::LAIRS.len() + CAVERNS) as f32).then_some(index as usize)
}

impl Plan {
    fn new(zone: Zone, base: f32, rooms: &[(Tile, &[Room])], marks: &[(Mark, f32, f32)]) -> Self {
        let mut tiles = [[Tile::Rock; TILES]; TILES];
        for &(tile, rooms) in rooms {
            for &(x0, z0, x1, z1) in rooms {
                for row in &mut tiles[z0..=z1] {
                    row[x0..=x1].fill(tile);
                }
            }
        }
        let level = |tile: Tile| match tile {
            Tile::Rock => None,
            Tile::Hall | Tile::Niche | Tile::Gate | Tile::Crack => Some(base),
            Tile::Low => Some(base - 1.4),
        };
        let mut floor = [[base; TILES]; TILES];
        for z in 0..TILES {
            for x in 0..TILES {
                floor[z][x] = level(tiles[z][x]).unwrap_or_else(|| {
                    // Under the walls the floor goes on as in the tiles around.
                    let around = (z.saturating_sub(1)..=(z + 1).min(TILES - 1))
                        .flat_map(|z| {
                            (x.saturating_sub(1)..=(x + 1).min(TILES - 1)).map(move |x| (x, z))
                        })
                        .filter_map(|(x, z)| level(tiles[z][x]));
                    let (sum, count) =
                        around.fold((0.0, 0.0), |(sum, count), y| (sum + y, count + 1.0));
                    if count > 0.0 { sum / count } else { base }
                });
            }
        }
        Self {
            zone,
            index: zone.lair().unwrap_or(0),
            base,
            tiles,
            floor,
            marks: marks.to_vec(),
        }
    }

    /// An ore cave: chambers of different height, and winding ways between them. Always the same
    /// for the same number.
    fn dig(number: usize) -> Self {
        /// Chambers along one side.
        const SIDE: usize = 3;
        const BASE: f32 = 10.0;
        let mut rng = ChaCha8Rng::seed_from_u64(0x00CA_7E00 + number as u64);
        let mut roll = move || random(&mut rng);
        let last = TILES as f32 - 2.0;
        let chambers: [(Vec2, f32, f32); SIDE * SIDE] = std::array::from_fn(|i| {
            let cell = Vec2::new((i % SIDE) as f32, (i / SIDE) as f32);
            let middle = cell * 7.5 + 4.5 + (Vec2::new(roll(), roll()) - 0.5) * 2.0;
            (middle, 1.7 + 1.5 * roll(), BASE - 1.8 * roll())
        });
        let mut tiles = [[Tile::Rock; TILES]; TILES];
        let mut level = [[None::<f32>; TILES]; TILES];
        let mut open = |at: Vec2, radius: f32, height: f32| {
            for (z, row) in tiles.iter_mut().enumerate() {
                for (x, tile) in row.iter_mut().enumerate() {
                    let place = Vec2::new(x as f32, z as f32) + 0.5;
                    let edge = place.min_element() < 1.0 || place.max_element() > last + 1.0;
                    if !edge && place.distance(at) <= radius {
                        *tile = Tile::Hall;
                        level[z][x].get_or_insert(height);
                    }
                }
            }
        };
        // Visits chambers next to those it has been to, until there are enough.
        let mut found = vec![(roll() * 8.99) as usize];
        open(
            chambers[found[0]].0,
            chambers[found[0]].1,
            chambers[found[0]].2,
        );
        while found.len() < SIDE * SIDE - 2 {
            let from = found[(roll() * (found.len() as f32 - 0.01)) as usize];
            let (x, z) = ((from % SIDE) as i32, (from / SIDE) as i32);
            let (dx, dz) = [(1, 0), (-1, 0), (0, 1), (0, -1)][(roll() * 3.99) as usize];
            let (x, z) = (x + dx, z + dz);
            let inside = |v: i32| (0..SIDE as i32).contains(&v);
            let to = (z * SIDE as i32 + x) as usize;
            if !inside(x) || !inside(z) || found.contains(&to) {
                continue;
            }
            found.push(to);
            let ((a, _, low), (b, wide, high)) = (chambers[from], chambers[to]);
            open(b, wide, high);
            let bow = (b - a).perp() * (roll() - 0.5) * 0.5;
            for i in 0..=24 {
                let way = i as f32 / 24.0;
                let at = a.lerp(b, way) + bow * (way * std::f32::consts::PI).sin();
                open(at, 1.05, low + (high - low) * way);
            }
        }
        let mut floor = [[BASE; TILES]; TILES];
        for (row, levels) in floor.iter_mut().zip(&level) {
            for (floor, level) in row.iter_mut().zip(levels) {
                *floor = level.unwrap_or(BASE - 0.9);
            }
        }
        // No steps: every tile comes close to those around it.
        for _ in 0..3 {
            let before = floor;
            for (z, row) in floor.iter_mut().enumerate() {
                for (x, height) in row.iter_mut().enumerate() {
                    let near = |v: usize| v.saturating_sub(1)..=(v + 1).min(TILES - 1);
                    let around = near(z).flat_map(|z| near(x).map(move |x| before[z][x]));
                    let (sum, count) =
                        around.fold((0.0, 0.0), |(sum, count), y| (sum + y, count + 1.0));
                    *height = sum / count;
                }
            }
        }
        let mut plan = Self {
            zone: Zone::Caverns,
            index: Zone::LAIRS.len() + number,
            base: BASE,
            tiles,
            floor,
            marks: Vec::new(),
        };
        // The way out is in the first chamber, and something glows in most of the others.
        for (nth, &chamber) in found.iter().enumerate() {
            let middle = chambers[chamber].0;
            let mark = if nth == 0 { Mark::Entry } else { Mark::Lamp };
            let foot = plan
                .feet()
                .min_by(|a, b| a.0.distance(middle).total_cmp(&b.0.distance(middle)));
            if let Some((at, wall)) = foot
                && nth % 3 != 2
            {
                let at = at + wall * if nth == 0 { 0.0 } else { 0.4 };
                plan.marks.push((mark, at.x, at.y));
            }
        }
        plan
    }

    /// The open tiles at the foot of a wall, as their middles in tiles and the way to the wall.
    /// The next two tiles on the other side are open as well, so that something fits there.
    fn feet(&self) -> impl Iterator<Item = (Vec2, Vec2)> {
        let open = |x: i32, z: i32| self.tile(x, z) != Tile::Rock;
        (0..TILES as i32)
            .flat_map(|z| (0..TILES as i32).map(move |x| (x, z)))
            .flat_map(|(x, z)| [(1, 0), (0, 1), (-1, 0), (0, -1)].map(|way| ((x, z), way)))
            .filter(move |&((x, z), (dx, dz))| {
                open(x, z) && !open(x + dx, z + dz) && open(x - dx, z - dz)
            })
            .map(|((x, z), (dx, dz))| {
                let middle = Vec2::new(x as f32, z as f32) + 0.5;
                (middle, Vec2::new(dx as f32, dz as f32))
            })
    }

    /// Where veins come out of the walls of an ore cave.
    pub(super) fn ore_places(&self) -> Vec<Vec3> {
        /// In tiles.
        const APART: f32 = 2.4;
        const MOST: usize = 16;
        let mut rng = ChaCha8Rng::seed_from_u64(0x0000_04E5 + self.index as u64);
        let mut feet: Vec<_> = self.feet().map(|foot| (random(&mut rng), foot)).collect();
        feet.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut places: Vec<Vec2> = Vec::with_capacity(MOST);
        for (_, (middle, wall)) in feet {
            let at = middle + wall * 0.32;
            let free = places.iter().all(|other| other.distance(at) >= APART)
                && (self.marks.iter()).all(|&(_, x, z)| Vec2::new(x, z).distance(at) >= 1.8);
            if free && places.len() < MOST {
                places.push(at);
            }
        }
        places
            .into_iter()
            .map(|at| self.place(at.x, at.y))
            .collect()
    }

    /// Which ore cave this is.
    pub fn cavern(&self) -> Option<usize> {
        self.index.checked_sub(Zone::LAIRS.len())
    }

    /// World `(x, z)` of its first corner.
    pub fn origin(&self) -> Vec2 {
        Vec2::new(FIRST + APART * self.index as f32, 0.0)
    }

    pub fn tile(&self, x: i32, z: i32) -> Tile {
        let inside = |i: i32| (0..TILES as i32).contains(&i);
        if inside(x) && inside(z) {
            self.tiles[z as usize][x as usize]
        } else {
            Tile::Rock
        }
    }

    pub fn tile_at(&self, at: Vec2) -> (i32, i32) {
        let tile = ((at - self.origin()) / TILE).floor();
        (tile.x as i32, tile.y as i32)
    }

    pub fn centre(&self, (x, z): (i32, i32)) -> Vec2 {
        self.origin() + (Vec2::new(x as f32, z as f32) + 0.5) * TILE
    }

    /// The middle of a tile, or a place given in tiles, on the floor.
    fn place(&self, x: f32, z: f32) -> Vec3 {
        let at = self.origin() + Vec2::new(x, z) * TILE;
        Vec3::new(at.x, self.floor_at(at), at.y)
    }

    pub fn marks(&self) -> impl Iterator<Item = (Mark, Vec3)> {
        (self.marks.iter()).map(|&(mark, x, z)| (mark, self.place(x, z)))
    }

    /// The first mark of this kind. Every plan has an entry, a den and a place for the part.
    pub fn mark(&self, wanted: Mark) -> Vec3 {
        (self.marks())
            .find(|(mark, _)| *mark == wanted)
            .map_or_else(|| self.place(12.0, 12.0), |(_, at)| at)
    }

    pub fn is_solid(&self, (x, z): (i32, i32), doors: Doors) -> bool {
        match self.tile(x, z) {
            Tile::Rock => true,
            Tile::Hall | Tile::Low | Tile::Niche => false,
            Tile::Gate => !doors.gate,
            Tile::Crack => !doors.crack,
        }
    }

    /// Height of the floor without the walls. Slopes between the middles of the tiles.
    pub fn floor_at(&self, at: Vec2) -> f32 {
        let local = (at - self.origin()) / TILE - 0.5;
        let corner = local.floor();
        let part = local - corner;
        let height = |dx: i32, dz: i32| {
            let clamped = |v: f32, d: i32| (v as i32 + d).clamp(0, TILES as i32 - 1) as usize;
            self.floor[clamped(corner.y, dz)][clamped(corner.x, dx)]
        };
        let near = height(0, 0) + (height(1, 0) - height(0, 0)) * part.x;
        let far = height(0, 1) + (height(1, 1) - height(0, 1)) * part.x;
        near + (far - near) * part.y
    }

    /// Height of the ground, whose walls are steep rises.
    pub fn height_at(&self, at: Vec2, doors: Doors) -> f32 {
        let (x, z) = self.tile_at(at);
        let mut nearest = f32::INFINITY;
        for dz in -1..=1 {
            for dx in -1..=1 {
                let tile = (x + dx, z + dz);
                if self.is_solid(tile, doors) {
                    let offset = (at - self.centre(tile)).abs() - TILE / 2.0;
                    nearest = nearest.min(offset.max(Vec2::ZERO).length());
                }
            }
        }
        self.floor_at(at) + RISE * (1.0 - nearest / FOOT).max(0.0)
    }

    /// Whether nothing solid lies on the straight line between two places.
    pub fn is_clear(&self, from: Vec2, to: Vec2, doors: Doors) -> bool {
        let steps = (from.distance(to) / 0.4).ceil().max(1.0) as u32;
        (0..=steps).all(|i| {
            let at = from.lerp(to, i as f32 / steps as f32);
            !self.is_solid(self.tile_at(at), doors)
        })
    }

    /// Where to walk to next on the shortest way. `None` if there is no way.
    pub fn next_step(&self, from: Vec2, to: Vec2, doors: Doors) -> Option<Vec2> {
        const FAR: u16 = u16::MAX;
        let aside = (to - from).normalize_or_zero().perp() * 0.7;
        if self.is_clear(from + aside, to + aside, doors)
            && self.is_clear(from - aside, to - aside, doors)
        {
            return Some(to);
        }
        let (start, goal) = (self.tile_at(from), self.tile_at(to));
        if start == goal {
            return Some(to);
        }
        let index = |(x, z): (i32, i32)| z as usize * TILES + x as usize;
        // The open tile beside a place that is in a wall.
        let beside = |(x, z): (i32, i32), at: Vec2| {
            (z - 1..=z + 1)
                .flat_map(|z| (x - 1..=x + 1).map(move |x| (x, z)))
                .filter(|tile| !self.is_solid(*tile, doors))
                .min_by(|&a, &b| {
                    let distance = |tile| self.centre(tile).distance(at);
                    distance(a).total_cmp(&distance(b))
                })
        };
        if self.is_solid(start, doors) {
            // Pushed up against the foot of a wall: first back onto the floor.
            return beside(start, from).map(|tile| self.centre(tile));
        }
        let goal = if self.is_solid(goal, doors) {
            // Dials and levers are on the face of a wall.
            beside(goal, to)?
        } else {
            goal
        };
        if start == goal {
            return Some(to);
        }
        let mut distance = [FAR; TILES * TILES];
        let mut queue = [(0, 0); TILES * TILES];
        distance[index(goal)] = 0;
        queue[0] = goal;
        let (mut head, mut tail) = (0, 1);
        let around = |(x, z): (i32, i32)| [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)];
        while head < tail && distance[index(start)] == FAR {
            let tile = queue[head];
            head += 1;
            for next in around(tile) {
                if !self.is_solid(next, doors) && distance[index(next)] == FAR {
                    distance[index(next)] = distance[index(tile)] + 1;
                    queue[tail] = next;
                    tail += 1;
                }
            }
        }
        around(start)
            .into_iter()
            .filter(|next| !self.is_solid(*next, doors) && distance[index(*next)] != FAR)
            .min_by_key(|next| distance[index(*next)])
            .map(|next| self.centre(next))
    }
}

/// The ground of the island together with that of its lairs.
pub struct Depths<'a, G> {
    outside: &'a G,
    doors: [Doors; 3],
}

impl<'a, G: Ground> Depths<'a, G> {
    pub fn new(outside: &'a G, lairs: &[Lair]) -> Self {
        let mut doors = [Doors {
            gate: false,
            crack: false,
        }; 3];
        for (doors, lair) in doors.iter_mut().zip(lairs) {
            *doors = lair.doors();
        }
        Self { outside, doors }
    }
}

impl<G: Ground> Ground for Depths<'_, G> {
    fn height_at(&self, x: f32, z: f32) -> f32 {
        match lair_index(x) {
            Some(index) => {
                let open = Doors {
                    gate: true,
                    crack: true,
                };
                let doors = *self.doors.get(index).unwrap_or(&open);
                PLANS[index].height_at(Vec2::new(x, z), doors)
            }
            None => self.outside.height_at(x, z),
        }
    }

    fn river_at(&self, x: f32, z: f32) -> Option<f32> {
        match lair_index(x) {
            Some(_) => None,
            None => self.outside.river_at(x, z),
        }
    }

    fn flow_at(&self, x: f32, z: f32) -> Vec2 {
        match lair_index(x) {
            Some(_) => Vec2::ZERO,
            None => self.outside.flow_at(x, z),
        }
    }
}

/// Something in reach that the use key works on, besides pickups and the ship.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    Note(NoteId),
    /// The way into a lair, which may have to be cleared first.
    Entrance(Zone),
    Exit(Zone),
    Crack(Zone),
    Device(Zone, usize),
    Hoist,
    /// The mouth of an ore cave.
    Cavern(usize),
    /// Out of it again.
    WayOut(usize),
    /// Of an old place.
    Chest(usize),
    /// A river.
    Drink,
}

impl GameState {
    /// Opens up the places under the island and sends the bosses there, if that has not been done.
    pub fn open_lairs(&mut self) {
        if !self.lairs.is_empty() || self.bosses.len() != Zone::LAIRS.len() {
            return;
        }
        for zone in Zone::LAIRS {
            let Some(boss) = self.bosses.iter_mut().find(|b| b.kind.zone() == zone) else {
                continue;
            };
            let mut lair = Lair::new(zone, boss.home);
            let part = boss.kind.drops();
            // From a game whose bosses still carried the parts.
            let found = self.shipyard.installed.contains(&part)
                || self.player.inventory.ship_parts.contains(&part)
                || (self.pickups.iter()).any(|p| p.loot == Loot::ShipPart(part));
            if found {
                lair.puzzle = Puzzle::Solved;
            }
            if boss.state != BossState::Defeated
                && let Some(plan) = plan(zone)
            {
                boss.home = plan.mark(Mark::Den);
                boss.position = boss.home;
                boss.state = BossState::Patrol {
                    waypoint: boss.home,
                };
            }
            self.lairs.push(lair);
        }
    }

    pub fn lair(&self, zone: Zone) -> Option<&Lair> {
        self.lairs.get(zone.lair()?)
    }

    pub(super) fn lair_mut(&mut self, zone: Zone) -> Option<&mut Lair> {
        self.lairs.get_mut(zone.lair()?)
    }

    /// The lair that the player is in.
    pub fn below(&self) -> Option<Zone> {
        lair_at(self.player.position)
    }

    /// Height of the water at a place.
    pub fn sea_at(&self, position: Vec3) -> f32 {
        match lair_at(position) {
            None => self.tide_level(),
            Some(Zone::TidalCave) => {
                let standing = self.tide_level().max(config::CAVE_WATER);
                match self.lair(Zone::TidalCave).map(|lair| lair.puzzle) {
                    Some(Puzzle::Draining { ticks_left }) => {
                        let left = ticks_left as f32 / config::DRAIN_TICKS as f32;
                        config::DRAINED_WATER + (standing - config::DRAINED_WATER) * left
                    }
                    Some(Puzzle::Solved) => config::DRAINED_WATER,
                    Some(_) | None => standing,
                }
            }
            // Far above the sea.
            Some(Zone::Beach | Zone::Forest | Zone::Ruins | Zone::Caverns) => -50.0,
        }
    }

    /// How far a place is below the surface of the sea or of a river.
    pub(super) fn depth_at(&self, position: Vec3, ground: &impl Ground) -> f32 {
        (self.water_at(position, ground) - position.y).max(0.0)
    }

    /// Height of the surface of the sea or of a river.
    pub(super) fn water_at(&self, position: Vec3, ground: &impl Ground) -> f32 {
        let river = (ground.river_at(position.x, position.z)).unwrap_or(f32::NEG_INFINITY);
        self.sea_at(position).max(river)
    }

    /// Where a page lies. The height is only right in the lairs.
    pub fn note_place(&self, note: NoteId) -> Option<Vec3> {
        let ship = self.shipyard.position;
        let inland = (-ship).with_y(0.0).normalize_or(Vec3::X);
        let aside = Vec3::new(-inland.z, 0.0, inland.x);
        match note {
            NoteId::LastWatch => Some(ship + inland * 5.5 + aside * 3.5),
            NoteId::Carpenter => Some(ship + inland * 6.0 - aside * 4.5),
            NoteId::Purser | NoteId::Diver | NoteId::Surgeon | NoteId::Scholar => {
                Some(plan(note.zone())?.mark(Mark::Note(note)))
            }
        }
    }

    /// What the use key works on here.
    pub fn handle(&self) -> Option<Handle> {
        let at = self.player.position.xz();
        let reach = |place: Vec3, range: f32| {
            let distance = place.xz().distance(at);
            (distance <= range).then_some(distance)
        };
        let notes = (NoteId::ALL.into_iter())
            .filter(|note| !self.notes.contains(note))
            .filter_map(|note| {
                let distance = reach(self.note_place(note)?, config::HANDLE_RANGE)?;
                Some((Handle::Note(note), distance))
            });
        if let Some(index) = self.cavern() {
            let mouth = cavern(index)?.mark(Mark::Entry);
            return reach(mouth, config::HANDLE_RANGE).map(|_| Handle::WayOut(index));
        }
        let nearest = |a: &(Handle, f32), b: &(Handle, f32)| a.1.total_cmp(&b.1);
        let Some(zone) = self.below() else {
            let entrances = (self.lairs.iter())
                // Nobody gets into the fallen temple.
                .filter(|lair| {
                    lair.open || lair.puzzle != Puzzle::Solved || lair.zone != Zone::Ruins
                })
                .filter_map(|lair| {
                    let distance = reach(lair.entrance, config::ENTRANCE_RANGE)?;
                    Some((Handle::Entrance(lair.zone), distance))
                });
            let caverns = (self.caverns.iter().enumerate()).filter_map(|(index, mouth)| {
                Some((
                    Handle::Cavern(index),
                    reach(*mouth, config::ENTRANCE_RANGE)?,
                ))
            });
            let chests = (self.landmarks.iter().enumerate())
                .filter(|(_, landmark)| !landmark.searched)
                .filter_map(|(index, landmark)| {
                    let chest = landmark.chest();
                    let place = Vec3::new(chest.x, landmark.position.y, chest.y);
                    // Not from the surface of the sea above it.
                    if (self.player.position.y - place.y).abs() > config::MELEE_HEIGHT {
                        return None;
                    }
                    Some((Handle::Chest(index), reach(place, config::HANDLE_RANGE)?))
                });
            // Sea water would not help.
            let river = self.player.depth > 0.1
                && self.tide_level() < self.player.position.y
                && self.player.vitals.thirst + 5.0 < config::VITAL_MAX;
            return notes
                .chain(entrances)
                .chain(caverns)
                .chain(chests)
                .min_by(nearest)
                .map(|(handle, _)| handle)
                .or(river.then_some(Handle::Drink));
        };
        let plan = plan(zone)?;
        let lair = self.lair(zone)?;
        let marks = plan.marks().filter_map(|(mark, place)| {
            let handle = match (mark, lair.puzzle) {
                (Mark::Entry, _) => Handle::Exit(zone),
                (Mark::Device(index), Puzzle::Dials { .. } | Puzzle::Valves { .. }) => {
                    Handle::Device(zone, index)
                }
                (Mark::Device(index), Puzzle::Switches { on }) if !on[index] => {
                    Handle::Device(zone, index)
                }
                (Mark::Hoist, Puzzle::Hoist) => Handle::Hoist,
                (
                    Mark::Device(_)
                    | Mark::Hoist
                    | Mark::Part
                    | Mark::Den
                    | Mark::Lamp
                    | Mark::Note(_),
                    _,
                ) => return None,
            };
            Some((handle, reach(place, config::HANDLE_RANGE)?))
        });
        let (x, z) = plan.tile_at(at);
        let crack = (-1..=1)
            .flat_map(|dz| (-1..=1).map(move |dx| (x + dx, z + dz)))
            .find(|&(x, z)| lair.cracked && plan.tile(x, z) == Tile::Crack)
            .map(|_| (Handle::Crack(zone), 0.5));
        notes
            .chain(marks)
            .chain(crack)
            .min_by(nearest)
            .map(|(h, _)| h)
    }

    /// Whether this could be used now, and if not, why.
    pub fn can_use(&self, handle: Handle) -> Result<(), Rejection> {
        let inventory = &self.player.inventory;
        match handle {
            Handle::Note(_)
            | Handle::Exit(_)
            | Handle::Device(..)
            | Handle::Cavern(_)
            | Handle::WayOut(_)
            | Handle::Drink => Ok(()),
            Handle::Chest(index) => {
                let unlit = (self.landmarks.get(index))
                    .is_some_and(|landmark| landmark.kind == crate::model::LandmarkKind::Beacon);
                if unlit && !inventory.can_afford(config::BEACON_COST) {
                    Err(Rejection::NotEnoughResources)
                } else {
                    Ok(())
                }
            }
            Handle::Entrance(zone) => {
                if zone == Zone::TidalCave && self.tide_level() > config::CAVE_TIDE {
                    return Err(Rejection::TideTooHigh);
                }
                let open = self.lair(zone).is_some_and(|lair| lair.open);
                match zone.gear() {
                    Some(gear) if !open && !inventory.gear.contains(&gear) => {
                        Err(Rejection::NeedsGear(gear))
                    }
                    Some(_) | None => Ok(()),
                }
            }
            Handle::Crack(_) => {
                let gear = crate::model::Gear::Crowbar;
                if inventory.gear.contains(&gear) {
                    Ok(())
                } else {
                    Err(Rejection::NeedsGear(gear))
                }
            }
            Handle::Hoist if !inventory.can_afford(config::HOIST_COST) => {
                Err(Rejection::NotEnoughResources)
            }
            Handle::Hoist => Ok(()),
        }
    }

    /// Whether the player sits in a niche, unseen as long as they keep still and dark.
    pub fn is_hidden(&self) -> bool {
        let player = &self.player;
        let Some(plan) = self.below().and_then(plan) else {
            return false;
        };
        let (x, z) = plan.tile_at(player.position.xz());
        plan.tile(x, z) == Tile::Niche
            && player.light.is_none()
            && player.action == PlayerAction::Free
            && player.velocity.xz().length() < 0.5
    }

    /// Whether any light falls on a place in the dark, apart from what the player carries.
    pub fn is_lit(&self, position: Vec3) -> bool {
        let at = position.xz();
        let near = |place: Vec2, range: f32| place.distance(at) <= range;
        if (self.flares.iter()).any(|f| near(f.position.xz(), config::FLARE_LIGHT)) {
            return true;
        }
        if let Some(plan) = plan_at(position) {
            return (plan.marks())
                .any(|(mark, place)| mark == Mark::Lamp && near(place.xz(), config::LAMP_RANGE));
        }
        self.buildings.iter().any(|building| {
            let range = match building.kind {
                BuildingKind::Torch => config::FIRE_RANGE,
                BuildingKind::Campfire
                    if matches!(building.condition, Condition::Active { .. }) =>
                {
                    config::FIRE_RANGE
                }
                BuildingKind::Spotlight if self.is_powered(building) => config::SPOTLIGHT_RANGE,
                BuildingKind::Campfire
                | BuildingKind::Spotlight
                | BuildingKind::Fence
                | BuildingKind::ThornFence
                | BuildingKind::SpikeTrap
                | BuildingKind::Bench
                | BuildingKind::Forge
                | BuildingKind::CartographyTable
                | BuildingKind::Tripwire
                | BuildingKind::SteelTrap
                | BuildingKind::PitchMoat
                | BuildingKind::NoiseAlarm
                | BuildingKind::Bait
                | BuildingKind::Tent
                | BuildingKind::Hammock
                | BuildingKind::Generator
                | BuildingKind::Foundation
                | BuildingKind::Floor
                | BuildingKind::Wall
                | BuildingKind::WindowWall
                | BuildingKind::StoneWall
                | BuildingKind::HalfWall
                | BuildingKind::Doorway
                | BuildingKind::Door
                | BuildingKind::Stairs
                | BuildingKind::Roof
                | BuildingKind::Gable
                | BuildingKind::Pillar
                | BuildingKind::Bed => return false,
            };
            near(building.centre(), range)
        })
    }

    /// Whether the player stands in the dark.
    pub fn is_dark(&self) -> bool {
        let night = match self.day_night.phase {
            DayPhase::Day => false,
            DayPhase::Night => true,
        };
        (night || self.below().is_some())
            && self.player.light.is_none()
            && !self.is_lit(self.player.position)
    }

    /// Makes a noise. Only the loudest one of a tick counts.
    pub(super) fn make_noise(&mut self, at: Vec3, reach: f32) {
        if self.sound.is_none_or(|sound| sound.reach < reach) {
            self.sound = Some(Sound { at, reach });
        }
    }
}

/// Goes in, clearing the way first if needed.
pub fn enter(state: &mut GameState, zone: Zone, events: &mut Vec<GameEvent>) {
    let Some(plan) = plan(zone) else { return };
    let Some(lair) = state.lair_mut(zone) else {
        return;
    };
    if !lair.open {
        lair.open = true;
        events.push(GameEvent::LairOpened(zone));
        return;
    }
    travel(state, plan.mark(Mark::Entry));
    events.push(GameEvent::LairEntered(zone));
}

pub fn leave(state: &mut GameState, zone: Zone, events: &mut Vec<GameEvent>) {
    let Some(entrance) = state.lair(zone).map(|lair| lair.entrance) else {
        return;
    };
    travel(state, entrance);
    events.push(GameEvent::LairLeft(zone));
}

pub(super) fn travel(state: &mut GameState, to: Vec3) {
    let player = &mut state.player;
    player.position = to;
    player.velocity = Vec3::ZERO;
    player.grounded = true;
    state.phantom = None;
}

pub fn throw_flare(state: &mut GameState, events: &mut Vec<GameEvent>) -> Result<(), Rejection> {
    let player = &mut state.player;
    let flares = player
        .inventory
        .supplies
        .get_mut(&crate::model::SupplyKind::Flare);
    match flares {
        Some(left) if *left > 0 => *left -= 1,
        Some(_) | None => return Err(Rejection::NotUsable),
    }
    let (sin, cos) = player.yaw.sin_cos();
    let ahead = Vec3::new(-sin, 0.45, -cos);
    state.flares.push(crate::model::Flare {
        position: player.position + Vec3::Y * 1.4,
        velocity: ahead * config::FLARE_SPEED,
        ticks_left: config::FLARE_TICKS,
    });
    events.push(GameEvent::FlareThrown);
    Ok(())
}

/// Lets flares fly, bounce and burn down.
pub fn burn_flares(state: &mut GameState, ground: &impl Ground) {
    for flare in &mut state.flares {
        flare.ticks_left -= 1;
        flare.velocity.y -= config::GRAVITY * config::TICK_SECONDS;
        let step = flare.velocity * config::TICK_SECONDS;
        let ahead = flare.position + step;
        if ground.height_at(ahead.x, ahead.z) > flare.position.y + 0.3 {
            // Off a wall.
            flare.velocity.x *= -0.3;
            flare.velocity.z *= -0.3;
            continue;
        }
        flare.position = ahead;
        let floor = ground.height_at(ahead.x, ahead.z) + 0.05;
        if flare.position.y < floor {
            flare.position.y = floor;
            flare.velocity *= Vec3::new(0.5, -0.25, 0.5);
            if flare.velocity.length() < 1.0 {
                flare.velocity = Vec3::ZERO;
            }
        }
    }
    state.flares.retain(|flare| flare.ticks_left > 0);
}
