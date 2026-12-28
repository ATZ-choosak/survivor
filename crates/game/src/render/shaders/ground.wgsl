// What covers the ground where. Prepended to terrain.wgsl and turf.wgsl, so that the blades have
// the color of the ground that they stand on.
const GRASS = vec3<f32>(0.112, 0.205, 0.042);
const DRY_GRASS = vec3<f32>(0.235, 0.240, 0.078);
const DEEP_GRASS = vec3<f32>(0.060, 0.135, 0.034);
const SOIL = vec3<f32>(0.135, 0.098, 0.058);

struct Ground {
    // Shares of the ground: grown over, and too steep for anything but rock.
    green: f32,
    steep: f32,
    // Share of the green part where earth shows.
    bare: f32,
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
    let dry = smoothstep(0.42, 0.80, out.wide * 0.55 + patches * 0.45 - 0.18 * thicket);
    out.grass = mix(mix(GRASS, DRY_GRASS, dry), DEEP_GRASS, 0.75 * smoothstep(0.0, 1.0, thicket + patches * 0.5));
    // Beaten paths and hollows without grass.
    let open = value_noise(at * 0.22 + 91.0) * 0.7 + out.rough * 0.3;
    out.bare = smoothstep(0.50, 0.74, open + 0.14 * thicket);
    return out;
}
