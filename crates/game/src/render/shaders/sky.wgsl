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

// Heaped clouds on a flat layer, thicker in the middle. x is how much they cover, y how much
// light reaches them.
fn clouds(direction: vec3<f32>) -> vec2<f32> {
    // Drops towards the horizon like a real layer does on a round earth.
    let at = direction.xz / (direction.y + 0.10) * 1.15 + globals.camera.w * vec2<f32>(0.0030, 0.0012);
    let cover = globals.quality.w;
    var p = at;
    var sum = 0.0;
    var weight = 0.5;
    let octaves = select(3, 5, globals.quality.z > 0.0);
    for (var i = 0; i < octaves; i++) {
        sum += weight * value_noise(p);
        p = p * 2.13 + vec2<f32>(17.3, 9.1);
        weight *= 0.5;
    }
    let total = 1.0 - weight * 2.0;
    let dense = sum / total;
    let edge = mix(0.66, 0.30, cover);
    let amount = smoothstep(edge, edge + 0.20, dense);
    // A second look towards the light: less cloud there means more sun here.
    let towards = normalize(globals.to_light.xz + vec2<f32>(0.001)) * 0.16;
    let ahead = value_noise(at + towards) * 0.5 + value_noise((at + towards) * 2.13 + vec2<f32>(17.3, 9.1)) * 0.25;
    let here = value_noise(at) * 0.5 + value_noise(at * 2.13 + vec2<f32>(17.3, 9.1)) * 0.25;
    let lit = clamp(0.62 + (here - ahead) * 2.2 - 0.55 * smoothstep(edge + 0.1, edge + 0.42, dense), 0.0, 1.0);
    return vec2<f32>(amount, lit);
}

fn stars(direction: vec3<f32>) -> f32 {
    let at = direction * 190.0;
    let cell = floor(at);
    let seed = hash3(cell);
    let center = cell + 0.5 + (vec3<f32>(hash3(cell + 3.1), hash3(cell + 5.7), hash3(cell + 9.2)) - 0.5) * 0.6;
    return smoothstep(0.35, 0.0, distance(at, center)) * smoothstep(0.985, 1.0, seed) * 1.4;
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
    let night = 1.0 - smoothstep(0.0, 0.06, globals.zenith.b);
    if night > 0.0 && direction.y > 0.0 {
        color += vec3<f32>(0.75, 0.82, 1.0) * (stars(direction) * night * clear);
    }
    let halo = 0.05 * pow(max(-from_sun, 0.0), 300.0);
    color += MOON * (clear * (halo + smoothstep(0.99980, 0.99988, -from_sun)));

    if direction.y > 0.0 {
        let cloud = clouds(direction);
        let sun = globals.light.rgb * (0.30 + 0.75 * cloud.y);
        let white = sun * 0.80 + globals.sky_light.rgb * 0.85;
        // They melt into the haze far away.
        let amount = cloud.x * smoothstep(0.0, 0.16, direction.y) * 0.95;
        color = mix(color, white, amount);
    }

    return vec4<f32>(dithered(color, in.clip.xy), 1.0);
}
