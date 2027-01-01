//! Trees, rocks and small plants, drawn as instances of a few meshes that are made once.

use std::mem::offset_of;

use glam::{Vec2, Vec3, Vec3Swizzles};
use sim::{Building, Form, Node, Patch, Picked, Spot};
use wgpu::util::DeviceExt;

use super::{
    DEPTH_FORMAT, Layer, PipelineBuilder,
    shadow::CASCADES,
    textures,
    turf::{Covered, Turf},
    with_common,
};
use crate::{
    camera::Frustum,
    felling::Felling,
    flora::{self, DETAILS, Plant},
    meadow::{CELL, KINDS, MARGIN, Meadow, Sprout, reach_of},
    models,
    settings::PlantQuality,
};

pub const SHADER: &str = concat!(
    include_str!("shaders/plant_form.wgsl"),
    include_str!("shaders/plant.wgsl")
);
pub const SHADOW_SHADER: &str = concat!(
    include_str!("shaders/plant_form.wgsl"),
    include_str!("shaders/plant_shadow.wgsl")
);

pub const VERTEX: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x3];
const PLANT: [wgpu::VertexAttribute; 4] =
    wgpu::vertex_attr_array![0 => Float32x4, 1 => Snorm8x4, 2 => Unorm8x4, 3 => Float32x3];
const SPROUT: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![4 => Float32x4, 5 => Float32x4, 6 => Unorm16x4];

