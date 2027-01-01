//! The island a game takes place on, and making one without holding up the window.

use std::{
    thread::{self, JoinHandle},
    time::Instant,
};

use glam::{Vec2, Vec3, Vec3Swizzles};
use sim::{BossKind, Zone};
use worldgen::{Heightmap, SEA_LEVEL, WorldConfig};

use crate::{meadow::Meadow, render::TerrainMesh};

pub struct World {
    pub map: Heightmap,
    pub sites: Sites,
}

/// Where things are, on the ground.
#[derive(Debug, Clone, PartialEq)]
pub struct Sites {
    pub spawn: Vec3,
    pub ship: Vec3,
    forest: Vec3,
    cave: Vec3,
    ruins: Vec3,
    /// Room for ore caves and old places, the nearest to the beach first, and then places on the
    /// sea floor.
    pub places: Vec<Vec3>,
    /// For the beacon.
    pub summit: Option<Vec3>,
    /// Where the masked people live.
    pub villages: Vec<Vec3>,
}

/// How many places there are to explore besides the lairs.
const PLACES: usize = 24;
/// How many ships lie on the sea floor, at most.
const SUNKEN: usize = 6;
const VILLAGES: usize = 3;

impl Sites {
    /// Scans the whole map, so call it at load time only.
    pub fn find(map: &Heightmap) -> Self {
        if let Some(sites) = map.find_sites() {
            let places = map.find_places(&sites, PLACES);
            let villages = map.find_villages(&sites, &places, VILLAGES);
            return Self {
                spawn: ashore(map, sites.ship.into()).unwrap_or(sites.spawn.into()),
                ship: sites.ship.into(),
                forest: sites.forest.into(),
                cave: sites.cave.into(),
                ruins: sites.ruins.into(),
                summit: map.find_summit(&sites).map(Vec3::from),
                villages: villages.into_iter().map(Vec3::from).collect(),
                places: (places.into_iter())
                    .map(Vec3::from)
                    .chain(sunken(map, sites.ship.into()))
                    .collect(),
            };
        }
        // Better a badly laid out game than none.
        log::warn!("this island has no room for every site, using a line across it");
        let spawn = map
            .find_spawn_point()
            .unwrap_or([0.0, map.height_at(0.0, 0.0), 0.0]);
        let spawn = Vec3::from(spawn);
        let on_the_way = |way: f32| {
            let at = spawn.lerp(Vec3::ZERO, way);
            at.with_y(map.height_at(at.x, at.z).max(SEA_LEVEL))
        };
        Self {
            spawn,
            ship: on_the_way(0.05),
            forest: on_the_way(0.4),
            cave: on_the_way(0.7),
            ruins: on_the_way(1.0),
            places: Vec::new(),
            summit: None,
            villages: Vec::new(),
        }
    }

    /// The middle of a zone. The beach is where the ship lies, and there are many ore caves.
    pub fn zone(&self, zone: Zone) -> Vec3 {
        match zone {
            Zone::Beach => self.ship,
            Zone::Forest => self.forest,
            Zone::TidalCave => self.cave,
            Zone::Ruins => self.ruins,
            Zone::Caverns => self.places.first().copied().unwrap_or(self.cave),
        }
    }

    pub fn boss(&self, kind: BossKind) -> Vec3 {
        let zone = Zone::ALL
            .into_iter()
            .find(|zone| zone.boss() == Some(kind))
            .expect("every boss has a zone");
        self.zone(zone)
    }
}

/// Where the sea leaves the player: the lowest dry sand near the ship, out of its shadow.
fn ashore(map: &Heightmap, ship: Vec3) -> Option<Vec3> {
    let dry = SEA_LEVEL + map.config().high_tide + 0.1;
    (0..96)
        .filter_map(|i| {
            let way = Vec2::from_angle(i as f32 / 32.0 * std::f32::consts::TAU);
            let at = ship.xz() + way * [10.0, 12.5, 15.0][i / 32];
            let place = Vec3::new(at.x, map.height_at(at.x, at.y), at.y);
            // Nothing steep on the way to the ship.
            let level = (1..8).all(|step| {
                let on = ship.xz().lerp(at, step as f32 / 8.0);
                let height = map.height_at(on.x, on.y);
                height > dry - 0.5 && (height - ship.y).abs() < 2.0
            });
            (place.y > dry && level).then_some(place)
        })
        .min_by(|a, b| a.y.total_cmp(&b.y))
}

