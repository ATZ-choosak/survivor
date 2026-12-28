// Prepended to the world shaders. Must match `Globals` in render/mod.rs.
struct Globals {
    clip_from_world: mat4x4<f32>,
    // World position in xyz, seconds of animation in w. The seconds wrap at WAVE_PERIOD.
    camera: vec4<f32>,
    // The view direction of a pixel is forward + right * clip.x + up * clip.y.
    // w holds one over the width and the height of the target in pixels.
    view_right: vec4<f32>,
    view_up: vec4<f32>,
    view_forward: vec4<f32>,
    // Unit vectors. `to_light` points at the sun or the moon, whichever is up.
    to_sun: vec4<f32>,
    to_light: vec4<f32>,
    // Linear RGB from here on.
    light: vec4<f32>,
    sun_disc: vec4<f32>,
    zenith: vec4<f32>,
    horizon: vec4<f32>,
    glow: vec4<f32>,
    sky_light: vec4<f32>,
    ground_light: vec4<f32>,
    // x: metres between terrain samples, y: half the map size in metres, z: sea level.
    grid: vec4<f32>,
    shadow_from_world: array<mat4x4<f32>, 3>,
    // xyz: metres per texel of each cascade, w: distance at which shadows end.
    shadow_size: vec4<f32>,
    // Number of cascades in use, waves on the water, 1 for the full water, share of the sky
    // that clouds cover.
    quality: vec4<f32>,
    // Lamps and shades in use, reach of small plants in metres, 1 for detailed surfaces.
    lamps_used: vec4<f32>,
    // World position in xyz, brightness in w.
    lamps: array<vec4<f32>, 8>,
    // Linear RGB, and the distance that the light reaches.
    lamp_colors: array<vec4<f32>, 8>,
    // Creatures that stand in the light of the lamps: middle and radius.
    shades: array<vec4<f32>, 12>,
}

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var shadow_maps: texture_depth_2d_array;
@group(0) @binding(2) var shadow_sampler: sampler_comparison;
// Terrain heights, one texel per sample. Not filterable, so read with textureLoad.
@group(0) @binding(3) var heights: texture_2d<f32>;

// The fog is thin across the island and complete well before the edge of the water plane.
const FOG_DISTANCE = 2600.0;
const UNDERWATER_DISTANCE = 9.0;

// The sky without sun and moon, for a unit vector. Everything below the horizon looks like the
// horizon, so distant fog has exactly the color of the sky behind it.
fn sky_color(direction: vec3<f32>) -> vec3<f32> {
    let up = max(direction.y, 0.0);
    // Starts flat, because a kink in the gradient would draw a line along the horizon.
    let rise = up * up / (up + 0.05);
    let base = mix(globals.zenith.rgb, globals.horizon.rgb, exp(-5.0 * rise));
    let level = normalize(vec3<f32>(direction.x, up, direction.z));
    let towards_sun = max(dot(level, globals.to_sun.xyz), 0.0);
    let wide = towards_sun * towards_sun * towards_sun;
    let narrow = pow(towards_sun, 40.0);
    return base + globals.glow.rgb * ((0.35 * wide + 0.65 * narrow) * exp(-2.5 * rise));
}

fn ambient(normal: vec3<f32>) -> vec3<f32> {
    return mix(globals.ground_light.rgb, globals.sky_light.rgb, normal.y * 0.5 + 0.5);
}

fn is_underwater() -> bool {
    return globals.camera.y < globals.grid.z;
}

// What everything fades to while the camera is below the surface.
fn underwater_color() -> vec3<f32> {
    return vec3<f32>(0.02, 0.14, 0.20) * (globals.light.rgb * globals.to_light.y + globals.sky_light.rgb);
}

fn with_fog(color: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let offset = world - globals.camera.xyz;
    let distance = length(offset);
    if is_underwater() {
        return mix(underwater_color(), color, exp(-distance / UNDERWATER_DISTANCE));
    }
    let depth = distance / FOG_DISTANCE;
    return mix(sky_color(offset / distance), color, exp(-depth * depth));
}

fn cascade_light(cascade: i32, world: vec3<f32>) -> f32 {
    let at = globals.shadow_from_world[cascade] * vec4<f32>(world, 1.0);
    let uv = at.xy * vec2<f32>(0.5, -0.5) + 0.5;
    // Four bilinear taps cover 3x3 texels, which makes the edge two texels wide.
    let half_texel = 0.5 / f32(textureDimensions(shadow_maps).x);
    var sum = 0.0;
    sum += textureSampleCompareLevel(shadow_maps, shadow_sampler, uv + vec2<f32>(-half_texel, -half_texel), cascade, at.z);
    sum += textureSampleCompareLevel(shadow_maps, shadow_sampler, uv + vec2<f32>(half_texel, -half_texel), cascade, at.z);
    sum += textureSampleCompareLevel(shadow_maps, shadow_sampler, uv + vec2<f32>(-half_texel, half_texel), cascade, at.z);
    sum += textureSampleCompareLevel(shadow_maps, shadow_sampler, uv + vec2<f32>(half_texel, half_texel), cascade, at.z);
    return sum * 0.25;
}

