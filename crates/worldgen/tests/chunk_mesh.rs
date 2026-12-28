mod common;

use common::{maps, small_maps};
use worldgen::{ChunkMesh, Heightmap, LOD_COUNT, build_chunk_mesh};

/// Full-size and small maps: every property here must hold for all layouts.
fn all_maps() -> impl Iterator<Item = &'static Heightmap> {
    maps().iter().chain(small_maps())
}

fn all_chunks(map: &Heightmap) -> impl Iterator<Item = (u32, u32)> {
    let chunks = map.config().chunks_per_side();
    (0..chunks).flat_map(move |cz| (0..chunks).map(move |cx| (cx, cz)))
}

/// Corner, central and off-centre chunks.
fn some_chunks(map: &Heightmap) -> [(u32, u32); 4] {
    let n = map.config().chunks_per_side();
    [
        (0, 0),
        (n / 2 - 1, n / 2),
        (n - 1, n - 1),
        (n / 4, 3 * n / 4),
    ]
}

fn surface_vertices(mesh: &ChunkMesh) -> usize {
    (mesh.quads as usize + 1).pow(2)
}

fn world(map: &Heightmap, chunk: (u32, u32), mesh: &ChunkMesh, v: usize) -> [f32; 3] {
    let [cx, cz] = map.chunk_center(chunk.0, chunk.1);
    let [x, y, z] = mesh.positions[v];
    [x + cx, y, z + cz]
}

fn face_normal(mesh: &ChunkMesh, triangle: &[u16]) -> [f32; 3] {
    let [a, b, c] = [0, 1, 2].map(|i| mesh.positions[usize::from(triangle[i])]);
    let e = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let f = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    [
        e[1] * f[2] - e[2] * f[1],
        e[2] * f[0] - e[0] * f[2],
        e[0] * f[1] - e[1] * f[0],
    ]
}

#[test]
fn counts_attributes_and_bounds() {
    for map in [&maps()[0], &maps()[4]].into_iter().chain(small_maps()) {
        for chunk in all_chunks(map) {
            for lod in 0..LOD_COUNT {
                let mesh = build_chunk_mesh(map, chunk.0, chunk.1, lod);
                let cells = map.config().chunk_cells as usize;
                let half = cells as f32 * map.config().spacing * 0.5;
                let n = cells >> lod;
                assert_eq!(mesh.quads as usize, n);
                assert_eq!(mesh.positions.len(), (n + 1) * (n + 1) + 4 * n);
                assert_eq!(mesh.normals.len(), mesh.positions.len());
                assert_eq!(mesh.indices.len(), 6 * n * n + 24 * n);
                assert!(
                    mesh.indices
                        .iter()
                        .all(|&i| usize::from(i) < mesh.positions.len())
                );
                assert!(mesh.positions.iter().flatten().all(|v| v.is_finite()));
                assert!(mesh.normals.iter().flatten().all(|v| v.is_finite()));
                for axis in 0..3 {
                    let values = mesh.positions.iter().map(|p| p[axis]);
                    assert_eq!(mesh.min[axis], values.clone().fold(f32::MAX, f32::min));
                    assert_eq!(mesh.max[axis], values.fold(f32::MIN, f32::max));
                }
                assert_eq!((mesh.min[0], mesh.max[0]), (-half, half));
                assert_eq!((mesh.min[2], mesh.max[2]), (-half, half));
            }
        }
    }
}

#[test]
fn surface_vertices_come_from_the_heightmap() {
    for map in all_maps() {
        for chunk in some_chunks(map) {
            for lod in 0..LOD_COUNT {
                let mesh = build_chunk_mesh(map, chunk.0, chunk.1, lod);
                for v in 0..surface_vertices(&mesh) {
                    let [x, y, z] = world(map, chunk, &mesh, v);
                    assert_eq!(y, map.height_at(x, z));
                    assert_eq!(mesh.normals[v], map.normal_at(x, z));
                }
            }
        }
    }
}