/// Gentle places on the sea floor, deep enough to dive for. The nearest to the ship first.
fn sunken(map: &Heightmap, ship: Vec3) -> Vec<Vec3> {
    const WAYS: usize = 72;
    let half = map.config().half_size();
    let mut found: Vec<Vec3> = Vec::new();
    let mut open: Vec<Vec3> = (0..WAYS)
        .filter_map(|way| {
            let out = Vec2::from_angle(way as f32 / WAYS as f32 * std::f32::consts::TAU);
            // From the open sea towards the coast, so that lakes do not count.
            let mut far = half * 1.3;
            while far > half * 0.2 {
                let at = out * far;
                let place = Vec3::new(at.x, map.height_at(at.x, at.y), at.y);
                let inside = at.abs().max_element() < half * 0.95;
                if inside && place.y > SEA_LEVEL - 9.0 {
                    let level = (0..8).all(|i| {
                        let at = at + Vec2::from_angle(i as f32 * 0.785) * 5.0;
                        (map.height_at(at.x, at.y) - place.y).abs() < 1.2
                    });
                    return (level && place.y < SEA_LEVEL - 6.0).then_some(place);
                }
                far -= 4.0;
            }
            None
        })
        .collect();
    open.sort_by(|a, b| a.distance(ship).total_cmp(&b.distance(ship)));
    for place in open {
        if found.len() < SUNKEN && found.iter().all(|other| other.distance(place) > 220.0) {
            found.push(place);
        }
    }
    found
}

/// A new island, and its mesh on the way to the GPU.
pub struct Generated {
    pub world: World,
    pub mesh: TerrainMesh,
    pub meadow: Meadow,
}

impl Generated {
    /// Takes a noticeable part of a second.
    pub fn new(seed: u32) -> Result<Self, String> {
        let start = Instant::now();
        let map = Heightmap::generate(&WorldConfig {
            high_tide: sim::config::TIDE_AMPLITUDE,
            ..WorldConfig::with_seed(seed)
        })
        .map_err(|e| e.to_string())?;
        let generated = start.elapsed().as_millis();
        let sites = Sites::find(&map);
        let placed = start.elapsed().as_millis();
        let (mesh, meadow) = thread::scope(|scope| {
            let meadow = scope.spawn(|| Meadow::grow(&map, sites.ship));
            let mesh = TerrainMesh::build(&map);
            (mesh, meadow.join().expect("plants do not panic"))
        });
        log::info!(
            "island {seed}: terrain {generated} ms, sites {} ms, mesh and plants {} ms",
            placed - generated,
            start.elapsed().as_millis() - placed,
        );
        Ok(Self {
            world: World { map, sites },
            mesh,
            meadow,
        })
    }
}

/// Makes an island on another thread.
pub struct Loader {
    thread: JoinHandle<Result<Generated, String>>,
}

impl Loader {
    pub fn start(seed: u32) -> Self {
        Self {
            thread: thread::spawn(move || Generated::new(seed)),
        }
    }

    pub fn is_finished(&self) -> bool {
        self.thread.is_finished()
    }

    /// Waits for the island if it is not finished yet.
    pub fn finish(self) -> Result<Generated, String> {
        self.thread
            .join()
            .unwrap_or_else(|_| Err("the island generator crashed".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loaded_island_has_every_site_on_its_ground() {
        let Generated { world, .. } = Loader::start(1).finish().unwrap();
        let World { map, sites } = &world;
        assert_eq!(map.config().seed, 1);
        assert_eq!(map.config().high_tide, sim::config::TIDE_AMPLITUDE);
        for at in Zone::ALL.map(|zone| sites.zone(zone)) {
            assert_eq!(at.y, map.height_at(at.x, at.z));
        }
        for (i, a) in BossKind::ALL.iter().enumerate() {
            for b in &BossKind::ALL[i + 1..] {
                assert!(sites.boss(*a).distance(sites.boss(*b)) > 50.0);
            }
        }
        // Within reach of whoever swims there.
        let sunken = sites.places.iter().filter(|at| at.y < -5.0);
        assert!(sunken.clone().count() >= 3);
        assert!(sunken.clone().all(|at| at.y > -sim::config::SWIM_LIMIT));
    }
}
