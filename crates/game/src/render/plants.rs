//! Trees, rocks and small plants, drawn as instances of a few meshes that are made once.

use std::mem::offset_of;

use glam::{Vec3, Vec3Swizzles};
use sim::{Building, GridCell, Node, NodeKind};
use wgpu::util::DeviceExt;

use super::{DEPTH_FORMAT, Layer, PipelineBuilder};
use crate::{
    camera::Frustum,
    meadow::{CELL, KINDS, Meadow, Sprout},
    models::{self, DETAILS, Mesh, Plant, Vertex},
    settings::PlantQuality,
};

pub const SHADER: &str = include_str!("shaders/plant.wgsl");
pub const SHADOW_SHADER: &str = include_str!("shaders/plant_shadow.wgsl");

pub const VERTEX: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x3];
const SPROUT: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![3 => Float32x4, 4 => Float32x4];

/// Room for the trees and rocks of an island, once for the view and once for the shadows.
const MOST_NODES: usize = 6144;
/// Trees further away than this throw shadows of their simple mesh.
const NEAR_SHADOWS: f32 = 40.0;
const FAR_SHADOWS: f32 = 170.0;

/// Part of the shared index buffer.
#[derive(Debug, Clone, Copy)]
pub struct Part {
    first: u32,
    end: u32,
    base: i32,
}

impl Part {
    /// Returns the triangles drawn.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, instances: std::ops::Range<u32>) -> u32 {
        if instances.is_empty() {
            return 0;
        }
        pass.draw_indexed(self.first..self.end, self.base, instances.clone());
        (self.end - self.first) / 3 * instances.len() as u32
    }
}

/// Meshes behind each other in one pair of buffers.
pub struct Library {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    pub parts: Vec<Part>,
}

impl Library {
    pub fn new(device: &wgpu::Device, label: &str, meshes: impl Iterator<Item = Mesh>) -> Self {
        let mut all = Mesh::default();
        let mut parts = Vec::new();
        for mesh in meshes {
            let first = all.indices.len() as u32;
            let base = all.vertices.len() as i32;
            all.vertices.extend(mesh.vertices);
            all.indices.extend(mesh.indices);
            parts.push(Part {
                first,
                end: all.indices.len() as u32,
                base,
            });
        }
        let buffer = |contents, usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        Self {
            vertices: buffer(
                bytemuck::cast_slice(&all.vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: buffer(
                bytemuck::cast_slice(&all.indices),
                wgpu::BufferUsages::INDEX,
            ),
            parts,
        }
    }

    pub fn bind(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
    }
}

pub fn vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: size_of::<Vertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &VERTEX,
    }
}

/// How much is drawn of the small plants.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlantPlan {
    /// They have shrunk to nothing this far from the camera.
    pub reach: f32,
    /// Share of them that is drawn at all.
    pub density: f32,
    /// Distances at which trees change to the middle and to the far mesh.
    pub trees: [f32; 2],
}

pub const fn plan(quality: PlantQuality) -> PlantPlan {
    match quality {
        PlantQuality::Few => PlantPlan {
            reach: 24.0,
            density: 0.35,
            trees: [10.0, 45.0],
        },
        PlantQuality::Some => PlantPlan {
            reach: 40.0,
            density: 0.65,
            trees: [18.0, 70.0],
        },
        PlantQuality::Many => PlantPlan {
            reach: 60.0,
            density: 1.0,
            trees: [30.0, 110.0],
        },
        PlantQuality::Lush => PlantPlan {
            reach: 90.0,
            density: 1.0,
            trees: [50.0, 170.0],
        },
    }
}

/// Meshes that nodes are drawn with. [`Plant::ALL`] starts with them.
const NODE_PLANTS: usize = 6;

pub struct Plants {
    view: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    /// One part per plant and level of detail.
    library: Library,
    nodes: wgpu::Buffer,
    /// By plant and detail; reused every frame.
    seen: [[Vec<Sprout>; DETAILS]; NODE_PLANTS],
    /// The same for shadows, which have a near and a far mesh.
    casting: [[Vec<Sprout>; 2]; NODE_PLANTS],
}

/// The small plants of one island.
pub struct MeadowBuffer {
    meadow: Meadow,
    sprouts: wgpu::Buffer,
    /// Where buildings stand and nothing grows.
    covered: Vec<GridCell>,
}

