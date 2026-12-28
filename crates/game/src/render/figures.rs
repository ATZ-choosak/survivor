//! Draws the creatures and the hands of [`crate::figures`].

use wgpu::util::DeviceExt;

use super::{DEPTH_FORMAT, Layer, PipelineBuilder, textures, with_common};
use crate::{
    camera::Frustum,
    figures::{BONES, Bone, CAPACITY, FIGURINES, Figures, Instance, Mesh, Model, Vertex},
};
use glam::Vec3;

pub const SHADER: &str = include_str!("shaders/figure.wgsl");
pub const SHADOW_SHADER: &str = include_str!("shaders/figure_shadow.wgsl");

pub const VERTEX: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
    0 => Float32x3, 1 => Snorm8x4, 2 => Snorm8x4, 3 => Unorm16x2, 4 => Uint8x4, 5 => Unorm8x4
];
const INSTANCE: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![6 => Uint32x2, 7 => Float32x2, 8 => Float32x4];
/// Beyond this distance the mesh with fewer triangles is enough.
const NEAR: f32 = 14.0;

/// Where a mesh lies in the buffers.
#[derive(Debug, Clone, Copy)]
struct Part {
    first: u32,
    end: u32,
    base: i32,
}

pub struct FigurePipelines {
    solid: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// Near and far mesh of every model.
    parts: Vec<[Part; 2]>,
    instances: wgpu::Buffer,
    bones: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    /// Reused for the upload.
    list: Vec<Instance>,
}

impl FigurePipelines {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pipelines: &PipelineBuilder,
        globals: &wgpu::BindGroupLayout,
        caster: &wgpu::BindGroupLayout,
    ) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("figures"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                textures::entry(1),
                textures::entry(2),
            ],
        });
        let pipeline_layout = |first| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("figures"),
                bind_group_layouts: &[Some(first), Some(&layout)],
                immediate_size: 0,
            })
        };
        let buffers = [
            Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &VERTEX,
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Instance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &INSTANCE,
            }),
        ];
        let solid = pipelines.build_with(
            device,
            "figures",
            &pipeline_layout(globals),
            &with_common(SHADER),
            &buffers,
            wgpu::PrimitiveState {
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            Layer::Solid,
        );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("figure shadow"),
            source: wgpu::ShaderSource::Wgsl(SHADOW_SHADER.into()),
        });
        let shadow = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("figure shadow"),
            layout: Some(&pipeline_layout(caster)),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &buffers,
            },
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
        });

        let mut vertices: Vec<Vertex> = Vec::new();
        let mut indices: Vec<u16> = Vec::new();
        let mut add = |mesh: &Mesh| {
            let part = Part {
                first: indices.len() as u32,
                end: (indices.len() + mesh.indices.len()) as u32,
                base: vertices.len() as i32,
            };
            vertices.extend_from_slice(&mesh.vertices);
            indices.extend_from_slice(&mesh.indices);
            part
        };
        let parts = (FIGURINES.iter())
            .map(|figurine| [add(&figurine.near), add(&figurine.far)])
            .collect();
        // Copies have to be a multiple of four bytes long.
        indices.resize(indices.len().next_multiple_of(2), 0);
        let filled = |label, contents, usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        let empty = |label, size: usize, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size as u64,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let bones = empty(
            "bones",
            BONES * size_of::<Bone>(),
            wgpu::BufferUsages::STORAGE,
        );
        let skins = textures::skins(device, queue);
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("figures"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: bones.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&skins.colors),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&skins.normals),
                },
            ],
        });
        Self {
            solid,
            shadow,
            vertices: filled(
                "figure vertices",
                bytemuck::cast_slice(&vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: filled(
                "figure indices",
                bytemuck::cast_slice(&indices),
                wgpu::BufferUsages::INDEX,
            ),
            parts,
            instances: empty(
                "figures",
                CAPACITY * size_of::<Instance>(),
                wgpu::BufferUsages::VERTEX,
            ),
            bones,
            bind_group,
            list: Vec::with_capacity(CAPACITY),
        }
    }

    pub fn upload(&mut self, queue: &wgpu::Queue, figures: &Figures) {
        if figures.list.is_empty() {
            return;
        }
        self.list.clear();
        self.list
            .extend(figures.list.iter().map(|figure| figure.instance));
        queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&self.list));
        queue.write_buffer(&self.bones, 0, bytemuck::cast_slice(&figures.bones));
    }

    /// Expects a pass from [`super::shadow::ShadowMaps::begin`]. Returns the triangles drawn.
    pub fn draw_shadow(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        figures: &Figures,
        volume: &Frustum,
    ) -> u32 {
        self.draw_all(pass, &self.shadow, figures, volume, |figure| {
            figure.casts.then_some(1)
        })
    }

    /// Expects the globals bind group to be set.
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        figures: &Figures,
        view: &Frustum,
        camera: Vec3,
    ) -> u32 {
        self.draw_all(pass, &self.solid, figures, view, |figure| {
            Some(usize::from(figure.at.distance(camera) > NEAR))
        })
    }

    fn draw_all(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipeline: &wgpu::RenderPipeline,
        figures: &Figures,
        volume: &Frustum,
        mesh: impl Fn(&crate::figures::Figure) -> Option<usize>,
    ) -> u32 {
        if figures.list.is_empty() {
            return 0;
        }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(1, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, self.instances.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        let mut triangles = 0;
        for (i, figure) in figures.list.iter().enumerate() {
            let Some(mesh) = mesh(figure) else { continue };
            if !volume.intersects(figure.at - figure.reach, figure.at + figure.reach) {
                continue;
            }
            let model: Model = figure.model;
            let part = self.parts[model as usize][mesh];
            pass.draw_indexed(part.first..part.end, part.base, i as u32..i as u32 + 1);
            triangles += (part.end - part.first) / 3;
        }
        triangles
    }
}
