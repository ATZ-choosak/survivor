//! Cascaded shadow maps: a few square depth maps of growing size around the view.
//!
//! Each cascade covers a sphere around its part of the view, so its size does not depend on
//! where the camera looks, and it only moves in whole texels. Both keep shadow edges still
//! while the camera moves.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, camera::rh};

use super::{DEPTH_FORMAT, extent_layers};
use crate::{camera::Camera, settings::ShadowQuality};

/// Most cascades that any quality uses.
pub const CASCADES: usize = 3;
/// Room for the cross-fade between cascades, for filtering and for moving receivers off their
/// surface, as a factor on the size.
const PADDING: f32 = 1.08;
/// Casters this far towards the light are included. Longer than the island is wide, because
/// the shadow of a mountain at sunset is just as long.
const CASTER_DISTANCE: f32 = 1500.0;
/// The grid of texels is fixed to a point near the camera that changes only once per this many
/// metres. The sun turns all the time, and a far-away origin would make the grid slide.
const ANCHOR_SPACING: f32 = 64.0;

/// What a [`ShadowQuality`] stands for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowPlan {
    /// Texels per side of each map.
    pub resolution: u32,
    /// Nearest first; empty without shadows.
    pub cascades: &'static [CascadePlan],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CascadePlan {
    /// How far along the view it reaches, in metres.
    pub reach: f32,
    /// Terrain casts from a mesh this many LODs coarser than the visible one.
    pub coarser: usize,
    /// Drawn again after this many frames. Only the last cascade may be older than one frame.
    pub interval: u32,
}

const fn plan(reach: f32, coarser: usize, interval: u32) -> CascadePlan {
    CascadePlan {
        reach,
        coarser,
        interval,
    }
}

impl CascadePlan {
    /// Metres by which terrain casters are lowered, so that a coarser mesh stays below the
    /// surface that receives the shadows.
    pub fn sink(&self) -> f32 {
        if self.coarser == 0 { 0.0 } else { 0.35 }
    }
}

const LOW: [CascadePlan; 1] = [plan(50.0, 1, 1)];
const MEDIUM: [CascadePlan; 2] = [plan(35.0, 0, 1), plan(220.0, 1, 4)];
const HIGH: [CascadePlan; 3] = [plan(30.0, 0, 1), plan(130.0, 0, 1), plan(600.0, 0, 1)];

