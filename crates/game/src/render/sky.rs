//! The sky behind everything else.

use super::{Layer, PipelineBuilder};

pub struct Sky {
    pipeline: wgpu::RenderPipeline,
}

impl Sky {
    pub fn new(device: &wgpu::Device, pipelines: &PipelineBuilder) -> Self {
        Self {
            pipeline: pipelines.build(
                device,
                "sky",
                include_str!("shaders/sky.wgsl"),
                &[],
                Default::default(),
                Layer::Background,
            ),
        }
    }

    /// Fills what is still empty, so draw it last. Expects the globals bind group to be set.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.draw(0..3, 0..1);
    }
}
