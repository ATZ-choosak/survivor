// Shafts of light between leaves and clouds: how much open sky lies between a pixel and the sun.
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let steps = 36;
    let way = in.light_at - in.uv;
    let shape = vec2<f32>(globals.view_up.w / globals.view_right.w, 1.0);
    let far = length(way * shape);
    let near = 1.0 - smoothstep(0.15, 1.25, far);
    if in.light_at.x < -8.0 || near <= 0.0 {
        return vec4<f32>(0.0);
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
    return vec4<f32>(vec3<f32>(open / total * near * near), 1.0);
}
