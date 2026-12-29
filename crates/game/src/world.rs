//! The island a game takes place on, and making one without holding up the window.

use std::{
    thread::{self, JoinHandle},
    time::Instant,
};

use glam::Vec3;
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
    /// Room for ore caves and old places, the nearest to the beach first.
    pub places: Vec<Vec3>,
}

/// How many places there are to explore besides the lairs.
const PLACES: usize = 24;

impl Sites {
    /// Scans the whole map, so call it at load time only.
    pub fn find(map: &Heightmap) -> Self {
        if let Some(sites) = map.find_sites() {
            return Self {
                spawn: sites.spawn.into(),
                ship: sites.ship.into(),
                forest: sites.forest.into(),
                cave: sites.cave.into(),
                ruins: sites.ruins.into(),
                places: (map.find_places(&sites, PLACES).into_iter())
                    .map(Vec3::from)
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
    }
}
