//! Draws the models of [`crate::props`] with one instance buffer that is made once.

use super::{DEPTH_FORMAT, Layer, PipelineBuilder, entities::sort, plants::Library};
use crate::{
    props::{self, CAPACITY, Placed, Prop, Vertex},
    shapes::Shapes,
};

const VERTEX: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
    0 => Float32x4, 1 => Snorm8x4, 2 => Float16x4, 3 => Float32x2, 4 => Unorm8x4
];
const INSTANCE: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
    5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 9 => Float32x4, 8 => Float32x3
];

pub const SHADER: &str = concat!(
    include_str!("shaders/weathering.wgsl"),
    include_str!("shaders/prop.wgsl")
);
pub const SHADOW_SHADER: &str = include_str!("shaders/prop_shadow.wgsl");

pub struct Props {
    solid: wgpu::RenderPipeline,
    clear: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    /// One part per prop.
    library: Library,
    /// Those with a shadow first, then those without, then the preview, each sorted by prop.
    instances: wgpu::Buffer,
    /// Reused for sorting.
    sorted: Vec<Placed>,
}

type Starts = [u32; Prop::COUNT + 1];

/// Where the props of each group start in this frame, with the end of the last one.
#[derive(Debug, Clone, Copy)]
pub struct Counts {
    casters: Starts,
    marks: Starts,
    clear: Starts,
}

impl Props {
    pub fn new(
        device: &wgpu::Device,
        pipelines: &PipelineBuilder,
        shadow_layout: &wgpu::PipelineLayout,
    ) -> Self {
        let buffers = [
            Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &VERTEX,
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Placed>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &INSTANCE,
            }),
        ];
        let primitive = wgpu::PrimitiveState {
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        };
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("prop shadow"),
            source: wgpu::ShaderSource::Wgsl(SHADOW_SHADER.into()),
        });
        let build =
            |label, layer| pipelines.build(device, label, SHADER, &buffers, primitive, layer);
        // Now rather than in the first frame that asks for it.
        Prop::Wall.bounds();
        Self {
            solid: build("props", Layer::Solid),
            clear: build("clear props", Layer::Overlay),
            shadow: device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("prop shadow"),
                layout: Some(shadow_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &buffers,
                },
                // The far sides cast, as for the blocks.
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
                "props",
                (props::meshes().into_iter()).map(|mesh| (mesh.vertices, mesh.indices)),
            ),
            instances: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("props"),
                size: (CAPACITY * size_of::<Placed>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            sorted: Vec::with_capacity(CAPACITY),
        }
    }

    /// Puts the props of this frame into the buffer.
    pub fn upload(&mut self, queue: &wgpu::Queue, shapes: &Shapes) -> Counts {
        self.sorted.clear();
        let mut add = |props: &[Placed]| sort(props, Placed::kind, CAPACITY, &mut self.sorted);
        let counts = Counts {
            casters: add(&shapes.props),
            marks: add(&shapes.prop_marks),
            clear: add(&shapes.clear_props),
        };
        queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&self.sorted));
        counts
    }

    /// Expects a pass from [`super::shadow::ShadowMaps::begin`]. Returns the triangles drawn.
    pub fn draw_shadow(&self, pass: &mut wgpu::RenderPass<'_>, counts: &Counts) -> u32 {
        self.draw_groups(pass, &self.shadow, &[&counts.casters])
    }

    /// Expects the globals bind group to be set, like the next one.
    pub fn draw_solid(&self, pass: &mut wgpu::RenderPass<'_>, counts: &Counts) -> u32 {
        self.draw_groups(pass, &self.solid, &[&counts.marks, &counts.casters])
    }

    /// Draw this last.
    pub fn draw_clear(&self, pass: &mut wgpu::RenderPass<'_>, counts: &Counts) -> u32 {
        self.draw_groups(pass, &self.clear, &[&counts.clear])
    }

    fn draw_groups(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipeline: &wgpu::RenderPipeline,
        groups: &[&Starts],
    ) -> u32 {
        if groups.iter().all(|starts| starts[0] == starts[Prop::COUNT]) {
            return 0;
        }
        pass.set_pipeline(pipeline);
        self.library.bind(pass);
        pass.set_vertex_buffer(1, self.instances.slice(..));
        let mut triangles = 0;
        for starts in groups {
            for (prop, part) in self.library.parts.iter().enumerate() {
                triangles += part.draw(pass, starts[prop]..starts[prop + 1]);
            }
        }
        triangles
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::offset_of;

    #[test]
    fn vertices_and_instances_match_the_attributes() {
        assert_eq!((size_of::<Vertex>(), size_of::<Placed>()), (40, 80));
        let offsets = VERTEX.map(|attribute| attribute.offset as usize);
        let fields = [
            offset_of!(Vertex, position),
            offset_of!(Vertex, normal),
            offset_of!(Vertex, color),
            offset_of!(Vertex, uv),
            offset_of!(Vertex, look),
        ];
        assert_eq!(offsets, fields);
        assert_eq!(offset_of!(Vertex, sway), 12);
        let offsets = INSTANCE.map(|attribute| attribute.offset as usize);
        let fields = [
            offset_of!(Placed, at),
            offset_of!(Placed, turn),
            offset_of!(Placed, color),
            offset_of!(Placed, cut),
            offset_of!(Placed, wear),
        ];
        assert_eq!(offsets, fields);
        assert_eq!(
            (offset_of!(Placed, glow), offset_of!(Placed, alpha)),
            (12, 44)
        );
        assert_eq!(
            (offset_of!(Placed, seed), offset_of!(Placed, wind)),
            (68, 72)
        );
    }
}
