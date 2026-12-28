//! Cascaded shadow maps: a few square depth maps of growing size around the view.
//!
//! Each cascade covers a sphere around its part of the view, so its size does not depend on
//! where the camera looks, and it only moves in whole texels. Both keep shadow edges still
//! while the camera moves.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, camera::rh};

use super::{DEPTH_FORMAT, extent_layers};
use crate::camera::{Camera, view_sphere};

pub const CASCADES: usize = 3;
/// How far along the view each cascade reaches, in metres.
const REACH: [f32; CASCADES] = [30.0, 130.0, 600.0];
/// No shadows beyond this distance from the camera; they fade out before it.
pub const SHADOW_DISTANCE: f32 = REACH[CASCADES - 1];
/// Texels per side of each map.
const RESOLUTION: u32 = 2048;
/// Room for the cross-fade between cascades, for filtering and for moving receivers off their
/// surface, as a factor on the size.
const PADDING: f32 = 1.08;
/// Casters this far towards the light are included. Longer than the island is wide, because
/// the shadow of a mountain at sunset is just as long.
const CASTER_DISTANCE: f32 = 1500.0;
/// The grid of texels is fixed to a point near the camera that changes only once per this many
/// metres. The sun turns all the time, and a far-away origin would make the grid slide.
const ANCHOR_SPACING: f32 = 64.0;

#[derive(Debug, Clone, Copy)]
pub struct Cascade {
    /// World to the clip space of the map: x and y in -1 to 1, z is 1 near the light and 0 far
    /// from it, the same reverse-Z as the main view.
    pub from_world: Mat4,
    /// Side of one texel in metres.
    pub texel: f32,
}

/// `to_light` must not be vertical.
pub fn cascades(camera: &Camera, aspect: f32, to_light: Vec3) -> [Cascade; CASCADES] {
    let light_from_world = rh::view::look_to_mat4(Vec3::ZERO, -to_light, Vec3::Y);
    let anchor = (camera.position / ANCHOR_SPACING).round() * ANCHOR_SPACING;
    REACH.map(|reach| {
        // Starts at the camera, so every cascade also covers what the smaller ones do.
        let (along, radius) = view_sphere(aspect, reach);
        let half_size = radius * PADDING;
        let texel = 2.0 * half_size / RESOLUTION as f32;

        let center = camera.position + camera.forward() * along - anchor;
        // The light looks along -z here, so larger z is closer to it.
        let center = light_from_world.transform_vector3(center);
        let snapped = (center / texel).round() * texel;
        let depth = CASTER_DISTANCE + half_size;
        let from_light = Mat4::from_scale(Vec3::new(1.0 / half_size, 1.0 / half_size, 1.0 / depth))
            * Mat4::from_translation(Vec3::new(-snapped.x, -snapped.y, half_size - center.z));
        Cascade {
            from_world: from_light * light_from_world * Mat4::from_translation(-anchor),
            texel,
        }
    })
}

/// Uniforms of one shadow pass; must match `Caster` in shaders/shadow.wgsl.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct Caster {
    pub clip_from_world: [[f32; 4]; 4],
    pub grid: [f32; 4],
}