pub const fn shadow_plan(quality: ShadowQuality) -> ShadowPlan {
    match quality {
        ShadowQuality::Off => ShadowPlan {
            resolution: 1,
            cascades: &[],
        },
        ShadowQuality::Low => ShadowPlan {
            resolution: 1024,
            cascades: &LOW,
        },
        ShadowQuality::Medium => ShadowPlan {
            resolution: 1536,
            cascades: &MEDIUM,
        },
        ShadowQuality::High => ShadowPlan {
            resolution: 2048,
            cascades: &HIGH,
        },
        ShadowQuality::Ultra => ShadowPlan {
            resolution: 3072,
            cascades: &HIGH,
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cascade {
    /// World to the clip space of the map: x and y in -1 to 1, z is 1 near the light and 0 far
    /// from it, the same reverse-Z as the main view.
    pub from_world: Mat4,
    /// Side of one texel in metres.
    pub texel: f32,
}

/// `to_light` must not be vertical.
pub fn cascade(
    camera: &Camera,
    aspect: f32,
    to_light: Vec3,
    plan: &CascadePlan,
    resolution: u32,
) -> Cascade {
    let light_from_world = rh::view::look_to_mat4(Vec3::ZERO, -to_light, Vec3::Y);
    let anchor = (camera.position / ANCHOR_SPACING).round() * ANCHOR_SPACING;
    let (along, radius) = if plan.interval > 1 {
        // The camera turns before this map is drawn again, so it covers every direction.
        (0.0, plan.reach)
    } else {
        // Starts at the camera, so every cascade also covers what the smaller ones do.
        camera.view_sphere(aspect, plan.reach)
    };
    let half_size = radius * PADDING;
    let texel = 2.0 * half_size / resolution as f32;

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
}

/// Remembers the cascade that each map was drawn with, because some are kept for a few frames.
#[derive(Debug)]
pub struct Schedule {
    plan: ShadowPlan,
    kept: [Option<Kept>; CASCADES],
}

#[derive(Debug, Clone, Copy)]
struct Kept {
    cascade: Cascade,
    camera: Vec3,
    age: u32,
}

/// The cascades of one frame.
#[derive(Debug, Clone, Copy)]
pub struct Due {
    pub cascades: [Cascade; CASCADES],
    /// Which maps have to be drawn now.
    pub draw: [bool; CASCADES],
    pub count: usize,
}

impl Schedule {
    pub fn new(quality: ShadowQuality) -> Self {
        Self {
            plan: shadow_plan(quality),
            kept: [None; CASCADES],
        }
    }

    pub fn plan(&self) -> &ShadowPlan {
        &self.plan
    }

    /// No shadows beyond this distance from the camera; they fade out before it.
    pub fn distance(&self) -> f32 {
        self.plan.cascades.last().map_or(0.0, |plan| plan.reach)
    }

    /// Forgets the maps, because the world or the light is a different one now.
    pub fn restart(&mut self) {
        self.kept = [None; CASCADES];
    }

    /// Decides what to draw in this frame, without a light at all if `lit` is false.
    pub fn next(&mut self, camera: &Camera, aspect: f32, to_light: Vec3, lit: bool) -> Due {
        let mut due = Due {
            cascades: [Cascade {
                from_world: Mat4::IDENTITY,
                texel: 1.0,
            }; CASCADES],
            draw: [false; CASCADES],
            count: 0,
        };
        if !lit {
            self.restart();
            return due;
        }
        due.count = self.plan.cascades.len();
        for (i, plan) in self.plan.cascades.iter().enumerate() {
            // The padding of the map hides a small step of the camera, but not a jump.
            let margin = plan.reach * (PADDING - 1.0) / 2.0;
            let usable = self.kept[i].filter(|kept| {
                kept.age < plan.interval && kept.camera.distance(camera.position) < margin
            });
            due.draw[i] = usable.is_none();
            let mut kept = usable.unwrap_or_else(|| Kept {
                cascade: cascade(camera, aspect, to_light, plan, self.plan.resolution),
                camera: camera.position,
                age: 0,
            });
            due.cascades[i] = kept.cascade;
            kept.age += 1;
            self.kept[i] = Some(kept);
        }
        due
    }
}

/// Uniforms of one shadow pass; must match `Caster` in shaders/shadow.wgsl.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct Caster {
    pub clip_from_world: [[f32; 4]; 4],
    pub grid: [f32; 4],
}

struct Map {
    /// `None` if the current quality has fewer cascades.
    view: Option<wgpu::TextureView>,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

/// The maps and what is needed to draw into them.
pub struct ShadowMaps {
    maps: [Map; CASCADES],
    /// All maps, for sampling.
    pub view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
    /// Layout of the uniforms of a pass.
    pub layout: wgpu::BindGroupLayout,
    /// Layout for pipelines that draw casters with nothing else.
    pub pipeline_layout: wgpu::PipelineLayout,
}

impl ShadowMaps {
    pub fn new(device: &wgpu::Device, plan: &ShadowPlan) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow caster"),
            entries: &[super::uniform_entry(0, wgpu::ShaderStages::VERTEX)],
        });
        let maps = std::array::from_fn(|_| {
            let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("shadow caster"),
                size: size_of::<Caster>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            Map {
                view: None,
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
        let texture = maps_texture(device, plan);
        let mut this = Self {
            maps,
            view: sampled_view(&texture),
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
            layout,
        };
        this.split(&texture, plan);
        this
    }

    /// Replaces the maps. Bind groups that use [`Self::view`] have to be made again.
    pub fn resize(&mut self, device: &wgpu::Device, plan: &ShadowPlan) {
        let texture = maps_texture(device, plan);
        self.view = sampled_view(&texture);
        self.split(&texture, plan);
    }

    fn split(&mut self, texture: &wgpu::Texture, plan: &ShadowPlan) {
        for (layer, map) in self.maps.iter_mut().enumerate() {
            map.view = (layer < plan.cascades.len()).then(|| {
                texture.create_view(&wgpu::TextureViewDescriptor {
                    label: Some("shadow cascade"),
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: layer as u32,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            });
        }
    }

    /// Starts the pass for one cascade in use, with its bind group set.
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
                view: map.view.as_ref().expect("the plan has this cascade"),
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

fn maps_texture(device: &wgpu::Device, plan: &ShadowPlan) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("shadow maps"),
        size: extent_layers([plan.resolution; 2], plan.cascades.len().max(1) as u32),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
}

fn sampled_view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some("shadow maps"),
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{camera::Frustum, lighting::Lighting};
    use sim::DayPhase;

    const ASPECT: f32 = 16.0 / 9.0;

    /// The cascades of a quality, each with its plan.
    fn cascades(
        quality: ShadowQuality,
        camera: &Camera,
        to_light: Vec3,
    ) -> Vec<(CascadePlan, Cascade)> {
        let ShadowPlan {
            resolution,
            cascades,
        } = shadow_plan(quality);
        let made = |plan: &CascadePlan| cascade(camera, ASPECT, to_light, plan, resolution);
        cascades.iter().map(|plan| (*plan, made(plan))).collect()
    }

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
            let all = ShadowQuality::ALL.map(|quality| cascades(quality, &camera, to_light));
            for (plan, cascade) in all.into_iter().flatten() {
                let reach = plan.reach;
                for point in visible_points(camera, reach) {
                    // Shadows end at this distance, so maps around the camera stop there too.
                    if plan.interval > 1 && point.distance(camera.position) > reach {
                        continue;
                    }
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
        let last = cascades(ShadowQuality::High, &camera, to_light)[CASCADES - 1].1;
        assert!(Frustum::new(&last.from_world).intersects(min, max));
    }

    #[test]
    fn camera_motion_moves_the_maps_by_whole_texels() {
        let to_light = Lighting::at(DayPhase::Day, 0.3).to_light;
        let start = Vec3::new(130.0, 12.0, -250.0);
        let point = start + Vec3::new(3.0, -1.0, -8.0);
        let texel_position = |camera: &Camera| {
            let resolution = shadow_plan(ShadowQuality::High).resolution as f32;
            cascades(ShadowQuality::High, camera, to_light)
                .into_iter()
                .map(|(_, c)| c.from_world.transform_point3(point) * resolution / 2.0)
                .collect::<Vec<_>>()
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
            let camera = Camera::new(Vec3::ONE, yaw, pitch);
            cascades(ShadowQuality::High, &camera, Vec3::ONE.normalize())
                .into_iter()
                .map(|(_, c)| c.texel)
                .collect::<Vec<_>>()
        };
        assert_eq!(sizes(0.0, 0.0), sizes(2.0, -1.2));
        let [near, _, far] = sizes(0.0, 0.0)[..] else {
            panic!("three cascades")
        };
        assert!(near < 0.05 && far < 1.0, "{near} {far}");
    }

    #[test]
    fn only_the_last_cascade_is_kept_and_only_while_it_fits() {
        for quality in ShadowQuality::ALL {
            let ShadowPlan { cascades, .. } = shadow_plan(quality);
            assert!(cascades.len() <= CASCADES);
            for (i, plan) in cascades.iter().enumerate() {
                assert!(plan.interval == 1 || i + 1 == cascades.len());
            }
        }

        let mut schedule = Schedule::new(ShadowQuality::Medium);
        let mut camera = Camera::new(Vec3::new(5.0, 9.0, 2.0), 0.0, 0.0);
        let mut draws = 0;
        for frame in 0..40 {
            camera.yaw += 0.2;
            camera.position.x += 0.05;
            let due = schedule.next(&camera, ASPECT, Vec3::ONE.normalize(), true);
            assert!(due.draw[0] && due.count == 2);
            assert_eq!(due.draw[1], frame % 4 == 0, "frame {frame}");
            draws += u32::from(due.draw[1]);
            // Whatever is near enough for a shadow is on the map, however old it is.
            for point in visible_points(camera, 220.0) {
                if point.distance(camera.position) < 220.0 {
                    let at = due.cascades[1].from_world.transform_point3(point);
                    assert!(at.x.abs() < 0.98 && at.y.abs() < 0.98);
                }
            }
        }
        assert_eq!(draws, 10);

        // Jumping away needs a new map at once.
        camera.position.z += 100.0;
        assert!(
            schedule
                .next(&camera, ASPECT, Vec3::ONE.normalize(), true)
                .draw[1]
        );
        assert!(
            !schedule
                .next(&camera, ASPECT, Vec3::ONE.normalize(), true)
                .draw[1]
        );
    }

    #[test]
    fn nothing_is_drawn_without_light_or_shadows() {
        let camera = Camera::new(Vec3::ZERO, 0.0, 0.0);
        let to_light = Vec3::ONE.normalize();
        let mut schedule = Schedule::new(ShadowQuality::High);
        assert_eq!(
            schedule.next(&camera, ASPECT, to_light, true).draw,
            [true; 3]
        );
        let dark = schedule.next(&camera, ASPECT, to_light, false);
        assert_eq!((dark.count, dark.draw), (0, [false; 3]));
        let off = Schedule::new(ShadowQuality::Off).next(&camera, ASPECT, to_light, true);
        assert_eq!((off.count, off.draw), (0, [false; 3]));
    }
}
