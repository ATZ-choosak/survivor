// The sea: one flat square at the tide level. Waves exist only in its normals.

// The square follows the camera and ends where the fog is long complete.
const HALF_SIZE = 12000.0;
// More than the near plane reaches down at any angle; see `NEAR` in camera.rs.
const MIN_EYE_DISTANCE = 0.14;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(vec2<u32>(index & 1u, index >> 1u)) * 2.0 - 1.0;
    let xz = globals.camera.xz + corner * HALF_SIZE;
    // The near plane would cut a hole into a surface right in front of the eyes, so keep it a
    // little away on its own side. The fragment shader finds the true place by itself.
    let offset = globals.grid.z - globals.camera.y;
    let side = select(-1.0, 1.0, offset > 0.0);
    let y = globals.camera.y + side * max(abs(offset), MIN_EYE_DISTANCE);
    return globals.clip_from_world * vec4<f32>(xz.x, y, xz.y, 1.0);
}

const TAU = 6.2831853;
// The animation repeats after this many seconds, so every frequency is a multiple of its
// inverse. Must match `WAVE_PERIOD` in render/mod.rs.
const WAVE_PERIOD = 512.0;
const GRAVITY = 9.81;

const WAVE_COUNT = 11;
// Heading in radians, wavelength in metres and steepness (the largest slope).
const WAVES = array<vec3<f32>, 11>(
    vec3<f32>(0.10, 23.0, 0.030),
    vec3<f32>(-0.55, 15.7, 0.034),
    vec3<f32>(0.62, 10.9, 0.036),
    vec3<f32>(-0.18, 7.3, 0.040),
    vec3<f32>(1.05, 5.1, 0.042),
    vec3<f32>(-0.92, 3.7, 0.044),
    vec3<f32>(0.33, 2.61, 0.046),
    vec3<f32>(-1.35, 1.83, 0.046),
    vec3<f32>(1.48, 1.31, 0.046),
    vec3<f32>(-0.41, 0.93, 0.046),
    vec3<f32>(0.80, 0.64, 0.042),
);

struct Waves {
    slope: vec2<f32>,
    // Variance of the slope of waves too small for this pixel.
    roughness: f32,
}

