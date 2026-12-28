//! Everything that talks to the GPU.

mod capture;
mod gpu;
mod shadow;
mod sky;
mod terrain;
mod water;

use std::{error::Error, path::Path, sync::Arc, time::Instant};

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use sim::GameState;
use wgpu::util::DeviceExt;
use winit::{dpi::PhysicalSize, event_loop::OwnedDisplayHandle, window::Window};
use worldgen::Heightmap;

use crate::{
    camera::{Camera, Frustum},
    lighting::Lighting,
};
use gpu::Gpu;
use shadow::{CASCADES, Caster, SHADOW_DISTANCE, ShadowMaps, cascades};
use sky::Sky;
use terrain::{Terrain, TerrainMesh};
use water::Water;

/// The water animation repeats after this many seconds, which keeps time precise in `f32`.
/// Must match `WAVE_PERIOD` in shaders/water.wgsl.
const WAVE_PERIOD: f64 = 512.0;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const CAPTURE_SIZE: [u32; 2] = [1920, 1080];

/// Shared by all world shaders; must match `Globals` in shaders/common.wgsl, which explains the
/// fields.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct Globals {
    clip_from_world: [[f32; 4]; 4],
    camera: [f32; 4],
    view_right: [f32; 4],
    view_up: [f32; 4],
    view_forward: [f32; 4],
    to_sun: [f32; 4],
    to_light: [f32; 4],
    light: [f32; 4],
    sun_disc: [f32; 4],
    zenith: [f32; 4],
    horizon: [f32; 4],
    glow: [f32; 4],
    sky_light: [f32; 4],
    ground_light: [f32; 4],
    grid: [f32; 4],
    shadow_from_world: [[[f32; 4]; 4]; CASCADES],
    shadow_size: [f32; 4],
}

/// What one frame drew of the terrain.
#[derive(Debug, Default, Clone, Copy)]
pub struct DrawStats {
    pub triangles: u32,
    pub chunks: u32,
    /// Triangles drawn into all shadow maps, on top of `triangles`.
    pub shadow_triangles: u32,
}

/// How a pipeline combines with what is already drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layer {
    /// Replaces what is behind it.
    Solid,
    /// Blends over what is behind it; outputs premultiplied alpha.
    Transparent,
    /// Drawn at depth 0, where nothing else is.
    Background,
}

/// The parts every world pipeline has in common.
struct PipelineBuilder {
    layout: wgpu::PipelineLayout,
    color_format: wgpu::TextureFormat,
}

impl PipelineBuilder {
    /// Builds a pipeline with entry points `vs_main` and `fs_main`, drawn with reverse-Z depth.
    fn build(
        &self,
        device: &wgpu::Device,
        label: &str,
        shader: &str,
        buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
        primitive: wgpu::PrimitiveState,
        layer: Layer,
    ) -> wgpu::RenderPipeline {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(with_common(shader).into()),
        });
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&self.layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers,
            },
            primitive,
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(layer != Layer::Background),
                depth_compare: Some(match layer {
                    Layer::Solid | Layer::Transparent => wgpu::CompareFunction::Greater,
                    // Depth 0 only equals the cleared value.
                    Layer::Background => wgpu::CompareFunction::GreaterEqual,
                }),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: self.color_format,
                    blend: match layer {
                        Layer::Solid | Layer::Background => None,
                        Layer::Transparent => Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    },
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

fn with_common(shader: &str) -> String {
    [include_str!("shaders/common.wgsl"), shader].concat()
}

pub struct Renderer {
    gpu: Gpu,
    depth: wgpu::TextureView,
    globals: wgpu::Buffer,
    globals_bind_group: wgpu::BindGroup,
    /// Sample spacing and half size of the map, in metres.
    spacing: f32,
    half_size: f32,
    shadows: ShadowMaps,
    terrain: Terrain,
    water: Water,
    sky: Sky,
}

