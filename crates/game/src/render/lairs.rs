//! Draws the insides of the lairs. They never change, so they are uploaded once.

use sim::Zone;

use super::{
    Layer, PipelineBuilder,
    plants::{Library, vertex_layout},
};
use crate::burrows;

pub const SHADER: &str = include_str!("shaders/lair.wgsl");

pub struct Lairs {
    pipeline: wgpu::RenderPipeline,
    /// One part per lair, in the order of [`Zone::LAIRS`].
    library: Library,
}

impl Lairs {
    pub fn new(device: &wgpu::Device, pipelines: &PipelineBuilder) -> Self {
        let primitive = wgpu::PrimitiveState {
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        };
        let buffers = [Some(vertex_layout())];
        let meshes = (Zone::LAIRS.into_iter()).filter_map(sim::plan).map(|plan| {
            let mesh = burrows::mesh(plan);
            (mesh.vertices, mesh.indices)
        });
        Self {
            pipeline: pipelines.build(device, "lairs", SHADER, &buffers, primitive, Layer::Solid),
            library: Library::new(device, "lairs", meshes),
        }
    }

    /// Returns the triangles drawn.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, zone: Zone) -> u32 {
        let Some(part) = zone.lair().and_then(|lair| self.library.parts.get(lair)) else {
            return 0;
        };
        pass.set_pipeline(&self.pipeline);
        self.library.bind(pass);
        part.draw(pass, 0..1)
    }
}
