// Draws terrain into one shadow map. Must match `Caster` in render/shadow.rs.
struct Caster {
    clip_from_world: mat4x4<f32>,
    // x: metres between terrain samples, y: half the map size in metres, z: metres by which
    // casters are lowered, see `Cascade::sink` in render/shadow.rs.
    grid: vec4<f32>,
}

@group(0) @binding(0) var<uniform> caster: Caster;

@vertex
fn vs_main(
    @location(0) grid_index: vec2<u32>,
    @location(1) height: f32,
) -> @builtin(position) vec4<f32> {
    let xz = vec2<f32>(grid_index) * caster.grid.x - caster.grid.y;
    return caster.clip_from_world * vec4<f32>(xz.x, height - caster.grid.z, xz.y, 1.0);
}