#[test]
fn surface_winds_up_and_splits_on_the_documented_diagonal() {
    for map in all_maps() {
        for chunk in some_chunks(map) {
            for lod in 0..LOD_COUNT {
                let mesh = build_chunk_mesh(map, chunk.0, chunk.1, lod);
                let n = mesh.quads as usize;
                let cell = (map.config().chunk_cells as usize / n) as f32 * map.config().spacing;
                for triangle in mesh.indices[..6 * n * n].as_chunks::<3>().0 {
                    assert!(face_normal(&mesh, triangle)[1] > 0.0);
                    // The only diagonal edge runs towards +x as z decreases.
                    let p = [0, 1, 2].map(|i| mesh.positions[usize::from(triangle[i])]);
                    let diagonals: Vec<_> = [(0, 1), (1, 2), (2, 0)]
                        .into_iter()
                        .map(|(a, b)| (p[b][0] - p[a][0], p[b][2] - p[a][2]))
                        .filter(|&(dx, dz)| dx != 0.0 && dz != 0.0)
                        .collect();
                    assert_eq!(diagonals.len(), 1);
                    assert_eq!(diagonals[0].0, -diagonals[0].1);
                    assert_eq!(diagonals[0].0.abs(), cell);
                }
            }
        }
    }
}

#[test]
fn lod0_triangles_agree_with_height_at() {
    for map in all_maps() {
        for chunk in some_chunks(map) {
            let mesh = build_chunk_mesh(map, chunk.0, chunk.1, 0);
            let [cx, cz] = map.chunk_center(chunk.0, chunk.1);
            for triangle in mesh.indices[..6 * (mesh.quads as usize).pow(2)]
                .as_chunks::<3>()
                .0
            {
                let p = [0, 1, 2].map(|i| mesh.positions[usize::from(triangle[i])]);
                // Barycentric points, including ones next to each edge.
                for w in [[0.34, 0.33, 0.33], [0.49, 0.49, 0.02], [0.02, 0.49, 0.49]] {
                    let at = |axis| (0..3).map(|i| w[i] * p[i][axis]).sum::<f32>();
                    let height = map.height_at(cx + at(0), cz + at(2));
                    assert!((height - at(1)).abs() < 1e-3);
                }
            }
        }
    }
}

#[test]
fn neighbours_share_identical_edges() {
    for map in all_maps() {
        for lod in 0..LOD_COUNT {
            let chunks = map.config().chunks_per_side();
            let meshes: Vec<_> = all_chunks(map)
                .map(|(cx, cz)| build_chunk_mesh(map, cx, cz, lod))
                .collect();
            let n = (map.config().chunk_cells as usize >> lod) + 1;
            for (cx, cz) in all_chunks(map) {
                let here = &meshes[(cz * chunks + cx) as usize];
                let check = |other: (u32, u32), a: usize, b: usize| {
                    let there = &meshes[(other.1 * chunks + other.0) as usize];
                    let p = world(map, (cx, cz), here, a);
                    let q = world(map, other, there, b);
                    assert_eq!(p.map(f32::to_bits), q.map(f32::to_bits));
                    assert_eq!(here.normals[a], there.normals[b]);
                };
                for t in 0..n {
                    if cx + 1 < chunks {
                        check((cx + 1, cz), t * n + n - 1, t * n);
                    }
                    if cz + 1 < chunks {
                        check((cx, cz + 1), (n - 1) * n + t, t);
                    }
                }
            }
        }
    }
}

/// Lowest point of the skirt under `v`, which must be a surface edge vertex.
fn skirt_bottom(mesh: &ChunkMesh, v: usize) -> f32 {
    let [x, y, z] = mesh.positions[v];
    mesh.positions[surface_vertices(mesh)..]
        .iter()
        .find(|p| p[0] == x && p[2] == z)
        .map(|p| {
            assert!(p[1] < y);
            p[1]
        })
        .expect("edge vertex without skirt")
}

