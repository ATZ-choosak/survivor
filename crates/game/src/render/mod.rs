//! Everything that talks to the GPU.

mod capture;
mod entities;
mod figures;
mod gpu;
mod lairs;
mod overlay;
mod plants;
mod post;
mod props;
mod rivers;
mod shadow;
mod sky;
mod terrain;
mod textures;
mod timer;
mod turf;
mod water;

use std::{
    error::Error,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use sim::{GameState, Shower, Weather};
use wgpu::util::DeviceExt;
use winit::{dpi::PhysicalSize, event_loop::OwnedDisplayHandle, window::Window};
use worldgen::Heightmap;

use crate::{
    camera::{Camera, Frustum},
    felling::Felling,
    lighting::Lighting,
    meadow::{Meadow, forest_at},
    ripples::{RINGS, Ripples},
    settings::{Quality, SurfaceQuality, WaterQuality},
    shapes::{LAMPS, SHADES, Shapes},
};
use entities::Entities;
use figures::FigurePipelines;
use gpu::Gpu;
use lairs::Lairs;
use overlay::Overlay;
pub use overlay::UiFrame;
use plants::{MeadowBuffer, Plants};
use post::{LIGHT_FORMAT, Pictures, Post, scaled_size};
use props::Props;
use rivers::{RiverPipelines, Rivers};
use shadow::{CASCADES, Caster, Due, Schedule, ShadowMaps};
use sky::Sky;
pub use terrain::TerrainMesh;
use terrain::{LodChoice, Terrain, TerrainPipelines};
use timer::GpuTimer;
use water::Water;

/// The water animation repeats after this many seconds, which keeps time precise in `f32`.
const WAVE_PERIOD: f64 = 512.0;

/// Distances at which fog hides all but a third: on the island, where it is complete well before
/// the edge of the water plane, and in the damp air of the lairs.
const FOG: f32 = 2600.0;
const FOG_BELOW: f32 = 44.0;
/// How thick the mist in the forest is, per metre: seen from inside it, and from a beach or a peak.
const MIST: f32 = 0.0115;
const MIST_FROM_OUTSIDE: f32 = 0.0014;
/// Mist that hides all but this share hides a tree.
const HIDDEN: f32 = 0.02;

/// Reads the ground under water. Goes before the shaders that need it.
const BED: &str = include_str!("shaders/bed.wgsl");
/// Rings on the water. Goes before the shaders of the sea and the rivers.
const RIPPLES: &str = include_str!("shaders/ripples.wgsl");

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub const CAPTURE_SIZE: [u32; 2] = [1920, 1080];

/// Behind the loading screen.
const LOADING_COLOR: wgpu::Color = wgpu::Color {
    r: 0.004,
    g: 0.012,
    b: 0.020,
    a: 1.0,
};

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
    mist: [f32; 4],
    grid: [f32; 4],
    shadow_from_world: [[[f32; 4]; 4]; CASCADES],
    shadow_size: [f32; 4],
    quality: [f32; 4],
    lamps_used: [f32; 4],
    lamps: [[f32; 4]; LAMPS],
    lamp_colors: [[f32; 4]; LAMPS],
    shades: [[f32; 4]; SHADES],
    ripples: [[f32; 4]; RINGS],
}

/// What one frame drew of the world.
#[derive(Debug, Default, Clone, Copy)]
pub struct DrawStats {
    pub triangles: u32,
    /// Chunks of terrain.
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
    /// Like `Transparent`, but does not hide what is drawn later.
    Overlay,
}

/// The world as one frame shows it.
#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub camera: &'a Camera,
    pub state: &'a GameState,
    /// Drives the animation of the water.
    pub seconds: f64,
    pub shapes: &'a Shapes,
    /// Height of the ground below the camera.
    pub ground: f32,
    /// What is being done to the trees and rocks.
    pub felling: &'a Felling,
    /// Rings on the water around the player.
    pub ripples: &'a Ripples,
}

/// A frame that was shown.
#[derive(Debug, Clone, Copy)]
pub struct Shown {
    pub stats: DrawStats,
    /// Time spent waiting for the display rather than working.
    pub waited: Duration,
}

/// The parts every world pipeline has in common.
struct PipelineBuilder {
    layout: wgpu::PipelineLayout,
    color_format: wgpu::TextureFormat,
}

