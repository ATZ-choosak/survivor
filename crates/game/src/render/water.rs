//! A flat sea that makes the coast readable. Replaced in M4.

use super::PipelineBuilder;

pub struct Water {
    pipeline: wgpu::RenderPipeline,
}

impl Water {
    pub fn new(device: &wgpu::Device, pipelines: &PipelineBuilder) -> Self {
        Self {
            pipeline: pipelines.build(
                device,
                "water",
                include_str!("shaders/water.wgsl"),
                &[],
                // Not culled, so the surface also shows from below.
                wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    ..Default::default()
                },
            ),
        }
    }

    /// Expects the globals bind group to be set.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.draw(0..4, 0..1);
    }
}
