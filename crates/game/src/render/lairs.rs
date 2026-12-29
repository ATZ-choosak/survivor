//! Draws the insides of the lairs and ore caves. They never change, so they are uploaded once.

use sim::{Plan, Zone};

use super::{
    Layer, PipelineBuilder,
    plants::{Library, vertex_layout},
};
use crate::burrows;

pub const SHADER: &str = include_str!("shaders/lair.wgsl");

pub struct Lairs {
    pipeline: wgpu::RenderPipeline,
    /// One part per plan, in the order of [`sim::plans`].
    library: Library,
}

impl Lairs {
    pub fn new(device: &wgpu::Device, pipelines: &PipelineBuilder) -> Self {
        let primitive = wgpu::PrimitiveState {
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        };
        let buffers = [Some(vertex_layout())];
        let meshes = sim::plans().iter().map(|plan| {
            let mesh = burrows::mesh(plan);
            (mesh.vertices, mesh.indices)
        });
        Self {
            pipeline: pipelines.build(device, "lairs", SHADER, &buffers, primitive, Layer::Solid),
            library: Library::new(device, "lairs", meshes),
        }
    }

    /// Returns the triangles drawn.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, plan: &Plan) -> u32 {
        let index = match plan.cavern() {
            Some(cavern) => Zone::LAIRS.len() + cavern,
            None => plan.zone.lair().unwrap_or(0),
        };
        let Some(part) = self.library.parts.get(index) else {
            return 0;
        };
        pass.set_pipeline(&self.pipeline);
        self.library.bind(pass);
        part.draw(pass, 0..1)
    }
}
