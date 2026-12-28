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
    // Number of cascades in use, waves on the water, 1 for the full water, torches in use.
    quality: vec4<f32>,
    // World position in xyz, brightness in w.
    torches: array<vec4<f32>, 8>,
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

const TORCH_REACH = 11.0;
const TORCH_COLOR = vec3<f32>(1.0, 0.45, 0.14);

fn torch_light(world: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    var sum = 0.0;
    for (var i = 0; i < i32(globals.quality.w); i++) {
        let offset = globals.torches[i].xyz - world;
        let distance2 = dot(offset, offset);
        // Fades to nothing at its reach instead of ending there.
        let window = max(1.0 - distance2 / (TORCH_REACH * TORCH_REACH), 0.0);
        let facing = max(dot(normal, offset) / sqrt(distance2), 0.0) * 0.8 + 0.2;
        sum += globals.torches[i].w * facing * window * window * 3.0 / (distance2 + 1.5);
    }
    return TORCH_COLOR * sum;
}

fn hash(p: vec2<f32>) -> vec3<f32> {
    var v = fract(vec3<f32>(p.xyx) * vec3<f32>(0.1031, 0.1030, 0.0973));
    v += dot(v, v.yxz + 33.33);
    return fract((v.xxy + v.yzz) * v.zyx);
}

// Adds noise of one step of the 8-bit target, which turns bands in smooth gradients into grain
// too fine to see. The target encodes to sRGB, so a step is wider in bright linear colors.
fn dithered(color: vec3<f32>, pixel: vec2<f32>) -> vec3<f32> {
    let step = max(2.2 * pow(max(color, vec3<f32>(0.0)), vec3<f32>(0.55)), vec3<f32>(0.0774)) / 255.0;
    let noise = hash(pixel) + hash(pixel + 71.7) - 1.0;
    return color + noise * step;
}
