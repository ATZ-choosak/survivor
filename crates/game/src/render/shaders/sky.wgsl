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

// The sky turns with the sun. The third axis points at the pole that everything turns around.
fn turning(direction: vec3<f32>) -> vec3<f32> {
    let sun = globals.to_sun.xyz;
    let pole = vec3<f32>(0.0, -0.57357644, 0.81915204);
    return vec3<f32>(dot(direction, sun), dot(direction, cross(pole, sun)), dot(direction, pole));
}

// One layer of stars: few bright ones or many faint ones.
fn star_layer(at: vec3<f32>, scale: f32, share: f32, size: f32) -> vec3<f32> {
    let p = at * scale;
    let cell = floor(p);
    let seed = hash3(cell);
    if seed > share {
        return vec3<f32>(0.0);
    }
    let own = seed / share;
    let center = cell + 0.5 + (vec3<f32>(hash3(cell + 3.1), hash3(cell + 5.7), hash3(cell + 9.2)) - 0.5) * 0.5;
    // Stars near the shell are the ones that the view goes through.
    let miss = length(cross(at, center) / length(at));
    let point = exp(-miss * miss / (size * size));
    let blink = 0.75 + 0.25 * sin(globals.camera.w * (1.5 + 5.0 * own) + own * 60.0);
    let tint = mix(vec3<f32>(1.0, 0.74, 0.50), vec3<f32>(0.66, 0.80, 1.0), smoothstep(0.1, 0.6, hash3(cell + 1.7)));
    return tint * (point * blink * (0.15 + 1.9 * own * own * own));
}

fn stars(direction: vec3<f32>) -> vec3<f32> {
    let at = turning(direction);
    // The band of our own galaxy, with dark clouds in it.
    let across = dot(at, normalize(vec3<f32>(0.35, 0.62, 0.70)));
    let cloud = noise3(at * 3.1 + 7.0) * 0.55 + noise3(at * 8.3) * 0.30 + noise3(at * 21.0) * 0.15;
    let band = exp(-across * across * 22.0) * smoothstep(0.28, 0.78, cloud);
    let dust = smoothstep(0.42, 0.70, noise3(at * 5.2 + 31.0)) * exp(-across * across * 90.0);
    let milk = mix(vec3<f32>(0.30, 0.36, 0.55), vec3<f32>(0.62, 0.50, 0.44), smoothstep(0.55, 0.85, cloud));
    var sum = milk * (band * (1.0 - 0.75 * dust) * 0.20);
    sum += star_layer(at, 70.0, 0.030, 0.085) * 1.5;
    sum += star_layer(at, 150.0, 0.018 + 0.05 * band, 0.13) * 0.75;
    if globals.quality.z > 0.0 {
        sum += star_layer(at, 290.0, 0.03 + 0.18 * band, 0.21) * 0.40;
    }
    return sum;
}

// A disc with dark seas and craters, and a glow around it. `far` is the cosine of the distance.
fn moon(direction: vec3<f32>, far: f32) -> vec3<f32> {
    const RADIUS = 0.030;
    let glow = 0.10 * pow(max(far, 0.0), 260.0) + 0.05 * pow(max(far, 0.0), 40.0);
    var sum = vec3<f32>(0.50, 0.62, 0.85) * glow;
    let center = -globals.to_sun.xyz;
    let side = normalize(cross(center, vec3<f32>(0.0, 0.0, 1.0)));
    let up = cross(side, center);
    let at = vec2<f32>(dot(direction, side), dot(direction, up)) / RADIUS;
    let d2 = dot(at, at);
    if far > 0.9 && d2 < 1.0 {
        let ball = vec3<f32>(at, sqrt(1.0 - d2));
        let seas = smoothstep(0.42, 0.66, noise3(ball * 1.9 + 4.0) * 0.7 + noise3(ball * 5.0) * 0.3);
        let craters = noise3(ball * 11.0 + 9.0) * 0.6 + noise3(ball * 23.0) * 0.4;
        // Not quite full.
        let lit = smoothstep(-0.12, 0.45, dot(ball, normalize(vec3<f32>(0.55, 0.25, 0.75))));
        let edge = 1.0 - smoothstep(0.94, 1.0, sqrt(d2));
        let color = mix(vec3<f32>(1.0, 0.97, 0.90), vec3<f32>(0.46, 0.48, 0.52), seas) * (0.72 + 0.5 * craters);
        sum = mix(sum, color * (1.9 * lit + 0.02), edge);
    }
    return sum;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    if is_underwater() {
        return vec4<f32>(exposed(underwater_color(normalize(in.direction))), 1.0);
    }
    let direction = normalize(in.direction);
    var color = sky_color(direction);

    // The discs sink into the haze, because the sea fades out before the true horizon.
    let clear = smoothstep(0.0, 0.05, direction.y);
    let from_sun = dot(direction, globals.to_sun.xyz);
    // Far brighter than white, so that it blinds and glows.
    let blaze = smoothstep(0.99955, 0.99972, from_sun) * 22.0
        + 0.9 * pow(max(from_sun, 0.0), 1400.0) + 0.16 * pow(max(from_sun, 0.0), 90.0)
        // In the mist it is a wide glow.
        + 2.2 * globals.mist.y * pow(max(from_sun, 0.0), 40.0);
    color += globals.sun_disc.rgb * (clear * blaze * smoothstep(-0.06, 0.02, globals.to_sun.y));
    let night = 1.0 - smoothstep(0.0, 0.10, globals.zenith.b);
    if direction.y > 0.0 && globals.to_sun.y < 0.05 {
        let haze = smoothstep(0.0, 0.22, direction.y);
        color += stars(direction) * (night * night * haze * (1.0 - 0.75 * globals.mist.y));
        color += moon(direction, -from_sun) * (clear * smoothstep(0.02, -0.08, globals.to_sun.y));
    }

    if direction.y > 0.0 {
        let cloud = clouds(direction);
        let sun = globals.light.rgb * (0.30 + 0.75 * cloud.y);
        let white = sun * 0.80 + globals.sky_light.rgb * 0.85;
        // They melt into the haze far away.
        // The mist of the forest hides them.
        let amount = cloud.x * smoothstep(0.0, 0.16, direction.y) * 0.96 * (1.0 - 0.97 * globals.mist.y);
        color = mix(color, white, amount);
    }

    return vec4<f32>(exposed(color), 1.0);
}