// How much of the sun or moon reaches a surface: 0 in shadow, 1 in the open.
fn light_visibility(world: vec3<f32>, normal: vec3<f32>) -> f32 {
    let cascades = i32(globals.quality.x);
    if cascades == 0 {
        return 1.0;
    }
    let end = globals.shadow_size.w;
    let fade = smoothstep(0.8 * end, end, distance(world, globals.camera.xyz));
    if fade >= 1.0 {
        return 1.0;
    }
    for (var i = 0; i < cascades; i++) {
        // Moving the point off its surface keeps the surface from shadowing itself. The error to
        // hide is about one texel, whatever the angle of the light.
        let receiver = world + normal * (1.5 * globals.shadow_size[i]);
        let at = globals.shadow_from_world[i] * vec4<f32>(receiver, 1.0);
        let edge = max(abs(at.x), abs(at.y));
        // Below 0 the point is under the volume of this map, for example far down a mountain.
        if edge < 0.98 && at.z > 0.0 {
            var visible = cascade_light(i, receiver);
            // Cross-fade so that the change in sharpness is not a line on the ground.
            let next = smoothstep(0.85, 0.98, edge);
            if next > 0.0 && i + 1 < cascades {
                let wider = world + normal * (1.5 * globals.shadow_size[i + 1]);
                visible = mix(visible, cascade_light(i + 1, wider), next);
            }
            return mix(visible, 1.0, fade);
        }
    }
    return 1.0;
}

// Share of the light that gets from a lamp past the creatures around it.
fn lamp_visibility(world: vec3<f32>, to_lamp: vec3<f32>) -> f32 {
    // Creatures are twice as tall as they are wide, which this makes round.
    let squeeze = vec3<f32>(1.0, 0.5, 1.0);
    let ray = to_lamp * squeeze;
    let length2 = dot(ray, ray);
    var visible = 1.0;
    for (var i = 0; i < i32(globals.lamps_used.y); i++) {
        let shade = globals.shades[i];
        let offset = (shade.xyz - world) * squeeze;
        // Nobody stands in their own light.
        if dot(offset, offset) < shade.w * shade.w * 2.2 {
            continue;
        }
        let along = dot(offset, ray) / length2;
        if along > 0.0 && along < 0.97 {
            let miss = distance(offset, ray * along);
            // Softer the further the shadow falls.
            visible *= smoothstep(shade.w * 0.55, shade.w * (1.0 + 0.5 * along), miss);
        }
    }
    return visible;
}

fn lamp_light(world: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    for (var i = 0; i < i32(globals.lamps_used.x); i++) {
        let offset = globals.lamps[i].xyz - world;
        let distance2 = dot(offset, offset);
        let reach = globals.lamp_colors[i].w;
        // Fades to nothing at its reach instead of ending there.
        let window = max(1.0 - distance2 / (reach * reach), 0.0);
        if window <= 0.0 {
            continue;
        }
        let facing = max(dot(normal, offset) / sqrt(distance2 + 0.01), 0.0) * 0.85 + 0.15;
        let strength = globals.lamps[i].w * facing * window * window * 3.6 / (distance2 * 0.55 + 1.5);
        sum += globals.lamp_colors[i].rgb * (strength * lamp_visibility(world, offset));
    }
    return sum;
}

// Whole numbers, because neighbours must get exactly the same value for the corner they share.
// With floats the compiler may round `(cell + 1) * k` differently, which leaves seams.
fn scramble(seed: u32) -> u32 {
    let v = seed * 747796405u + 2891336453u;
    let w = ((v >> ((v >> 28u) + 4u)) ^ v) * 277803737u;
    return (w >> 22u) ^ w;
}

fn hash(p: vec2<f32>) -> vec3<f32> {
    let cell = vec2<u32>(vec2<i32>(floor(p)));
    let bits = scramble((cell.x * 73856093u) ^ (cell.y * 19349663u));
    return vec3<f32>(vec3<u32>(bits, bits >> 10u, bits >> 20u) & vec3<u32>(1023u)) / 1023.0;
}

fn value_noise(p: vec2<f32>) -> f32 {
    let cell = floor(p);
    let f = p - cell;
    let s = f * f * (3.0 - 2.0 * f);
    let low = mix(hash(cell).x, hash(cell + vec2<f32>(1.0, 0.0)).x, s.x);
    let high = mix(hash(cell + vec2<f32>(0.0, 1.0)).x, hash(cell + 1.0).x, s.x);
    return mix(low, high, s.y);
}

fn hash3(p: vec3<f32>) -> f32 {
    let cell = vec3<u32>(vec3<i32>(floor(p)));
    let bits = scramble((cell.x * 73856093u) ^ (cell.y * 19349663u) ^ (cell.z * 83492791u));
    return f32(bits >> 8u) / 16777215.0;
}

fn noise3(p: vec3<f32>) -> f32 {
    let cell = floor(p);
    let f = p - cell;
    let s = f * f * (3.0 - 2.0 * f);
    let e = vec2<f32>(0.0, 1.0);
    let near = mix(
        mix(hash3(cell), hash3(cell + e.yxx), s.x),
        mix(hash3(cell + e.xyx), hash3(cell + e.yyx), s.x), s.y);
    let far = mix(
        mix(hash3(cell + e.xxy), hash3(cell + e.yxy), s.x),
        mix(hash3(cell + e.xyy), hash3(cell + e.yyy), s.x), s.y);
    return mix(near, far, s.z);
}

// Adds noise of one step of the 8-bit target, which turns bands in smooth gradients into grain
// too fine to see. The target encodes to sRGB, so a step is wider in bright linear colors.
fn dithered(color: vec3<f32>, pixel: vec2<f32>) -> vec3<f32> {
    let step = max(2.2 * pow(max(color, vec3<f32>(0.0)), vec3<f32>(0.55)), vec3<f32>(0.0774)) / 255.0;
    let noise = hash(pixel) + hash(pixel + 71.7) - 1.0;
    return color + noise * step;
}
