//! Single blades of grass around the camera. The shader works out where they stand, so all that is
//! kept is where buildings leave no room for them.

use glam::{IVec2, Vec2, Vec3, Vec3Swizzles};

use super::{
    Layer, PipelineBuilder,
    plants::{Library, PlantPlan},
    with_common,
};
use crate::{
    camera::Frustum,
    flora::{DETAILS, Plant},
};

pub const SHADER: &str = concat!(
    include_str!("shaders/ground.wgsl"),
    include_str!("shaders/turf.wgsl")
);

/// Side of a tile in metres, tiles along one side of the pattern, and tufts in a tile. Must match
/// shaders/turf.wgsl.
const TILE: f32 = 5.0;
const TILES: i32 = 20;
const TUFTS: u32 = 256;
/// Distances at which tiles change to the middle and to the far mesh.
const NEAR: [f32; 2] = [7.0, 20.0];
/// Side of a cell of the map of covered ground in metres, and cells along one side of it.
const COVER_CELL: f32 = 0.5;
const COVERED: u32 = 4096;
/// Around the middle of the ship.
const SHIP_RADIUS: f32 = 6.0;

/// Share of the tufts that is drawn at a distance. Must match shaders/turf.wgsl.
fn share(distance: f32, reach: f32) -> f32 {
    (1.1 - 1.1 * distance / reach).clamp(0.0, 1.0)
}

/// Where a tile is in the pattern, which repeats.
fn slot(tile: IVec2) -> i32 {
    let within = tile.rem_euclid(IVec2::splat(TILES));
    within.y * TILES + within.x
}

pub struct Turf {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

/// Where on an island no grass grows.
pub struct Covered {
    cells: wgpu::Texture,
    bind_group: wgpu::BindGroup,
    ship: Vec2,
}

impl Covered {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, turf: &Turf, ship: Vec3) -> Self {
        // A new texture is all zeros.
        let cells = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("covered ground"),
            size: super::extent([COVERED; 2]),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("covered ground"),
            layout: &turf.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(
                    &cells.create_view(&Default::default()),
                ),
            }],
        });
        let this = Self {
            cells,
            bind_group,
            ship: ship.xz(),
        };
        this.refresh(queue, ship.xz(), SHIP_RADIUS, |_| false);
        this
    }

    /// Asks again about every place this close to `middle` whether a building stands there.
    pub fn refresh(
        &self,
        queue: &wgpu::Queue,
        middle: Vec2,
        radius: f32,
        is_built: impl Fn(Vec2) -> bool,
    ) {
        let half = COVERED as i32 / 2;
        // Lairs are far outside the island and have no grass.
        let cell = |at: Vec2| {
            ((at / COVER_CELL).floor().as_ivec2() + half)
                .clamp(IVec2::ZERO, IVec2::splat(COVERED as i32))
        };
        let (low, high) = (cell(middle - radius), cell(middle + radius + COVER_CELL));
        let size = (high - low).as_uvec2();
        if size.min_element() == 0 {
            return;
        }
        let texels: Vec<u8> = (low.y..high.y)
            .flat_map(|y| (low.x..high.x).map(move |x| IVec2::new(x, y)))
            .map(|cell| {
                let at = ((cell - half).as_vec2() + 0.5) * COVER_CELL;
                u8::from(is_built(at) || at.distance(self.ship) < SHIP_RADIUS)
            })
            .collect();
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.cells,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: low.x as u32,
                    y: low.y as u32,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            &texels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size.x),
                rows_per_image: None,
            },
            super::extent(size.into()),
        );
    }
}

