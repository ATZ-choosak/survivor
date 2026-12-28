// Draws blocks into one shadow map. Must match `Caster` in render/shadow.rs.
struct Caster {
    clip_from_world: mat4x4<f32>,
    grid: vec4<f32>,
}

@group(0) @binding(0) var<uniform> caster: Caster;

@vertex
fn vs_main(
    @location(0) position: vec4<f32>,
    @location(3) center: vec4<f32>,
    @location(4) half_size: vec4<f32>,
    @location(5) rotation: vec4<f32>,
) -> @builtin(position) vec4<f32> {
    let v = position.xyz * half_size.xyz;
    let t = 2.0 * cross(rotation.xyz, v);
    let world = center.xyz + v + rotation.w * t + cross(rotation.xyz, t);
    return caster.clip_from_world * vec4<f32>(world, 1.0);
}