/// Heights along the east (`axis_x`) or south edge of a mesh, or the west/north edge.
fn edge(mesh: &ChunkMesh, axis_x: bool, far: bool) -> Vec<(f32, f32)> {
    let n = mesh.quads as usize + 1;
    (0..n)
        .map(|t| {
            let fixed = if far { n - 1 } else { 0 };
            let v = if axis_x { t * n + fixed } else { fixed * n + t };
            (mesh.positions[v][1], skirt_bottom(mesh, v))
        })
        .collect()
}

/// Interpolates an edge polyline at `s` in `0..=1`.
fn lerp_edge(edge: &[(f32, f32)], s: f32) -> f32 {
    let at = s * (edge.len() - 1) as f32;
    let i = (at as usize).min(edge.len() - 2);
    edge[i].0 + (edge[i + 1].0 - edge[i].0) * (at - i as f32)
}

#[test]
fn skirts_cover_gaps_between_neighbouring_lods() {
    for map in all_maps() {
        let chunks = map.config().chunks_per_side();
        let meshes: Vec<Vec<_>> = (0..LOD_COUNT)
            .map(|lod| {
                all_chunks(map)
                    .map(|(cx, cz)| build_chunk_mesh(map, cx, cz, lod))
                    .collect()
            })
            .collect();
        for (cx, cz) in all_chunks(map) {
            for (axis_x, next) in [(true, (cx + 1, cz)), (false, (cx, cz + 1))] {
                if next.0 >= chunks || next.1 >= chunks {
                    continue;
                }
                for lod in 0..LOD_COUNT as usize - 1 {
                    for (a_lod, b_lod) in [(lod, lod + 1), (lod + 1, lod)] {
                        let a = edge(&meshes[a_lod][(cz * chunks + cx) as usize], axis_x, true);
                        let b = &meshes[b_lod][(next.1 * chunks + next.0) as usize];
                        let b = edge(b, axis_x, false);
                        for step in 0..=512 {
                            let s = step as f32 / 512.0;
                            let (top_a, top_b) = (lerp_edge(&a, s), lerp_edge(&b, s));
                            // The higher side's skirt has to reach the lower surface.
                            let higher = if top_a > top_b { &a } else { &b };
                            let bottoms: Vec<_> =
                                higher.iter().map(|&(_, low)| (low, 0.0)).collect();
                            assert!(lerp_edge(&bottoms, s) <= top_a.min(top_b));
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn skirts_face_away_from_the_chunk() {
    for map in all_maps() {
        for lod in 0..LOD_COUNT {
            let chunk = some_chunks(map)[3];
            let mesh = build_chunk_mesh(map, chunk.0, chunk.1, lod);
            let n = mesh.quads as usize;
            let skirt = &mesh.indices[6 * n * n..];
            assert_eq!(skirt.len(), 24 * n);
            for triangle in skirt.as_chunks::<3>().0 {
                let normal = face_normal(&mesh, triangle);
                let p = [0, 1, 2].map(|i| mesh.positions[usize::from(triangle[i])]);
                let centre = |axis: usize| (p[0][axis] + p[1][axis] + p[2][axis]) / 3.0;
                assert_eq!(normal[1], 0.0);
                assert!(normal[0] * centre(0) + normal[2] * centre(2) > 0.0);
            }
        }
    }
}

#[test]
fn widest_chunks_fit_u16_indices() {
    let map = &small_maps()[0];
    let mesh = build_chunk_mesh(map, 1, 1, 0);
    assert_eq!(map.config().chunk_cells, 240);
    assert_eq!(mesh.positions.len(), 241 * 241 + 4 * 240);
    // Every vertex is referenced, so no index wrapped around.
    let mut used = vec![false; mesh.positions.len()];
    for &i in &mesh.indices {
        used[usize::from(i)] = true;
    }
    assert!(used.iter().all(|&u| u));
}
