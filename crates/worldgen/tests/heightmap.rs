mod common;

use std::num::NonZeroUsize;

use common::maps;
use worldgen::{Heightmap, SEA_LEVEL, WorldConfig};

fn bits(map: &Heightmap) -> Vec<u32> {
    map.samples().iter().map(|h| h.to_bits()).collect()
}

#[test]
fn thread_count_does_not_change_a_bit() {
    for seed in [1, 42, u32::MAX] {
        let config = WorldConfig::with_seed(seed);
        let generate = |threads| {
            let threads = NonZeroUsize::new(threads).unwrap();
            bits(&Heightmap::generate_with_threads(&config, threads).unwrap())
        };
        let single = generate(1);
        for threads in [2, 3, 7, 8, 64, 5000] {
            assert!(
                generate(threads) == single,
                "seed {seed}, {threads} threads"
            );
        }
        assert!(bits(&Heightmap::generate(&config).unwrap()) == single);
    }
}

#[test]
fn seeds_give_different_islands() {
    let maps = maps();
    for (i, a) in maps.iter().enumerate() {
        for b in &maps[i + 1..] {
            assert!(bits(a) != bits(b));
        }
    }
}

#[test]
fn dimensions_and_coordinates() {
    let map = &maps()[0];
    assert_eq!(map.samples_per_side(), 1025);
    assert_eq!(map.samples().len(), 1025 * 1025);
    assert_eq!(map.world_coord(0), -512.0);
    assert_eq!(map.world_coord(512), 0.0);
    assert_eq!(map.world_coord(1024), 512.0);
    assert_eq!(map.samples()[3 * 1025 + 7], map.sample(7, 3));
}

#[test]
fn every_height_is_finite_and_in_range() {
    for map in maps() {
        let depth = map.config().seabed_depth;
        for &h in map.samples() {
            assert!(h.is_finite() && (-depth..200.0).contains(&h), "{h}");
        }
    }
}

#[test]
fn border_is_clearly_under_water() {
    for map in maps() {
        let depth = map.config().seabed_depth;
        for i in 0..map.samples_per_side() {
            for h in [
                map.sample(i, 0),
                map.sample(i, 1024),
                map.sample(0, i),
                map.sample(1024, i),
            ] {
                assert_eq!(h, -depth);
            }
        }
    }
}

#[test]
fn land_fraction_and_peak_are_sane() {
    for map in maps() {
        let seed = map.config().seed;
        let samples = map.samples();
        let land = samples.iter().filter(|&&h| h > SEA_LEVEL).count();
        let fraction = land as f32 / samples.len() as f32;
        assert!(
            (0.20..0.50).contains(&fraction),
            "seed {seed}: land {fraction}"
        );

        let (at, peak) = samples
            .iter()
            .copied()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        assert!((80.0..=150.0).contains(&peak), "seed {seed}: peak {peak}");
        let x = map.world_coord(at % 1025);
        let z = map.world_coord(at / 1025);
        assert!(x.hypot(z) < 260.0, "seed {seed}: peak at {x},{z}");
    }
}

#[test]
fn one_landmass_dominates() {
    for map in maps() {
        let side = map.samples_per_side();
        let samples = map.samples();
        let mut seen = vec![false; samples.len()];
        let (mut total, mut largest) = (0, 0);
        for start in 0..samples.len() {
            if seen[start] || samples[start] <= SEA_LEVEL {
                continue;
            }
            seen[start] = true;
            let mut stack = vec![start];
            let mut size = 0;
            while let Some(at) = stack.pop() {
                size += 1;
                // The border is under water, so neighbours of land are always in range.
                for n in [at - 1, at + 1, at - side, at + side] {
                    if !seen[n] && samples[n] > SEA_LEVEL {
                        seen[n] = true;
                        stack.push(n);
                    }
                }
            }
            total += size;
            largest = largest.max(size);
        }
        let share = largest as f32 / total as f32;
        assert!(share > 0.95, "seed {}: {share}", map.config().seed);
    }
}

#[test]
fn beaches_are_gentle() {
    for map in maps() {
        let mut slopes = Vec::new();
        for iz in 0..1025 {
            for ix in 0..1025 {
                if map.sample(ix, iz).abs() < 1.5 {
                    let [x, y, z] = map.sample_normal(ix, iz);
                    slopes.push(x.hypot(z) / y);
                }
            }
        }
        slopes.sort_by(f32::total_cmp);
        assert!(slopes.len() > 5000);
        let median = slopes[slopes.len() / 2];
        let p95 = slopes[slopes.len() * 95 / 100];
        let seed = map.config().seed;
        assert!(median < 0.15, "seed {seed}: median slope {median}");
        assert!(p95 < 0.35, "seed {seed}: p95 slope {p95}");
    }
}

