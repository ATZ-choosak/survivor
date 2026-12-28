use crate::heightmap::Heightmap;

/// Number of levels of detail. LOD `n` keeps every `2^n`-th sample.
pub const LOD_COUNT: u32 = 4;

/// Extra skirt depth in metres beyond the largest measured gap.
const SKIRT_MARGIN: f32 = 0.5;

/// Triangle list of one chunk at one LOD.
///
/// `x` and `z` of the positions are relative to [`Heightmap::chunk_center`]; `y` is the world
/// height. The first `(quads + 1)^2` vertices are the surface grid, row-major with rows along
/// `z`; its `6 * quads^2` indices come first. Skirt vertices and indices follow.
#[derive(Debug, Clone, PartialEq)]
pub struct ChunkMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u16>,
    /// Local bounds of all positions, skirt included.
    pub min: [f32; 3],
    pub max: [f32; 3],
    /// Surface grid quads per side.
    pub quads: u32,
    /// How far the skirt hangs below the surface edge.
    pub skirt_depth: f32,
}

/// Builds the mesh of chunk `(cx, cz)` at `lod`.
///
/// # Panics
///
/// If the chunk is out of range or `lod >= LOD_COUNT`.
pub fn build_chunk_mesh(map: &Heightmap, cx: u32, cz: u32, lod: u32) -> ChunkMesh {
    let config = map.config();
    let chunks = config.chunks_per_side();
    assert!(cx < chunks && cz < chunks, "chunk out of range");
    assert!(lod < LOD_COUNT, "lod out of range");

    let cells = config.chunk_cells as usize;
    let step = 1usize << lod;
    let n = cells / step;
    let (x0, z0) = (cx as usize * cells, cz as usize * cells);

    let vertex_count = (n + 1) * (n + 1) + 4 * n;
    let mut positions = Vec::with_capacity(vertex_count);
    let mut normals = Vec::with_capacity(vertex_count);
    let mut indices = Vec::with_capacity(6 * n * n + 24 * n);
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];

    let local = |i: usize| ((i * step) as f32 - (cells / 2) as f32) * config.spacing;
    for j in 0..=n {
        for i in 0..=n {
            let (ix, iz) = (x0 + i * step, z0 + j * step);
            let position = [local(i), map.sample(ix, iz), local(j)];
            grow(&mut min, &mut max, position);
            positions.push(position);
            normals.push(map.sample_normal(ix, iz));
        }
    }

    // Validation caps chunk_cells at 240, so every index fits.
    let index = |i: usize, j: usize| (j * (n + 1) + i) as u16;
    for j in 0..n {
        for i in 0..n {
            let (p00, p_x1) = (index(i, j), index(i + 1, j));
            let (p_z1, p11) = (index(i, j + 1), index(i + 1, j + 1));
            indices.extend_from_slice(&[p00, p_z1, p_x1, p_z1, p11, p_x1]);
        }
    }

    // Perimeter in the order that makes the skirt face away from the chunk.
    let perimeter = |k: usize| {
        let (side, t) = (k / n, k % n);
        match side {
            0 => index(t, 0),
            1 => index(n, t),
            2 => index(n - t, n),
            _ => index(0, n - t),
        }
    };
    let skirt_depth = skirt_depth(map, x0, z0, cells, step);
    let first_skirt = positions.len();
    for k in 0..4 * n {
        let top = usize::from(perimeter(k));
        let [x, y, z] = positions[top];
        let bottom = [x, y - skirt_depth, z];
        grow(&mut min, &mut max, bottom);
        positions.push(bottom);
        normals.push(normals[top]);
    }
    for k in 0..4 * n {
        let next = (k + 1) % (4 * n);
        let (a, b) = (perimeter(k), perimeter(next));
        let (a_low, b_low) = ((first_skirt + k) as u16, (first_skirt + next) as u16);
        indices.extend_from_slice(&[a, b, a_low, b, b_low, a_low]);
    }

    ChunkMesh {
        positions,
        normals,
        indices,
        min,
        max,
        quads: n as u32,
        skirt_depth,
    }
}

fn grow(min: &mut [f32; 3], max: &mut [f32; 3], p: [f32; 3]) {
    for axis in 0..3 {
        min[axis] = min[axis].min(p[axis]);
        max[axis] = max[axis].max(p[axis]);
    }
}

/// Deepest crack that can open along this chunk's edges against a neighbour one LOD finer or
/// coarser, measured from the heights, plus [`SKIRT_MARGIN`].
fn skirt_depth(map: &Heightmap, x0: usize, z0: usize, cells: usize, step: usize) -> f32 {
    let neighbour_steps = [
        (step > 1).then_some(step / 2),
        (step < 1 << (LOD_COUNT - 1)).then_some(step * 2),
    ];
    let edges: [&dyn Fn(usize) -> f32; 4] = [
        &|t| map.sample(x0 + t, z0),
        &|t| map.sample(x0 + t, z0 + cells),
        &|t| map.sample(x0, z0 + t),
        &|t| map.sample(x0 + cells, z0 + t),
    ];

    let mut gap = 0.0f32;
    for edge in edges {
        // Height at `t` of the edge polyline that keeps every `s`-th sample.
        let line = |t: usize, s: usize| {
            let start = (t / s * s).min(cells - s);
            let f = (t - start) as f32 / s as f32;
            edge(start) + (edge(start + s) - edge(start)) * f
        };
        for other in neighbour_steps.into_iter().flatten() {
            for t in 0..=cells {
                gap = gap.max((line(t, step) - line(t, other)).abs());
            }
        }
    }
    gap + SKIRT_MARGIN
}
