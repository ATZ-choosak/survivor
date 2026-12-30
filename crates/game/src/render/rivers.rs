//! Rivers and waterfalls: strips of water along the courses that the world generator laid, and
//! the spray below the falls.

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};
use wgpu::util::DeviceExt;
use worldgen::River;

use super::{Layer, PipelineBuilder};
use crate::camera::Frustum;

pub const SHADER: &str = concat!(
    include_str!("shaders/bed.wgsl"),
    include_str!("shaders/ripples.wgsl"),
    include_str!("shaders/rivers.wgsl")
);
pub const SPRAY_SHADER: &str = include_str!("shaders/spray.wgsl");

/// Vertices from one bank to the other, and rows of one fall.
const ACROSS: usize = 5;
const FALL_ROWS: usize = 9;
/// How far the water reaches under the banks.
const UNDER: f32 = 1.1;
/// Clouds of spray per fall.
const CLOUDS: usize = 7;
/// Points of a river that are culled together.
const PIECE: usize = 48;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
struct Vertex {
    position: [f32; 3],
    /// Metres from the middle, and seconds that the water took to get here.
    flow: [f32; 2],
    /// Direction of the current as `x` and `z`, its steepness, and 1 where it falls freely.
    current: [f32; 4],
}

const VERTEX: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32x4];

/// A cloud of spray: its place, its size, and a number of its own.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
struct Cloud {
    place: [f32; 3],
    size: f32,
    seed: f32,
}

const CLOUD: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32, 2 => Float32];

/// A piece of a river that is seen or not.
struct Piece {
    min: Vec3,
    max: Vec3,
    indices: std::ops::Range<u32>,
}

#[derive(Default)]
struct Mesh {
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
    pieces: Vec<Piece>,
    clouds: Vec<Cloud>,
}

impl Mesh {
    fn new(rivers: &[River]) -> Self {
        let mut mesh = Self::default();
        for river in rivers {
            mesh.add(river);
        }
        mesh
    }

    /// `half_width` is that of the strip, which goes on under the banks.
    fn row(&mut self, at: Vec2, level: f32, half_width: f32, current: [f32; 4], seconds: f32) {
        let side = Vec2::new(-current[1], current[0]);
        for i in 0..ACROSS {
            let aside = (i as f32 / (ACROSS - 1) as f32 * 2.0 - 1.0) * half_width;
            let place = at + side * aside;
            self.vertices.push(Vertex {
                position: [place.x, level, place.y],
                flow: [aside, seconds],
                current,
            });
        }
    }

    /// Joins the last two rows.
    fn join(&mut self) {
        let end = self.vertices.len() as u32;
        let across = ACROSS as u32;
        let (above, below) = (end - 2 * across, end - across);
        for i in 0..across - 1 {
            self.indices.extend([
                above + i,
                below + i,
                above + i + 1,
                above + i + 1,
                below + i,
                below + i + 1,
            ]);
        }
    }

    fn finish(&mut self, first_vertex: usize, first_index: usize) {
        let (mut min, mut max) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for vertex in &self.vertices[first_vertex..] {
            min = min.min(vertex.position.into());
            max = max.max(vertex.position.into());
        }
        self.pieces.push(Piece {
            min,
            max,
            indices: first_index as u32..self.indices.len() as u32,
        });
    }

    fn add(&mut self, river: &River) {
        let points = &river.points;
        let mut seconds = 0.0;
        let mut start = (self.vertices.len(), self.indices.len());
        for (i, point) in points.iter().enumerate() {
            let at = Vec2::from(point.at);
            let before = Vec2::from(points[i.saturating_sub(1)].at);
            let after = &points[(i + 1).min(points.len() - 1)];
            let ahead = (Vec2::from(after.at) - before).normalize_or(Vec2::X);
            let steep = if point.falls {
                0.0
            } else {
                ((point.level - after.level) / 2.0).clamp(0.0, 1.0)
            };
            let current = [ahead.x, ahead.y, steep, 0.0];
            // There are no banks beside the edge of a fall.
            let under = if point.falls { -0.35 } else { UNDER };
            self.row(at, point.level, point.half_width + under, current, seconds);
            if i > 0 {
                self.join();
            }
            if point.falls {
                seconds = self.fall(point.level, after, at, ahead, point.half_width, seconds);
            } else {
                seconds += 2.0 / (0.7 + 5.0 * steep);
            }
            if i % PIECE == PIECE - 1 || i + 1 == points.len() {
                self.finish(start.0, start.1);
                // The next piece starts with the row that this one ends with.
                start = (self.vertices.len() - ACROSS, self.indices.len());
            }
        }
    }

    /// Water that leaves the edge at the speed of the river and drops in an arc.
    fn fall(
        &mut self,
        top: f32,
        below: &worldgen::RiverPoint,
        at: Vec2,
        ahead: Vec2,
        half_width: f32,
        mut seconds: f32,
    ) -> f32 {
        let height = top - below.level;
        for row in 0..FALL_ROWS {
            let down = row as f32 / (FALL_ROWS - 1) as f32;
            // Falls with the square of the time, so the way ahead goes with the root.
            let out = 0.35 + (0.7 + 0.09 * height) * down.sqrt();
            let current = [ahead.x, ahead.y, 1.0, 1.0];
            // Narrower than the river, between the rocks at the edge.
            let width = (half_width * (0.86 + 0.10 * down)).max(0.6);
            let level = top - (height + 0.1) * down * down.sqrt().max(0.55);
            self.row(at + ahead * out, level, width, current, seconds);
            self.join();
            seconds += height / (FALL_ROWS as f32 * 7.0);
        }
        let foot = at + ahead * (1.2 + 0.09 * height);
        let side = ahead.perp();
        for i in 0..CLOUDS {
            let part = i as f32 / (CLOUDS - 1) as f32 * 2.0 - 1.0;
            let place = foot + side * (part * half_width * 0.9) + ahead * (i % 3) as f32 * 0.8;
            self.clouds.push(Cloud {
                place: [place.x, below.level, place.y],
                size: 0.9 + 0.22 * height,
                seed: i as f32 * 0.37 + foot.x.fract().abs(),
            });
        }
        seconds
    }
}