impl MeadowBuffer {
    pub fn new(device: &wgpu::Device, meadow: Meadow) -> Self {
        Self {
            sprouts: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("meadow"),
                contents: if meadow.sprouts.is_empty() {
                    &[0; size_of::<Sprout>()]
                } else {
                    bytemuck::cast_slice(&meadow.sprouts)
                },
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            }),
            meadow,
            covered: Vec::new(),
        }
    }

    /// Removes the plants under new buildings and brings them back where one is gone.
    pub fn make_room(&mut self, queue: &wgpu::Queue, buildings: &[Building]) {
        let cells = || buildings.iter().map(|building| building.cell);
        if cells().eq(self.covered.iter().copied()) {
            return;
        }
        for cell in &self.covered {
            if !cells().any(|other| other == *cell) {
                self.show(queue, *cell, true);
            }
        }
        for cell in cells() {
            if !self.covered.contains(&cell) {
                self.show(queue, cell, false);
            }
        }
        self.covered.clear();
        self.covered.extend(cells());
    }

    fn show(&self, queue: &wgpu::Queue, cell: GridCell, visible: bool) {
        /// Leaves hang over the edge.
        const MARGIN: f32 = 0.35;
        let centre = cell.centre();
        for square in &self.meadow.cells {
            let nearest = centre.clamp(square.min.xz(), square.max.xz());
            if cell.distance(nearest) > MARGIN {
                continue;
            }
            for i in square.ends[0]..square.ends[KINDS.len()] {
                let sprout = &self.meadow.sprouts[i as usize];
                if cell.distance(sprout.place.xz()) < MARGIN {
                    let scale = if visible { sprout.scale } else { 0.0 };
                    let at = i as usize * size_of::<Sprout>() + offset_of!(Sprout, scale);
                    queue.write_buffer(&self.sprouts, at as u64, bytemuck::bytes_of(&scale));
                }
            }
        }
    }
}

impl Plants {
    pub fn new(
        device: &wgpu::Device,
        pipelines: &PipelineBuilder,
        shadow_layout: &wgpu::PipelineLayout,
    ) -> Self {
        let buffers = [
            Some(vertex_layout()),
            Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Sprout>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &SPROUT,
            }),
        ];
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("plant shadow"),
            source: wgpu::ShaderSource::Wgsl(SHADOW_SHADER.into()),
        });
        // Leaves have two sides, so nothing is culled.
        let primitive = wgpu::PrimitiveState::default();
        Self {
            view: pipelines.build(device, "plants", SHADER, &buffers, primitive, Layer::Solid),
            shadow: device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("plant shadow"),
                layout: Some(shadow_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &buffers,
                },
                primitive,
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Greater),
                    stencil: Default::default(),
                    // Away from the light, which is towards 0 in reverse-Z.
                    bias: wgpu::DepthBiasState {
                        constant: -2,
                        slope_scale: -2.0,
                        clamp: 0.0,
                    },
                }),
                multisample: Default::default(),
                fragment: None,
                multiview_mask: None,
                cache: None,
            }),
            library: Library::new(
                device,
                "plants",
                Plant::ALL
                    .into_iter()
                    .flat_map(|plant| (0..DETAILS).map(move |detail| plant.mesh(detail))),
            ),
            nodes: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("trees"),
                size: (3 * MOST_NODES * size_of::<Sprout>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            seen: Default::default(),
            casting: Default::default(),
        }
    }

    /// Sorts out which trees and rocks this frame needs. `struck` shakes one of them.
    pub fn upload(
        &mut self,
        queue: &wgpu::Queue,
        nodes: &[Node],
        struck: Option<(usize, f32)>,
        camera: Vec3,
        view: &Frustum,
        plan: &PlantPlan,
    ) {
        self.seen.iter_mut().flatten().for_each(Vec::clear);
        self.casting.iter_mut().flatten().for_each(Vec::clear);
        for (index, node) in nodes.iter().take(MOST_NODES).enumerate() {
            let distance = node.position.distance(camera);
            let Some((plant, mut sprout)) = sprout(node) else {
                continue;
            };
            if let Some((shaken, age)) = struck
                && shaken == index
            {
                sprout.lean = 0.035 * (age * 38.0).sin() * (1.0 - age / 0.5).max(0.0);
            }
            let slot = Plant::ALL.iter().position(|p| *p == plant).unwrap_or(0);
            let wide = Vec3::new(7.0, 1.0, 7.0);
            let top = Vec3::new(7.0, 15.0, 7.0);
            if view.intersects(node.position - wide, node.position + top) {
                let detail = plan.trees.iter().filter(|limit| distance > **limit).count();
                self.seen[slot][detail].push(sprout);
            }
            if distance < FAR_SHADOWS {
                self.casting[slot][usize::from(distance > NEAR_SHADOWS)].push(sprout);
            }
        }
        let mut at = 0;
        let mut write = |sprouts: &Vec<Sprout>| {
            let offset = (at * size_of::<Sprout>()) as u64;
            queue.write_buffer(&self.nodes, offset, bytemuck::cast_slice(sprouts));
            at += sprouts.len();
        };
        self.seen.iter().flatten().for_each(&mut write);
        self.casting.iter().flatten().for_each(&mut write);
    }

    /// Expects the globals bind group to be set. Returns the triangles drawn.
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        meadow: &MeadowBuffer,
        camera: Vec3,
        view: &Frustum,
        plan: &PlantPlan,
    ) -> u32 {
        pass.set_pipeline(&self.view);
        self.library.bind(pass);
        pass.set_vertex_buffer(1, self.nodes.slice(..));
        let mut triangles = 0;
        let mut at = 0;
        for (plant, details) in self.seen.iter().enumerate() {
            for (detail, sprouts) in details.iter().enumerate() {
                let end = at + sprouts.len() as u32;
                triangles += self.library.parts[plant * DETAILS + detail].draw(pass, at..end);
                at = end;
            }
        }

        pass.set_vertex_buffer(1, meadow.sprouts.slice(..));
        for cell in &meadow.meadow.cells {
            let nearest = camera.clamp(cell.min, cell.max);
            let distance = nearest.distance(camera);
            if distance > plan.reach || !view.intersects(cell.min, cell.max) {
                continue;
            }
            let detail = match distance {
                d if d < CELL * 0.4 => 0,
                d if d < CELL * 1.6 => 1,
                _ => 2,
            };
            for (kind, plant) in KINDS.into_iter().enumerate() {
                let (first, end) = (cell.ends[kind], cell.ends[kind + 1]);
                let count = ((end - first) as f32 * plan.density) as u32;
                let part = plant as usize * DETAILS + detail;
                triangles += self.library.parts[part].draw(pass, first..first + count);
            }
        }
        triangles
    }

    /// Expects a pass from [`super::shadow::ShadowMaps::begin`]. The first cascade shows the
    /// near trees in detail.
    pub fn draw_shadow(&self, pass: &mut wgpu::RenderPass<'_>, first_cascade: bool) -> u32 {
        pass.set_pipeline(&self.shadow);
        self.library.bind(pass);
        pass.set_vertex_buffer(1, self.nodes.slice(..));
        let mut at: u32 = self.seen.iter().flatten().map(|s| s.len() as u32).sum();
        let mut triangles = 0;
        for (plant, ranges) in self.casting.iter().enumerate() {
            for (far, sprouts) in ranges.iter().enumerate() {
                let end = at + sprouts.len() as u32;
                // Far ones too, because shadows are long in the morning and evening.
                let detail = if first_cascade && far == 0 { 1 } else { 2 };
                let part = self.library.parts[plant * DETAILS + detail];
                triangles += part.draw(pass, at..end);
                at = end;
            }
        }
        triangles
    }
}

