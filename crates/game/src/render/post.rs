//! What a camera adds to the light of the world: glow around bright things, shafts of light and
//! reflections in the lens, and the way from light to the colors of the screen. Also stretches
//! the picture over the window if it was drawn in another size.

use super::{extent, fragment_entry, with_common};
use crate::settings::EffectQuality;

/// Keeps light that is far brighter than the screen.
pub const LIGHT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Pictures of the glow, each half as wide as the one before.
const LEVELS: u32 = 6;

pub const BLOOM_SHADER: &str = include_str!("shaders/bloom.wgsl");

pub fn rays_shader() -> String {
    with_common(
        &[
            include_str!("shaders/screen.wgsl"),
            include_str!("shaders/rays.wgsl"),
        ]
        .concat(),
    )
}

pub fn shader() -> String {
    with_common(
        &[
            include_str!("shaders/screen.wgsl"),
            include_str!("shaders/post.wgsl"),
        ]
        .concat(),
    )
}

pub struct Post {
    first: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    rays: wgpu::RenderPipeline,
    /// In the order of [`EffectQuality::ALL`].
    finish: [wgpu::RenderPipeline; 3],
    chain_layout: wgpu::BindGroupLayout,
    screen_layout: wgpu::BindGroupLayout,
    finish_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}

/// The picture of the world and what is made from it, for one size of the window.
pub struct Pictures {
    pub world: wgpu::TextureView,
    /// Bloom from the largest to the smallest.
    levels: Vec<wgpu::TextureView>,
    /// Reads the world, and then each level but the last.
    down: Vec<wgpu::BindGroup>,
    /// Reads each level but the first.
    up: Vec<wgpu::BindGroup>,
    rays: wgpu::TextureView,
    screen: wgpu::BindGroup,
    finish: wgpu::BindGroup,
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

const PICTURE: wgpu::BindingType = wgpu::BindingType::Texture {
    sample_type: wgpu::TextureSampleType::Float { filterable: true },
    view_dimension: wgpu::TextureViewDimension::D2,
    multisampled: false,
};
const SAMPLER: wgpu::BindingType = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);