impl Renderer {
    pub async fn new(
        window: Arc<Window>,
        display: OwnedDisplayHandle,
        map: &Heightmap,
        vsync: bool,
    ) -> Result<Self, Box<dyn Error>> {
        let start = Instant::now();
        let gpu = Gpu::new(window, display, vsync).await?;
        let device = &gpu.device;

        let shadows = ShadowMaps::new(device);
        let heights = upload_heights(&gpu, map);
        let both = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals"),
            entries: &[
                uniform_entry(0, both),
                fragment_entry(
                    1,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                ),
                fragment_entry(
                    2,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                ),
                fragment_entry(
                    3,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
            ],
        });
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let globals_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: globals.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&shadows.view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&shadows.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&heights),
                },
            ],
        });

        let pipelines = PipelineBuilder {
            layout: device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("world"),
                bind_group_layouts: &[Some(&bind_group_layout)],
                immediate_size: 0,
            }),
            color_format: gpu.color_format(),
        };
        let water = Water::new(device, &pipelines);
        let sky = Sky::new(device, &pipelines);
        log::info!("GPU ready in {} ms", start.elapsed().as_millis());

        let start = Instant::now();
        let mesh = TerrainMesh::build(map);
        log::info!("terrain meshed in {} ms", start.elapsed().as_millis());
        let start = Instant::now();
        let bytes = mesh.gpu_bytes();
        let terrain = Terrain::new(device, &pipelines, &shadows.pipeline_layout, mesh);
        // Wait for the copy so that the time is real and the first frame does not pay for it.
        gpu.queue.submit([]);
        device.poll(wgpu::PollType::wait_indefinitely())?;
        log::info!(
            "terrain uploaded in {} ms: {:.1} MB",
            start.elapsed().as_millis(),
            bytes as f64 / 1e6
        );

        let config = map.config();
        Ok(Self {
            depth: create_depth(device, gpu.size()),
            globals,
            globals_bind_group,
            spacing: config.spacing,
            half_size: config.half_size(),
            shadows,
            terrain,
            water,
            sky,
            gpu,
        })
    }

    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        self.gpu.resize(size);
        if !self.gpu.is_minimized() {
            self.depth = create_depth(&self.gpu.device, self.gpu.size());
        }
    }

    pub fn is_minimized(&self) -> bool {
        self.gpu.is_minimized()
    }

    /// Draws and presents one frame. `None` means the frame was skipped. `seconds` drives the
    /// animation of the water.
    pub fn render(
        &mut self,
        camera: &Camera,
        state: &GameState,
        seconds: f64,
    ) -> Result<Option<DrawStats>, Box<dyn Error>> {
        let Some(frame) = self.gpu.acquire()? else {
            return Ok(None);
        };
        let color = frame.texture.create_view(&Default::default());
        let globals = self.globals(camera, state, seconds, self.gpu.size());
        let stats = self.draw_world(camera, globals, &color, &self.depth);
        self.gpu.present(frame);
        Ok(Some(stats))
    }

    /// Draws one frame into an offscreen texture and saves it as a BMP file.
    pub fn capture(
        &self,
        camera: &Camera,
        state: &GameState,
        seconds: f64,
        path: &Path,
    ) -> Result<DrawStats, Box<dyn Error>> {
        let device = &self.gpu.device;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("capture"),
            size: extent(CAPTURE_SIZE),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.gpu.color_format(),
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let color = texture.create_view(&Default::default());
        let depth = create_depth(device, CAPTURE_SIZE);
        let globals = self.globals(camera, state, seconds, CAPTURE_SIZE);
        let stats = self.draw_world(camera, globals, &color, &depth);
        capture::save_bmp(device, &self.gpu.queue, &texture, path)?;
        Ok(stats)
    }

    fn globals(
        &self,
        camera: &Camera,
        state: &GameState,
        seconds: f64,
        [width, height]: [u32; 2],
    ) -> Globals {
        let color = |c: Vec3| c.extend(1.0).to_array();
        let aspect = width as f32 / height as f32;
        let [right, up, forward] = camera.rays(aspect);
        let light = Lighting::at(state.day_night.phase, state.day_night.progress());
        let cascades = cascades(camera, aspect, light.to_light);
        let [near, middle, far] = cascades.map(|c| c.texel);
        Globals {
            clip_from_world: camera.view_proj(aspect).to_cols_array_2d(),
            camera: camera
                .position
                .extend((seconds % WAVE_PERIOD) as f32)
                .to_array(),
            view_right: right.extend(1.0 / width as f32).to_array(),
            view_up: up.extend(1.0 / height as f32).to_array(),
            view_forward: forward.extend(0.0).to_array(),
            to_sun: light.to_sun.extend(0.0).to_array(),
            to_light: light.to_light.extend(0.0).to_array(),
            light: color(light.light),
            sun_disc: color(light.sun_disc),
            zenith: color(light.sky.zenith),
            horizon: color(light.sky.horizon),
            glow: color(light.sky.glow),
            sky_light: color(light.sky.sky_light),
            ground_light: color(light.sky.ground_light),
            // The tide moves less than half a millimetre per tick, so it needs no interpolation.
            grid: [self.spacing, self.half_size, state.tide_level(), 0.0],
            shadow_from_world: cascades.map(|c| c.from_world.to_cols_array_2d()),
            shadow_size: [near, middle, far, SHADOW_DISTANCE],
        }
    }

    fn draw_world(
        &self,
        camera: &Camera,
        globals: Globals,
        color: &wgpu::TextureView,
        depth: &wgpu::TextureView,
    ) -> DrawStats {
        let queue = &self.gpu.queue;
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        let mut shadow_triangles = 0;
        for (layer, clip_from_world) in globals.shadow_from_world.into_iter().enumerate() {
            let caster = Caster {
                clip_from_world,
                grid: globals.grid,
            };
            let volume = Frustum::new(&Mat4::from_cols_array_2d(&clip_from_world));
            let mut pass = self.shadows.begin(queue, &mut encoder, layer, &caster);
            shadow_triangles += self
                .terrain
                .draw_shadow(&mut pass, camera.position, &volume)
                .triangles;
        }

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("world"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    // The sky covers everything that is left.
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    // Reverse-Z: 0 is infinitely far away.
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &self.globals_bind_group, &[]);
        let view = Frustum::new(&Mat4::from_cols_array_2d(&globals.clip_from_world));
        let stats = self.terrain.draw(&mut pass, camera.position, &view);
        self.water.draw(&mut pass);
        self.sky.draw(&mut pass);
        drop(pass);
        queue.submit([encoder.finish()]);
        DrawStats {
            shadow_triangles,
            ..stats
        }
    }
}