/// How a node is drawn, unless [`crate::shapes`] does that.
fn sprout(node: &Node) -> Option<(Plant, Sprout)> {
    let turn = models::turn_at(node.position.xz());
    let wild = turn / std::f32::consts::TAU;
    let stands = node.stands();
    let (plant, scale) = match node.kind {
        NodeKind::Palm | NodeKind::Tree if !stands => (Plant::Stump, 1.0),
        NodeKind::Palm if wild < 0.45 => (Plant::LeaningPalm, 0.9 + 0.5 * wild),
        NodeKind::Palm => (Plant::Palm, 0.65 + 0.55 * wild),
        NodeKind::Tree if wild < 0.6 => (Plant::Tree, 0.85 + 0.6 * wild),
        NodeKind::Tree => (Plant::TallTree, 0.5 + 0.6 * wild),
        NodeKind::Rock if stands => (Plant::Boulder, 0.75 + 0.55 * wild),
        NodeKind::Rock | NodeKind::Wreck => return None,
    };
    Some((
        plant,
        Sprout {
            place: node.position,
            scale,
            turn: [turn.cos(), turn.sin()],
            tint: 0.8 + 0.4 * (wild * 7.0).fract(),
            lean: 0.0,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffers_match_the_attributes() {
        let offsets = VERTEX.map(|attribute| attribute.offset as usize);
        let fields = [
            offset_of!(Vertex, position),
            offset_of!(Vertex, normal),
            offset_of!(Vertex, color),
        ];
        assert_eq!(offsets, fields);
        assert_eq!(offset_of!(Vertex, sway), 12);
        assert_eq!(offset_of!(Vertex, leaf), 28);
        assert_eq!(size_of::<Vertex>(), 44);
        assert_eq!(size_of::<Sprout>(), 32);
        assert_eq!(offset_of!(Sprout, turn), 16);
    }

    #[test]
    fn plants_are_found_by_their_number() {
        for (i, plant) in Plant::ALL.into_iter().enumerate() {
            assert_eq!(plant as usize, i);
        }
        assert_eq!(Plant::ALL[NODE_PLANTS - 1], Plant::Stump);
        // Every mesh of a tree may end up in the buffer: once seen, once casting.
        const { assert!(MOST_NODES >= 6000) }
    }
}
