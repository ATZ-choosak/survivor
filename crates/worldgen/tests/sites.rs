use std::{collections::VecDeque, num::NonZeroUsize};

use worldgen::{Heightmap, Sites, WorldConfig};

fn all(sites: &Sites) -> [[f32; 3]; 5] {
    [
        sites.spawn,
        sites.ship,
        sites.forest,
        sites.cave,
        sites.ruins,
    ]
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

/// Walks a 2 m grid from the spawn point with the climbing limit of the game rules, and returns
/// whether it comes within 3 m of `goal`.
fn can_walk(map: &Heightmap, start: [f32; 3], goal: [f32; 3]) -> bool {
    const STEP: f32 = 2.0;
    let half = map.config().half_size();
    let side = (2.0 * half / STEP) as i32;
    let mut seen = vec![false; (side * side) as usize];
    let cell = |v: f32| ((v + half) / STEP) as i32;
    let mut queue = VecDeque::from([(cell(start[0]), cell(start[2]))]);
    while let Some((cx, cz)) = queue.pop_front() {
        let (x, z) = (cx as f32 * STEP - half, cz as f32 * STEP - half);
        if (x - goal[0]).hypot(z - goal[2]) < 3.0 {
            return true;
        }
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (nx, nz) = (cx + dx, cz + dz);
            if !(0..side).contains(&nx) || !(0..side).contains(&nz) {
                continue;
            }
            let there = map.height_at(nx as f32 * STEP - half, nz as f32 * STEP - half);
            let rise = there - map.height_at(x, z);
            let index = (nz * side + nx) as usize;
            if !seen[index] && rise <= STEP && there > -1.2 {
                seen[index] = true;
                queue.push_back((nx, nz));
            }
        }
    }
    false
}

#[test]
fn every_seed_has_all_sites_apart_and_within_reach() {
    let check = |seed: u32| {
        let map =
            Heightmap::generate_with_threads(&WorldConfig::with_seed(seed), NonZeroUsize::MIN)
                .unwrap();
        let sites = map
            .find_sites()
            .unwrap_or_else(|| panic!("seed {seed} has no room"));
        assert_eq!(map.find_sites(), Some(sites));
        assert_eq!(Some(sites.spawn), map.find_spawn_point());
        for at in all(&sites) {
            assert_eq!(at[1], map.height_at(at[0], at[2]));
            assert!(can_walk(&map, sites.spawn, at), "seed {seed}: {at:?}");
        }
        assert!((10.0..=30.0).contains(&distance(sites.spawn, sites.ship)));
        assert!(sites.ship[1] >= map.config().high_tide);
        let tide = map.config().high_tide;
        assert!(
            (-tide..tide).contains(&sites.cave[1]),
            "never floods or never dries"
        );
        let places = map.find_places(&sites, 24);
        assert!(places.len() >= 20, "seed {seed}: {} places", places.len());
        assert_eq!(places, map.find_places(&sites, 24));
        for (i, &at) in places.iter().enumerate() {
            assert!(at[1] == map.height_at(at[0], at[2]) && at[1] > tide);
            assert!(
                places[..i]
                    .iter()
                    .chain(&all(&sites))
                    .all(|&other| distance(at, other) > 100.0)
            );
        }
        let zones = [sites.spawn, sites.forest, sites.cave, sites.ruins];
        for (i, &a) in zones.iter().enumerate() {
            for &b in &zones[i + 1..] {
                assert!(distance(a, b) >= 100.0, "seed {seed}: {a:?} {b:?}");
            }
        }
    };
    let next = std::sync::atomic::AtomicU32::new(0);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                loop {
                    let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if seed >= 48 {
                        break;
                    }
                    check(seed);
                }
            });
        }
    });
}
