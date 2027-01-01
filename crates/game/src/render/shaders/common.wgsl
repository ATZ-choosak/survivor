// Prepended to the world shaders. Must match `Globals` in render/mod.rs.
struct Globals {
    clip_from_world: mat4x4<f32>,
    // World position in xyz, seconds of animation in w. The seconds wrap at WAVE_PERIOD.
    camera: vec4<f32>,
    // The view direction of a pixel is forward + right * clip.x + up * clip.y.
    // w holds one over the width and the height of the target in pixels.
    view_right: vec4<f32>,
    view_up: vec4<f32>,
    // w: how far from the camera single blades of grass stand, or 0 without them.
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
    // w: how far trees are drawn.
    sky_light: vec4<f32>,
    ground_light: vec4<f32>,
    // How thick the mist is per metre where it is thickest, and how much forest is around the
    // camera, from 0 to 1.
    mist: vec4<f32>,
    // x: metres between terrain samples, y: half the map size in metres, z: sea level,
    // w: metres at which fog hides everything but a third.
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
    // Rings on the water: middle, seconds since it began, and strength.
    ripples: array<vec4<f32>, 12>,
}

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var shadow_maps: texture_depth_2d_array;
@group(0) @binding(2) var shadow_sampler: sampler_comparison;
// Heights of the ground and of the rivers, one texel per sample. Not filterable, so read with textureLoad.
@group(0) @binding(3) var heights: texture_2d<f32>;
// Surfaces made by tools/blender/materials.py, one per layer. Neutral colors with roughness in
// alpha, and the first two parts of the normal.
@group(0) @binding(4) var surface_colors: texture_2d_array<f32>;
@group(0) @binding(5) var surface_normals: texture_2d_array<f32>;
@group(0) @binding(6) var surface_sampler: sampler;

// The layers. Must match `Texture` in shapes.rs.
const SAND_LAYER = 0;
const GRASS_LAYER = 1;
const SOIL_LAYER = 2;
const ROCK_LAYER = 3;
const PLANK_LAYER = 4;
const BARK_LAYER = 5;
const METAL_LAYER = 6;
const CLOTH_LAYER = 7;
const MASONRY_LAYER = 8;
const HIDE_LAYER = 9;
const CHIPPED_LAYER = 10;
const ROPE_LAYER = 11;
const MOSS_LAYER = 12;
const SNOW_LAYER = 13;
const THATCH_LAYER = 14;

// How fast water takes the colors out of what is seen through it, per metre.
const THROUGH_WATER = vec3<f32>(0.115, 0.034, 0.030);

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
fn underwater_color(direction: vec3<f32>) -> vec3<f32> {
    let depth = max(globals.grid.z - globals.camera.y, 0.0);
    let light = globals.light.rgb * globals.to_light.y + globals.sky_light.rgb;
    // Brighter above and towards the sun, dark in the deep.
    let up = 0.5 + 0.5 * direction.y;
    let sunny = pow(max(dot(direction, globals.to_light.xyz), 0.0), 6.0);
    let color = mix(vec3<f32>(0.008, 0.095, 0.150), vec3<f32>(0.035, 0.330, 0.400), up * up);
    return (color + vec3<f32>(0.03, 0.12, 0.12) * sunny) * light * exp(-0.045 * depth);
}

// The net of light that waves throw on the sea floor, around 1.
fn caustics(at: vec2<f32>) -> f32 {
    let time = globals.camera.w * 0.9 + 23.0;
    let p = (at * 1.15) % 6.2831853 - 250.0;
    var i = p;
    var sum = 1.0;
    for (var n = 0; n < 3; n++) {
        let t = time * (1.0 - 3.5 / f32(n + 1));
        i = p + vec2<f32>(cos(t - i.x) + sin(t + i.y), sin(t - i.y) + cos(t + i.x));
        sum += 1.0 / length(p / (vec2<f32>(sin(i.x + t), cos(i.y + t)) / 0.005));
    }
    return pow(abs(1.17 - pow(sum / 3.0, 1.4)), 8.0);
}

