// Turns the light of the world into what the screen can show, as a camera would.
@group(1) @binding(2) var world: texture_2d<f32>;
@group(1) @binding(3) var bloom: texture_2d<f32>;
@group(1) @binding(4) var rays: texture_2d<f32>;

// Set for each quality: bloom, and shafts with the reflections in the lens.
override BLOOM: bool = true;
override LENS: bool = true;

// Reflections of the sun between the glasses of the lens, on the line through the middle.
fn flare(uv: vec2<f32>, sun: vec2<f32>) -> vec3<f32> {
    let shape = vec2<f32>(globals.view_up.w / globals.view_right.w, 1.0);
    let at = (uv - 0.5) * shape;
    let base = (sun - 0.5) * shape;
    var spots = array<vec4<f32>, 7>(
        // Place on the line, radius, strength, and how much it is a ring.
        vec4<f32>(0.55, 0.030, 0.30, 0.0),
        vec4<f32>(0.32, 0.075, 0.10, 0.6),
        vec4<f32>(-0.18, 0.022, 0.35, 0.0),
        vec4<f32>(-0.42, 0.110, 0.08, 0.8),
        vec4<f32>(-0.62, 0.050, 0.18, 0.3),
        vec4<f32>(-0.95, 0.180, 0.07, 0.9),
        vec4<f32>(-1.30, 0.070, 0.13, 0.4),
    );
    var tints = array<vec3<f32>, 7>(
        vec3<f32>(1.0, 0.72, 0.38), vec3<f32>(0.45, 0.85, 0.60), vec3<f32>(0.55, 0.75, 1.0),
        vec3<f32>(0.95, 0.55, 0.45), vec3<f32>(0.50, 0.90, 0.85), vec3<f32>(0.70, 0.60, 1.0),
        vec3<f32>(1.0, 0.80, 0.50),
    );
    var sum = vec3<f32>(0.0);
    for (var i = 0; i < 7; i++) {
        let spot = spots[i];
        let offset = at - base * spot.x;
        // Six blades close the lens.
        let turn = atan2(offset.y, offset.x) + 0.3;
        let blade = cos(floor(0.5 + turn / 1.0471976) * 1.0471976 - turn);
        let d = length(offset) * blade / spot.y;
        let disc = 1.0 - smoothstep(0.86, 1.0, d);
        let ring = disc * smoothstep(0.35, 0.95, d);
        sum += tints[i] * (spot.z * mix(disc * (0.65 + 0.35 * d), ring, spot.w));
    }
    // A star of thin beams around the sun itself.
    let offset = at - base;
    let far = length(offset);
    let turn = atan2(offset.y, offset.x);
    let beams = pow(abs(cos(turn * 3.0 + 0.4)), 60.0) + 0.5 * pow(abs(cos(turn * 7.0 + 1.1)), 40.0);
    sum += vec3<f32>(1.0, 0.86, 0.66) * (beams * exp(-far * 9.0) * 0.8 + 0.35 * exp(-far * 7.0));
    // And a streak across the picture.
    sum += vec3<f32>(0.45, 0.65, 1.0) * (0.10 * exp(-abs(offset.y) * 190.0) * exp(-abs(offset.x) * 2.6));
    return sum;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    var uv = in.uv;
    let diving = is_underwater() && globals.light.g > 0.0;
    if is_underwater() {
        // Everything wavers a little.
        let time = globals.camera.w;
        uv += vec2<f32>(sin(uv.y * 17.0 + time * 1.9), cos(uv.x * 13.0 + time * 1.5)) * 0.0011;
    }
    var color = textureSampleLevel(world, linear_sampler, uv, 0.0).rgb;
    if BLOOM {
        color += textureSampleLevel(bloom, linear_sampler, uv, 0.0).rgb * 0.16;
    }
    if LENS && in.light_at.x > -8.0 {
        let texel = 1.0 / vec2<f32>(textureDimensions(rays));
        var shaft = 0.0;
        for (var i = 0; i < 4; i++) {
            let side = vec2<f32>(f32(i & 1) * 2.0 - 1.0, f32(i >> 1u) * 2.0 - 1.0);
            shaft += textureSampleLevel(rays, linear_sampler, uv + texel * side, 0.0).r * 0.25;
        }
        let light = globals.light.rgb;
        color += light * (shaft * 0.30 * haze());
        // The moon is too weak for the lens.
        let day = smoothstep(0.25, 0.9, light.r);
        if in.seen > 0.0 && day > 0.0 {
            color += light * flare(uv, in.light_at) * (in.seen * day * 0.42);
        }
    }
    if LENS && diving {
        // Beams that fan out from where the sun stands above the waves.
        let clip = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
        let ray = normalize(globals.view_forward.xyz + globals.view_right.xyz * clip.x + globals.view_up.xyz * clip.y);
        let axis = normalize(globals.to_light.xyz + vec3<f32>(0.0, 0.8, 0.0));
        let side = normalize(cross(axis, vec3<f32>(0.31, 0.0, 0.95)));
        let turn = atan2(dot(ray, cross(axis, side)), dot(ray, side));
        let time = globals.camera.w;
        let beams = value_noise(vec2<f32>(turn * 9.0 + 40.0, time * 0.35)) * value_noise(vec2<f32>(turn * 23.0 + 90.0, time * 0.5 + 7.0));
        let towards = smoothstep(-0.25, 0.95, dot(ray, axis));
        let depth = globals.grid.z - globals.camera.y;
        color += vec3<f32>(0.10, 0.42, 0.42) * globals.light.rgb * (smoothstep(0.18, 0.75, beams) * towards * towards * exp(-0.09 * depth) * 0.55);
    }
    // Darker towards the corners.
    let corner = (uv - 0.5) * vec2<f32>(1.0, 0.85);
    color *= 1.0 - 0.55 * dot(corner, corner);
    // A little more color and contrast.
    let gray = dot(color, vec3<f32>(0.25, 0.62, 0.13));
    color = max(mix(vec3<f32>(gray), color, 1.07), vec3<f32>(0.0));
    return vec4<f32>(dithered(color, in.clip.xy), 1.0);
}
