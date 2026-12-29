// A triangle over the whole screen, and where the sun is on it. Goes before rays.wgsl and
// post.wgsl.
@group(1) @binding(0) var depths: texture_depth_2d;
@group(1) @binding(1) var linear_sampler: sampler;

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // Place of the sun or the moon.
    @location(1) @interpolate(flat) light_at: vec2<f32>,
    // How well it can be seen, from 0 to 1.
    @location(2) @interpolate(flat) seen: f32,
}

fn is_sky(uv: vec2<f32>) -> bool {
    let size = vec2<f32>(textureDimensions(depths));
    let texel = vec2<i32>(clamp(uv, vec2<f32>(0.0), vec2<f32>(0.9999)) * size);
    return textureLoad(depths, texel, 0) <= 0.0;
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOutput {
    let at = vec2<f32>(vec2<u32>((index << 1u) & 2u, index & 2u));
    var out: VertexOutput;
    out.clip = vec4<f32>(at * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0);
    out.uv = at;
    let sun = globals.clip_from_world * vec4<f32>(globals.camera.xyz + globals.to_light.xyz * 1000.0, 1.0);
    out.light_at = vec2<f32>(-9.0);
    out.seen = 0.0;
    if sun.w > 0.0 && globals.light.g > 0.0 && !is_underwater() {
        let place = sun.xy / sun.w * vec2<f32>(0.5, -0.5) + 0.5;
        out.light_at = place;
        // Behind leaves only a part of it is seen.
        let shape = globals.view_right.w / globals.view_up.w;
        var open = 0.0;
        for (var i = 0; i < 16; i++) {
            let turn = f32(i) * 2.4;
            let away = 0.012 * sqrt((f32(i) + 0.5) / 16.0);
            let uv = place + vec2<f32>(cos(turn) * shape, sin(turn)) * away;
            open += f32(is_sky(uv) && all(uv > vec2<f32>(0.0)) && all(uv < vec2<f32>(1.0)));
        }
        out.seen = open / 16.0;
    }
    return out;
}

fn haze() -> f32 {
    // Damp air in the morning and in the evening.
    return mix(1.0, 0.42, smoothstep(0.05, 0.55, globals.to_light.y));
}
