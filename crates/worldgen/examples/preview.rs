//! Writes a shaded top-down view of an island as a 24-bit BMP (north/-Z up, +X right).
//!
//! `cargo run -p worldgen --release --example preview -- <out.bmp> [seed]`

use std::io::{BufWriter, Write};

use worldgen::{Heightmap, SEA_LEVEL, WorldConfig};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let path = args.next().ok_or("usage: preview <out.bmp> [seed]")?;
    let seed = args.next().map_or(Ok(1), |s| s.parse())?;

    let map = Heightmap::generate(&WorldConfig::with_seed(seed))?;
    let mut marks = Vec::new();
    if let Some(sites) = map.find_sites() {
        marks.extend([
            (sites.spawn, [230, 20, 20]),
            (sites.forest, [255, 160, 0]),
            (sites.cave, [255, 0, 255]),
            (sites.ruins, [160, 0, 255]),
        ]);
        let places = map.find_places(&sites, 24);
        println!("{} places", places.len());
        marks.extend(places.into_iter().map(|at| (at, [255, 255, 0])));
    }
    write_bmp(&path, &map, &marks)?;
    for river in map.rivers() {
        let falls: Vec<_> = (river.points.windows(2))
            .filter(|p| p[0].falls)
            .map(|p| (p[0].level - p[1].level).round())
            .collect();
        println!(
            "river {} m from {:.0} m, falls {falls:?}",
            river.points.len() * 2,
            river.points[0].level
        );
    }

    let samples = map.samples();
    let land = samples.iter().filter(|&&h| h > SEA_LEVEL).count();
    let peak = samples.iter().copied().fold(f32::MIN, f32::max);
    println!(
        "seed {seed}: land {:.1}%, peak {peak:.1} m",
        100.0 * land as f32 / samples.len() as f32
    );
    Ok(())
}

fn write_bmp(path: &str, map: &Heightmap, sites: &[([f32; 3], [u8; 3])]) -> std::io::Result<()> {
    let side = map.samples_per_side();
    let row_bytes = (side * 3).next_multiple_of(4);
    let data_size = row_bytes * side;
    let mut out = BufWriter::new(std::fs::File::create(path)?);

    out.write_all(b"BM")?;
    for v in [54 + data_size as u32, 0, 54, 40, side as u32, side as u32] {
        out.write_all(&v.to_le_bytes())?;
    }
    out.write_all(&1u16.to_le_bytes())?;
    out.write_all(&24u16.to_le_bytes())?;
    for v in [0, data_size as u32, 2835, 2835, 0, 0] {
        out.write_all(&v.to_le_bytes())?;
    }

    let mut row = vec![0u8; row_bytes];
    // BMP rows run bottom-up, so start at the largest z.
    for iz in (0..side).rev() {
        for ix in 0..side {
            let [r, g, b] = color(map, ix, iz, sites);
            row[ix * 3..ix * 3 + 3].copy_from_slice(&[b, g, r]);
        }
        out.write_all(&row)?;
    }
    out.flush()
}

fn color(map: &Heightmap, ix: usize, iz: usize, sites: &[([f32; 3], [u8; 3])]) -> [u8; 3] {
    for &([x, _, z], color) in sites {
        let d = (map.world_coord(ix) - x).hypot(map.world_coord(iz) - z);
        if d < 9.0 {
            return color;
        }
    }
    let height = map.sample(ix, iz);
    let at = (map.world_coord(ix), map.world_coord(iz));
    if let Some(level) = map.river_at(at.0, at.1) {
        let falls = (map.rivers().iter().flat_map(|river| &river.points))
            .any(|p| p.falls && (p.at[0] - at.0).hypot(p.at[1] - at.1) < 7.0);
        return if falls {
            [255, 255, 255]
        } else if level < 0.2 {
            [70, 170, 190]
        } else {
            [40, 110, 220]
        };
    }
    let [nx, ny, nz] = map.sample_normal(ix, iz);
    let base: [f32; 3] = if height <= SEA_LEVEL {
        let depth = (-height / map.config().seabed_depth).clamp(0.0, 1.0);
        return [
            (70.0 - 55.0 * depth) as u8,
            (170.0 - 120.0 * depth) as u8,
            (190.0 - 80.0 * depth) as u8,
        ];
    } else if height < 3.0 {
        [220.0, 204.0, 150.0]
    } else if ny < 0.74 {
        [125.0, 115.0, 105.0]
    } else if height > 135.0 {
        [245.0, 245.0, 250.0]
    } else {
        let t = height / 90.0;
        [80.0 + 50.0 * t, 145.0 - 35.0 * t, 60.0 + 20.0 * t]
    };
    // Sun from the north-west, 45 degrees up.
    let light = (-0.5 * nx + 0.707 * ny - 0.5 * nz).max(0.0);
    base.map(|c| (c * (0.35 + 0.9 * light)).min(255.0) as u8)
}
