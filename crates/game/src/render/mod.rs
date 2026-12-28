//! Everything that talks to the GPU.

mod capture;
mod gpu;
mod terrain;
mod water;

use std::{error::Error, path::Path, sync::Arc, time::Instant};

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use winit::{dpi::PhysicalSize, event_loop::OwnedDisplayHandle, window::Window};
use worldgen::Heightmap;

use crate::camera::{Camera, Frustum};
use gpu::Gpu;
use terrain::{Terrain, TerrainMesh};
use water::Water;

/// Linear RGB of a clear daytime horizon: background and fog.
const SKY: Vec3 = Vec3::new(0.25, 0.50, 0.80);
/// Direction towards the sun, not normalized.
const TO_SUN: Vec3 = Vec3::new(0.55, 0.65, 0.35);

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const CAPTURE_SIZE: [u32; 2] = [1920, 1080];

/// Shared by all shaders; must match `Globals` in shaders/common.wgsl.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    camera: [f32; 4],
    to_sun: [f32; 4],
    sky: [f32; 4],
    grid: [f32; 4],
}

/// What one frame drew of the terrain.
#[derive(Debug, Default, Clone, Copy)]
pub struct DrawStats {
    pub triangles: u32,
    pub chunks: u32,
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
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(self.color_format.into())],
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
    /// Sample spacing and half size of the map, for [`Globals::grid`].
    grid: [f32; 4],
    terrain: Terrain,
    water: Water,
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

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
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
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            }],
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
        log::info!("GPU ready in {} ms", start.elapsed().as_millis());

        let start = Instant::now();
        let mesh = TerrainMesh::build(map);
        log::info!("terrain meshed in {} ms", start.elapsed().as_millis());
        let start = Instant::now();
        let bytes = mesh.gpu_bytes();
        let terrain = Terrain::new(device, &pipelines, mesh);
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
            grid: [config.spacing, config.half_size(), 0.0, 0.0],
            terrain,
            water,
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

    /// Draws and presents one frame. `None` means the frame was skipped.
    pub fn render(&mut self, camera: &Camera) -> Result<Option<DrawStats>, Box<dyn Error>> {
        let Some(frame) = self.gpu.acquire()? else {
            return Ok(None);
        };
        let color = frame.texture.create_view(&Default::default());
        let stats = self.draw_world(camera, &color, &self.depth, self.gpu.size());
        self.gpu.present(frame);
        Ok(Some(stats))
    }

    /// Draws one frame into an offscreen texture and saves it as a BMP file.
    pub fn capture(&self, camera: &Camera, path: &Path) -> Result<DrawStats, Box<dyn Error>> {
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
        let stats = self.draw_world(camera, &color, &depth, CAPTURE_SIZE);
        capture::save_bmp(device, &self.gpu.queue, &texture, path)?;
        Ok(stats)
    }

    fn draw_world(
        &self,
        camera: &Camera,
        color: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        [width, height]: [u32; 2],
    ) -> DrawStats {
        let view_proj = camera.view_proj(width as f32 / height as f32);
        self.gpu.queue.write_buffer(
            &self.globals,
            0,
            bytemuck::bytes_of(&Globals {
                view_proj: view_proj.to_cols_array_2d(),
                camera: camera.position.extend(0.0).to_array(),
                to_sun: TO_SUN.normalize().extend(0.0).to_array(),
                sky: SKY.extend(1.0).to_array(),
                grid: self.grid,
            }),
        );

        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("world"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(clear_color(SKY)),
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
        let stats = self
            .terrain
            .draw(&mut pass, camera.position, &Frustum::new(&view_proj));
        self.water.draw(&mut pass);
        drop(pass);
        self.gpu.queue.submit([encoder.finish()]);
        stats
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

fn extent([width, height]: [u32; 2]) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

fn clear_color(color: Vec3) -> wgpu::Color {
    let [r, g, b] = color.as_dvec3().to_array();
    wgpu::Color { r, g, b, a: 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::naga::{TypeInner, front::wgsl};

    #[test]
    fn globals_match_the_shader_layout() {
        for shader in [
            include_str!("shaders/terrain.wgsl"),
            include_str!("shaders/water.wgsl"),
        ] {
            let module = wgsl::parse_str(&with_common(shader)).unwrap();
            let (members, span) = module
                .types
                .iter()
                .find_map(|(_, ty)| match &ty.inner {
                    TypeInner::Struct { members, span }
                        if ty.name.as_deref() == Some("Globals") =>
                    {
                        Some((members, *span))
                    }
                    _ => None,
                })
                .unwrap();
            assert_eq!(span as usize, size_of::<Globals>());
            let offsets: Vec<_> = members.iter().map(|m| m.offset as usize).collect();
            assert_eq!(
                offsets,
                [
                    std::mem::offset_of!(Globals, view_proj),
                    std::mem::offset_of!(Globals, camera),
                    std::mem::offset_of!(Globals, to_sun),
                    std::mem::offset_of!(Globals, sky),
                    std::mem::offset_of!(Globals, grid),
                ]
            );
        }
    }
}