fn create_depth(device: &wgpu::Device, size: [u32; 2]) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("depth"),
            size: extent(size),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

fn extent(size: [u32; 2]) -> wgpu::Extent3d {
    extent_layers(size, 1)
}

fn extent_layers([width, height]: [u32; 2], layers: u32) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: layers,
    }
}

fn uniform_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn fragment_entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty,
        count: None,
    }
}

/// Copies the heightmap to the GPU as it is, one texel per sample.
fn upload_heights(gpu: &Gpu, map: &Heightmap) -> wgpu::TextureView {
    let side = map.samples_per_side() as u32;
    gpu.device
        .create_texture_with_data(
            &gpu.queue,
            &wgpu::TextureDescriptor {
                label: Some("heights"),
                size: extent([side; 2]),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R32Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            Default::default(),
            bytemuck::cast_slice(map.samples()),
        )
        .create_view(&Default::default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::offset_of;
    use wgpu::naga::{Module, TypeInner, front::wgsl, valid};

    fn world_shaders() -> [String; 3] {
        [
            include_str!("shaders/terrain.wgsl"),
            include_str!("shaders/water.wgsl"),
            include_str!("shaders/sky.wgsl"),
        ]
        .map(with_common)
    }

    /// Size of a struct in a shader, and the names and offsets of its members.
    fn layout(module: &Module, name: &str) -> (usize, Vec<(String, usize)>) {
        module
            .types
            .iter()
            .find_map(|(_, ty)| match &ty.inner {
                TypeInner::Struct { members, span } if ty.name.as_deref() == Some(name) => {
                    let member =
                        |m: &wgpu::naga::StructMember| (m.name.clone().unwrap(), m.offset as usize);
                    Some((*span as usize, members.iter().map(member).collect()))
                }
                _ => None,
            })
            .unwrap()
    }

    macro_rules! offsets {
        ($ty:ty: $($field:ident)*) => {
            vec![$((stringify!($field).to_string(), offset_of!($ty, $field))),*]
        };
    }

    #[test]
    fn uniforms_match_the_shader_layout() {
        let globals = offsets!(Globals: clip_from_world camera view_right view_up view_forward
            to_sun to_light light sun_disc zenith horizon glow sky_light ground_light grid
            shadow_from_world shadow_size);
        for shader in world_shaders() {
            let module = wgsl::parse_str(&shader).unwrap();
            assert_eq!(
                layout(&module, "Globals"),
                (size_of::<Globals>(), globals.clone())
            );
        }
        let module = wgsl::parse_str(include_str!("shaders/shadow.wgsl")).unwrap();
        assert_eq!(
            layout(&module, "Caster"),
            (size_of::<Caster>(), offsets!(Caster: clip_from_world grid))
        );
    }

    #[test]
    fn shaders_are_valid() {
        let shadow = include_str!("shaders/shadow.wgsl").to_string();
        for shader in world_shaders().into_iter().chain([shadow]) {
            let module = wgsl::parse_str(&shader).unwrap_or_else(|e| panic!("{e}"));
            valid::Validator::new(valid::ValidationFlags::all(), Default::default())
                .validate(&module)
                .unwrap_or_else(|e| panic!("{e:?}"));
        }
    }

    #[test]
    fn constants_repeated_in_shaders_agree() {
        let common = include_str!("shaders/common.wgsl");
        assert!(common.contains(&format!("const CASCADES = {CASCADES};")));
        let water = include_str!("shaders/water.wgsl");
        assert!(water.contains(&format!("const WAVE_PERIOD = {WAVE_PERIOD:.1};")));
    }
}
