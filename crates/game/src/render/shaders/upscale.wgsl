// Stretches the drawn world over the window.
@group(0) @binding(0) var world: texture_2d<f32>;
@group(0) @binding(1) var linear_sampler: sampler;

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOutput {
    let at = vec2<f32>(vec2<u32>((index << 1u) & 2u, index & 2u));
    var out: VertexOutput;
    out.clip = vec4<f32>(at * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0);
    out.uv = at;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(textureSampleLevel(world, linear_sampler, in.uv, 0.0).rgb, 1.0);
}
