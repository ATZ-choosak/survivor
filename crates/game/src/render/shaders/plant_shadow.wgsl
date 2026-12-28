// Draws plants into one shadow map. Must match `Caster` in render/shadow.rs.
struct Caster {
    clip_from_world: mat4x4<f32>,
    grid: vec4<f32>,
}

@group(0) @binding(0) var<uniform> caster: Caster;

struct ShadowOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) layer: f32,
    @location(2) below: f32,
    @location(3) @interpolate(flat) gone: f32,
}

@vertex
fn vs_main(in: PlantVertex) -> ShadowOutput {
    let form = form(in);
    var out: ShadowOutput;
    out.clip = caster.clip_from_world * vec4<f32>(in.place.xyz + form.offset, 1.0);
    out.uv = in.look.xy;
    out.layer = in.look.z;
    out.below = form.below;
    out.gone = in.state.w;
    return out;
}

@fragment
fn fs_main(in: ShadowOutput) {
    let dx = dpdx(in.uv);
    let dy = dpdy(in.uv);
    if in.below > 0.0 || (in.gone < 1.0 && fract(dot(in.clip.xy, vec2<f32>(0.618, 0.755))) < in.gone) {
        discard;
    }
    if in.layer >= 0.0 && in.layer != RINGS_LAYER {
        if textureSampleGrad(leaf_colors, leaf_sampler, in.uv, i32(in.layer), dx, dy).a < 0.5 {
            discard;
        }
    }
}
