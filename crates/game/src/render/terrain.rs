//! Island rendering: every chunk at every LOD lives in one vertex buffer, and all chunks share
//! one index range per LOD. The CPU culls chunks and picks their LOD each frame.

use std::ops::Range;

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use worldgen::{Heightmap, LOD_COUNT, build_chunk_mesh};

use super::{DEPTH_FORMAT, DrawStats, Layer, PipelineBuilder};
use crate::camera::Frustum;

pub const SHADER: &str = concat!(
    include_str!("shaders/ground.wgsl"),
    include_str!("shaders/terrain.wgsl")
);

const LODS: usize = LOD_COUNT as usize;

/// LOD `n` is used up to `LOD_REACH[n]` chunk sides away; the last LOD has no limit. With 64 m
/// chunks that is 128, 256 and 512 m.
///
/// Skirts only hide a difference of one LOD between neighbours. That always holds: distances
/// to neighbouring chunks differ by at most one chunk side (see [`chunk_distance`]), while
/// every LOD in between two others covers at least two. The terrain detail setting scales the
/// distances, so its factor must be at least 0.5.
const LOD_REACH: [f32; LODS - 1] = [2.0, 4.0, 8.0];

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
struct Vertex {
    /// Index of the terrain sample along x and z over the whole map. The shader turns it into a
    /// world position, so chunks sharing an edge get identical coordinates there.
    grid: [u16; 2],
    height: f32,
    /// `x` and `z` of the unit normal as snorm; `y` is always positive.
    normal: [i16; 2],
}

const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Uint16x2, 1 => Float32, 2 => Snorm16x2];

struct Chunk {
    /// World bounds over all LODs, skirts included.
    min: Vec3,
    max: Vec3,
    /// Start of this chunk's vertices at each LOD.
    base_vertex: [i32; LODS],
}

/// The whole island ready for upload.
pub struct TerrainMesh {
    vertices: Vec<Vertex>,
    indices: Vec<u16>,
    layout: Layout,
}

/// Where the parts of the island are, in the world and in its buffers.
struct Layout {
    index_ranges: [Range<u32>; LODS],
    chunks: Vec<Chunk>,
    chunk_side: f32,
    /// Highest point of the island.
    top: f32,
}

impl Layout {
    /// The chunks inside `frustum`, each with its LOD.
    fn visible<'a>(
        &'a self,
        frustum: &'a Frustum,
        lods: LodChoice,
    ) -> impl Iterator<Item = (&'a Chunk, usize)> {
        self.chunks
            .iter()
            .filter(|chunk| frustum.intersects(chunk.min, chunk.max))
            .map(move |chunk| {
                let distance = chunk_distance(lods.camera, chunk.min, chunk.max, self.top);
                let lod = lod_at(distance, self.chunk_side, lods.scale) + lods.coarser;
                (chunk, lod.min(LODS - 1))
            })
    }

    fn triangles(&self, lod: usize) -> u32 {
        self.index_ranges[lod].len() as u32 / 3
    }
}

