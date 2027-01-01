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
const ROCK = vec3<f32>(0.150, 0.146, 0.134);
const SNOW = vec3<f32>(0.80, 0.84, 0.90);
const GRAVEL = vec3<f32>(0.155, 0.140, 0.115);

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    var normal = normalize(in.normal);
    let height = in.world.y;
    let at = in.world.xz;
    let distance = distance(in.world, globals.camera.xyz);

    let ground = ground_at(at, height, normal.y);
    let rough = ground.rough;
    let green = ground.green;
    let steep = ground.steep;
    let river = river_depth(at);

    // How much of the small detail this pixel can show.
    let near = globals.lamps_used.w * (1.0 - smoothstep(18.0, 42.0, distance));
    var sand = SAND * (0.86 + 0.28 * ground.wide);
    var grass = ground.grass;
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
            var small = detail(GRASS_LAYER, in.world / 1.7, up, dx / 1.7, dy / 1.7, 0.8);
            if ground.moss > 0.0 && distance < 45.0 {
                let moss = detail(MOSS_LAYER, in.world / 2.1, up, dx / 2.1, dy / 2.1, 0.9);
                small.tint = mix(small.tint, moss.tint, ground.moss);
                small.normal = mix(small.normal, moss.normal, ground.moss);
            }
            // Its pattern would show from afar.
            let shown = textured * (1.0 - smoothstep(15.0, 45.0, distance));
            let earth = detail(SOIL_LAYER, in.world / 2.3, up, dx / 2.3, dy / 2.3, 0.9);
            grass = mix(grass * mix(vec3<f32>(1.0), small.tint, shown), (SOIL + GRASS * 0.08) * mix(vec3<f32>(1.0), earth.tint, textured), ground.bare);
            bend += mix((small.normal - up) * shown, earth.normal - up, ground.bare) * green;
        }
        normal = normalize(normal + bend * textured * (1.0 - steep));
        if steep > 0.0 {
            let cliff = detail(ROCK_LAYER, in.world / 3.4, flat_normal, dx / 3.4, dy / 3.4, 1.1);
            rock *= mix(vec3<f32>(1.0), cliff.tint, textured);
            normal = normalize(normal + (cliff.normal - flat_normal) * steep * textured);
        }
    }
    if globals.lamps_used.w > 0.0 && green > 0.0 {
        // Clumps of higher and darker grass, which are all that is seen of it from afar.
        let clumps = value_noise(at * 0.85 + 20.0) * 0.55 + value_noise(at * 0.31 + 60.0) * 0.45;
        let specks = value_noise(at * 2.6) - 0.5;
        let seen = smoothstep(12.0, 45.0, distance);
        let fine = 1.0 - smoothstep(60.0, 180.0, distance);
        grass *= mix(1.0, 0.50 + 0.75 * smoothstep(0.25, 0.75, clumps) + 0.35 * specks * fine, seen);
    } else {
        // Without the pictures of soil and needles the forest floor would be a lawn.
        grass = mix(grass, mix(DEEP_GRASS, SOIL, 0.35), 0.75 * smoothstep(5.0, 10.0, height));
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
        // Between the blades it is dark.
        let blades = smoothstep(globals.view_forward.w, 0.4 * globals.view_forward.w, distance);
        grass *= 1.0 - 0.30 * blades * (1.0 - ground.bare);
    }
    if steep > 0.0 && globals.lamps_used.w > 0.0 {
        // Layers that run through the hill, and big blocks. The small ones would only flicker
        // far away.
        let far = 1.0 - smoothstep(40.0, 140.0, distance);
        let blocks = noise3(in.world * vec3<f32>(0.22, 0.30, 0.22) + 5.0);
        let layers = noise3(vec3<f32>(at.x * 0.10, height * 0.95 + blocks * 2.5, at.y * 0.10));
        let cracks = mix(0.5, noise3(in.world * 1.9), far);
        // From afar they would look like waves.
        let shown = mix(0.38, 1.0, 1.0 - smoothstep(120.0, 420.0, distance));
        let large = noise3(in.world * 0.045 + 21.0);
        rock *= mix(1.0, 0.35 + 0.75 * smoothstep(0.15, 0.85, layers) + 0.45 * blocks + 0.30 * cracks, shown)
            * (0.72 + 0.56 * large);
        // Lichen and thin soil on what is less steep.
        rock = mix(rock, vec3<f32>(0.085, 0.105, 0.032), 0.80 * smoothstep(0.35, 0.70, blocks) * smoothstep(0.50, 0.75, normal.y)
            * (1.0 - smoothstep(TREE_LINE - 15.0, TREE_LINE + 15.0, height)));
        normal = normalize(normal + vec3<f32>(cracks - 0.5, 0.0, blocks - 0.5) * 0.45 * steep * shown);
    }
    // The tide leaves the sand dark and shiny.
    let level = globals.grid.z;
    let wet = 1.0 - smoothstep(0.05, 0.55, height - level + (rough - 0.5) * 0.35);
    // Coral sand lies pale on the sea floor, where nothing darkens it.
    sand = mix(sand, mix(WET_SAND, SAND * 0.80, smoothstep(0.3, 2.5, level - height)), wet);

    var albedo = mix(sand, grass, green);
    // From far away, the crowns of the trees that are too far to draw.
    let canopy = smoothstep(0.55, 0.95, distance / globals.sky_light.w) * green * (1.0 - steep)
        * (1.0 - smoothstep(TREE_LINE - 25.0, TREE_LINE, height)) * smoothstep(3.0, 6.0, height);
    if canopy > 0.0 {
        let crowns = value_noise(at * 0.17) * 0.6 + value_noise(at * 0.41 + 30.0) * 0.4;
        albedo = mix(albedo, mix(vec3<f32>(0.016, 0.028, 0.013), vec3<f32>(0.055, 0.078, 0.030), crowns), canopy);
        normal = normalize(normal + vec3<f32>(crowns - 0.5, 0.0, value_noise(at.yx * 0.19 + 11.0) - 0.5) * canopy);
    }
    albedo = mix(albedo, rock, steep);
    // Pebbles in the bed of a river, dark where they are wet.
    let bed = smoothstep(-0.55, -0.15, river) * (1.0 - 0.6 * steep);
    if bed > 0.0 {
        let stones = value_noise(at * 4.7) * 0.6 + value_noise(at * 11.0) * 0.4;
        let gravel = GRAVEL * (0.45 + 1.1 * mix(0.5, stones, 1.0 - smoothstep(20.0, 60.0, distance)));
        albedo = mix(albedo, gravel * mix(1.0, 0.55, smoothstep(-0.25, -0.05, river)), bed);
    }
    // Snow hides everything but the cliffs, and lies on their ledges.
    let ledges = smoothstep(0.50, 0.78, mix(flat_normal.y, normal.y, 0.35) + (rough - 0.5) * 0.4);
    let snow = ground.snow * mix(1.0, ledges * 0.75, steep) * (1.0 - bed);
    if snow > 0.0 {
        let drifts = 0.92 + 0.16 * value_noise(at * 0.6);
        albedo = mix(albedo, SNOW * drifts, snow);
        normal = normalize(mix(normal, flat_normal, 0.75 * snow));
        if textured > 0.0 {
            let up = vec3<f32>(0.0, 1.0, 0.0);
            let crust = detail(SNOW_LAYER, in.world / 4.3, up, dx / 4.3, dy / 4.3, 2.6);
            albedo *= mix(vec3<f32>(1.0), crust.tint, snow * textured);
            normal = normalize(normal + (crust.normal - up) * snow * textured);
        }
    }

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
    if snow > 0.5 && distance < 40.0 {
        // Single crystals catch the sun.
        let glitter = smoothstep(0.985, 1.0, hash(floor(at * 45.0) + floor(globals.camera.xz * 1.5)).x);
        color += globals.light.rgb * (glitter * direct * 0.8 * (1.0 - distance / 40.0));
    }
    return vec4<f32>(exposed(with_fog(color, in.world)), 1.0);
}