impl Post {
    pub fn new(
        device: &wgpu::Device,
        window: wgpu::TextureFormat,
        globals: &wgpu::BindGroupLayout,
    ) -> Self {
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        let depth = wgpu::BindGroupLayoutEntry {
            // The vertex shader looks whether the sun is hidden.
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ..fragment_entry(
                0,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            )
        };
        let chain_layout = layout(
            "bloom",
            &[fragment_entry(0, PICTURE), fragment_entry(1, SAMPLER)],
        );
        let screen_layout = layout("rays", &[depth, fragment_entry(1, SAMPLER)]);
        let finish_layout = layout(
            "post",
            &[
                depth,
                fragment_entry(1, SAMPLER),
                fragment_entry(2, PICTURE),
                fragment_entry(3, PICTURE),
                fragment_entry(4, PICTURE),
            ],
        );
        let module = |label, source: String| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            })
        };
        let bloom = module("bloom", BLOOM_SHADER.to_string());
        let rays = module("rays", rays_shader());
        let post = module("post", shader());
        let pipeline = |label,
                        module: &wgpu::ShaderModule,
                        entry,
                        groups: &[Option<&wgpu::BindGroupLayout>],
                        format,
                        blend,
                        constants: &[(&str, f64)]| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: groups,
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(entry),
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants,
                        ..Default::default()
                    },
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let add = wgpu::BlendState {
            color: add,
            alpha: add,
        };
        let chain = |label, entry, blend| {
            let groups = [Some(&chain_layout)];
            pipeline(label, &bloom, entry, &groups, LIGHT_FORMAT, blend, &[])
        };
        Self {
            first: chain("bloom first", "fs_first", None),
            down: chain("bloom down", "fs_down", None),
            up: chain("bloom up", "fs_up", Some(add)),
            rays: pipeline(
                "rays",
                &rays,
                "fs_main",
                &[Some(globals), Some(&screen_layout)],
                RAYS_FORMAT,
                None,
                &[],
            ),
            finish: EffectQuality::ALL.map(|effects| {
                let constants = [
                    ("BLOOM", f64::from(u8::from(has_bloom(effects)))),
                    ("LENS", f64::from(u8::from(has_lens(effects)))),
                ];
                let groups = [Some(globals), Some(&finish_layout)];
                pipeline("post", &post, "fs_main", &groups, window, None, &constants)
            }),
            chain_layout,
            screen_layout,
            finish_layout,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("post"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
        }
    }

    pub fn pictures(
        &self,
        device: &wgpu::Device,
        size: [u32; 2],
        depth: &wgpu::TextureView,
    ) -> Pictures {
        let picture = |label, size: [u32; 2], format, levels| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: extent(size),
                mip_level_count: levels,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let half = size.map(|side| (side / 2).max(1));
        let count = LEVELS.min(half[0].max(half[1]).ilog2() + 1);
        let world = picture("light", size, LIGHT_FORMAT, 1).create_view(&Default::default());
        let bloom = picture("bloom", half, LIGHT_FORMAT, count);
        let rays = picture("rays", half, RAYS_FORMAT, 1).create_view(&Default::default());
        let levels: Vec<_> = (0..count)
            .map(|level| {
                bloom.create_view(&wgpu::TextureViewDescriptor {
                    base_mip_level: level,
                    mip_level_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let view = wgpu::BindingResource::TextureView;
        let bind = |label, layout, resources: &[wgpu::BindingResource<'_>]| {
            let entries: Vec<_> = (resources.iter().enumerate())
                .map(|(i, resource)| wgpu::BindGroupEntry {
                    binding: i as u32,
                    resource: resource.clone(),
                })
                .collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout,
                entries: &entries,
            })
        };
        let sampler = || wgpu::BindingResource::Sampler(&self.sampler);
        let read = |picture| bind("bloom", &self.chain_layout, &[view(picture), sampler()]);
        let (_, all_but_last) = levels.split_last().expect("at least one level");
        Pictures {
            down: std::iter::once(&world)
                .chain(all_but_last)
                .map(read)
                .collect(),
            up: levels[1..].iter().map(read).collect(),
            screen: bind("rays", &self.screen_layout, &[view(depth), sampler()]),
            finish: bind(
                "post",
                &self.finish_layout,
                &[
                    view(depth),
                    sampler(),
                    view(&world),
                    view(&levels[0]),
                    view(&rays),
                ],
            ),
            world,
            levels,
            rays,
        }
    }

    /// Makes everything that [`Post::finish`] adds to the world. `sunny` says whether sun or
    /// moon shine at all.
    pub fn prepare(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        pictures: &Pictures,
        globals: &wgpu::BindGroup,
        effects: EffectQuality,
        sunny: bool,
    ) {
        if has_bloom(effects) {
            for (level, source) in pictures.down.iter().enumerate() {
                let mut pass = begin(encoder, "bloom down", &pictures.levels[level], false);
                pass.set_pipeline(if level == 0 { &self.first } else { &self.down });
                pass.set_bind_group(0, source, &[]);
                pass.draw(0..3, 0..1);
            }
            for (level, source) in pictures.up.iter().enumerate().rev() {
                let mut pass = begin(encoder, "bloom up", &pictures.levels[level], true);
                pass.set_pipeline(&self.up);
                pass.set_bind_group(0, source, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        if has_lens(effects) {
            let mut pass = begin(encoder, "rays", &pictures.rays, false);
            if sunny {
                pass.set_pipeline(&self.rays);
                pass.set_bind_group(0, globals, &[]);
                pass.set_bind_group(1, &pictures.screen, &[]);
                pass.draw(0..3, 0..1);
            }
        }
    }

    /// Fills the window with the finished picture.
    pub fn finish(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pictures: &Pictures,
        globals: &wgpu::BindGroup,
        effects: EffectQuality,
    ) {
        pass.set_pipeline(&self.finish[effects as usize]);
        pass.set_bind_group(0, globals, &[]);
        pass.set_bind_group(1, &pictures.finish, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// Red for the shafts around the sun on the screen, green for the light in the mist.
const RAYS_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg8Unorm;

fn has_bloom(effects: EffectQuality) -> bool {
    match effects {
        EffectQuality::Off => false,
        EffectQuality::Bloom | EffectQuality::Lens => true,
    }
}

fn has_lens(effects: EffectQuality) -> bool {
    match effects {
        EffectQuality::Off | EffectQuality::Bloom => false,
        EffectQuality::Lens => true,
    }
}

fn begin<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    label: &str,
    target: &wgpu::TextureView,
    keep: bool,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: if keep {
                    wgpu::LoadOp::Load
                } else {
                    wgpu::LoadOp::Clear(wgpu::Color::BLACK)
                },
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    })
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