// Share of the light of sun or moon that is left below the surface of the sea.
fn sunken_light(world: vec3<f32>) -> f32 {
    let depth = globals.grid.z - world.y;
    if depth < 0.03 || globals.light.g <= 0.0 {
        return 1.0;
    }
    let left = exp(-0.030 * depth);
    let shown = (1.0 - smoothstep(25.0, 60.0, distance(world, globals.camera.xyz)))
        * smoothstep(0.03, 0.9, depth) * exp(-0.045 * depth) * globals.quality.z;
    if shown < 0.02 {
        return left;
    }
    // Along the light, so that the net bends over whatever lies there.
    let at = world.xz + globals.to_light.xz * (depth / max(globals.to_light.y, 0.3));
    return left * mix(1.0, 0.55 + 4.6 * min(caustics(at), 0.9), shown);
}

// How much of its thickness the mist has at a height. It hangs in the forest, and neither over the
// beach nor over the peaks.
fn mist_at(height: f32) -> f32 {
    return smoothstep(1.0, 14.0, height) * (1.0 - smoothstep(60.0, 112.0, height));
}

// Share of the light that gets through the mist between the camera and a place.
fn through_mist(world: vec3<f32>, distance: f32) -> f32 {
    let eye = globals.camera.y;
    let thick = (mist_at(eye) + mist_at((eye + world.y) * 0.5) + mist_at(world.y)) / 3.0;
    // Thinner towards the tree tops, and hardly any right in front of the eyes.
    let low = 0.45 + 0.55 * exp(-max(world.y - eye - 3.0, 0.0) * 0.045);
    return exp(-globals.mist.x * thick * low * distance * distance / (distance + 22.0));
}

fn with_fog(color: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let offset = world - globals.camera.xyz;
    let distance = length(offset);
    if is_underwater() {
        let left = exp(-distance * THROUGH_WATER);
        return color * left + underwater_color(offset / distance) * (1.0 - exp(-0.042 * distance));
    }
    let depth = distance / globals.grid.w;
    // What lies below the surface loses its red first. Light bends down on its way in, so even a
    // grazing view passes through little more than the depth.
    let sunk = max(globals.grid.z - world.y, 0.0);
    let steep = offset.y / distance;
    let way = min(sunk / sqrt(1.0 - (1.0 - steep * steep) * 0.565), distance);
    return mix(sky_color(offset / distance), color * exp(-way * 1.3 * THROUGH_WATER), exp(-depth * depth) * through_mist(world, distance));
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
    return open_sky(world, normal) * sunken_light(world);
}

fn open_sky(world: vec3<f32>, normal: vec3<f32>) -> f32 {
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
    return lamp_light_and_shine(world, normal, normal, 1.0).light;
}

struct LampLight {
    light: vec3<f32>,
    shine: vec3<f32>,
}

// How strongly a surface mirrors a light, compared with how strongly a white one scatters it.
fn shininess(normal: vec3<f32>, view: vec3<f32>, to_light: vec3<f32>, rough: f32) -> f32 {
    let halfway = normalize(view + to_light);
    let sharp = max(dot(normal, halfway), 0.0);
    let grazing = max(dot(to_light, halfway), 0.0);
    let a = max(rough * rough, 0.02);
    let spread = sharp * sharp * (a * a - 1.0) + 1.0001;
    return a * a / (spread * spread * max(0.1, grazing * grazing) * (rough * 4.0 + 2.0));
}

fn lamp_light_and_shine(world: vec3<f32>, normal: vec3<f32>, view: vec3<f32>, rough: f32) -> LampLight {
    var sum = vec3<f32>(0.0);
    var shine = vec3<f32>(0.0);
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
        let light = globals.lamp_colors[i].rgb * (strength * lamp_visibility(world, offset));
        sum += light;
        if rough < 0.95 {
            shine += light * min(shininess(normal, view, normalize(offset), rough), 12.0);
        }
    }
    return LampLight(sum, shine);
}

