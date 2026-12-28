struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
}

@vertex
fn vs_main(
    @location(0) grid_index: vec2<u32>,
    @location(1) height: f32,
    @location(2) normal_xz: vec2<f32>,
) -> VertexOutput {
    let xz = vec2<f32>(grid_index) * globals.grid.x - globals.grid.y;
    let world = vec3<f32>(xz.x, height, xz.y);
    // Terrain normals always point up, so y follows from x and z.
    let y = sqrt(max(1.0 - dot(normal_xz, normal_xz), 0.0));

    var out: VertexOutput;
    out.clip = globals.clip_from_world * vec4<f32>(world, 1.0);
    out.world = world;
    out.normal = vec3<f32>(normal_xz.x, y, normal_xz.y);
    return out;
}

const SAND = vec3<f32>(0.66, 0.53, 0.335);
const WET_SAND = vec3<f32>(0.30, 0.225, 0.135);
const GRASS = vec3<f32>(0.105, 0.185, 0.045);
const DRY_GRASS = vec3<f32>(0.20, 0.215, 0.07);
const SOIL = vec3<f32>(0.115, 0.085, 0.05);
const ROCK = vec3<f32>(0.21, 0.19, 0.165);
const PEAK = vec3<f32>(0.62, 0.64, 0.67);

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    var normal = normalize(in.normal);
    let height = in.world.y;
    let at = in.world.xz;
    let distance = distance(in.world, globals.camera.xyz);

    let rough = value_noise(at * 0.35);
    let wide = value_noise(at * 0.045 + 40.0);
    // Sand reaches a little above high tide, further where it blew up the slope.
    let edge = height + (rough - 0.5) * 1.5;
    let green = smoothstep(2.3, 3.4, edge);
    let steep = 1.0 - smoothstep(0.74, 0.85, normal.y + (rough - 0.5) * 0.10);

    // How much of the small detail this pixel can show.
    let near = globals.lamps_used.w * (1.0 - smoothstep(18.0, 42.0, distance));
    var sand = SAND * (0.86 + 0.28 * wide);
    var grass = mix(GRASS, DRY_GRASS, smoothstep(0.35, 0.75, wide * 0.6 + rough * 0.4));
    // Dark earth under the trees; the same waves as in `thicket` in meadow.rs.
    let thicket = sin(at.x * 0.023 + 1.3) * cos(at.y * 0.019 - 0.7) + 0.5 * sin(at.x * 0.05 + at.y * 0.04);
    grass = mix(grass, SOIL + GRASS * 0.25, 0.65 * smoothstep(0.1, 0.9, thicket + rough * 0.6));
    var rock = ROCK;
    let textured = globals.lamps_used.w * (1.0 - smoothstep(60.0, 110.0, distance));
    let dx = dpdx(in.world);
    let dy = dpdy(in.world);
    let flat_normal = normal;
    if textured > 0.0 {
        let up = vec3<f32>(0.0, 1.0, 0.0);
        var bend = vec3<f32>(0.0);
        // Two sizes at once hide that the pattern repeats.
        if green < 1.0 {
            let small = detail(SAND_LAYER, in.world / 1.7, up, dx / 1.7, dy / 1.7, 0.8);
            let large = detail(SAND_LAYER, in.world.zyx / 6.3, up, dx.zyx / 6.3, dy.zyx / 6.3, 0.5);
            sand *= mix(vec3<f32>(1.0), small.tint * mix(vec3<f32>(1.0), large.tint, 0.6), textured);
            bend += (small.normal + large.normal - 2.0 * up) * (1.0 - green);
        }
        if green > 0.0 {
            let small = detail(GRASS_LAYER, in.world / 1.1, up, dx / 1.1, dy / 1.1, 0.8);
            let earth = detail(SOIL_LAYER, in.world / 2.3, up, dx / 2.3, dy / 2.3, 0.9);
            let bare = smoothstep(0.35, 0.95, thicket * 0.7 + rough * 0.8);
            grass = mix(grass * mix(vec3<f32>(1.0), small.tint, textured), (SOIL + GRASS * 0.12) * mix(vec3<f32>(1.0), earth.tint, textured), bare * 0.8);
            bend += mix(small.normal - up, earth.normal - up, bare * 0.8) * green;
        }
        normal = normalize(normal + bend * textured * (1.0 - steep));
        if steep > 0.0 {
            let cliff = detail(ROCK_LAYER, in.world / 3.4, flat_normal, dx / 3.4, dy / 3.4, 1.1);
            rock *= mix(vec3<f32>(1.0), cliff.tint, textured);
            normal = normalize(normal + (cliff.normal - flat_normal) * steep * textured);
        }
    }
    if near > 0.0 {
        // Low dunes, small ripples and footprints of the wind.
        let bend = value_noise(at * 0.8) * 5.0;
        let phase = at.x * 5.1 + at.y * 2.6 + bend;
        let ripple = vec2<f32>(5.1, 2.6) * cos(phase) * 0.018 * smoothstep(0.35, 0.75, value_noise(at * 0.5 + 9.0));
        let e = 0.07;
        let bumps = value_noise(at * 3.3);
        let slope = vec2<f32>(value_noise((at + vec2<f32>(e, 0.0)) * 3.3) - bumps, value_noise((at + vec2<f32>(0.0, e)) * 3.3) - bumps) / e * 0.10;
        let sandy = (1.0 - green) * (1.0 - steep);
        normal = normalize(normal - vec3<f32>(ripple.x + slope.x, 0.0, ripple.y + slope.y) * near * mix(0.6, 1.0, sandy));
        let shells = smoothstep(0.965, 0.985, hash(floor(at * 14.0)).x) * smoothstep(0.35, 0.1, length(fract(at * 14.0) - 0.5));
        sand *= mix(1.0, 0.94 + 0.12 * bumps, near);
        sand = mix(sand, vec3<f32>(0.70, 0.62, 0.52), shells * near * 0.7);
        let tufts = value_noise(at * 9.0) * 0.6 + value_noise(at * 27.0) * 0.4;
        grass *= mix(1.0, 0.80 + 0.4 * tufts, near);
    }
    if steep > 0.0 && globals.lamps_used.w > 0.0 {
        // Layers and cracks.
        let layers = noise3(vec3<f32>(at.x * 0.35, height * 1.6 + rough * 1.5, at.y * 0.35));
        let cracks = noise3(in.world * 2.3);
        rock *= 0.55 + 0.6 * layers + 0.35 * cracks;
        normal = normalize(normal + vec3<f32>(cracks - 0.5, 0.0, layers - 0.5) * 0.45 * steep);
    }
    // The tide leaves the sand dark and shiny.
    let level = globals.grid.z;
    let wet = 1.0 - smoothstep(0.05, 0.55, height - level + (rough - 0.5) * 0.35);
    sand = mix(sand, WET_SAND, wet);

    var albedo = mix(sand, grass, green);
    albedo = mix(albedo, PEAK, smoothstep(82.0, 96.0, height + rough * 6.0));
    albedo = mix(albedo, rock, steep);

    // Slopes that face away from the light need no shadow, and lookups there are unreliable.
    let facing = max(dot(normal, globals.to_light.xyz), 0.0);
    var direct = 0.0;
    if facing > 0.0 {
        direct = facing * light_visibility(in.world, normalize(in.normal));
    }
    let light = globals.light.rgb * direct + ambient(normal) + lamp_light(in.world, normal);
    var color = albedo * light;
    if wet > 0.0 && height > level - 0.1 {
        let view = normalize(in.world - globals.camera.xyz);
        let grazing = pow(1.0 - max(-dot(view, in.normal), 0.0), 5.0);
        color += sky_color(reflect(view, normalize(in.normal))) * wet * grazing * 0.6 * (1.0 - green);
    }
    return vec4<f32>(dithered(with_fog(color, in.world), in.clip.xy), 1.0);
}