impl TerrainMesh {
    pub fn build(map: &Heightmap) -> Self {
        let config = map.config();
        let side = config.chunks_per_side();
        let mut mesh = Self {
            vertices: Vec::new(),
            indices: Vec::new(),
            layout: Layout {
                index_ranges: Default::default(),
                chunks: Vec::with_capacity((side * side) as usize),
                chunk_side: config.chunk_cells as f32 * config.spacing,
                top: f32::NEG_INFINITY,
            },
        };
        // Rows of chunks on every core, then behind each other in the same order as ever.
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get() as u32);
        let rows = side.div_ceil(threads.min(side));
        let parts: Vec<Self> = std::thread::scope(|scope| {
            let bands: Vec<_> = (0..side)
                .step_by(rows as usize)
                .map(|first| {
                    let mut part = mesh.empty();
                    scope.spawn(move || {
                        for cz in first..(first + rows).min(side) {
                            for cx in 0..side {
                                part.add_chunk(map, cx, cz);
                            }
                        }
                        part
                    })
                })
                .collect();
            (bands.into_iter())
                .map(|band| band.join().expect("chunks do not panic"))
                .collect()
        });
        mesh.vertices
            .reserve_exact(parts.iter().map(|part| part.vertices.len()).sum());
        for part in parts {
            let first = mesh.vertices.len() as i32;
            mesh.vertices.extend_from_slice(&part.vertices);
            mesh.layout.top = mesh.layout.top.max(part.layout.top);
            (mesh.layout.chunks).extend(part.layout.chunks.into_iter().map(|mut chunk| {
                chunk.base_vertex = chunk.base_vertex.map(|vertex| vertex + first);
                chunk
            }));
            if mesh.indices.is_empty() {
                mesh.indices = part.indices;
                mesh.layout.index_ranges = part.layout.index_ranges;
            }
        }
        mesh
    }

    fn empty(&self) -> Self {
        Self {
            vertices: Vec::new(),
            indices: Vec::new(),
            layout: Layout {
                index_ranges: Default::default(),
                chunks: Vec::new(),
                ..self.layout
            },
        }
    }

    fn add_chunk(&mut self, map: &Heightmap, cx: u32, cz: u32) {
        let config = map.config();
        let [center_x, center_z] = map.chunk_center(cx, cz);
        let center = Vec3::new(center_x, 0.0, center_z);
        let half_cells = (config.chunk_cells / 2) as f32;
        let grid = |chunk: u32, local: f32| {
            (chunk * config.chunk_cells) as u16
                + (local / config.spacing + half_cells).round() as u16
        };

        let mut chunk = Chunk {
            min: Vec3::INFINITY,
            max: Vec3::NEG_INFINITY,
            base_vertex: [0; LODS],
        };
        for lod in 0..LODS {
            let mesh = build_chunk_mesh(map, cx, cz, lod as u32);
            chunk.min = chunk.min.min(center + Vec3::from(mesh.min));
            chunk.max = chunk.max.max(center + Vec3::from(mesh.max));
            chunk.base_vertex[lod] = self.vertices.len() as i32;
            self.vertices
                .extend(mesh.positions.iter().zip(&mesh.normals).map(
                    |(&[x, height, z], &[normal_x, _, normal_z])| Vertex {
                        grid: [grid(cx, x), grid(cz, z)],
                        height,
                        normal: [snorm16(normal_x), snorm16(normal_z)],
                    },
                ));

            // Indices depend only on the LOD, so the first chunk's serve all of them.
            if self.layout.chunks.is_empty() {
                let start = self.indices.len() as u32;
                self.indices.extend_from_slice(&mesh.indices);
                self.layout.index_ranges[lod] = start..self.indices.len() as u32;
            }
        }
        self.layout.top = self.layout.top.max(chunk.max.y);
        self.layout.chunks.push(chunk);
    }

    /// Bytes of GPU memory taken by the vertex and index buffers.
    pub fn gpu_bytes(&self) -> usize {
        size_of_val(&self.vertices[..]) + size_of_val(&self.indices[..])
    }
}

fn snorm16(v: f32) -> i16 {
    (v * f32::from(i16::MAX)).round() as i16
}

/// Distance that decides a chunk's LOD: from the camera to the chunk's square, at the height
/// of the highest terrain if the camera is above that.
///
/// Using one height for all chunks keeps LODs of neighbours close. Distances to their own
/// bounding boxes could jump between a cliff top and the beach below it.
fn chunk_distance(camera: Vec3, min: Vec3, max: Vec3, top: f32) -> f32 {
    let nearest = camera.clamp(min, max);
    let above = (camera.y - top).max(0.0);
    Vec3::new(camera.x - nearest.x, above, camera.z - nearest.z).length()
}