pub struct RiverPipelines {
    water: wgpu::RenderPipeline,
    spray: wgpu::RenderPipeline,
}

impl RiverPipelines {
    pub fn new(device: &wgpu::Device, pipelines: &PipelineBuilder) -> Self {
        Self {
            water: pipelines.build(
                device,
                "rivers",
                SHADER,
                &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &VERTEX,
                })],
                Default::default(),
                Layer::Transparent,
            ),
            spray: pipelines.build(
                device,
                "spray",
                SPRAY_SHADER,
                &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Cloud>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &CLOUD,
                })],
                wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    ..Default::default()
                },
                Layer::Overlay,
            ),
        }
    }
}

/// The rivers of one island on the GPU.
pub struct Rivers {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    clouds: wgpu::Buffer,
    cloud_count: u32,
    pieces: Vec<Piece>,
}

impl Rivers {
    pub fn new(device: &wgpu::Device, rivers: &[River]) -> Self {
        let mesh = Mesh::new(rivers);
        let buffer = |label, bytes: &[u8], usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                // An island without rivers still needs something to bind.
                contents: if bytes.is_empty() { &[0; 64] } else { bytes },
                usage,
            })
        };
        Self {
            vertices: buffer(
                "river vertices",
                bytemuck::cast_slice(&mesh.vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: buffer(
                "river indices",
                bytemuck::cast_slice(&mesh.indices),
                wgpu::BufferUsages::INDEX,
            ),
            clouds: buffer(
                "spray",
                bytemuck::cast_slice(&mesh.clouds),
                wgpu::BufferUsages::VERTEX,
            ),
            cloud_count: mesh.clouds.len() as u32,
            pieces: mesh.pieces,
        }
    }

    /// Expects the globals bind group to be set, and the terrain to be drawn. Returns the
    /// triangles drawn.
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipelines: &RiverPipelines,
        view: &Frustum,
    ) -> u32 {
        pass.set_pipeline(&pipelines.water);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        let mut triangles = 0;
        for piece in &self.pieces {
            if view.intersects(piece.min, piece.max) {
                pass.draw_indexed(piece.indices.clone(), 0, 0..1);
                triangles += piece.indices.len() as u32 / 3;
            }
        }
        triangles
    }

    /// Draw this after everything that the spray hangs in front of.
    pub fn draw_spray(&self, pass: &mut wgpu::RenderPass<'_>, pipelines: &RiverPipelines) -> u32 {
        if self.cloud_count == 0 {
            return 0;
        }
        pass.set_pipeline(&pipelines.spray);
        pass.set_vertex_buffer(0, self.clouds.slice(..));
        pass.draw(0..4, 0..self.cloud_count);
        2 * self.cloud_count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use worldgen::{Heightmap, WorldConfig};

    #[test]
    fn vertex_layouts_match_the_structs() {
        use std::mem::offset_of;
        assert_eq!(size_of::<Vertex>(), 36);
        assert_eq!(
            VERTEX.map(|a| a.offset as usize),
            [
                offset_of!(Vertex, position),
                offset_of!(Vertex, flow),
                offset_of!(Vertex, current)
            ]
        );
        assert_eq!(size_of::<Cloud>(), 20);
        assert_eq!(
            CLOUD.map(|a| a.offset as usize),
            [
                offset_of!(Cloud, place),
                offset_of!(Cloud, size),
                offset_of!(Cloud, seed)
            ]
        );
    }

    #[test]
    fn every_river_is_one_strip_that_runs_down() {
        let map = Heightmap::generate(&WorldConfig::with_seed(3)).unwrap();
        let mesh = Mesh::new(map.rivers());
        let falls = map.rivers().iter().flat_map(|r| &r.points);
        let falls = falls.filter(|p| p.falls).count();
        assert_eq!(mesh.clouds.len(), falls * CLOUDS);
        let points: usize = map.rivers().iter().map(|r| r.points.len()).sum();
        let rows = points + falls * FALL_ROWS;
        assert_eq!(mesh.vertices.len(), rows * ACROSS);
        let strips = rows - map.rivers().len();
        assert_eq!(mesh.indices.len(), strips * (ACROSS - 1) * 6);
        let drawn: usize = mesh.pieces.iter().map(|p| p.indices.len()).sum();
        assert_eq!(drawn, mesh.indices.len());
        for piece in &mesh.pieces {
            for i in piece.indices.clone() {
                let vertex = &mesh.vertices[mesh.indices[i as usize] as usize];
                let at = Vec3::from(vertex.position);
                assert!(at.cmpge(piece.min).all() && at.cmple(piece.max).all());
            }
        }
        for rows in mesh.vertices.chunks(ACROSS).collect::<Vec<_>>().windows(2) {
            // A new river starts at 0 seconds.
            if rows[1][0].flow[1] > 0.0 {
                assert!(rows[1][0].position[1] <= rows[0][0].position[1] + 0.11);
            }
        }
    }
}