impl Turf {
    pub fn new(
        device: &wgpu::Device,
        pipelines: &PipelineBuilder,
        globals: &wgpu::BindGroupLayout,
        vertices: wgpu::VertexBufferLayout<'_>,
    ) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("covered ground"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Uint,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("turf"),
            bind_group_layouts: &[Some(globals), Some(&layout)],
            immediate_size: 0,
        });
        Self {
            // Blades have two sides, so nothing is culled.
            pipeline: pipelines.build_with(
                device,
                "turf",
                &pipeline_layout,
                &with_common(SHADER),
                &[Some(vertices)],
                wgpu::PrimitiveState::default(),
                Layer::Solid,
            ),
            layout,
        }
    }

    /// `ground` is the height below the camera. Expects the globals bind group to be set. Returns
    /// the triangles drawn.
    #[expect(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        library: &Library,
        covered: &Covered,
        camera: Vec3,
        ground: f32,
        view: &Frustum,
        plan: &PlantPlan,
    ) -> u32 {
        let reach = plan.turf;
        // Seen from high above there are no blades either.
        if reach == 0.0 || camera.y - ground > reach {
            return 0;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(1, &covered.bind_group, &[]);
        library.bind(pass);
        let here = (camera.xz() / TILE).floor().as_ivec2();
        let mut triangles = 0;
        for i in 0..TILES * TILES {
            let tile = here - TILES / 2 + IVec2::new(i % TILES, i / TILES);
            let low = tile.as_vec2() * TILE;
            let nearest = camera.xz().clamp(low, low + TILE);
            let distance = nearest.distance(camera.xz());
            let count = (share(distance, reach) * TUFTS as f32).ceil() as u32;
            // Slopes rise about as much as they are long.
            let rise = distance + 2.0 * TILE;
            let min = Vec3::new(low.x, ground - rise, low.y);
            let max = Vec3::new(low.x + TILE, ground + rise, low.y + TILE);
            if count == 0 || !view.intersects(min, max) {
                continue;
            }
            let first = slot(tile) as u32 * TUFTS;
            let detail = NEAR.iter().filter(|limit| distance > **limit).count();
            let part = &library.parts[Plant::Turf as usize * DETAILS + detail];
            triangles += part.draw(pass, first..first + count);
        }
        triangles
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{render::plants::plan, settings::PlantQuality};

    #[test]
    fn the_shader_has_the_same_pattern() {
        let shader = include_str!("shaders/turf.wgsl");
        assert!(shader.contains(&format!("const TILE = {TILE:.1};")));
        assert!(shader.contains(&format!("const TILES = {TILES};")));
        assert!(shader.contains(&format!("const TUFTS = {TUFTS}u;")));
        assert!(shader.contains(&format!("const COVER_CELL = {COVER_CELL:.1};")));
    }

    #[test]
    fn the_shader_finds_every_tile_again() {
        let shader = include_str!("shaders/turf.wgsl");
        assert!(shader.contains("let share = min(1.1 - 1.1 * away / reach, 1.0);"));
        assert!(shader.contains("let column = vec2<i32>(slot % TILES, slot / TILES);"));
        assert!(shader.contains("let first = here - TILES / 2;"));
        assert!(shader.contains("first + (((column - first) % TILES) + TILES) % TILES"));
        for here in [IVec2::ZERO, IVec2::new(-37, 11), IVec2::new(102, -99)] {
            let first = here - TILES / 2;
            for i in 0..TILES * TILES {
                let tile = first + IVec2::new(i % TILES, i / TILES);
                let slot = slot(tile);
                // The same as in the shader.
                let column = IVec2::new(slot % TILES, slot / TILES);
                let found = first + (((column - first) % TILES) + TILES) % TILES;
                assert_eq!(found, tile);
            }
        }
    }

    #[test]
    fn the_pattern_covers_the_reach() {
        for quality in [
            PlantQuality::Few,
            PlantQuality::Some,
            PlantQuality::Many,
            PlantQuality::Lush,
        ] {
            // The camera is anywhere in the middle tile.
            assert!(plan(quality).turf <= TILE * (TILES / 2 - 1) as f32);
        }
        assert_eq!(share(0.0, 30.0), 1.0);
        assert_eq!(share(30.0, 30.0), 0.0);
    }
}
