// Draws blocks into one shadow map. Must match `Caster` in render/shadow.rs.
struct Caster {
    clip_from_world: mat4x4<f32>,
    grid: vec4<f32>,
}

@group(0) @binding(0) var<uniform> caster: Caster;

@vertex
fn vs_main(
    @builtin(vertex_index) index: u32,
    @location(0) center: vec4<f32>,
    @location(1) half_size: vec4<f32>,
    @location(2) rotation: vec4<f32>,
) -> @builtin(position) vec4<f32> {
    let world = center.xyz + rotate(rotation, cube_corner(index) * half_size.xyz);
    return caster.clip_from_world * vec4<f32>(world, 1.0);
}
