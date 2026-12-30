// Running water. Its pattern moves with the current, faster where the bed is steep.
struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) flow: vec2<f32>,
    @location(2) current: vec4<f32>,
}

@vertex
fn vs_main(
    @location(0) position: vec3<f32>,
    @location(1) flow: vec2<f32>,
    @location(2) current: vec4<f32>,
) -> VertexOutput {
    var out: VertexOutput;
    out.clip = globals.clip_from_world * vec4<f32>(position, 1.0);
    // Far away the ground is drawn coarser than the bed is cut, and would cover the water.
    let distance = distance(position, globals.camera.xyz);
    out.clip.z *= 1.0 + 0.03 * smoothstep(90.0, 500.0, distance);
    out.world = position;
    out.flow = flow;
    out.current = current;
    return out;
}

const CLEAR = vec3<f32>(0.055, 0.16, 0.115);
const DARK = vec3<f32>(0.012, 0.055, 0.050);
const FOAM = vec3<f32>(0.74, 0.78, 0.79);
const ABSORPTION = 0.85;

// Noise that drifts with the current, blurred where a pixel covers much of it.
fn drift(p: vec2<f32>, blur: f32) -> f32 {
    return mix(value_noise(p), 0.5, clamp(blur, 0.0, 1.0));
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let time = globals.camera.w;
    let view = normalize(globals.camera.xyz - in.world);
    let falling = smoothstep(0.2, 0.8, in.current.w);
    let steep = in.current.z;
    let ahead = normalize(in.current.xy + vec2<f32>(1e-4, 0.0));
    let aside = vec2<f32>(-ahead.y, ahead.x);
    let away = distance(in.world, globals.camera.xyz);
    // Metres across, and seconds of flow: the pattern stretches where the water is fast.
    let p = vec2<f32>(in.flow.x, in.flow.y - time);
    let pixel = away * globals.view_up.w * 2.0;

    let ground = seabed(in.world.xz);
    let depth = max(in.world.y - ground.height, 0.0);
    let visible = light_visibility(in.world, vec3<f32>(0.0, 1.0, 0.0));
    let daylight = globals.light.rgb * (max(globals.to_light.y, 0.0) * visible) + globals.sky_light.rgb;

    if falling > 0.0 {
        // Strings of white water that tear apart on the way down.
        let strings = drift(vec2<f32>(p.x * 5.0, p.y * 2.2), pixel * 2.0) * 0.55
            + drift(vec2<f32>(p.x * 13.0 + 40.0, p.y * 4.5), pixel * 5.0) * 0.45;
        let body = drift(vec2<f32>(p.x * 1.6 + 9.0, p.y * 1.1), pixel);
        let white = clamp(smoothstep(0.22, 0.68, strings) * 0.75 + 0.45 * body, 0.0, 1.0);
        let through = pow(max(dot(-view, globals.to_light.xyz), 0.0), 3.0) * 0.5;
        let light = globals.light.rgb * visible * (0.38 + through) + globals.sky_light.rgb * 0.95
            + lamp_light(in.world, view);
        let color = mix(vec3<f32>(0.16, 0.30, 0.33), vec3<f32>(0.86, 0.91, 0.93), white) * light;
        let alpha = mix(0.62, 0.98, white);
        let fogged = with_fog(color, in.world);
        return vec4<f32>(exposed(fogged) * alpha, alpha);
    }

    // Ripples along the current and across it.
    let e = 0.12;
    let a = vec2<f32>(p.x * 1.3, p.y * 1.5);
    let b = vec2<f32>(p.x * 3.4 + 30.0, p.y * 3.1);
    let calm = 1.0 - clamp(pixel * 3.0, 0.0, 1.0);
    let here = value_noise(a) + 0.5 * value_noise(b);
    let right = value_noise(a + vec2<f32>(e * 1.3, 0.0)) + 0.5 * value_noise(b + vec2<f32>(e * 3.4, 0.0));
    let next = value_noise(a + vec2<f32>(0.0, e * 1.5)) + 0.5 * value_noise(b + vec2<f32>(0.0, e * 3.1));
    let bumps = vec2<f32>(right - here, next - here) * (0.55 + 1.6 * steep) * calm;
    let spread = rings(in.world.xz, away);
    let slope = aside * bumps.x + ahead * bumps.y + spread.slope;
    let normal = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));

    let facing = max(dot(normal, view), 0.0);
    let bent = lens(spread.slope, view);
    let fresnel = bent.x + 0.02 + (0.98 - bent.x) * pow(1.0 - min(facing + 0.08, 1.0), 5.0);
    var mirrored = reflect(-view, normal);
    mirrored.y = abs(mirrored.y) + 0.03;
    // Trees and banks take most of the sky above a river.
    let reflection = sky_color(normalize(mirrored)) * mix(0.55, 1.0, smoothstep(0.0, 0.5, mirrored.y));
    let shine = globals.light.rgb * visible * min(shininess(normal, view, globals.to_light.xyz, 0.18), 6.0) * 0.05;

    let opacity = max(1.0 - exp(-ABSORPTION * depth / max(view.y, 0.35)), bent.y);
    let body = mix(DARK, CLEAR, exp(-0.7 * depth)) * daylight;

    // White where it rushes, and in thin lines along the banks and around the foot of a fall.
    let patches = drift(vec2<f32>(p.x * 1.1, p.y * 1.2), pixel) * 0.55 + drift(vec2<f32>(p.x * 4.3, p.y * 3.3), pixel * 3.0) * 0.45;
    let rush = smoothstep(0.05, 0.30, steep);
    let edge = 1.0 - smoothstep(0.02, 0.22, depth);
    let foam = clamp(smoothstep(0.78 - 0.55 * rush, 0.98 - 0.35 * rush, patches) * (0.25 + rush)
        + edge * smoothstep(0.35, 0.7, patches) * 0.5
        + spread.foam * smoothstep(0.4, 0.7, patches), 0.0, 1.0) * globals.quality.z;

    let rim = smoothstep(0.0, 0.05, depth);
    var alpha = 1.0 - (1.0 - opacity) * (1.0 - fresnel * rim);
    var color = body * (opacity * (1.0 - fresnel)) + reflection * (fresnel * rim) + shine * rim
        + lamp_light(in.world, normal) * 0.04;
    color = mix(color, FOAM * daylight, foam);
    alpha = mix(alpha, 1.0, foam);
    let fogged = with_fog(color / max(alpha, 0.001), in.world);
    return vec4<f32>(exposed(fogged) * alpha, alpha);
}
