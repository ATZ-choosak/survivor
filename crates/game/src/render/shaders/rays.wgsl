// How far the light in the mist is followed, in metres along the view.
const LIT_MIST = 60.0;
const LIT_STEPS = 9;
// Must match `NEAR` in camera.rs.
const NEAR = 0.1;

// Whether sun or moon reach a place in the air, by the two finest maps.
fn is_lit(world: vec3<f32>) -> f32 {
    for (var i = 0; i < 2; i++) {
        let at = globals.shadow_from_world[i] * vec4<f32>(world, 1.0);
        if max(abs(at.x), abs(at.y)) < 0.98 && at.z > 0.0 {
            return textureSampleCompareLevel(shadow_maps, shadow_sampler, at.xy * vec2<f32>(0.5, -0.5) + 0.5, i, at.z);
        }
    }
    return 1.0;
}

// Light that the mist in front of a pixel catches between the trees.
fn lit_mist(in: VertexOutput) -> f32 {
    if globals.mist.y < 0.02 || globals.quality.x < 2.0 || globals.light.g <= 0.0 || is_underwater() {
        return 0.0;
    }
    let size = vec2<f32>(textureDimensions(depths));
    let depth = textureLoad(depths, vec2<i32>(in.uv * size), 0);
    let end = min(NEAR / max(depth, 1e-6), LIT_MIST);
    let clip = vec2<f32>(in.uv.x * 2.0 - 1.0, 1.0 - in.uv.y * 2.0);
    let ray = globals.view_forward.xyz + globals.view_right.xyz * clip.x + globals.view_up.xyz * clip.y;
    // Every pixel of a square of 4x4 starts elsewhere; post.wgsl takes their mean.
    let p = vec2<u32>(in.clip.xy) & vec2<u32>(3u);
    let a = p.x ^ p.y;
    let order = ((a & 1u) << 3u) | ((p.y & 1u) << 2u) | (a & 2u) | ((p.y & 2u) >> 1u);
    let start = (f32(order) + 0.5) / 16.0;
    var sum = 0.0;
    for (var i = 0; i < LIT_STEPS; i++) {
        // Finer near the camera.
        let t = (f32(i) + start) / f32(LIT_STEPS);
        let far = end * t * t;
        sum += is_lit(globals.camera.xyz + ray * far) * t * exp(-0.02 * far);
    }
    return sum * 2.0 * end / f32(LIT_STEPS) * length(ray) * globals.mist.x * globals.mist.y;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(lens_shafts(in), lit_mist(in), 0.0, 1.0);
}

// Shafts of light between leaves and clouds: how much open sky lies between a pixel and the sun.
fn lens_shafts(in: VertexOutput) -> f32 {
    let steps = 36;
    let way = in.light_at - in.uv;
    let shape = vec2<f32>(globals.view_up.w / globals.view_right.w, 1.0);
    let far = length(way * shape);
    let near = 1.0 - smoothstep(0.15, 1.25, far);
    if in.light_at.x < -8.0 || near <= 0.0 {
        return 0.0;
    }
    let start = hash(in.clip.xy).x;
    var open = 0.0;
    var total = 0.0;
    for (var i = 0; i < steps; i++) {
        let share = (f32(i) + start) / f32(steps);
        let at = in.uv + way * min(share * min(0.75 / max(far, 0.001), 1.0), 1.0);
        let weight = 1.0 - 0.6 * share;
        total += weight;
        if all(at >= vec2<f32>(0.0)) && all(at <= vec2<f32>(1.0)) && is_sky(at) {
            open += weight;
        }
    }
    return open / total * near * near;
}