/// `scale` stretches the ranges, see [`crate::settings::TerrainDetail::lod_scale`].
fn lod_at(distance: f32, chunk_side: f32, scale: f32) -> usize {
    LOD_REACH
        .iter()
        .take_while(|&&reach| distance > reach * scale * chunk_side)
        .count()
}

/// Draws terrain; the island itself comes separately, because it can change.
pub struct TerrainPipelines {
    main: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
}

impl TerrainPipelines {
    /// `shadow_layout` is the pipeline layout for drawing into the shadow maps.
    pub fn new(
        device: &wgpu::Device,
        pipelines: &PipelineBuilder,
        shadow_layout: &wgpu::PipelineLayout,
    ) -> Self {
        let buffers = [Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &VERTEX_ATTRIBUTES,
        })];
        Self {
            main: pipelines.build(
                device,
                "terrain",
                SHADER,
                &buffers,
                wgpu::PrimitiveState {
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: Some(wgpu::Face::Back),
                    ..Default::default()
                },
                Layer::Solid,
            ),
            shadow: shadow_pipeline(device, shadow_layout, &buffers),
        }
    }
}

/// One island on the GPU.
pub struct Terrain {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    layout: Layout,
}

/// How to pick the LOD of a chunk.
#[derive(Debug, Clone, Copy)]
pub struct LodChoice {
    pub camera: Vec3,
    /// See [`lod_at`].
    pub scale: f32,
    /// This many LODs coarser than the distance asks for.
    pub coarser: usize,
}

impl Terrain {
    pub fn new(device: &wgpu::Device, mesh: TerrainMesh) -> Self {
        Self {
            vertices: device.create_buffer_init(&BufferInitDescriptor {
                label: Some("terrain vertices"),
                contents: bytemuck::cast_slice(&mesh.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            }),
            indices: device.create_buffer_init(&BufferInitDescriptor {
                label: Some("terrain indices"),
                contents: bytemuck::cast_slice(&mesh.indices),
                usage: wgpu::BufferUsages::INDEX,
            }),
            layout: mesh.layout,
        }
    }

    /// Draws the chunks inside `frustum`. Expects the globals bind group to be set.
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipelines: &TerrainPipelines,
        frustum: &Frustum,
        lods: LodChoice,
    ) -> DrawStats {
        pass.set_pipeline(&pipelines.main);
        self.draw_chunks(pass, frustum, lods)
    }

    /// Draws the chunks inside the volume of one shadow map, seen by the main camera or not.
    /// Expects a pass from [`super::shadow::ShadowMaps::begin`].
    ///
    /// LODs still follow from the distance to the main camera: a chunk then casts shadows from
    /// the same surface that receives them. Casters that are coarser than that have to sink
    /// below it, or they would shadow it in patches.
    pub fn draw_shadow(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipelines: &TerrainPipelines,
        volume: &Frustum,
        lods: LodChoice,
    ) -> DrawStats {
        pass.set_pipeline(&pipelines.shadow);
        self.draw_chunks(pass, volume, lods)
    }

    fn draw_chunks(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        frustum: &Frustum,
        lods: LodChoice,
    ) -> DrawStats {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);

        let mut stats = DrawStats::default();
        for (chunk, lod) in self.layout.visible(frustum, lods) {
            stats.chunks += 1;
            stats.triangles += self.layout.triangles(lod);
            let indices = self.layout.index_ranges[lod].clone();
            pass.draw_indexed(indices, chunk.base_vertex[lod], 0..1);
        }
        stats
    }
}

