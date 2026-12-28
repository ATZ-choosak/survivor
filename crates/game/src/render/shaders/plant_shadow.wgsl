// Draws plants into one shadow map. Must match `Caster` in render/shadow.rs.
struct Caster {
    clip_from_world: mat4x4<f32>,
    grid: vec4<f32>,
}

@group(0) @binding(0) var<uniform> caster: Caster;

@vertex
fn vs_main(
    @location(0) position: vec4<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) color: vec3<f32>,
    @location(3) place: vec4<f32>,
    @location(4) look: vec4<f32>,
) -> @builtin(position) vec4<f32> {
    let turned = vec3<f32>(
        position.x * look.x - position.z * look.y + look.w * position.y,
        position.y,
        position.x * look.y + position.z * look.x,
    );
    return caster.clip_from_world * vec4<f32>(place.xyz + turned * place.w, 1.0);
}
