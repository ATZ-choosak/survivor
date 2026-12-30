// Rings that spread on the water around whoever moves in it. Goes before the shaders of the sea
// and the rivers.

// How fast a ring spreads, in metres per second.
const RING_SPEED = 1.15;

struct Rings {
    slope: vec2<f32>,
    // White water where they are steepest.
    foam: f32,
}

fn rings(at: vec2<f32>, away: f32) -> Rings {
    var out = Rings(vec2<f32>(0.0), 0.0);
    // Too fine to be seen from further away.
    if away > 26.0 {
        return out;
    }
    for (var i = 0; i < 12; i++) {
        let ring = globals.ripples[i];
        if ring.w <= 0.0 {
            continue;
        }
        let offset = at - ring.xy;
        let radius = length(offset);
        let front = 0.15 + RING_SPEED * ring.z;
        let behind = radius - front;
        let width = 0.13 + 0.13 * ring.z;
        if abs(behind) > 3.0 * width {
            continue;
        }
        let packet = exp(-behind * behind / (width * width));
        // Lower the larger it gets.
        let height = ring.w * packet * exp(-0.8 * ring.z) / (0.6 + 0.5 * front);
        let steep = cos(behind * 24.0) * height;
        out.slope += offset / max(radius, 0.05) * steep;
        out.foam += height * smoothstep(0.35, 1.0, ring.w) * smoothstep(1.1, 0.1, ring.z);
    }
    let faded = 1.0 - smoothstep(16.0, 26.0, away);
    out.slope *= 2.2 * faded;
    out.foam = clamp(out.foam * faded, 0.0, 1.0);
    return out;
}

// What a ring does to somebody who looks down on it: one side mirrors more of the sky, x, and the
// other hides more of the ground, y.
fn lens(slope: vec2<f32>, view: vec3<f32>) -> vec2<f32> {
    let side = dot(slope, normalize(globals.to_light.xz + vec2<f32>(1e-3, 0.0)) * 0.7 + view.xz);
    return clamp(vec2<f32>(side, -side) * 1.3, vec2<f32>(0.0), vec2<f32>(0.40));
}
