// Light that spills over from what is very bright: halves the picture again and again, and adds
// it all up on the way back.
@group(0) @binding(0) var source: texture_2d<f32>;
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

fn look(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(source, linear_sampler, uv, 0.0).rgb;
}

fn brightest(color: vec3<f32>) -> f32 {
    return max(color.r, max(color.g, color.b));
}

// Only what is brighter than a white surface in the sun.
fn spill(uv: vec2<f32>) -> vec4<f32> {
    let color = look(uv);
    let bright = brightest(color);
    let kept = color * (max(bright - 1.15, 0.0) / max(bright, 0.001));
    // Single bright pixels count less, or they would flicker.
    let weight = 1.0 / (1.0 + brightest(kept));
    return vec4<f32>(kept * weight, weight);
}

@fragment
fn fs_first(in: VertexOutput) -> @location(0) vec4<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(source));
    var sum = spill(in.uv) * 2.0;
    sum += spill(in.uv + texel * vec2<f32>(-1.0, -1.0));
    sum += spill(in.uv + texel * vec2<f32>(1.0, -1.0));
    sum += spill(in.uv + texel * vec2<f32>(-1.0, 1.0));
    sum += spill(in.uv + texel * vec2<f32>(1.0, 1.0));
    return vec4<f32>(sum.rgb / sum.a, 1.0);
}

@fragment
fn fs_down(in: VertexOutput) -> @location(0) vec4<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(source));
    var sum = look(in.uv) * 0.25;
    for (var i = 0; i < 4; i++) {
        let side = vec2<f32>(f32(i & 1) * 2.0 - 1.0, f32(i >> 1u) * 2.0 - 1.0);
        sum += look(in.uv + texel * side) * 0.125;
        sum += look(in.uv + texel * 2.0 * vec2<f32>(side.x * f32(i % 3 == 0), side.y * f32(i % 3 != 0))) * 0.0625;
    }
    return vec4<f32>(sum, 1.0);
}

// Blended onto the next larger picture, which keeps the light of all sizes.
@fragment
fn fs_up(in: VertexOutput) -> @location(0) vec4<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(source));
    var sum = look(in.uv) * 4.0;
    for (var i = 0; i < 4; i++) {
        let side = vec2<f32>(f32(i & 1) * 2.0 - 1.0, f32(i >> 1u) * 2.0 - 1.0);
        sum += look(in.uv + texel * side);
    }
    sum += 2.0 * (look(in.uv + texel * vec2<f32>(1.0, 0.0)) + look(in.uv - texel * vec2<f32>(1.0, 0.0)));
    sum += 2.0 * (look(in.uv + texel * vec2<f32>(0.0, 1.0)) + look(in.uv - texel * vec2<f32>(0.0, 1.0)));
    return vec4<f32>(sum / 16.0 * 0.85, 1.0);
}
