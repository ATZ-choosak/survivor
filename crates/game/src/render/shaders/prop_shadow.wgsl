// Draws props into one shadow map. Must match `Caster` in render/shadow.rs.
struct Caster {
    clip_from_world: mat4x4<f32>,
    grid: vec4<f32>,
}

@group(0) @binding(0) var<uniform> caster: Caster;

@vertex
fn vs_main(
    @location(0) position: vec4<f32>,
    @location(5) at: vec4<f32>,
    @location(6) turn: vec4<f32>,
    @location(4) look: vec4<f32>,
    @location(8) state: vec3<f32>,
    @location(9) cut: vec4<f32>,
) -> @builtin(position) vec4<f32> {
    // The pennant moves as in shaders/prop.wgsl.
    let flutter = 0.055 * (cos(state.z - 5.3 * position.w) - cos(state.z));
    // What is not built yet is flattened onto the end of what is.
    let beyond = dot(cut.xyz, position.xyz) - cut.w + (look.z - 0.5) * 0.24 * length(cut.xyz);
    let v = position.xyz + vec3<f32>(0.0, 0.0, flutter) - cut.xyz * max(beyond, 0.0);
    let t = 2.0 * cross(turn.xyz, v);
    let world = at.xyz + v + turn.w * t + cross(turn.xyz, t);
    return caster.clip_from_world * vec4<f32>(world, 1.0);
}