// All light that a solid surface sends to the camera. `flat_normal` is the normal without the
// small bumps of the texture.
fn lighting(world: vec3<f32>, normal: vec3<f32>, flat_normal: vec3<f32>, base: vec3<f32>, rough: f32, metal: f32) -> vec3<f32> {
    let view = normalize(globals.camera.xyz - world);
    let to_light = globals.to_light.xyz;
    let facing = max(dot(normal, to_light), 0.0);
    var direct = vec3<f32>(0.0);
    var shine = 0.0;
    if facing > 0.0 && dot(flat_normal, to_light) > 0.0 && globals.light.g > 0.0 {
        direct = globals.light.rgb * (facing * light_visibility(world, flat_normal));
        shine = min(shininess(normal, view, to_light, rough), 12.0);
    }
    let lamps = lamp_light_and_shine(world, normal, view, rough);
    let mirrored = mix(vec3<f32>(0.04), base, metal);
    let scattered = base * (1.0 - metal * 0.85);
    let rim = pow(1.0 - max(dot(normal, view), 0.0), 5.0);
    let around = ambient(reflect(-view, normal)) * (mirrored + (1.0 - rough) * rim) * (1.0 - 0.55 * rough);
    return scattered * (direct + ambient(normal) + lamps.light)
        + mirrored * (direct * shine + lamps.shine) + around;
}

struct Detail {
    // Around 1.
    tint: vec3<f32>,
    rough: f32,
    normal: vec3<f32>,
}

// A repeating surface on something of any form. `p` is the place in units of the texture, whose
// grain runs along x; `normal` and the result are in the same space. Leaves out the sides that
// can hardly be seen. The changes of `p` from pixel to pixel choose the level of detail.
fn detail(layer: i32, p: vec3<f32>, normal: vec3<f32>, dx: vec3<f32>, dy: vec3<f32>, bumps: f32) -> Detail {
    var weights = abs(normal);
    weights = weights * weights * weights * weights;
    weights = max(weights / (weights.x + weights.y + weights.z) - 0.06, vec3<f32>(0.0));
    weights /= weights.x + weights.y + weights.z;
    var texel = vec4<f32>(0.0);
    var bend = vec3<f32>(0.0);
    if weights.x > 0.0 {
        texel += weights.x * textureSampleGrad(surface_colors, surface_sampler, p.zy, layer, dx.zy, dy.zy);
        let n = textureSampleGrad(surface_normals, surface_sampler, p.zy, layer, dx.zy, dy.zy).rg * 2.0 - 1.0;
        bend += weights.x * vec3<f32>(0.0, n.y, n.x);
    }
    if weights.y > 0.0 {
        texel += weights.y * textureSampleGrad(surface_colors, surface_sampler, p.xz, layer, dx.xz, dy.xz);
        let n = textureSampleGrad(surface_normals, surface_sampler, p.xz, layer, dx.xz, dy.xz).rg * 2.0 - 1.0;
        bend += weights.y * vec3<f32>(n.x, 0.0, n.y);
    }
    if weights.z > 0.0 {
        texel += weights.z * textureSampleGrad(surface_colors, surface_sampler, p.xy, layer, dx.xy, dy.xy);
        let n = textureSampleGrad(surface_normals, surface_sampler, p.xy, layer, dx.xy, dy.xy).rg * 2.0 - 1.0;
        bend += weights.z * vec3<f32>(n.x, n.y, 0.0);
    }
    return Detail(texel.rgb * 2.0, texel.a, normalize(normal + bend * bumps));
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
fn dithered(linear: vec3<f32>, pixel: vec2<f32>) -> vec3<f32> {
    // Very bright light rolls off softly instead of being cut, as on film.
    let over = max(linear - 0.62, vec3<f32>(0.0));
    let color = min(linear, vec3<f32>(0.62)) + 0.38 * (1.0 - exp(-over / 0.38));
    let step = max(2.2 * pow(max(color, vec3<f32>(0.0)), vec3<f32>(0.55)), vec3<f32>(0.0774)) / 255.0;
    let noise = hash(pixel) + hash(pixel + 71.7) - 1.0;
    return color + noise * step;
}

// What a pixel of the world sends out. Bright light is kept for post.wgsl.
fn exposed(color: vec3<f32>) -> vec3<f32> {
    return clamp(color, vec3<f32>(0.0), vec3<f32>(60.0));
}
