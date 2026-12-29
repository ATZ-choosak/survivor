//! Draws the blocks of [`crate::shapes`] with one instance buffer that is made once.

use super::{
    DEPTH_FORMAT, Layer, PipelineBuilder,
    plants::{Library, vertex_layout},
};
use crate::{
    models::Shape,
    shapes::{Block, CAPACITY, Shapes},
};

const ATTRIBUTES: [wgpu::VertexAttribute; 4] =
    wgpu::vertex_attr_array![3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4];
const SHAPES: usize = Shape::ALL.len();

pub const SHADER: &str = concat!(
    include_str!("shaders/weathering.wgsl"),
    include_str!("shaders/entity.wgsl")
);
pub const SHADOW_SHADER: &str = include_str!("shaders/entity_shadow.wgsl");

pub struct Entities {
    solid: wgpu::RenderPipeline,
    clear: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    /// One part per shape.
    library: Library,
    /// Casters first, then marks, then clear blocks, each sorted by shape.
    instances: wgpu::Buffer,
    /// Reused for sorting.
    sorted: Vec<Block>,
}

/// Where the shapes of each group start in this frame, with the end of the last one.
#[derive(Debug, Default, Clone, Copy)]
pub struct Counts {
    casters: [u32; SHAPES + 1],
    marks: [u32; SHAPES + 1],
    clear: [u32; SHAPES + 1],
}

impl Entities {
    pub fn new(
        device: &wgpu::Device,
        pipelines: &PipelineBuilder,
        shadow_layout: &wgpu::PipelineLayout,
    ) -> Self {
        let buffers = [
            Some(vertex_layout()),
            Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Block>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &ATTRIBUTES,
            }),
        ];
        let primitive = wgpu::PrimitiveState {
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        };
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("entity shadow"),
            source: wgpu::ShaderSource::Wgsl(SHADOW_SHADER.into()),
        });
        Self {
            solid: pipelines.build(
                device,
                "entities",
                SHADER,
                &buffers,
                primitive,
                Layer::Solid,
            ),
            clear: pipelines.build(
                device,
                "clear entities",
                SHADER,
                &buffers,
                primitive,
                Layer::Overlay,
            ),
            shadow: device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("entity shadow"),
                layout: Some(shadow_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &buffers,
                },
                // The far sides cast, as for the terrain, so lit sides cannot shadow themselves.
                primitive: wgpu::PrimitiveState {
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
            }),
            library: Library::new(
                device,
                "shapes",
                Shape::ALL.into_iter().map(|shape| {
                    let mesh = shape.mesh();
                    (mesh.vertices, mesh.indices)
                }),
            ),
            instances: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("entities"),
                size: (CAPACITY * size_of::<Block>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            sorted: Vec::with_capacity(CAPACITY),
        }
    }

    /// Puts the blocks of this frame into the buffer.
    pub fn upload(&mut self, queue: &wgpu::Queue, shapes: &Shapes) -> Counts {
        self.sorted.clear();
        let mut add = |blocks: &[Block]| sort(blocks, Block::shape, CAPACITY, &mut self.sorted);
        let counts = Counts {
            casters: add(&shapes.casters),
            marks: add(&shapes.marks),
            clear: add(&shapes.clear),
        };
        queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&self.sorted));
        counts
    }

    /// Expects a pass from [`super::shadow::ShadowMaps::begin`]. Returns the triangles drawn.
    pub fn draw_shadow(&self, pass: &mut wgpu::RenderPass<'_>, counts: Counts) -> u32 {
        self.draw_groups(pass, &self.shadow, &[counts.casters])
    }

    /// Expects the globals bind group to be set, like the next one.
    pub fn draw_solid(&self, pass: &mut wgpu::RenderPass<'_>, counts: Counts) -> u32 {
        self.draw_groups(pass, &self.solid, &[counts.marks, counts.casters])
    }

    /// Draw this last.
    pub fn draw_clear(&self, pass: &mut wgpu::RenderPass<'_>, counts: Counts) -> u32 {
        self.draw_groups(pass, &self.clear, &[counts.clear])
    }

    fn draw_groups(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipeline: &wgpu::RenderPipeline,
        groups: &[[u32; SHAPES + 1]],
    ) -> u32 {
        if groups.iter().all(|starts| starts[0] == starts[SHAPES]) {
            return 0;
        }
        pass.set_pipeline(pipeline);
        self.library.bind(pass);
        pass.set_vertex_buffer(1, self.instances.slice(..));
        let mut triangles = 0;
        for starts in groups {
            for (shape, part) in self.library.parts.iter().enumerate() {
                triangles += part.draw(pass, starts[shape]..starts[shape + 1]);
            }
        }
        triangles
    }
}

/// Appends `items` sorted by `kind`, as far as `capacity` allows. Returns where each kind starts,
/// and the end of the last one: `STARTS` is one more than there are kinds.
pub(super) fn sort<T: Copy, const STARTS: usize>(
    items: &[T],
    kind: impl Fn(&T) -> usize,
    capacity: usize,
    sorted: &mut Vec<T>,
) -> [u32; STARTS] {
    let first = sorted.len();
    // `Shapes` never collects more, but too many must not become a crash.
    let items = &items[..items.len().min(capacity - first)];
    let mut starts = [0; STARTS];
    starts[0] = first as u32;
    for item in items {
        starts[kind(item) + 1] += 1;
    }
    for i in 1..STARTS {
        starts[i] += starts[i - 1];
    }
    sorted.extend_from_slice(items);
    let mut next = starts;
    for item in items {
        let slot = &mut next[kind(item)];
        sorted[*slot as usize] = *item;
        *slot += 1;
    }
    starts
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::offset_of;

    #[test]
    fn instances_match_the_attributes() {
        assert_eq!(size_of::<Block>(), 64);
        let offsets = ATTRIBUTES.map(|attribute| attribute.offset as usize);
        let fields = [
            offset_of!(Block, center),
            offset_of!(Block, half_size),
            offset_of!(Block, rotation),
            offset_of!(Block, color),
        ];
        assert_eq!(offsets, fields);
        assert_eq!(offset_of!(Block, glow), 12);
        assert_eq!(offset_of!(Block, alpha), 28);
    }

    #[test]
    fn blocks_are_sorted_by_shape_and_none_is_lost() {
        let shapes = [3, 0, 8, 0, 3, 5].map(|shape| {
            let mut block: Block = bytemuck::Zeroable::zeroed();
            block.alpha = shape as f32;
            block.set_shape(Shape::ALL[shape]);
            block
        });
        let mut sorted = vec![shapes[0]];
        let starts: [u32; SHAPES + 1] = sort(&shapes, Block::shape, CAPACITY, &mut sorted);
        assert_eq!((starts[0], starts[SHAPES], sorted.len()), (1, 7, 7));
        for shape in 0..SHAPES {
            for block in &sorted[starts[shape] as usize..starts[shape + 1] as usize] {
                assert_eq!(block.alpha, shape as f32);
            }
        }
        let many = vec![shapes[0]; CAPACITY + 5];
        let _: [u32; SHAPES + 1] = sort(&many, Block::shape, CAPACITY, &mut sorted);
        assert_eq!(sorted.len(), CAPACITY);
    }
}
