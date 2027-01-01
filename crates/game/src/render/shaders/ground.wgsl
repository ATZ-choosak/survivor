// What covers the ground where. Prepended to terrain.wgsl and turf.wgsl, so that the blades have
// the color of the ground that they stand on.
const GRASS = vec3<f32>(0.128, 0.148, 0.045);
const DRY_GRASS = vec3<f32>(0.240, 0.215, 0.088);
// Moss in the shade of the trees.
const DEEP_GRASS = vec3<f32>(0.056, 0.076, 0.020);
// The forest ends where it gets cold, and snow lies on the highest ground. Must match
// `TREE_LINE` and `SNOW_LINE` in the rules.
const TREE_LINE = 92.0;
const SNOW_LINE = 118.0;
const NO_RIVER = -1000.0;
// Fallen needles.
const SOIL = vec3<f32>(0.082, 0.056, 0.034);

struct Ground {
    // Shares of the ground: grown over, and too steep for anything but rock.
    green: f32,
    steep: f32,
    // Share of the green part where earth shows.
    bare: f32,
    // Share of the green part where moss grows between the trees.
    moss: f32,
    snow: f32,
    grass: vec3<f32>,
    // Noise that others build on.
    rough: f32,
    wide: f32,
}

fn ground_at(at: vec2<f32>, height: f32, up: f32) -> Ground {
    var out: Ground;
    out.rough = value_noise(at * 0.35);
    out.wide = value_noise(at * 0.045 + 40.0);
    // Sand reaches a little above high tide, further where it blew up the slope.
    out.green = smoothstep(2.3, 3.4, height + (out.rough - 0.5) * 1.5);
    let crumbs = value_noise(at * 1.3 + 3.0);
    out.steep = 1.0 - smoothstep(0.765, 0.815, up + (out.rough - 0.5) * 0.11 + (crumbs - 0.5) * 0.06);
    // Dark earth under the trees; the same waves as in `thicket` in meadow.rs.
    let thicket = sin(at.x * 0.023 + 1.3) * cos(at.y * 0.019 - 0.7) + 0.5 * sin(at.x * 0.05 + at.y * 0.04);
    let patches = value_noise(at * 0.16 + 7.0);
    let dry = 0.7 * smoothstep(0.50, 0.88, out.wide * 0.55 + patches * 0.45 - 0.18 * thicket);
    out.grass = mix(mix(GRASS, DRY_GRASS, dry), DEEP_GRASS, 0.75 * smoothstep(0.0, 1.0, thicket + patches * 0.5));
    out.moss = smoothstep(0.0, 1.0, thicket + patches * 0.5) * smoothstep(5.0, 10.0, height) * (1.0 - smoothstep(TREE_LINE - 22.0, TREE_LINE, height));
    // Beaten paths and hollows without grass.
    let open = value_noise(at * 0.22 + 91.0) * 0.7 + out.rough * 0.3;
    out.bare = smoothstep(0.50, 0.74, open + 0.17 * thicket);
    // Thin and brown between the last trees and the snow.
    let high = smoothstep(TREE_LINE - 22.0, SNOW_LINE - 8.0, height + (out.wide - 0.5) * 22.0);
    out.grass = mix(out.grass, vec3<f32>(0.175, 0.150, 0.085), high * 0.85);
    out.bare = max(out.bare, high * smoothstep(0.35, 0.7, open + 0.25 * high));
    // Lies first in hollows and where the ground is flat.
    out.snow = smoothstep(-6.0, 7.0, height - SNOW_LINE + (out.wide - 0.5) * 26.0 + (out.rough - 0.5) * 9.0 + (up - 0.86) * 60.0);
    return out;
}

// How deep the river is here; below 0 next to it.
fn river_depth(at: vec2<f32>) -> f32 {
    let last = vec2<i32>(textureDimensions(heights)) - 2;
    let p = (at + globals.grid.y) / globals.grid.x;
    let cell = clamp(vec2<i32>(floor(p)), vec2<i32>(0), last);
    let f = clamp(p - vec2<f32>(cell), vec2<f32>(0.0), vec2<f32>(1.0));
    let a = river_texel(cell);
    let b = river_texel(cell + vec2<i32>(1, 0));
    let c = river_texel(cell + vec2<i32>(0, 1));
    let d = river_texel(cell + vec2<i32>(1, 1));
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

fn river_texel(cell: vec2<i32>) -> f32 {
    let texel = textureLoad(heights, cell, 0).rg;
    return select(max(texel.g - texel.r, -0.8), -0.8, texel.g <= NO_RIVER);
}