impl PipelineBuilder {
    fn build(
        &self,
        device: &wgpu::Device,
        label: &str,
        shader: &str,
        buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
        primitive: wgpu::PrimitiveState,
        layer: Layer,
    ) -> wgpu::RenderPipeline {
        let shader = with_common(shader);
        self.build_with(
            device,
            label,
            &self.layout,
            &shader,
            buffers,
            primitive,
            layer,
        )
    }

    /// Builds a pipeline with entry points `vs_main` and `fs_main`, drawn with reverse-Z depth.
    #[expect(clippy::too_many_arguments)]
    fn build_with(
        &self,
        device: &wgpu::Device,
        label: &str,
        layout: &wgpu::PipelineLayout,
        shader: &str,
        buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
        primitive: wgpu::PrimitiveState,
        layer: Layer,
    ) -> wgpu::RenderPipeline {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(shader.into()),
        });
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers,
            },
            primitive,
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(match layer {
                    Layer::Solid | Layer::Transparent => true,
                    Layer::Background | Layer::Overlay => false,
                }),
                depth_compare: Some(match layer {
                    Layer::Solid | Layer::Transparent | Layer::Overlay => {
                        wgpu::CompareFunction::Greater
                    }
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
                        Layer::Transparent | Layer::Overlay => {
                            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING)
                        }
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
    quality: Quality,
    targets: Targets,
    globals: wgpu::Buffer,
    globals_layout: wgpu::BindGroupLayout,
    shadows: ShadowMaps,
    schedule: Schedule,
    terrain: TerrainPipelines,
    water: Water,
    rivers: RiverPipelines,
    sky: Sky,
    entities: Entities,
    props: Props,
    figures: FigurePipelines,
    lairs: Lairs,
    plants: Plants,
    materials: textures::Surfaces,
    surface_sampler: wgpu::Sampler,
    post: Post,
    overlay: Overlay,
    timer: Option<GpuTimer>,
    gpu_ms: Option<f32>,
    island: Option<Island>,
}

/// What belongs to one island.
struct Island {
    terrain: Terrain,
    rivers: Rivers,
    meadow: MeadowBuffer,
    heights: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
    /// Sample spacing and half size of the map, in metres.
    spacing: f32,
    half_size: f32,
}

/// What depends on the size of the window.
struct Targets {
    /// Size of the drawn world in pixels.
    size: [u32; 2],
    depth: wgpu::TextureView,
    pictures: Pictures,
}

