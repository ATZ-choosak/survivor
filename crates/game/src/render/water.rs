//! The sea: one plane at the tide level. The shader does the rest.

use super::{Layer, PipelineBuilder};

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
                Layer::Transparent,
            ),
        }
    }

    /// Expects the globals bind group to be set, and the terrain to be drawn.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.draw(0..4, 0..1);
    }
}
