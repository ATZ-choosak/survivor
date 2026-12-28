use std::hint::black_box;
use std::time::Duration;

use criterion::{Criterion, criterion_group, criterion_main};
use worldgen::{Heightmap, LOD_COUNT, WorldConfig, build_chunk_mesh};

fn benches(c: &mut Criterion) {
    let config = WorldConfig::default();
    c.bench_function("generate_heightmap_2049", |b| {
        b.iter(|| Heightmap::generate(black_box(&config)).unwrap());
    });

    let map = Heightmap::generate(&config).unwrap();
    let chunks = config.chunks_per_side();
    c.bench_function("mesh_all_chunks_all_lods", |b| {
        b.iter(|| {
            for lod in 0..LOD_COUNT {
                for cz in 0..chunks {
                    for cx in 0..chunks {
                        black_box(build_chunk_mesh(black_box(&map), cx, cz, lod));
                    }
                }
            }
        });
    });

    c.bench_function("find_spawn_point", |b| {
        b.iter(|| black_box(&map).find_spawn_point());
    });
}

criterion_group! {
    name = group;
    config = Criterion::default()
        .sample_size(10)
        .warm_up_time(Duration::from_secs(1))
        .measurement_time(Duration::from_secs(4));
    targets = benches
}
criterion_main!(group);
