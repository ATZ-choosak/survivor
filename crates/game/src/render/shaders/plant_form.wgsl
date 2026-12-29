// Where the points of a plant end up. Prepended to plant.wgsl and plant_shadow.wgsl.
// Must match `Vertex` in flora.rs and `Sprout` in meadow.rs.
struct PlantVertex {
    @location(0) position: vec4<f32>, // w: metres that the wind moves it
    @location(1) normal: vec4<f32>,   // w: light that shines through
    @location(2) color: vec4<f32>,    // w: how much it shines
    @location(3) look: vec3<f32>,     // place in the picture and its layer, or a surface
    @location(4) place: vec4<f32>,    // w: scale
    @location(5) turn: vec4<f32>,     // cosine and sine of the direction, tint, lean
    @location(6) state: vec4<f32>,    // depth and side of the cut, fall, pixels left out
}

// Surfaces that are not pictures of leaves. Must match tools/blender/flora.py.
const PLAIN = -1.0;
const BARK = -2.0;
const ROCK = -3.0;
// Corals, whose color depends on where they stand.
const CORAL = -4.0;
const RINGS_LAYER = 5.0;
// Height at which trees are cut, in the units of their mesh.
const CUT = 0.8;

struct Form {
    // From the place of the plant.
    offset: vec3<f32>,
    normal: vec3<f32>,
    // Place and normal as it stood before it fell.
    rest: vec3<f32>,
    rest_normal: vec3<f32>,
    // 1 where an axe has opened the trunk.
    fresh: f32,
    // Above 0 for what is left out, because it stays behind as a stump.
    below: f32,
}

fn form(in: PlantVertex) -> Form {
    let c = in.turn.x;
    let s = in.turn.y;
    var p = in.position.xyz;
    p = vec3<f32>(p.x * c - p.z * s, p.y, p.x * s + p.z * c);
    var n = in.normal.xyz;
    n = vec3<f32>(n.x * c - n.z * s, n.y, n.x * s + n.z * c);
    var out = Form(p, n, p, n, 0.0, 0.0);
    let small = in.state.w >= 1.0;
    let angle = in.state.y * 6.2831853;
    // From the middle of the trunk to who cuts it.
    let toward = vec2<f32>(cos(angle), sin(angle));
    if in.state.x > 0.0 && in.look.z == BARK && in.look.x > 0.0 {
        // Flat below and slanted above, like the bite of an axe.
        let radius = in.look.x * 1.12;
        let height = p.y - CUT;
        let tall = select(0.13, 0.34, height > 0.0) * (0.45 + 0.55 * in.state.x);
        let depth = radius * (0.35 + 1.15 * in.state.x) * max(1.0 - abs(height) / tall, 0.0);
        let over = dot(p.xz, toward) - (radius - depth);
        if depth > 0.0 && over > 0.0 {
            p.x -= toward.x * over;
            p.z -= toward.y * over;
            out.fresh = clamp(over * 40.0, 0.0, 1.0);
        }
    }
    if in.look.z == RINGS_LAYER && in.normal.y < 0.0 {
        // The end of a trunk is inside it until it falls, and smaller by the notch.
        let over = dot(p.xz, toward) + 0.35 * in.state.x * 0.3;
        if in.state.z == 0.0 {
            p = vec3<f32>(0.0, CUT, 0.0);
        } else if over > 0.0 {
            p.x -= toward.x * over;
            p.z -= toward.y * over;
        }
    }
    p *= in.place.w;
    out.rest = p;
    if in.state.z > 0.0 {
        out.below = CUT - in.position.y;
        // Around the hinge, away from the cut.
        let turn = in.state.z * 3.14159265;
        let hinge = CUT * in.place.w;
        let away = -toward;
        let ahead = dot(p.xz, away);
        let up = p.y - hinge;
        let moved = ahead * cos(turn) + up * sin(turn) - ahead;
        p = vec3<f32>(p.x + away.x * moved, hinge + up * cos(turn) - ahead * sin(turn), p.z + away.y * moved);
        let n_ahead = dot(n.xz, away);
        let n_moved = n_ahead * cos(turn) + n.y * sin(turn) - n_ahead;
        n = vec3<f32>(n.x + away.x * n_moved, n.y * cos(turn) - n_ahead * sin(turn), n.z + away.y * n_moved);
    }
    // Swings to and fro after a blow.
    p.x += toward.x * in.turn.w * p.y;
    p.z += toward.y * in.turn.w * p.y;
    out.offset = p;
    out.normal = n;
    return out;
}

@group(1) @binding(0) var leaf_colors: texture_2d_array<f32>;
@group(1) @binding(1) var leaf_normals: texture_2d_array<f32>;
@group(1) @binding(2) var leaf_sampler: sampler;