struct Map {
    view: wgpu::TextureView,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

/// The maps and what is needed to draw into them.
pub struct ShadowMaps {
    maps: [Map; CASCADES],
    /// All maps, for sampling.
    pub view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
    /// Layout for pipelines that draw casters.
    pub pipeline_layout: wgpu::PipelineLayout,
}

impl ShadowMaps {
    pub fn new(device: &wgpu::Device) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow maps"),
            size: extent_layers([RESOLUTION; 2], CASCADES as u32),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow caster"),
            entries: &[super::uniform_entry(0, wgpu::ShaderStages::VERTEX)],
        });
        let maps = std::array::from_fn(|layer| {
            let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("shadow caster"),
                size: size_of::<Caster>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            Map {
                view: texture.create_view(&wgpu::TextureViewDescriptor {
                    label: Some("shadow cascade"),
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: layer as u32,
                    array_layer_count: Some(1),
                    ..Default::default()
                }),
                bind_group: device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("shadow caster"),
                    layout: &layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniforms.as_entire_binding(),
                    }],
                }),
                uniforms,
            }
        });
        Self {
            maps,
            view: texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some("shadow maps"),
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            }),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("shadow"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                // Reverse-Z: lit where the surface is at least as close to the light.
                compare: Some(wgpu::CompareFunction::GreaterEqual),
                ..Default::default()
            }),
            pipeline_layout: device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("shadow caster"),
                bind_group_layouts: &[Some(&layout)],
                immediate_size: 0,
            }),
        }
    }

    /// Starts the pass for one cascade, with its bind group set.
    pub fn begin<'a>(
        &self,
        queue: &wgpu::Queue,
        encoder: &'a mut wgpu::CommandEncoder,
        layer: usize,
        caster: &Caster,
    ) -> wgpu::RenderPass<'a> {
        let map = &self.maps[layer];
        queue.write_buffer(&map.uniforms, 0, bytemuck::bytes_of(caster));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("shadow"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &map.view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &map.bind_group, &[]);
        pass
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{camera::Frustum, lighting::Lighting};
    use sim::DayPhase;

    const ASPECT: f32 = 16.0 / 9.0;

    fn lights() -> impl Iterator<Item = Vec3> {
        [DayPhase::Day, DayPhase::Night]
            .into_iter()
            .flat_map(|phase| (0..=20).map(move |i| Lighting::at(phase, i as f32 / 20.0).to_light))
    }

    /// Points on screen up to `reach` metres along the view.
    fn visible_points(camera: Camera, reach: f32) -> impl Iterator<Item = Vec3> {
        let [right, up, forward] = camera.rays(ASPECT);
        [-1.0, 0.0, 1.0].into_iter().flat_map(move |x| {
            [-1.0, 0.0, 1.0].into_iter().flat_map(move |y| {
                [0.01, 0.5, 1.0]
                    .map(move |z| camera.position + (forward + right * x + up * y) * (z * reach))
            })
        })
    }

    #[test]
    fn cascades_cover_their_part_of_the_view_and_its_casters() {
        for (i, to_light) in lights().enumerate() {
            let camera = Camera::new(
                Vec3::new(370.0, 30.0, -210.0),
                i as f32,
                (i as f32 * 0.7).sin() * 1.5,
            );
            for (cascade, reach) in cascades(&camera, ASPECT, to_light).iter().zip(REACH) {
                for point in visible_points(camera, reach) {
                    let at = cascade.from_world.transform_point3(point);
                    assert!(at.x.abs() < 0.97 && at.y.abs() < 0.97, "{at}");
                    assert!((0.0..=1.0).contains(&at.z), "{at}");

                    // A caster far towards the light lands on the same texel, nearer the light.
                    let caster = point + to_light * (CASTER_DISTANCE - 2.0 * reach).max(200.0);
                    let caster = cascade.from_world.transform_point3(caster);
                    assert!((caster - at).truncate().length() < 1e-3);
                    assert!(caster.z > at.z && caster.z <= 1.0);
                }
            }
        }
    }

    #[test]
    fn casters_behind_the_camera_are_not_culled() {
        let camera = Camera::new(Vec3::new(0.0, 10.0, 0.0), 0.0, 0.0);
        // Low light from behind: +Z is behind a camera with yaw 0.
        let to_light = Vec3::new(0.0, 0.2, 1.0).normalize();
        let hill = Vec3::new(0.0, 80.0, 380.0);
        let (min, max) = (hill - 32.0, hill + 32.0);
        assert!(!Frustum::new(&camera.view_proj(ASPECT)).intersects(min, max));
        let last = cascades(&camera, ASPECT, to_light)[CASCADES - 1];
        assert!(Frustum::new(&last.from_world).intersects(min, max));
    }

    #[test]
    fn camera_motion_moves_the_maps_by_whole_texels() {
        let to_light = Lighting::at(DayPhase::Day, 0.3).to_light;
        let start = Vec3::new(130.0, 12.0, -250.0);
        let point = start + Vec3::new(3.0, -1.0, -8.0);
        let texel_position = |camera: &Camera| {
            cascades(camera, ASPECT, to_light)
                .map(|c| c.from_world.transform_point3(point) * RESOLUTION as f32 / 2.0)
        };
        let reference = texel_position(&Camera::new(start, 0.0, 0.0));
        let mut moved = 0.0f32;
        for i in 0..200 {
            let t = i as f32;
            let offset = Vec3::new((t * 0.31).sin(), (t * 0.17).sin(), (t * 0.23).cos()) * 6.0;
            let camera = Camera::new(start + offset, t * 0.37, (t * 0.11).sin());
            for (now, then) in texel_position(&camera).iter().zip(&reference) {
                let shift = (now - then).truncate();
                assert!(
                    (shift - shift.round()).abs().max_element() < 0.02,
                    "{shift}"
                );
                moved = moved.max(shift.length());
            }
        }
        assert!(moved > 100.0);
    }

    #[test]
    fn map_size_does_not_depend_on_the_view_direction() {
        let sizes = |yaw, pitch| {
            cascades(
                &Camera::new(Vec3::ONE, yaw, pitch),
                ASPECT,
                Vec3::ONE.normalize(),
            )
            .map(|c| c.texel)
        };
        assert_eq!(sizes(0.0, 0.0), sizes(2.0, -1.2));
        let [near, _, far] = sizes(0.0, 0.0);
        assert!(near < 0.05 && far < 1.0, "{near} {far}");
    }
}