// `dx` and `dy` are the changes of `at` to the neighbouring pixels.
fn waves(at: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> Waves {
    let time = globals.camera.w;
    // Bends the wave fronts, which would otherwise cross each other in a regular grid.
    let bend = TAU / WAVE_PERIOD * 40.0 * time;
    var p = at + 1.7 * vec2<f32>(sin(at.y * 0.093 + bend), sin(at.x * 0.081 - bend));
    p += 0.45 * vec2<f32>(sin(p.y * 0.47 + p.x * 0.21 - bend), sin(p.x * 0.53 - p.y * 0.17 + bend));

    var table = WAVES;
    var out = Waves(vec2<f32>(0.0), 0.0);
    for (var i = 0; i < WAVE_COUNT; i++) {
        let wave = table[i];
        let direction = vec2<f32>(cos(wave.x), sin(wave.x));
        let k = TAU / wave.y;
        let cycles = round(sqrt(GRAVITY * k) * WAVE_PERIOD / TAU);
        // Fade out waves that a pixel cannot resolve, instead of letting them flicker.
        let footprint = k * (abs(dot(dx, direction)) + abs(dot(dy, direction)));
        let kept = exp(-0.25 * footprint * footprint);
        let phase = k * dot(direction, p) - fract(cycles * time / WAVE_PERIOD) * TAU;
        out.slope += direction * (wave.z * kept * cos(phase));
        out.roughness += 0.5 * wave.z * wave.z * (1.0 - kept * kept);
    }
    return out;
}

struct Seabed {
    height: f32,
    slope: f32,
}

fn seabed(world: vec2<f32>) -> Seabed {
    let last = vec2<i32>(textureDimensions(heights)) - 1;
    let grid = clamp((world + globals.grid.y) / globals.grid.x, vec2<f32>(0.0), vec2<f32>(last));
    let cell = min(vec2<i32>(grid), last - 1);
    let f = grid - vec2<f32>(cell);
    let h00 = textureLoad(heights, cell, 0).r;
    let h10 = textureLoad(heights, cell + vec2<i32>(1, 0), 0).r;
    let h01 = textureLoad(heights, cell + vec2<i32>(0, 1), 0).r;
    let h11 = textureLoad(heights, cell + vec2<i32>(1, 1), 0).r;
    let gradient = vec2<f32>(mix(h10 - h00, h11 - h01, f.y), mix(h01 - h00, h11 - h10, f.x));
    return Seabed(
        mix(mix(h00, h10, f.x), mix(h01, h11, f.x), f.y),
        length(gradient) / globals.grid.x,
    );
}

fn value_noise(p: vec2<f32>) -> f32 {
    let cell = floor(p);
    let f = p - cell;
    let s = f * f * (3.0 - 2.0 * f);
    let low = mix(hash(cell).x, hash(cell + vec2<f32>(1.0, 0.0)).x, s.x);
    let high = mix(hash(cell + vec2<f32>(0.0, 1.0)).x, hash(cell + 1.0).x, s.x);
    return mix(low, high, s.y);
}

// `shore` is the distance to dry land and `pixel` the size of a pixel, both in metres.
fn foam(at: vec2<f32>, shore: f32, pixel: f32) -> f32 {
    let time = globals.camera.w;
    if shore > 14.0 + pixel {
        return 0.0;
    }
    let patches = value_noise(at * 0.23 + 200.0);
    let bubbles = mix(value_noise(at * 2.3 + 90.0) * 0.6 + value_noise(at * 6.1) * 0.4, 0.5,
        clamp(pixel * 2.0, 0.0, 1.0));

    // The edge of the water, washing in and out by a metre or so.
    let wash = sin(TAU * (fract(time * 72.0 / WAVE_PERIOD) + patches));
    let width = max(1.3 + 0.6 * wash, 1.5 * pixel);
    let film = 1.0 - smoothstep(0.0, width, shore);
    let edge = smoothstep(0.25, 0.75, film * 0.75 + bubbles * 0.5 * smoothstep(0.0, 0.3, film));

    // Lines of small breakers that roll towards the beach.
    let roll = fract(shore / 5.5 + time * 56.0 / WAVE_PERIOD + patches * 1.3);
    let line = smoothstep(0.60, 0.85, roll) * (1.0 - smoothstep(0.85, 1.0, roll));
    let near = 1.0 - smoothstep(3.0, 14.0, shore);
    let breakers = line * near * smoothstep(0.40, 0.75, bubbles) * (1.0 - clamp(pixel, 0.0, 1.0));

    return clamp(max(edge, breakers * 0.8), 0.0, 1.0);
}

const SHALLOW = vec3<f32>(0.045, 0.25, 0.25);
const DEEP = vec3<f32>(0.010, 0.075, 0.13);
const FOAM = vec3<f32>(0.72, 0.75, 0.76);
// Per metre of water that the view passes through.
const ABSORPTION = 0.50;

@fragment
fn fs_main(@builtin(position) pixel: vec4<f32>) -> @location(0) vec4<f32> {
    // Computed from the pixel, because interpolating over kilometres is off by centimetres.
    let screen = pixel.xy * vec2<f32>(globals.view_right.w, globals.view_up.w);
    let clip = vec2<f32>(screen.x * 2.0 - 1.0, 1.0 - screen.y * 2.0);
    let ray = globals.view_forward.xyz + globals.view_right.xyz * clip.x + globals.view_up.xyz * clip.y;
    let distance = clamp((globals.grid.z - globals.camera.y) / ray.y, 0.0, 2.0 * HALF_SIZE);
    let at = globals.camera.xz + ray.xz * distance;
    let world = vec3<f32>(at.x, globals.grid.z, at.y);
    let dx = dpdx(at);
    let dy = dpdy(at);

    let up = vec3<f32>(0.0, 1.0, 0.0);
    let view = -normalize(ray);
    let to_light = globals.to_light.xyz;
    let visible = light_visibility(world, up);
    let daylight = globals.light.rgb * (to_light.y * visible) + globals.sky_light.rgb;

    if is_underwater() {
        // From below: a bright ceiling.
        let color = with_fog(SHALLOW * daylight * 1.5, world);
        return vec4<f32>(dithered(color, pixel.xy), 1.0);
    }

    let ground = seabed(at);
    let depth = max(globals.grid.z - ground.height, 0.0);
    let water = waves(at, dx, dy);
    // Waves flatten out at the very edge of the water.
    let slope = water.slope * smoothstep(0.0, 1.0, depth);
    let normal = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));

    // Seen from low angles, only the sides of waves that face the camera are visible. That keeps
    // the distant sea darker than the sky.
    let facing = max(dot(normal, view), 0.0);
    let roughness = 0.0012 + water.roughness;
    let fresnel = 0.02 + 0.98 * pow(1.0 - min(sqrt(facing * facing + 2.5 * roughness), 1.0), 5.0);

    var mirrored = reflect(-view, normal);
    mirrored.y = abs(mirrored.y) + 4.0 * roughness;
    let reflection = sky_color(normalize(mirrored));

    // The sun or moon mirrored by the many small waves that happen to face the right way.
    let halfway = normalize(view + to_light);
    let needed = -halfway.xz / halfway.y - slope;
    let chance = exp(-dot(needed, needed) / (2.0 * roughness)) / (TAU * roughness);
    let glint_fresnel = 0.02 + 0.98 * pow(1.0 - max(dot(view, halfway), 0.0), 5.0);
    let h2 = halfway.y * halfway.y;
    let strength = visible * glint_fresnel * chance / (4.0 * h2 * h2 * max(facing, 0.08));
    // Levels off instead of clipping, which would wash its color out to white.
    let glint = globals.light.rgb * (0.9 * strength / (strength + 2.5));

    // Light refracts down, so even a grazing view passes through little more than the depth.
    let cos_below = sqrt(1.0 - (1.0 - view.y * view.y) * 0.565);
    let opacity = 1.0 - exp(-ABSORPTION * depth / cos_below);
    let body = mix(DEEP, SHALLOW, exp(-0.28 * depth)) * daylight;

    let area = abs(dx.x * dy.y - dx.y * dy.x);
    let white = foam(at, depth / clamp(ground.slope, 0.02, 1.0), sqrt(area));

    // Premultiplied: the seabed drawn before shows through where the water is shallow.
    let edge = smoothstep(0.0, 0.06, depth);
    var alpha = 1.0 - (1.0 - opacity) * (1.0 - fresnel * edge);
    var color = body * (opacity * (1.0 - fresnel)) + reflection * (fresnel * edge) + glint * edge;
    color = mix(color, FOAM * daylight, white);
    alpha = mix(alpha, 1.0, white);

    // Fog replaces the color of the water only; the seabed that shows through has its own.
    let fogged = with_fog(color / max(alpha, 0.001), world);
    return vec4<f32>(dithered(fogged, pixel.xy) * alpha, alpha);
}
