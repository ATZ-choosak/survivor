mod common;

use std::num::NonZeroUsize;

use common::maps;
use worldgen::{Heightmap, NoiseLayer, SEA_LEVEL, WorldConfig, build_chunk_mesh};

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
    assert_eq!(map.samples_per_side(), 2049);
    assert_eq!(map.samples().len(), 2049 * 2049);
    assert_eq!(map.world_coord(0), -1024.0);
    assert_eq!(map.world_coord(1024), 0.0);
    assert_eq!(map.world_coord(2048), 1024.0);
    assert_eq!(map.samples()[3 * 2049 + 7], map.sample(7, 3));
}

#[test]
fn every_height_is_finite_and_in_range() {
    for map in maps() {
        let depth = map.config().seabed_depth;
        for &h in map.samples() {
            assert!(h.is_finite() && (-depth..300.0).contains(&h), "{h}");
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
                map.sample(i, 2048),
                map.sample(0, i),
                map.sample(2048, i),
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
        assert!((170.0..=280.0).contains(&peak), "seed {seed}: peak {peak}");
        let x = map.world_coord(at % 2049);
        let z = map.world_coord(at / 2049);
        assert!(x.hypot(z) < 520.0, "seed {seed}: peak at {x},{z}");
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
        for iz in 0..2049 {
            for ix in 0..2049 {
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
        for (ix, iz) in (0..2048)
            .step_by(37)
            .flat_map(|x| (0..2048).step_by(41).map(move |z| (x, z)))
            .chain([(2047, 2047)])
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
    for v in [-1e30, -1025.0, 1025.0, f32::INFINITY, f32::NEG_INFINITY] {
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
        for (ix, iz) in [(1024, 1024), (800, 1200), (1300, 960), (1, 2047), (0, 2048)] {
            let n = map.sample_normal(ix, iz);
            let at = map.normal_at(map.world_coord(ix), map.world_coord(iz));
            assert_eq!(n, at);
            let length = n.iter().map(|c| c * c).sum::<f32>().sqrt();
            assert!((length - 1.0).abs() < 1e-5 && n[1] > 0.0);
        }
        let dx = (map.sample(1025, 1024) - map.sample(1023, 1024)) / 2.0;
        let dz = (map.sample(1024, 1025) - map.sample(1024, 1023)) / 2.0;
        let n = map.sample_normal(1024, 1024);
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
        assert!((2.0..=6.0).contains(&y), "seed {seed}: height {y}");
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

/// FNV-1a (64 bit) taking each height's `u32` bit pattern as one input unit, in
/// [`Heightmap::samples`] order.
fn fingerprint(map: &Heightmap) -> u64 {
    map.samples().iter().fold(0xcbf2_9ce4_8422_2325, |hash, h| {
        (hash ^ u64::from(h.to_bits())).wrapping_mul(0x0100_0000_01b3)
    })
}

/// A failure here means that existing saves, which store only the seed, now load a different
/// island. Raise `GENERATOR_VERSION` whenever these values change.
#[test]
fn golden_output_is_unchanged() {
    for (seed, expected) in [(1, 0x0a9b_83c3_9227_1fa8), (42, 0x6ffe_e7b9_d772_25e0)] {
        let map = maps().iter().find(|m| m.config().seed == seed).unwrap();
        let actual = fingerprint(map);
        assert_eq!(actual, expected, "seed {seed} is now {actual:#018x}");
    }
}

/// The full island at a sixteenth of the resolution.
fn coarse(seed: u32) -> WorldConfig {
    WorldConfig {
        cells: 128,
        spacing: 16.0,
        chunk_cells: 8,
        ..WorldConfig::with_seed(seed)
    }
}

/// These seeds hash to a layer seed next to `i32::MAX`, which overflowed inside
/// `fastnoise-lite`. Only builds with overflow checks, such as the test profile, panic.
#[test]
fn seeds_near_the_noise_seed_limit_generate() {
    for seed in [561_677_400, 879_147_066, 1_085_045_213] {
        let map = Heightmap::generate(&coarse(seed)).unwrap();
        assert!(map.samples().iter().all(|h| h.is_finite()), "seed {seed}");
    }
}

type Case = (&'static str, fn(&mut WorldConfig));

#[test]
fn every_bound_is_enforced() {
    // Each entry breaks one bound; the text must appear in the error.
    let cases: &[Case] = &[
        ("chunk_cells", |c| c.chunk_cells = 0),
        ("chunk_cells", |c| c.chunk_cells = 60),
        ("chunk_cells", |c| c.chunk_cells = 248),
        ("cells must", |c| c.cells = 0),
        ("cells must", |c| c.cells = 1000),
        ("cells must", |c| c.cells = 8256),
        ("spacing", |c| c.spacing = 1e-40),
        ("spacing", |c| c.spacing = 0.09),
        ("spacing", |c| c.spacing = 16.1),
        ("spacing", |c| c.spacing = 1e37),
        ("seabed_depth", |c| c.seabed_depth = 0.9),
        ("seabed_depth", |c| c.seabed_depth = 501.0),
        ("seabed_depth", |c| c.seabed_depth = f32::NAN),
        ("shore_radius", |c| c.shore_radius = 0.04),
        ("shore_radius", |c| c.shore_radius = 1.1),
        ("beach_slope", |c| c.beach_slope = 0.0009),
        ("beach_slope", |c| c.beach_slope = 1.1),
        ("hill_inland_width", |c| c.hill_inland_width = 0.9),
        ("hill_inland_width", |c| c.hill_inland_width = 10_001.0),
        ("mountain_inland_width", |c| c.mountain_inland_width = 0.9),
        ("mountain_inland_width", |c| {
            c.mountain_inland_width = 10_001.0
        }),
        ("hill_height", |c| c.hill_height = -0.1),
        ("hill_height", |c| c.hill_height = 201.0),
        ("mountain_height", |c| c.mountain_height = -0.1),
        ("mountain_height", |c| c.mountain_height = 1001.0),
        ("crest_radius", |c| c.crest_radius = -0.1),
        ("crest_radius", |c| c.crest_radius = 25.1),
        ("warp_amplitude", |c| c.warp_amplitude = -0.1),
        ("warp_amplitude", |c| c.warp_amplitude = 1001.0),
        ("warp_amplitude", |c| c.warp_amplitude = 1e30),
        ("high_tide", |c| c.high_tide = -0.1),
        ("high_tide", |c| c.high_tide = 10.1),
        ("high_tide", |c| c.high_tide = f32::INFINITY),
        ("edge fade", |c| c.edge_fade_start = -0.1),
        ("edge fade", |c| c.edge_fade_start = c.edge_fade_end),
        ("edge fade", |c| c.edge_fade_end = 1.0),
        ("octaves", |c| c.hills.octaves = 0),
        ("octaves", |c| c.mountains.octaves = 11),
        ("octaves", |c| c.warp.octaves = 140),
        ("frequency", |c| c.hills.frequency = 0.9e-5),
        ("frequency", |c| c.mountains.frequency = 1.1),
        ("lacunarity", |c| c.warp.lacunarity = 0.9),
        ("lacunarity", |c| c.hills.lacunarity = 4.1),
        ("lacunarity", |c| c.hills.lacunarity = 10.0),
        ("gain", |c| c.mountains.gain = 0.009),
        ("gain", |c| c.warp.gain = 1.1),
        ("finest noise octave", |c| {
            (c.hills.frequency, c.hills.lacunarity, c.hills.octaves) = (1.0, 4.0, 6);
        }),
    ];
    assert!(WorldConfig::default().validate().is_ok());
    for (i, (expected, break_it)) in cases.iter().enumerate() {
        let mut config = WorldConfig::default();
        break_it(&mut config);
        let error = Heightmap::generate(&config)
            .expect_err(expected)
            .to_string();
        assert!(error.contains(expected), "case {i}: {error}");
    }
}

#[test]
fn configs_at_the_limits_give_finite_maps_and_meshes() {
    let layer = |frequency, octaves, lacunarity, gain| NoiseLayer {
        frequency,
        octaves,
        lacunarity,
        gain,
    };
    let lowest = |seed| WorldConfig {
        spacing: 0.1,
        seabed_depth: 1.0,
        shore_radius: 0.05,
        beach_slope: 0.001,
        hill_inland_width: 1.0,
        mountain_inland_width: 1.0,
        hill_height: 0.0,
        mountain_height: 0.0,
        warp_amplitude: 0.0,
        high_tide: 0.0,
        hills: layer(1e-5, 1, 1.0, 0.01),
        mountains: layer(1e-5, 1, 1.0, 0.01),
        warp: layer(1e-5, 1, 1.0, 0.01),
        ..coarse(seed)
    };
    // The largest map, with noise at both ends of the finest-octave limit.
    let highest = |seed| WorldConfig {
        cells: 8192,
        chunk_cells: 128,
        spacing: 16.0,
        seabed_depth: 500.0,
        shore_radius: 1.0,
        beach_slope: 1.0,
        hill_inland_width: 10_000.0,
        mountain_inland_width: 10_000.0,
        hill_height: 200.0,
        mountain_height: 1000.0,
        warp_amplitude: 1000.0,
        high_tide: 10.0,
        hills: layer(1.0, 10, 2.0, 1.0),
        mountains: layer(1000.0 / 262_144.0, 10, 4.0, 1.0),
        warp: layer(1.0, 5, 4.0, 1.0),
        ..WorldConfig::with_seed(seed)
    };
    // The largest map is too slow to generate here, so its noise and ranges run on a grid
    // with the same extent: 16 m * 8192 = 128 km.
    let highest_extent = |seed| WorldConfig {
        cells: 512,
        spacing: 16.0,
        chunk_cells: 64,
        ..highest(seed)
    };
    for seed in [1, 42, u32::MAX] {
        assert!(highest(seed).validate().is_ok());
        for config in [lowest(seed), highest_extent(seed)] {
            let map = Heightmap::generate(&config).unwrap();
            assert!(map.samples().iter().all(|h| h.is_finite()));
            assert_eq!(map.sample(0, 0), -config.seabed_depth);
            let middle = config.chunks_per_side() / 2;
            let mesh = build_chunk_mesh(&map, middle, middle, 0);
            assert!(mesh.positions.iter().flatten().all(|v| v.is_finite()));
            assert!(mesh.normals.iter().flatten().all(|v| v.is_finite()));
        }
    }
}

#[test]
fn island_centre_depends_on_the_seed() {
    let mut centres: Vec<f32> = maps().iter().map(|m| m.sample(1024, 1024)).collect();
    centres.sort_by(f32::total_cmp);
    assert!(centres.windows(2).all(|w| w[1] - w[0] > 0.1), "{centres:?}");
}

/// Folded ridge lines bent by 2.4 m or more here, and drew as sawteeth.
#[test]
fn crests_are_smooth_enough_for_the_grid() {
    for map in maps() {
        let side = map.config().samples_per_side();
        let h = |x: usize, z: usize| map.samples()[z * side + x];
        for z in 1..side - 1 {
            for x in 1..side - 1 {
                let at = (map.world_coord(x), map.world_coord(z));
                if near_river(map, at) {
                    continue;
                }
                let bend_x = h(x - 1, z) + h(x + 1, z) - 2.0 * h(x, z);
                let bend_z = h(x, z - 1) + h(x, z + 1) - 2.0 * h(x, z);
                let bend = bend_x.abs().max(bend_z.abs());
                assert!(bend < 1.3, "seed {}: {bend} at {x}, {z}", map.config().seed);
            }
        }
    }
}

/// Whether a river has cut the ground here.
fn near_river(map: &Heightmap, (x, z): (f32, f32)) -> bool {
    (map.rivers().iter())
        .flat_map(|river| &river.points)
        .any(|p| (p.at[0] - x).abs() < 40.0 && (p.at[1] - z).abs() < 40.0)
}

#[test]
fn rivers_run_downhill_between_banks_to_the_sea() {
    for map in maps() {
        let seed = map.config().seed;
        let rivers = map.rivers();
        assert!(rivers.len() >= 4, "seed {seed}: {} rivers", rivers.len());
        let falls = (rivers.iter().flat_map(|r| &r.points))
            .filter(|p| p.falls)
            .count();
        assert!(falls >= 8, "seed {seed}: {falls} falls");
        let mut mouths = 0;
        for river in rivers {
            assert!(river.points.windows(2).all(|p| p[1].level <= p[0].level));
            let last = river.points[river.points.len() - 1];
            mouths += u32::from(last.level < -1.0);
            for pair in river.points.windows(2) {
                let ([x, z], [next_x, next_z]) = (pair[0].at, pair[1].at);
                assert!((next_x - x).hypot(next_z - z) < 2.5);
                assert!(
                    map.height_at(x, z) < pair[0].level + 0.05,
                    "seed {seed}: dry at {:?}, {} of {}",
                    pair[0],
                    map.height_at(x, z),
                    river.points.len()
                );
            }
        }
        assert!(mouths >= 3, "seed {seed}: {mouths} mouths");
        // Water never stands next to lower ground, except where it falls.
        let falling: Vec<[f32; 2]> = (rivers.iter().flat_map(|r| &r.points))
            .filter(|p| p.falls)
            .map(|p| p.at)
            .collect();
        let mut wet = 0;
        let mut spills = 0;
        for iz in 1..2048 {
            for ix in 1..2048 {
                let (x, z) = (map.world_coord(ix), map.world_coord(iz));
                let Some(level) = map.river_at(x, z) else {
                    continue;
                };
                wet += 1;
                for (dx, dz) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                    let open = map.river_at(x + dx, z + dz).is_none()
                        && map.height_at(x + dx, z + dz) < level - 0.35;
                    let falls = (falling.iter()).any(|at| (at[0] - x).hypot(at[1] - z) < 14.0);
                    spills += u32::from(open && !falls && level >= 0.5);
                }
            }
        }
        assert!(wet > 5_000, "seed {seed}: {wet}"); // At most a trickle where two rivers meet.
        assert!(spills * 1000 < wet, "seed {seed}: {spills} of {wet} spill");
    }
}
