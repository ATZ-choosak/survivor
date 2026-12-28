// Clouds of fine drops that rise from the foot of a waterfall. Each is a square that faces the
// camera and comes back when it has faded away.
struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec2<f32>,
    @location(1) world: vec3<f32>,
    @location(2) @interpolate(flat) life: vec2<f32>,
}

@vertex
fn vs_main(
    @builtin(vertex_index) index: u32,
    @location(0) place: vec3<f32>,
    @location(1) size: f32,
    @location(2) seed: f32,
) -> VertexOutput {
    let corner = vec2<f32>(vec2<u32>(index & 1u, index >> 1u)) * 2.0 - 1.0;
    // A whole number of rounds in the time after which the animation repeats.
    let age = fract(globals.camera.w * 140.0 / 512.0 + seed);
    let grown = size * (0.45 + 0.75 * age);
    let middle = place + vec3<f32>(0.0, size * (0.15 + 0.65 * age), 0.0);
    let right = normalize(globals.view_right.xyz);
    let world = middle + (right * corner.x + vec3<f32>(0.0, 1.0, 0.0) * corner.y) * grown;
    var out: VertexOutput;
    out.clip = globals.clip_from_world * vec4<f32>(world, 1.0);
    out.at = corner;
    out.world = world;
    out.life = vec2<f32>(age, seed);
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let distance = length(in.at);
    let torn = value_noise(in.at * 2.3 + in.life.y * 37.0 + vec2<f32>(0.0, -in.life.x * 2.0));
    let round = 1.0 - smoothstep(0.15, 1.0, distance + (torn - 0.5) * 0.5);
    let alpha = round * 0.34 * smoothstep(0.0, 0.2, in.life.x) * (1.0 - smoothstep(0.45, 1.0, in.life.x));
    if alpha < 0.004 {
        discard;
    }
    let light = globals.light.rgb * 0.45 + globals.sky_light.rgb;
    let fogged = with_fog(vec3<f32>(0.80, 0.86, 0.88) * light, in.world);
    return vec4<f32>(dithered(fogged, in.clip.xy) * alpha, alpha);
}
