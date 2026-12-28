// Floors, walls and ceilings of the closed places. Must match `Vertex` in models.rs, whose first
// spare number holds the layer of the texture here, and the other one the metres it covers.
struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) @interpolate(flat) look: vec2<f32>,
}

@vertex
fn vs_main(
    @location(0) position: vec4<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) color: vec3<f32>,
) -> VertexOutput {
    var out: VertexOutput;
    out.clip = globals.clip_from_world * vec4<f32>(position.xyz, 1.0);
    out.world = position.xyz;
    out.normal = normal.xyz;
    out.color = color;
    out.look = vec2<f32>(position.w, normal.w);
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let flat_normal = normalize(in.normal);
    let p = in.world / in.look.y;
    let layer = i32(in.look.x);
    var q = p;
    var seam = 0.0;
    var board = 0.5;
    if layer == PLANK_LAYER {
        // Boards of their own, laid along the grain, with gaps in between.
        let axis = abs(flat_normal);
        var across = in.world.y;
        var along = in.world.z;
        if axis.y > axis.x && axis.y > axis.z {
            across = in.world.z;
            along = in.world.x;
        } else if axis.z > axis.x {
            along = in.world.x;
        }
        let row = floor(across / 0.27);
        let shift = hash(vec2<f32>(row, 7.0)).x * 3.0;
        let piece = floor((along + shift) / 2.6);
        let own = hash(vec2<f32>(row, piece));
        board = own.x;
        q += vec3<f32>(own.x, own.y, own.x + own.y) * 7.0;
        let edge = (0.5 - abs(fract(across / 0.27) - 0.5)) * 0.27;
        let end = (0.5 - abs(fract((along + shift) / 2.6) - 0.5)) * 2.6;
        let soft = 0.004 + length(fwidth(in.world));
        seam = (1.0 - smoothstep(0.003, 0.006 + soft, min(edge, end))) * 0.92;
    }
    let look = detail(layer, q, flat_normal, dpdx(p), dpdy(p), 1.0);
    // Damp runs down in streaks, and everything that the water reaches is wet.
    let streaks = noise3(in.world * vec3<f32>(1.7, 0.35, 1.7)) * 0.7 + noise3(in.world * 6.0) * 0.3;
    let wet = max(smoothstep(0.50, 0.72, streaks), 1.0 - smoothstep(0.1, 0.9, in.world.y - globals.grid.z));
    let grime = 0.72 + 0.56 * noise3(in.world * 0.8);
    let base = in.color * look.tint * grime * mix(1.0, 0.55, wet) * (0.72 + 0.56 * board) * (1.0 - seam);
    let color = lighting(in.world, look.normal, flat_normal, base, mix(look.rough, 0.38, wet), 0.0);
    return vec4<f32>(dithered(with_fog(color, in.world), in.clip.xy), 1.0);
}