/// Room for the trees and rocks of an island, once for the view and once for all shadows.
const MOST_NODES: usize = 48_000;
/// Trees further away than this throw shadows of their simple mesh.
const NEAR_SHADOWS: f32 = 40.0;
const FAR_SHADOWS: f32 = 170.0;
/// Young trees, logs and stones closer than this throw a shadow, too.
const SMALL_SHADOWS: f32 = 26.0;
/// Trees are sorted into this many rings around the camera, and drawn from the inside out, because
/// near ones hide most of what is behind them. Each ring has one level of detail.
const RINGS: usize = 6;
const RING_DETAIL: [usize; RINGS] = [0, 1, 2, 2, 2, 2];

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
    pub fn new<V: bytemuck::Pod>(
        device: &wgpu::Device,
        label: &str,
        meshes: impl Iterator<Item = (Vec<V>, Vec<u32>)>,
    ) -> Self {
        let (mut all_vertices, mut all_indices) = (Vec::new(), Vec::new());
        let mut parts = Vec::new();
        for (vertices, indices) in meshes {
            let first = all_indices.len() as u32;
            let base = all_vertices.len() as i32;
            all_vertices.extend(vertices);
            all_indices.extend(indices);
            parts.push(Part {
                first,
                end: all_indices.len() as u32,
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
                bytemuck::cast_slice(&all_vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: buffer(
                bytemuck::cast_slice(&all_indices),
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
        array_stride: size_of::<models::Vertex>() as u64,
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
    /// Single blades of grass are drawn up to here, if at all.
    pub turf: f32,
    /// No trees are drawn beyond this. The ground takes on their color.
    pub forest: f32,
}

pub const fn plan(quality: PlantQuality) -> PlantPlan {
    match quality {
        PlantQuality::Few => PlantPlan {
            reach: 24.0,
            density: 0.70,
            trees: [9.0, 26.0],
            turf: 11.0,
            forest: 220.0,
        },
        PlantQuality::Some => PlantPlan {
            reach: 40.0,
            density: 0.85,
            trees: [14.0, 38.0],
            turf: 18.0,
            forest: 320.0,
        },
        PlantQuality::Many => PlantPlan {
            reach: 60.0,
            density: 1.0,
            trees: [17.0, 44.0],
            turf: 30.0,
            forest: 460.0,
        },
        PlantQuality::Lush => PlantPlan {
            reach: 90.0,
            density: 1.0,
            trees: [34.0, 85.0],
            turf: 45.0,
            forest: 700.0,
        },
    }
}

/// Meshes that nodes are drawn with.
const NODE_PLANTS: usize = Plant::OF_NODES;

pub struct Plants {
    view: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    pub turf: Turf,
    /// Pictures of leaves.
    leaves: wgpu::BindGroup,
    /// One part per plant and level of detail.
    library: Library,
    nodes: wgpu::Buffer,
    /// By ring and plant; reused every frame.
    seen: [[Vec<Sprout>; NODE_PLANTS]; RINGS],
    /// The same for the shadows of each cascade, which have a near and a far mesh.
    casting: [[[Vec<Sprout>; 2]; NODE_PLANTS]; CASCADES],
    /// All of them in the order of the buffer.
    all: Vec<Sprout>,
}

/// Ground that a building stands on.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Footprint {
    spot: Spot,
    half: Vec2,
}

impl Footprint {
    /// `None` for what does not lie on the ground.
    fn of(building: &Building) -> Option<Self> {
        let lies = match building.kind.form() {
            Form::Foundation => true,
            Form::Thing | Form::Barrier | Form::Side | Form::Stairs | Form::Pillar => {
                building.spot.base.is_none()
            }
            Form::Floor | Form::Gable | Form::Roof => false,
        };
        lies.then(|| Self {
            spot: building.spot,
            half: building.kind.half(),
        })
    }

    fn distance(&self, at: Vec2) -> f32 {
        let beyond = self.spot.local(at).abs() - self.half;
        beyond.max(Vec2::ZERO).length()
    }
}

/// The small plants of one island.
pub struct MeadowBuffer {
    meadow: Meadow,
    sprouts: wgpu::Buffer,
    /// Where buildings stand and nothing grows.
    covered: Vec<Footprint>,
    /// Where the player has picked them.
    picked: Vec<Picked>,
    ground: Covered,
}

impl MeadowBuffer {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        plants: &Plants,
        meadow: Meadow,
    ) -> Self {
        Self {
            ground: Covered::new(device, queue, &plants.turf, meadow.ship),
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
            picked: Vec::new(),
        }
    }

    /// Removes the plants under new buildings and brings them back where one is gone.
    pub fn make_room(&mut self, queue: &wgpu::Queue, buildings: &[Building]) {
        let footprints = || buildings.iter().filter_map(Footprint::of);
        if footprints().eq(self.covered.iter().copied()) {
            return;
        }
        let before = std::mem::replace(&mut self.covered, footprints().collect());
        let gone = before.iter().filter(|old| !self.covered.contains(old));
        let new = self.covered.iter().filter(|new| !before.contains(new));
        for footprint in gone.chain(new) {
            self.refresh(queue, footprint);
        }
    }

    /// Shows or hides everything around a place, depending on what stands there now.
    fn refresh(&self, queue: &wgpu::Queue, changed: &Footprint) {
        let (middle, reach) = (changed.spot.middle, changed.half.length() + MARGIN);
        (self.ground).refresh(queue, middle, reach, |at| self.is_covered(at));
        for square in &self.meadow.cells {
            let nearest = middle.clamp(square.min.xz(), square.max.xz());
            if middle.distance(nearest) > reach {
                continue;
            }
            for i in square.ends[0]..square.ends[KINDS.len()] {
                let at = self.meadow.sprouts[i as usize].place.xz();
                if middle.distance(at) < reach {
                    self.resize(queue, i, !self.is_covered(at) && !self.is_picked(at));
                }
            }
        }
    }

    fn is_covered(&self, at: Vec2) -> bool {
        (self.covered.iter()).any(|footprint| footprint.distance(at) < MARGIN)
    }

    fn resize(&self, queue: &wgpu::Queue, index: u32, visible: bool) {
        let sprout = &self.meadow.sprouts[index as usize];
        let scale = if visible { sprout.scale } else { 0.0 };
        let at = index as usize * size_of::<Sprout>() + offset_of!(Sprout, scale);
        queue.write_buffer(&self.sprouts, at as u64, bytemuck::bytes_of(&scale));
    }

    fn is_picked(&self, at: Vec2) -> bool {
        let patch = Patch::containing(at);
        self.picked.iter().any(|picked| picked.patch == patch)
    }

    /// Removes the plants that were picked and brings back those that have grown again.
    pub fn pick(&mut self, queue: &wgpu::Queue, picked: &[Picked]) {
        if picked == self.picked {
            return;
        }
        let before = std::mem::replace(&mut self.picked, picked.to_vec());
        let has = |list: &[Picked], patch: Patch| list.iter().any(|p| p.patch == patch);
        let changed = (before.iter().filter(|p| !has(picked, p.patch)))
            .chain(picked.iter().filter(|p| !has(&before, p.patch)));
        for &Picked { patch, .. } in changed {
            for square in &self.meadow.cells {
                let middle = (square.min.xz() + square.max.xz()) / 2.0;
                if patch.distance(middle) > CELL {
                    continue;
                }
                for i in square.ends[0]..square.ends[KINDS.len()] {
                    let at = self.meadow.sprouts[i as usize].place.xz();
                    if Patch::containing(at) == patch {
                        self.resize(queue, i, !self.is_covered(at) && !self.is_picked(at));
                    }
                }
            }
        }
    }
}

impl Plants {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pipelines: &PipelineBuilder,
        globals: &wgpu::BindGroupLayout,
        caster: &wgpu::BindGroupLayout,
    ) -> Self {
        let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("leaves"),
            entries: &[
                textures::entry(0),
                textures::entry(1),
                super::fragment_entry(2, sampler),
            ],
        });
        let foliage = textures::foliage(device, queue);
        let view = wgpu::BindingResource::TextureView;
        let leaves = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("leaves"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: view(&foliage.colors),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: view(&foliage.normals),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&textures::sampler(device)),
                },
            ],
        });
        let pipeline_layout = |first| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("plants"),
                bind_group_layouts: &[Some(first), Some(&layout)],
                immediate_size: 0,
            })
        };
        let vertices = wgpu::VertexBufferLayout {
            array_stride: size_of::<flora::Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &PLANT,
        };
        let buffers = [
            Some(vertices.clone()),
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
            view: pipelines.build_with(
                device,
                "plants",
                &pipeline_layout(globals),
                &with_common(SHADER),
                &buffers,
                primitive,
                Layer::Solid,
            ),
            turf: Turf::new(device, pipelines, globals, vertices),
            leaves,
            shadow: device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("plant shadow"),
                layout: Some(&pipeline_layout(caster)),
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
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[],
                }),
                multiview_mask: None,
                cache: None,
            }),
            library: Library::new(
                device,
                "plants",
                flora::meshes().map(|mesh| (mesh.vertices, mesh.indices)),
            ),
            nodes: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("trees"),
                size: (3 * (MOST_NODES + 16) * size_of::<Sprout>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            seen: Default::default(),
            casting: Default::default(),
            all: Vec::new(),
        }
    }

    /// Sorts out which trees and rocks this frame needs. `felling` shows what is
    /// being done to them.
    #[expect(clippy::too_many_arguments)]
    pub fn upload(
        &mut self,
        queue: &wgpu::Queue,
        nodes: &[Node],
        meadow: &MeadowBuffer,
        felling: &Felling,
        camera: Vec3,
        view: &Frustum,
        volumes: &[Option<Frustum>; CASCADES],
        plan: &PlantPlan,
    ) {
        self.seen.iter_mut().flatten().for_each(Vec::clear);
        (self.casting.iter_mut().flatten().flatten()).for_each(Vec::clear);
        let mut room = 3 * MOST_NODES;
        let mut add = |plant: Plant, sprout: Sprout, distance: f32, falling: bool| {
            let slot = plant as usize;
            let (mut wide, tall) = extent(plant);
            let mut deep = 2.0;
            if falling {
                // It may lie in any direction, also down a slope.
                (wide, deep) = (tall, tall);
            }
            let (min, max) = (
                sprout.place - Vec3::new(wide, deep, wide),
                sprout.place + Vec3::new(wide, tall, wide),
            );
            // The last places are for the plants that come after.
            if room <= CASCADES {
                return;
            }
            if view.intersects(min, max) {
                self.seen[ring(distance / size(plant), plan)][slot].push(sprout);
                room -= 1;
            }
            if distance > FAR_SHADOWS {
                return;
            }
            for (volume, casting) in volumes.iter().zip(&mut self.casting) {
                if (volume.as_ref()).is_some_and(|volume| volume.intersects(min, max)) {
                    casting[slot][usize::from(distance > NEAR_SHADOWS)].push(sprout);
                    room -= 1;
                }
            }
        };
        // Dissolves at the end of its reach.
        let fade = |sprout: &mut Sprout, distance: f32| {
            let gone = (distance / plan.forest - 0.86) / 0.14;
            if gone > 0.0 {
                sprout.state[3] = sprout.state[3].max((gone * 60_000.0) as u16);
            }
        };
        for (index, node) in nodes.iter().take(MOST_NODES).enumerate() {
            let distance = node.position.distance(camera);
            if distance > plan.forest {
                continue;
            }
            let Some((mut plant, mut sprout)) = flora::standing(node) else {
                continue;
            };
            if node.stands() {
                let damage = 1.0 - node.hp / node.kind.max_hp();
                felling.mark(index, damage, &mut sprout);
                fade(&mut sprout, distance);
            } else {
                plant = flora::remains(plant);
            }
            add(plant, sprout, distance, false);
        }
        for &(plant, mut sprout) in &meadow.meadow.giants {
            let distance = sprout.place.distance(camera);
            if distance < plan.forest {
                fade(&mut sprout, distance);
                add(plant, sprout, distance, false);
            }
        }
        for (plant, sprout) in felling.falling() {
            add(plant, sprout, sprout.place.distance(camera), true);
        }
        // In one piece, because every write has its price.
        self.all.clear();
        for sprouts in self.seen.iter().flatten() {
            self.all.extend_from_slice(sprouts);
        }
        for sprouts in self.casting.iter().flatten().flatten() {
            self.all.extend_from_slice(sprouts);
        }
        if !self.all.is_empty() {
            queue.write_buffer(&self.nodes, 0, bytemuck::cast_slice(&self.all));
        }
    }

    /// Only trees and rocks. Expects the globals bind group to be set. Returns the triangles
    /// drawn.
    pub fn draw_nodes(&self, pass: &mut wgpu::RenderPass<'_>) -> u32 {
        pass.set_pipeline(&self.view);
        pass.set_bind_group(1, &self.leaves, &[]);
        self.library.bind(pass);
        pass.set_vertex_buffer(1, self.nodes.slice(..));
        let mut triangles = 0;
        let mut at = 0;
        for (ring, plants) in self.seen.iter().enumerate() {
            let detail = RING_DETAIL[ring];
            for (plant, sprouts) in plants.iter().enumerate() {
                let end = at + sprouts.len() as u32;
                triangles += self.library.parts[plant * DETAILS + detail].draw(pass, at..end);
                at = end;
            }
        }
        triangles
    }

    /// Expects the globals bind group to be set. Returns the triangles drawn.
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        meadow: &MeadowBuffer,
        camera: Vec3,
        ground: f32,
        view: &Frustum,
        plan: &PlantPlan,
    ) -> u32 {
        let mut triangles = self.draw_nodes(pass);
        pass.set_vertex_buffer(1, meadow.sprouts.slice(..));
        for cell in &meadow.meadow.cells {
            let nearest = camera.clamp(cell.min, cell.max);
            let distance = nearest.distance(camera);
            if distance > plan.reach * FURTHEST_KIND || !view.intersects(cell.min, cell.max) {
                continue;
            }
            for (kind, plant) in KINDS.into_iter().enumerate() {
                let (first, end) = (cell.ends[kind], cell.ends[kind + 1]);
                let further = reach_of(plant);
                if first == end || distance > plan.reach * further {
                    continue;
                }
                let detail = match distance / further {
                    d if d < CELL * 0.4 => 0,
                    d if d < CELL * 1.6 => 1,
                    _ => 2,
                };
                let count = ((end - first) as f32 * plan.density) as u32;
                let part = plant as usize * DETAILS + detail;
                triangles += self.library.parts[part].draw(pass, first..first + count);
            }
        }
        let covered = &meadow.ground;
        let turf = &self.turf;
        triangles += turf.draw(pass, &self.library, covered, camera, ground, view, plan);
        triangles
    }

    /// Expects a pass from [`super::shadow::ShadowMaps::begin`]. The first cascade shows the
    /// near trees in detail, and what lies between them.
    pub fn draw_shadow(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        meadow: &MeadowBuffer,
        camera: Vec3,
        cascade: usize,
        plan: &PlantPlan,
    ) -> u32 {
        let first_cascade = cascade == 0;
        pass.set_pipeline(&self.shadow);
        pass.set_bind_group(1, &self.leaves, &[]);
        self.library.bind(pass);
        pass.set_vertex_buffer(1, self.nodes.slice(..));
        let count = |sprouts: &Vec<Sprout>| sprouts.len() as u32;
        let mut at: u32 = self.seen.iter().flatten().map(count).sum();
        at += (self.casting[..cascade].iter().flatten().flatten())
            .map(count)
            .sum::<u32>();
        let mut triangles = 0;
        for (plant, ranges) in self.casting[cascade].iter().enumerate() {
            for (far, sprouts) in ranges.iter().enumerate() {
                let end = at + sprouts.len() as u32;
                // Far ones too, because shadows are long in the morning and evening.
                let detail = if first_cascade && far == 0 { 1 } else { 2 };
                let part = self.library.parts[plant * DETAILS + detail];
                triangles += part.draw(pass, at..end);
                at = end;
            }
        }
        if first_cascade {
            pass.set_vertex_buffer(1, meadow.sprouts.slice(..));
            for cell in &meadow.meadow.cells {
                if camera.clamp(cell.min, cell.max).distance(camera) > SMALL_SHADOWS {
                    continue;
                }
                for (kind, plant) in KINDS.into_iter().enumerate() {
                    if !matches!(plant, Plant::Sapling | Plant::Log | Plant::MossyStones) {
                        continue;
                    }
                    let (first, end) = (cell.ends[kind], cell.ends[kind + 1]);
                    let count = ((end - first) as f32 * plan.density) as u32;
                    let part = &self.library.parts[plant as usize * DETAILS + 1];
                    triangles += part.draw(pass, first..first + count);
                }
            }
        }
        triangles
    }
}