fn shadow_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::include_wgsl!("shaders/shadow.wgsl"));
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("terrain shadow"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers,
        },
        primitive: wgpu::PrimitiveState {
            front_face: wgpu::FrontFace::Ccw,
            // Only slopes facing away from the light cast shadows. Light that enters a hill also
            // leaves it, so nothing is missed, and lit slopes cannot shadow themselves.
            cull_mode: Some(wgpu::Face::Front),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Greater),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: None,
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        camera::Camera,
        render::shadow::{cascade, shadow_plan},
        settings::{Level, Quality, TerrainDetail},
    };
    use worldgen::WorldConfig;

    /// For an island of 2 by 2 km.
    const TRIANGLE_BUDGET: u32 = 600_000;

    fn island(seed: u32) -> (Heightmap, TerrainMesh) {
        let map = Heightmap::generate(&WorldConfig::with_seed(seed)).unwrap();
        let mesh = TerrainMesh::build(&map);
        (map, mesh)
    }

    fn lods(mesh: &TerrainMesh, camera: Vec3, scale: f32) -> Vec<usize> {
        mesh.layout
            .chunks
            .iter()
            .map(|chunk| {
                let distance = chunk_distance(camera, chunk.min, chunk.max, mesh.layout.top);
                lod_at(distance, mesh.layout.chunk_side, scale)
            })
            .collect()
    }

    /// Camera positions over, on, under, beside and far above the island.
    fn cameras() -> impl Iterator<Item = Vec3> {
        let across = (-20..=20).map(|i| i as f32 * 37.3);
        let heights = [
            -50.0, 1.7, 60.0, 110.0, 200.0, 239.0, 300.0, 390.0, 600.0, 2000.0,
        ];
        heights.into_iter().flat_map(move |y| {
            let across = across.clone();
            across
                .clone()
                .flat_map(move |x| across.clone().map(move |z| Vec3::new(x, y, z)))
        })
    }

    #[test]
    fn vertex_layout_matches_the_struct() {
        assert_eq!(size_of::<Vertex>(), 12);
        let offsets = VERTEX_ATTRIBUTES.map(|attribute| attribute.offset as usize);
        assert_eq!(
            offsets,
            [
                std::mem::offset_of!(Vertex, grid),
                std::mem::offset_of!(Vertex, height),
                std::mem::offset_of!(Vertex, normal),
            ]
        );
    }

    #[test]
    fn all_chunks_share_the_indices_of_their_lod() {
        let (map, mesh) = island(3);
        let side = map.config().chunks_per_side();
        for lod in 0..LODS {
            let range = &mesh.layout.index_ranges[lod];
            let shared = &mesh.indices[range.start as usize..range.end as usize];
            for cz in 0..side {
                for cx in 0..side {
                    let own = build_chunk_mesh(&map, cx, cz, lod as u32);
                    assert!(own.indices == shared, "chunk {cx},{cz} lod {lod}");
                }
            }
        }
    }

    #[test]
    fn packed_vertices_keep_position_and_normal() {
        let (map, mesh) = island(2);
        let config = map.config();
        for (cx, cz) in [(0, 0), (15, 15), (7, 9)] {
            let chunk = &mesh.layout.chunks[(cz * config.chunks_per_side() + cx) as usize];
            let [center_x, center_z] = map.chunk_center(cx, cz);
            for lod in 0..LODS {
                let source = build_chunk_mesh(&map, cx, cz, lod as u32);
                let packed = &mesh.vertices[chunk.base_vertex[lod] as usize..];
                for (i, position) in source.positions.iter().enumerate() {
                    // The same arithmetic as terrain.wgsl.
                    let [x, z] = packed[i]
                        .grid
                        .map(|g| f32::from(g) * config.spacing - config.half_size());
                    let expected = [position[0] + center_x, position[1], position[2] + center_z];
                    assert_eq!([x, packed[i].height, z], expected);

                    let [nx, nz] = packed[i].normal.map(|n| f32::from(n) / 32767.0);
                    let ny = (1.0 - nx * nx - nz * nz).sqrt();
                    let normal = Vec3::from(source.normals[i]);
                    assert!(normal.distance(Vec3::new(nx, ny, nz)) < 1e-3);
                }
            }
        }
    }

    #[test]
    fn lod_ranges_match_the_plan() {
        let lods =
            [0.0, 128.0, 129.0, 256.0, 257.0, 512.0, 513.0, 9000.0].map(|d| lod_at(d, 64.0, 1.0));
        assert_eq!(lods, [0, 0, 1, 1, 2, 2, 3, 3]);
    }

    #[test]
    fn neighbours_never_differ_by_more_than_one_lod() {
        let (map, mesh) = island(1);
        let side = map.config().chunks_per_side() as usize;
        let mut boundaries = 0;
        let scales = TerrainDetail::ALL.map(TerrainDetail::lod_scale);
        for (camera, scale) in cameras().flat_map(|c| scales.map(|scale| (c, scale))) {
            let lods = lods(&mesh, camera, scale);
            for (i, &lod) in lods.iter().enumerate() {
                let east = (i % side + 1 < side).then(|| lods[i + 1]);
                let south = lods.get(i + side).copied();
                for neighbour in [east, south].into_iter().flatten() {
                    assert!(lod.abs_diff(neighbour) <= 1, "camera at {camera}");
                    boundaries += u32::from(lod != neighbour);
                }
            }
        }
        assert!(boundaries > 0);
    }

    #[test]
    fn whole_island_fits_the_triangle_budget_before_culling() {
        for seed in [1, 2] {
            let (_, mesh) = island(seed);
            let most = cameras()
                .map(|camera| {
                    lods(&mesh, camera, 1.0)
                        .into_iter()
                        .map(|lod| mesh.layout.index_ranges[lod].len() as u32 / 3)
                        .sum::<u32>()
                })
                .max()
                .unwrap();
            assert!(most <= TRIANGLE_BUDGET, "{most} triangles");
        }
    }

    /// What one frame draws of the island in a quality level: on screen, and in all shadow maps
    /// if every one of them is updated.
    fn frame_triangles(mesh: &TerrainMesh, camera: &Camera, level: Level) -> (u32, u32) {
        const ASPECT: f32 = 16.0 / 9.0;
        let quality = Quality::preset(level);
        let count = |frustum: &Frustum, coarser| {
            let lods = LodChoice {
                camera: camera.position,
                scale: quality.terrain.lod_scale(),
                coarser,
            };
            (mesh.layout.visible(frustum, lods))
                .map(|(_, lod)| mesh.layout.triangles(lod))
                .sum::<u32>()
        };
        let to_light = Vec3::new(0.7, 0.5, 0.3).normalize();
        let shadows = shadow_plan(quality.shadows);
        let casters = shadows
            .cascades
            .iter()
            .map(|plan| {
                let cascade = cascade(camera, ASPECT, to_light, plan, shadows.resolution);
                count(&Frustum::new(&cascade.from_world), plan.coarser)
            })
            .sum();
        (count(&Frustum::new(&camera.view_proj(ASPECT)), 0), casters)
    }

    #[test]
    fn every_level_draws_no_more_than_it_may() {
        let (map, mesh) = island(2);
        let mut most = [(0, 0); 4];
        for i in 0..400 {
            let (x, z) = (
                (i % 20) as f32 * 80.0 - 760.0,
                (i / 20) as f32 * 80.0 - 760.0,
            );
            let y = map.height_at(x, z).max(0.0) + if i % 3 == 0 { 40.0 } else { 1.7 };
            let camera = Camera::new(Vec3::new(x, y, z), i as f32 * 0.7, -0.1);
            for (level, most) in Level::ALL.into_iter().zip(&mut most) {
                let (seen, casters) = frame_triangles(&mesh, &camera, level);
                *most = (most.0.max(seen), most.1.max(casters));
            }
        }
        println!("most triangles on screen and in shadow maps: {most:?}");
        let limits = [
            (210_000, 0),
            (250_000, 220_000),
            (TRIANGLE_BUDGET, 950_000),
            (TRIANGLE_BUDGET, 1_500_000),
        ];
        for (most, limit) in most.into_iter().zip(limits) {
            assert!(
                most.0 <= limit.0 && most.1 <= limit.1,
                "{most:?} > {limit:?}"
            );
        }
    }
}
