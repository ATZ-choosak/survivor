// Fills the pixels that nothing else covered.
struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) direction: vec3<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOutput {
    // One triangle over the whole screen, infinitely far away in reverse-Z.
    let at = vec2<f32>(vec2<u32>((index << 1u) & 2u, index & 2u)) * 2.0 - 1.0;

    var out: VertexOutput;
    out.clip = vec4<f32>(at, 0.0, 1.0);
    out.direction = globals.view_forward.xyz + globals.view_right.xyz * at.x + globals.view_up.xyz * at.y;
    return out;
}

const MOON = vec3<f32>(0.62, 0.68, 0.78);

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    if is_underwater() {
        return vec4<f32>(dithered(underwater_color(), in.clip.xy), 1.0);
    }
    let direction = normalize(in.direction);
    var color = sky_color(direction);

    // The discs sink into the haze, because the sea fades out before the true horizon.
    let clear = smoothstep(0.0, 0.05, direction.y);
    let from_sun = dot(direction, globals.to_sun.xyz);
    color += globals.sun_disc.rgb * (clear * smoothstep(0.99972, 0.99982, from_sun));
    let halo = 0.05 * pow(max(-from_sun, 0.0), 300.0);
    color += MOON * (clear * (halo + smoothstep(0.99980, 0.99988, -from_sun)));

    return vec4<f32>(dithered(color, in.clip.xy), 1.0);
}