/// The longest of [`reach_of`].
const FURTHEST_KIND: f32 = 2.7;

/// In which of the [`RINGS`] something stands.
fn ring(distance: f32, plan: &PlantPlan) -> usize {
    let [near, middle] = plan.trees;
    let limits = [near, middle, middle * 1.6, middle * 2.6, middle * 4.2];
    limits.iter().filter(|limit| distance > **limit).count()
}

/// How much larger than a tree something is, which keeps its detail that much longer.
fn size(plant: Plant) -> f32 {
    if plant == Plant::Outcrop { 2.5 } else { 1.0 }
}

/// How far it reaches to the side and up while it stands.
fn extent(plant: Plant) -> (f32, f32) {
    if matches!(plant, Plant::Spruce | Plant::OldSpruce) {
        (6.0, 38.0)
    } else if plant == Plant::Outcrop {
        (10.0, 9.0)
    } else {
        (7.0, 15.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffers_match_the_attributes() {
        use crate::models::Vertex;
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

        let offsets = PLANT.map(|attribute| attribute.offset as usize);
        let fields = [
            offset_of!(flora::Vertex, position),
            offset_of!(flora::Vertex, normal),
            offset_of!(flora::Vertex, color),
            offset_of!(flora::Vertex, look),
        ];
        assert_eq!(offsets, fields);
        assert_eq!(offset_of!(flora::Vertex, sway), 12);
        assert_eq!(size_of::<flora::Vertex>(), 36);

        let offsets = SPROUT.map(|attribute| attribute.offset as usize);
        let fields = [
            offset_of!(Sprout, place),
            offset_of!(Sprout, turn),
            offset_of!(Sprout, state),
        ];
        assert_eq!(offsets, fields);
        assert_eq!(offset_of!(Sprout, scale), 12);
        assert_eq!(size_of::<Sprout>(), 40);
        const { assert!(MOST_NODES >= 36_000) }
    }

    #[test]
    fn rings_go_outwards_with_ever_less_detail() {
        assert!(RING_DETAIL.is_sorted());
        for quality in PlantQuality::ALL {
            let plan = plan(quality);
            assert_eq!(ring(0.0, &plan), 0);
            assert_eq!(ring(f32::MAX, &plan), RINGS - 1);
            let rings = (0..700).map(|metres| ring(metres as f32, &plan));
            assert!(rings.is_sorted());
        }
        let furthest = KINDS.into_iter().map(reach_of).fold(1.0, f32::max);
        assert_eq!(furthest, FURTHEST_KIND);
        const { assert!(FURTHEST_KIND <= crate::meadow::FURTHEST) }
        let shader = include_str!("shaders/plant.wgsl");
        assert!(shader.contains(&format!("const FURTHEST = {:.1};", crate::meadow::FURTHEST)));
    }

    #[test]
    fn trees_are_cut_at_the_same_height_everywhere() {
        let shader = include_str!("shaders/plant_form.wgsl");
        assert!(shader.contains(&format!("const CUT = {};", flora::CUT)));
    }
}
