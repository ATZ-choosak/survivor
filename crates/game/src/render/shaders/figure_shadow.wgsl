// Draws creatures into one shadow map. Must match `Caster` in render/shadow.rs and figure.wgsl.
struct Caster {
    clip_from_world: mat4x4<f32>,
    grid: vec4<f32>,
}

struct Bone {
    turn: vec4<f32>,
    shift: vec4<f32>,
}

@group(0) @binding(0) var<uniform> caster: Caster;
@group(1) @binding(0) var<storage, read> bones: array<Bone>;

@vertex
fn vs_main(
    @location(0) position: vec3<f32>,
    @location(4) joints: vec4<u32>,
    @location(5) weights: vec4<f32>,
    @location(6) first_bone_and_skin: vec2<u32>,
) -> @builtin(position) vec4<f32> {
    var world = vec3<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        let bone = bones[first_bone_and_skin.x + joints[i]];
        let v = position * bone.shift.w;
        let t = 2.0 * cross(bone.turn.xyz, v);
        world += weights[i] * (v + bone.turn.w * t + cross(bone.turn.xyz, t) + bone.shift.xyz);
    }
    return caster.clip_from_world * vec4<f32>(world, 1.0);
}