impl Renderer {
    pub async fn new(
        window: Arc<Window>,
        display: OwnedDisplayHandle,
        vsync: bool,
        quality: Quality,
    ) -> Result<Self, Box<dyn Error>> {
        let start = Instant::now();
        let gpu = Gpu::new(window, display, vsync).await?;
        let device = &gpu.device;

        let schedule = Schedule::new(quality.shadows);
        let shadows = ShadowMaps::new(device, schedule.plan());
        let both = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let globals_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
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
                wgpu::BindGroupLayoutEntry {
                    visibility: both,
                    ..fragment_entry(
                        3,
                        wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                    )
                },
                textures::entry(4),
                textures::entry(5),
                fragment_entry(
                    6,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
            ],
        });
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let pipelines = PipelineBuilder {
            layout: device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("world"),
                bind_group_layouts: &[Some(&globals_layout)],
                immediate_size: 0,
            }),
            color_format: LIGHT_FORMAT,
        };
        let post = Post::new(device, gpu.color_format(), &globals_layout);
        let this = Self {
            quality,
            targets: Targets::new(&gpu, &post, gpu.size(), quality.render_scale),
            globals,
            terrain: TerrainPipelines::new(device, &pipelines, &shadows.pipeline_layout),
            water: Water::new(device, &pipelines),
            rivers: RiverPipelines::new(device, &pipelines),
            sky: Sky::new(device, &pipelines),
            entities: Entities::new(device, &pipelines, &shadows.pipeline_layout),
            props: Props::new(device, &pipelines, &shadows.pipeline_layout),
            figures: FigurePipelines::new(
                device,
                &gpu.queue,
                &pipelines,
                &globals_layout,
                &shadows.layout,
            ),
            lairs: Lairs::new(device, &pipelines),
            plants: Plants::new(
                device,
                &gpu.queue,
                &pipelines,
                &globals_layout,
                &shadows.layout,
            ),
            materials: textures::materials(device, &gpu.queue),
            surface_sampler: textures::sampler(device),
            overlay: Overlay::new(device, gpu.color_format()),
            timer: GpuTimer::new(device, &gpu.queue),
            gpu_ms: None,
            globals_layout,
            shadows,
            schedule,
            post,
            island: None,
            gpu,
        };
        if this.timer.is_none() {
            log::info!("this GPU does not report how long it works");
        }
        log::info!("GPU ready in {} ms", start.elapsed().as_millis());
        Ok(this)
    }

    /// Replaces the island. Takes long enough to be noticed, so call it at load time only.
    pub fn set_island(
        &mut self,
        map: &Heightmap,
        mesh: TerrainMesh,
        meadow: Meadow,
    ) -> Result<(), Box<dyn Error>> {
        let start = Instant::now();
        let bytes = mesh.gpu_bytes();
        // The old island first, so that both never need memory at the same time.
        self.island = None;
        let heights = upload_heights(&self.gpu, map);
        let config = map.config();
        self.island = Some(Island {
            terrain: Terrain::new(&self.gpu.device, mesh),
            rivers: Rivers::new(&self.gpu.device, map.rivers()),
            meadow: MeadowBuffer::new(&self.gpu.device, &self.gpu.queue, &self.plants, meadow),
            bind_group: self.bind_globals(&heights),
            heights,
            spacing: config.spacing,
            half_size: config.half_size(),
        });
        self.schedule.restart();
        // Wait for the copy so that the time is real and the first frame does not pay for it.
        self.gpu.queue.submit([]);
        self.gpu.device.poll(wgpu::PollType::wait_indefinitely())?;
        log::info!(
            "terrain uploaded in {} ms: {:.1} MB",
            start.elapsed().as_millis(),
            bytes as f64 / 1e6
        );
        Ok(())
    }

    fn bind_globals(&self, heights: &wgpu::TextureView) -> wgpu::BindGroup {
        self.gpu
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("globals"),
                layout: &self.globals_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.globals.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&self.shadows.view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.shadows.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(heights),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(&self.materials.colors),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::TextureView(&self.materials.normals),
                    },
                    wgpu::BindGroupEntry {
                        binding: 6,
                        resource: wgpu::BindingResource::Sampler(&self.surface_sampler),
                    },
                ],
            })
    }

    /// Makes only what the change needs, so calling it with the same quality costs nothing.
    pub fn set_quality(&mut self, quality: Quality) {
        let before = std::mem::replace(&mut self.quality, quality);
        if before.render_scale != quality.render_scale {
            self.resize_targets();
        }
        if before.shadows != quality.shadows {
            self.schedule = Schedule::new(quality.shadows);
            self.shadows.resize(&self.gpu.device, self.schedule.plan());
            if let Some(mut island) = self.island.take() {
                island.bind_group = self.bind_globals(&island.heights);
                self.island = Some(island);
            }
        }
    }

    pub fn set_vsync(&mut self, vsync: bool) {
        self.gpu.set_vsync(vsync);
    }

    pub fn device_type(&self) -> wgpu::DeviceType {
        self.gpu.device_type
    }

    /// How long the GPU worked on a recent frame in milliseconds, if it can tell.
    pub fn gpu_ms(&self) -> Option<f32> {
        self.gpu_ms
    }

    pub fn max_texture_side(&self) -> usize {
        self.gpu.device.limits().max_texture_dimension_2d as usize
    }

    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        self.gpu.resize(size);
        if !self.gpu.is_minimized() {
            self.resize_targets();
        }
    }

    fn resize_targets(&mut self) {
        let scale = self.quality.render_scale;
        self.targets = Targets::new(&self.gpu, &self.post, self.gpu.size(), scale);
    }

    pub fn is_minimized(&self) -> bool {
        self.gpu.is_minimized()
    }

    /// Draws and presents one frame: the scene if there is one and its island is loaded, and
    /// the UI over it. `None` means the frame was skipped.
    pub fn render(
        &mut self,
        scene: Option<Scene>,
        mut ui: UiFrame,
    ) -> Result<Option<Shown>, Box<dyn Error>> {
        self.overlay.update_textures(&self.gpu, &mut ui);
        let start = Instant::now();
        let acquired = self.gpu.acquire();
        let waited = start.elapsed();
        let frame = match acquired {
            Ok(Some(frame)) => frame,
            Ok(None) | Err(_) => {
                self.overlay.free_textures(&mut ui);
                return acquired.map(|_| None);
            }
        };
        let window = frame.texture.create_view(&Default::default());
        let stats = self.draw(scene, &ui, &window, self.gpu.size());
        self.gpu.present(frame);
        self.overlay.free_textures(&mut ui);
        let latest = self
            .timer
            .as_mut()
            .and_then(|timer| timer.collect(&self.gpu.device));
        self.gpu_ms = latest.or(self.gpu_ms);
        Ok(Some(Shown { stats, waited }))
    }

    /// Draws one frame into an offscreen texture and saves it as a BMP file.
    pub fn capture(
        &mut self,
        scene: Option<Scene>,
        mut ui: UiFrame,
        path: &Path,
    ) -> Result<DrawStats, Box<dyn Error>> {
        let texture = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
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
        let scale = self.quality.render_scale;
        self.targets = Targets::new(&self.gpu, &self.post, CAPTURE_SIZE, scale);
        self.overlay.update_textures(&self.gpu, &mut ui);
        let stats = self.draw(scene, &ui, &color, CAPTURE_SIZE);
        self.overlay.free_textures(&mut ui);
        capture::save_bmp(&self.gpu.device, &self.gpu.queue, &texture, path)?;
        Ok(stats)
    }

    fn globals(&self, scene: &Scene, island: &Island, light: &Lighting, due: &Due) -> Globals {
        let Scene {
            camera,
            state,
            seconds,
            shapes,
            ground: _,
            felling: _,
            ripples,
        } = *scene;
        let color = |c: Vec3| c.extend(1.0).to_array();
        let [width, height] = self.targets.size.map(|side| side as f32);
        let aspect = width / height;
        let [right, up, forward] = camera.rays(aspect);
        let [near, middle, far] = due.cascades.map(|c| c.texel);
        let full_water = match self.quality.water {
            WaterQuality::Simple => 0.0,
            WaterQuality::Full => 1.0,
        };
        let below = sim::plan_at(camera.position).is_some();
        // By day nobody sees torch light, so it costs nothing either.
        let dusk = if below {
            1.0
        } else {
            1.0 - ((light.to_sun.y + 0.05) / 0.25).clamp(0.0, 1.0)
        };
        let mut lamps = [[0.0; 4]; LAMPS];
        let mut lamp_colors = [[0.0; 4]; LAMPS];
        let mut shades = [[0.0; 4]; SHADES];
        let mut used = [0; 2];
        if dusk > 0.0 {
            for (i, lamp) in shapes.lamps.iter().take(LAMPS).enumerate() {
                lamps[i] = lamp.at.extend(lamp.brightness * dusk).to_array();
                lamp_colors[i] = lamp.color.extend(lamp.reach).to_array();
                used[0] = i + 1;
            }
            for (i, shade) in shapes.shades.iter().take(SHADES).enumerate() {
                shades[i] = shade.to_array();
                used[1] = i + 1;
            }
        }
        // More than all of it leaves no gaps.
        let cover = if shapes.storm { 1.75 } else { cover(state) };
        let forest = if below {
            0.0
        } else {
            forest_at(camera.position)
        };
        let mist = if below { 0.0 } else { mist(forest) };
        let detailed = match self.quality.surfaces {
            SurfaceQuality::Plain => 0.0,
            SurfaceQuality::Detailed => 1.0,
        };
        Globals {
            clip_from_world: camera.view_proj(aspect).to_cols_array_2d(),
            camera: camera
                .position
                .extend((seconds % WAVE_PERIOD) as f32)
                .to_array(),
            view_right: right.extend(1.0 / width).to_array(),
            view_up: up.extend(1.0 / height).to_array(),
            view_forward: forward
                .extend(plants::plan(self.quality.plants).turf)
                .to_array(),
            to_sun: light.to_sun.extend(0.0).to_array(),
            to_light: light.to_light.extend(0.0).to_array(),
            light: color(light.light),
            sun_disc: color(light.sun_disc),
            zenith: color(light.sky.zenith),
            horizon: color(light.sky.horizon),
            glow: color(light.sky.glow),
            sky_light: (light.sky.sky_light)
                .extend(plants::plan(self.quality.plants).forest)
                .to_array(),
            ground_light: color(light.sky.ground_light),
            mist: [mist, forest, 0.0, 0.0],
            // The tide moves less than half a millimetre per tick, so it needs no interpolation.
            grid: [
                island.spacing,
                island.half_size,
                state.sea_at(camera.position),
                if below {
                    FOG_BELOW
                } else {
                    // Rain takes the view.
                    let storm = if shapes.storm { 0.40 } else { 1.0 };
                    FOG * (1.0 - 0.72 * overcast(state)) * storm
                },
            ],
            shadow_from_world: due.cascades.map(|c| c.from_world.to_cols_array_2d()),
            shadow_size: [near, middle, far, self.schedule.distance()],
            quality: [
                due.count as f32,
                water::wave_count(self.quality.water) as f32,
                full_water,
                cover,
            ],
            lamps_used: [
                used[0] as f32,
                used[1] as f32,
                plants::plan(self.quality.plants).reach,
                detailed,
            ],
            lamps,
            lamp_colors,
            shades,
            ripples: ripples.packed(),
        }
    }

    fn draw(
        &mut self,
        scene: Option<Scene>,
        ui: &UiFrame,
        window: &wgpu::TextureView,
        size: [u32; 2],
    ) -> DrawStats {
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        if let Some(timer) = &mut self.timer {
            timer.begin(&mut encoder);
        }
        let mut stats = DrawStats::default();
        let mut drawn = None;
        if let (Some(scene), Some(mut island)) = (scene, self.island.take()) {
            let buildings = &scene.state.buildings;
            island.meadow.make_room(&self.gpu.queue, buildings);
            island.meadow.pick(&self.gpu.queue, &scene.state.picked);
            let sunny;
            (stats, sunny) = self.draw_world(&scene, &island, &mut encoder);
            (self.post).prepare(
                &mut encoder,
                &self.targets.pictures,
                &island.bind_group,
                self.quality.effects,
                sunny,
            );
            drawn = Some(island);
        }

        self.overlay.prepare(&self.gpu, &mut encoder, ui, size);
        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("window"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: window,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(LOADING_COLOR),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            })
            .forget_lifetime();
        if let Some(island) = &drawn {
            let (pictures, effects) = (&self.targets.pictures, self.quality.effects);
            (self.post).finish(&mut pass, pictures, &island.bind_group, effects);
        }
        self.overlay.draw(&mut pass, ui, size);
        drop(pass);
        if let Some(timer) = &self.timer {
            timer.end(&mut encoder);
        }
        self.gpu.queue.submit([encoder.finish()]);
        self.island = drawn.or(self.island.take());
        stats
    }

    fn draw_world(
        &mut self,
        scene: &Scene,
        island: &Island,
        encoder: &mut wgpu::CommandEncoder,
    ) -> (DrawStats, bool) {
        let camera = scene.camera;
        let [width, height] = self.targets.size;
        let below = sim::plan_at(camera.position);
        let light = match below {
            Some(_) => Lighting::underground(),
            None => Lighting::at(
                scene.state.day_night.phase,
                scene.state.day_night.progress(),
            )
            .overcast(overcast(scene.state))
            .misty(forest_at(camera.position)),
        };
        // Sun and moon swap at the horizon, where both are dark and cast nothing.
        let lit = light.light != Vec3::ZERO;
        let aspect = width as f32 / height as f32;
        let due = self.schedule.next(camera, aspect, light.to_light, lit);

        let globals = self.globals(scene, island, &light, &due);
        let queue = &self.gpu.queue;
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        let blocks = self.entities.upload(queue, scene.shapes);
        let props = self.props.upload(queue, scene.shapes);
        self.figures.upload(queue, &scene.shapes.figures);
        let view = Frustum::new(&Mat4::from_cols_array_2d(&globals.clip_from_world));
        let mut plants = plants::plan(self.quality.plants);
        if below.is_none() {
            // What the mist hides anyway is not worth drawing.
            plants.forest = plants.forest.min(sight(mist(forest_at(camera.position))));
        }
        let volumes = std::array::from_fn(|layer| {
            due.draw[layer].then(|| Frustum::new(&due.cascades[layer].from_world))
        });
        self.plants.upload(
            queue,
            &scene.state.nodes,
            &island.meadow,
            scene.felling,
            camera.position,
            &view,
            &volumes,
            &plants,
        );
        let mut lods = LodChoice {
            camera: camera.position,
            scale: self.quality.terrain.lod_scale(),
            coarser: 0,
        };

        let mut shadow_triangles = 0;
        for (layer, plan) in self.schedule.plan().cascades.iter().enumerate() {
            if !due.draw[layer] {
                continue;
            }
            let from_world = due.cascades[layer].from_world;
            let [spacing, half_size, ..] = globals.grid;
            let caster = Caster {
                clip_from_world: from_world.to_cols_array_2d(),
                grid: [spacing, half_size, plan.sink(), 0.0],
            };
            lods.coarser = plan.coarser;
            let volume = Frustum::new(&from_world);
            let mut pass = self.shadows.begin(queue, encoder, layer, &caster);
            shadow_triangles += island
                .terrain
                .draw_shadow(&mut pass, &self.terrain, &volume, lods)
                .triangles;
            shadow_triangles += self.entities.draw_shadow(&mut pass, blocks);
            shadow_triangles += self.props.draw_shadow(&mut pass, &props);
            shadow_triangles += (self.plants).draw_shadow(
                &mut pass,
                &island.meadow,
                camera.position,
                layer,
                &plants,
            );
            let figures = &scene.shapes.figures;
            shadow_triangles += self.figures.draw_shadow(&mut pass, figures, &volume);
        }
        lods.coarser = 0;

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("world"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.targets.pictures.world,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    // The sky covers everything that is left.
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.targets.depth,
                depth_ops: Some(wgpu::Operations {
                    // Reverse-Z: 0 is infinitely far away.
                    load: wgpu::LoadOp::Clear(0.0),
                    // Tells later where the sky is.
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &island.bind_group, &[]);
        // Near things first, because they hide much of the rest.
        let mut triangles = self.entities.draw_solid(&mut pass, blocks);
        triangles += self.props.draw_solid(&mut pass, &props);
        let figures = &scene.shapes.figures;
        triangles += (self.figures).draw(&mut pass, figures, &view, camera.position);
        if let Some(plan) = below {
            // Nothing of the island can be seen from there.
            triangles += self.lairs.draw(&mut pass, plan);
            triangles += self.plants.draw_nodes(&mut pass);
            triangles += self.props.draw_clear(&mut pass, &props);
            triangles += self.entities.draw_clear(&mut pass, blocks);
            let stats = DrawStats {
                triangles,
                shadow_triangles,
                ..DrawStats::default()
            };
            return (stats, false);
        }
        let meadow = &island.meadow;
        triangles += (self.plants).draw(
            &mut pass,
            meadow,
            camera.position,
            scene.ground,
            &view,
            &plants,
        );
        let stats = island.terrain.draw(&mut pass, &self.terrain, &view, lods);
        triangles += island.rivers.draw(&mut pass, &self.rivers, &view);
        self.water.draw(&mut pass);
        self.sky.draw(&mut pass);
        triangles += island.rivers.draw_spray(&mut pass, &self.rivers);
        triangles += self.props.draw_clear(&mut pass, &props);
        triangles += self.entities.draw_clear(&mut pass, blocks);
        let stats = DrawStats {
            triangles: stats.triangles + triangles,
            shadow_triangles,
            ..stats
        };
        (stats, lit)
    }
}

impl Targets {
    fn new(gpu: &Gpu, post: &Post, window: [u32; 2], render_scale: u32) -> Self {
        let limit = gpu.device.limits().max_texture_dimension_2d;
        let size = scaled_size(window, render_scale, limit);
        let depth = create_depth(&gpu.device, size);
        Self {
            size,
            pictures: post.pictures(&gpu.device, size, &depth),
            depth,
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
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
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

/// Stands for a dry place in the texture of heights. Must match shaders/ground.wgsl.
const NO_RIVER: f32 = -1000.0;

/// Copies the heightmap to the GPU as it is, one texel per sample: the height of the ground, and
/// that of the river over it.
fn upload_heights(gpu: &Gpu, map: &Heightmap) -> wgpu::TextureView {
    let side = map.samples_per_side() as u32;
    let texels: Vec<[f32; 2]> = (map.samples().iter().zip(map.river_levels()))
        .map(|(&height, &river)| [height, river.max(NO_RIVER)])
        .collect();
    gpu.device
        .create_texture_with_data(
            &gpu.queue,
            &wgpu::TextureDescriptor {
                label: Some("heights"),
                size: extent([side; 2]),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rg32Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            Default::default(),
            bytemuck::cast_slice(&texels),
        )
        .create_view(&Default::default())
}

/// Share of the sky that clouds cover. They gather before a storm or a shower.
fn cover(state: &GameState) -> f32 {
    let still = |ticks_left: u32, seconds: u32| {
        (ticks_left as f32 / sim::config::seconds(seconds) as f32).min(1.0)
    };
    let storm = match state.weather {
        Weather::Clear { ticks_left } => 0.38 + 0.62 * (1.0 - still(ticks_left, 60)),
        Weather::AcidRain { .. } => 1.0,
    };
    let shower = match state.shower {
        Shower::Dry { ticks_left } => 0.38 + 0.52 * (1.0 - still(ticks_left, 40)),
        Shower::Falling { ticks_left } => 0.38 + 0.52 * still(ticks_left, 30),
    };
    storm.max(shower)
}

/// How thick the mist is where there is `forest` around the camera, see [`forest_at`].
fn mist(forest: f32) -> f32 {
    MIST_FROM_OUTSIDE + (MIST - MIST_FROM_OUTSIDE) * forest
}

/// How far away the mist hides a tree. It starts slowly, as in shaders/common.wgsl, and is
/// thinner for who looks uphill.
fn sight(mist: f32) -> f32 {
    const UPHILL: f32 = 0.75;
    -HIDDEN.ln() / (UPHILL * mist) + 36.0
}

/// How far the clouds have closed, from 0 to 1.
fn overcast(state: &GameState) -> f32 {
    ((cover(state) - 0.5) / 0.38).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::offset_of;
    use wgpu::naga::{Module, TypeInner, front::wgsl, valid};

    fn world_shaders() -> [String; 11] {
        [
            terrain::SHADER,
            turf::SHADER,
            &water::shader(),
            rivers::SHADER,
            rivers::SPRAY_SHADER,
            include_str!("shaders/sky.wgsl"),
            entities::SHADER,
            props::SHADER,
            plants::SHADER,
            figures::SHADER,
            lairs::SHADER,
        ]
        .map(with_common)
    }

    fn shadow_shaders() -> [&'static str; 5] {
        [
            include_str!("shaders/shadow.wgsl"),
            entities::SHADOW_SHADER,
            props::SHADOW_SHADER,
            plants::SHADOW_SHADER,
            figures::SHADOW_SHADER,
        ]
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
            to_sun to_light light sun_disc zenith horizon glow sky_light ground_light mist grid
            shadow_from_world shadow_size quality lamps_used lamps lamp_colors shades ripples);
        for shader in world_shaders() {
            let module = wgsl::parse_str(&shader).unwrap();
            assert_eq!(
                layout(&module, "Globals"),
                (size_of::<Globals>(), globals.clone())
            );
        }
        for shader in shadow_shaders() {
            let module = wgsl::parse_str(shader).unwrap();
            assert_eq!(
                layout(&module, "Caster"),
                (size_of::<Caster>(), offsets!(Caster: clip_from_world grid))
            );
        }
    }

    #[test]
    fn shaders_are_valid() {
        let post = [
            post::BLOOM_SHADER.to_string(),
            post::rays_shader(),
            post::shader(),
        ];
        let shadows = shadow_shaders().map(str::to_string);
        for shader in world_shaders().into_iter().chain(shadows).chain(post) {
            let module = wgsl::parse_str(&shader).unwrap_or_else(|e| panic!("{e}"));
            valid::Validator::new(valid::ValidationFlags::all(), Default::default())
                .validate(&module)
                .unwrap_or_else(|e| panic!("{e:?}"));
        }
    }

    #[test]
    fn constants_repeated_in_shaders_agree() {
        let common = include_str!("shaders/common.wgsl");
        assert!(common.contains(&format!("array<mat4x4<f32>, {CASCADES}>")));
        assert!(common.contains(&format!("lamps: array<vec4<f32>, {LAMPS}>")));
        assert!(common.contains(&format!("lamp_colors: array<vec4<f32>, {LAMPS}>")));
        assert!(common.contains(&format!("shades: array<vec4<f32>, {SHADES}>")));
    }
}
