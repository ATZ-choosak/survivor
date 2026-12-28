//! The texture that the world is drawn into when its size differs from the window's.

use super::extent;

pub struct Upscaler {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}

/// A texture for the world, and the bindings to stretch it over the window.
pub struct Scaled {
    pub view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
}

/// Size of the drawn world for a window of `window` pixels.
pub fn scaled_size(window: [u32; 2], percent: u32, limit: u32) -> [u32; 2] {
    let longest = u64::from(window[0].max(window[1]).max(1));
    window.map(|side| {
        let side = u64::from(side);
        let scaled = (side * u64::from(percent) + 50) / 100;
        // Both sides shrink alike when one hits the limit.
        let most = u64::from(limit) * side / longest;
        scaled.min(most).max(1) as u32
    })
}

impl Upscaler {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("upscale"),
            entries: &[
                super::fragment_entry(
                    0,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                super::fragment_entry(
                    1,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
            ],
        });
        let module = device.create_shader_module(wgpu::include_wgsl!("shaders/upscale.wgsl"));
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("upscale"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        Self {
            pipeline: device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("upscale"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                multiview_mask: None,
                cache: None,
            }),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("upscale"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            layout,
        }
    }

    pub fn target(
        &self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        size: [u32; 2],
    ) -> Scaled {
        let view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("scaled world"),
                size: extent(size),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scaled world"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        Scaled { view, bind_group }
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, scaled: &Scaled) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &scaled.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_scale_and_stay_possible() {
        assert_eq!(scaled_size([1920, 1080], 100, 8192), [1920, 1080]);
        assert_eq!(scaled_size([1920, 1080], 60, 8192), [1152, 648]);
        assert_eq!(scaled_size([1920, 1080], 150, 8192), [2880, 1620]);
        assert_eq!(scaled_size([7680, 4320], 150, 8192), [8192, 4608]);
        assert_eq!(scaled_size([1, 1], 50, 8192), [1, 1]);
    }
}