#[test]
fn height_at_interpolates_on_the_documented_triangles() {
    for map in maps() {
        // Cells across the island, including the last cell of the map.
        for (ix, iz) in (0..1024)
            .step_by(37)
            .flat_map(|x| (0..1024).step_by(41).map(move |z| (x, z)))
            .chain([(1023, 1023)])
        {
            let (x, z) = (map.world_coord(ix), map.world_coord(iz));
            let h = |dx, dz| map.sample(ix + dx, iz + dz);
            let check = |fx: f32, fz: f32, expected: f32| {
                let got = map.height_at(x + fx, z + fz);
                assert!((got - expected).abs() < 1e-3, "{got} != {expected}");
            };
            check(0.0, 0.0, h(0, 0));
            check(1.0, 1.0, h(1, 1));
            // The cell centre lies on the diagonal from (x0, z1) to (x1, z0).
            check(0.5, 0.5, 0.5 * (h(1, 0) + h(0, 1)));
            check(0.25, 0.25, 0.5 * h(0, 0) + 0.25 * (h(1, 0) + h(0, 1)));
            check(0.75, 0.75, 0.5 * h(1, 1) + 0.25 * (h(1, 0) + h(0, 1)));
        }
    }
}

#[test]
fn sampling_outside_the_map_is_clamped() {
    let map = &maps()[1];
    let depth = map.config().seabed_depth;
    for v in [-1e30, -513.0, 513.0, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(map.height_at(v, 0.0), -depth);
        assert_eq!(map.height_at(0.0, v), -depth);
        assert_eq!(map.normal_at(v, v), [0.0, 1.0, 0.0]);
    }
    assert!(map.height_at(f32::NAN, f32::NAN).is_finite());
    assert!(map.normal_at(f32::NAN, 0.0).iter().all(|c| c.is_finite()));
}

#[test]
fn normals_are_central_differences() {
    for map in maps() {
        for (ix, iz) in [(512, 512), (400, 600), (650, 480), (1, 1023), (0, 1024)] {
            let n = map.sample_normal(ix, iz);
            let at = map.normal_at(map.world_coord(ix), map.world_coord(iz));
            assert_eq!(n, at);
            let length = n.iter().map(|c| c * c).sum::<f32>().sqrt();
            assert!((length - 1.0).abs() < 1e-5 && n[1] > 0.0);
        }
        let dx = (map.sample(513, 512) - map.sample(511, 512)) / 2.0;
        let dz = (map.sample(512, 513) - map.sample(512, 511)) / 2.0;
        let n = map.sample_normal(512, 512);
        assert!((n[0] / n[1] + dx).abs() < 1e-4);
        assert!((n[2] / n[1] + dz).abs() < 1e-4);
    }
}

#[test]
fn chunk_heights_are_indexed_x_then_z() {
    let map = &maps()[2];
    let heights = map.chunk_heights_xz(7, 9);
    assert_eq!(heights.len(), 65);
    for (x, column) in heights.iter().enumerate() {
        assert_eq!(column.len(), 65);
        for (z, &h) in column.iter().enumerate() {
            assert_eq!(h, map.sample(7 * 64 + x, 9 * 64 + z));
        }
    }
}

#[test]
fn spawn_point_is_dry_gentle_coastal_and_deterministic() {
    for map in maps() {
        let seed = map.config().seed;
        let spawn = map.find_spawn_point().expect("no spawn point");
        assert_eq!(map.find_spawn_point(), Some(spawn));
        let [x, y, z] = spawn;
        assert_eq!(y, map.height_at(x, z));
        assert!((1.0..=6.0).contains(&y), "seed {seed}: height {y}");
        assert!(map.normal_at(x, z)[1] >= 0.985, "seed {seed}");

        let near_water = (-64..=64).any(|dz| {
            (-64..=64).any(|dx| {
                let (dx, dz) = (dx as f32, dz as f32);
                dx.hypot(dz) <= 65.0 && map.height_at(x + dx, z + dz) < SEA_LEVEL
            })
        });
        assert!(near_water, "seed {seed}: spawn is not near the coast");
    }
}

#[test]
fn invalid_configs_are_rejected() {
    let valid = WorldConfig::default();
    assert!(valid.validate().is_ok());
    let cases: [fn(&mut WorldConfig); 7] = [
        |c| c.cells = 1000,
        |c| c.chunk_cells = 60,
        |c| c.chunk_cells = 256,
        |c| c.spacing = 0.0,
        |c| c.seabed_depth = f32::NAN,
        |c| c.edge_fade_end = 1.0,
        |c| c.hills.octaves = 0,
    ];
    for (i, break_it) in cases.iter().enumerate() {
        let mut config = valid.clone();
        break_it(&mut config);
        assert!(Heightmap::generate(&config).is_err(), "case {i}");
    }
}

#[test]
fn island_centre_depends_on_the_seed() {
    let mut centres: Vec<f32> = maps().iter().map(|m| m.sample(512, 512)).collect();
    centres.sort_by(f32::total_cmp);
    assert!(centres.windows(2).all(|w| w[1] - w[0] > 0.1), "{centres:?}");
}
