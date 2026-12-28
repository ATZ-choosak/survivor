//! Draws the blocks of [`crate::shapes`] with one instance buffer that is made once.

use super::{DEPTH_FORMAT, Layer, PipelineBuilder};
use crate::shapes::{Block, CAPACITY, Shapes};

const ATTRIBUTES: [wgpu::VertexAttribute; 4] =
    wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4];
const CUBE_VERTICES: u32 = 36;

pub const SHADER: &str = concat!(
    include_str!("shaders/cube.wgsl"),
    include_str!("shaders/entity.wgsl")
);
pub const SHADOW_SHADER: &str = concat!(
    include_str!("shaders/cube.wgsl"),
    include_str!("shaders/entity_shadow.wgsl")
);

pub struct Entities {
    solid: wgpu::RenderPipeline,
    clear: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    /// Casters first, then marks, then clear blocks.
    instances: wgpu::Buffer,
}

/// Where the parts of the buffer end in this frame.
#[derive(Debug, Default, Clone, Copy)]
pub struct Counts {
    casters: u32,
    solid: u32,
    all: u32,
}

impl Entities {
    pub fn new(
        device: &wgpu::Device,
        pipelines: &PipelineBuilder,
        shadow_layout: &wgpu::PipelineLayout,
    ) -> Self {
        let buffers = [Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Block>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &ATTRIBUTES,
        })];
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
            instances: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("entities"),
                size: (CAPACITY * size_of::<Block>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        }
    }

    /// Puts the blocks of this frame into the buffer.
    pub fn upload(&self, queue: &wgpu::Queue, shapes: &Shapes) -> Counts {
        let mut end = 0;
        let mut write = |blocks: &[Block]| {
            // `Shapes` never collects more, but too many must not become a crash.
            let count = blocks.len().min(CAPACITY - end);
            let offset = (end * size_of::<Block>()) as u64;
            queue.write_buffer(
                &self.instances,
                offset,
                bytemuck::cast_slice(&blocks[..count]),
            );
            end += count;
            end as u32
        };
        Counts {
            casters: write(&shapes.casters),
            solid: write(&shapes.marks),
            all: write(&shapes.clear),
        }
    }

    /// Expects a pass from [`super::shadow::ShadowMaps::begin`]. Returns the triangles drawn.
    pub fn draw_shadow(&self, pass: &mut wgpu::RenderPass<'_>, counts: Counts) -> u32 {
        self.draw_range(pass, &self.shadow, 0..counts.casters)
    }

    /// Expects the globals bind group to be set, like the next one.
    pub fn draw_solid(&self, pass: &mut wgpu::RenderPass<'_>, counts: Counts) -> u32 {
        self.draw_range(pass, &self.solid, 0..counts.solid)
    }

    /// Draw this last.
    pub fn draw_clear(&self, pass: &mut wgpu::RenderPass<'_>, counts: Counts) -> u32 {
        self.draw_range(pass, &self.clear, counts.solid..counts.all)
    }

    fn draw_range(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipeline: &wgpu::RenderPipeline,
        blocks: std::ops::Range<u32>,
    ) -> u32 {
        if blocks.is_empty() {
            return 0;
        }
        pass.set_pipeline(pipeline);
        pass.set_vertex_buffer(0, self.instances.slice(..));
        pass.draw(0..CUBE_VERTICES, blocks.clone());
        blocks.len() as u32 * CUBE_VERTICES / 3
    }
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
}
