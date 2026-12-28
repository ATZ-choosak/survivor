// Trees, rocks and small plants. Must match `Vertex` in models.rs and `Sprout` in meadow.rs.
struct Vertex {
    @location(0) position: vec4<f32>, // w: metres that the wind moves it
    @location(1) normal: vec4<f32>,   // w: light that shines through
    @location(2) color: vec3<f32>,
    @location(3) place: vec4<f32>,    // w: scale
    @location(4) look: vec4<f32>,     // cosine and sine of the direction, tint, lean
}

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) leaf: f32,
}

@vertex
fn vs_main(in: Vertex) -> VertexOutput {
    let turn = in.look.xy;
    let turned = vec3<f32>(
        in.position.x * turn.x - in.position.z * turn.y,
        in.position.y,
        in.position.x * turn.y + in.position.z * turn.x,
    );
    var local = turned * in.place.w;
    // Small plants shrink away at the end of their reach. Trees are tall and stay.
    let distance = distance(in.place.xyz, globals.camera.xyz);
    if in.normal.w > 0.0 && abs(in.position.y) < 2.0 && in.position.w < 0.11 && globals.lamps_used.z > 0.0 {
        let reach = globals.lamps_used.z;
        local *= 1.0 - smoothstep(0.75 * reach, reach, distance) * f32(in.look.w == 0.0 && in.place.w < 1.7);
    }
    local.x += in.look.w * local.y;
    let time = globals.camera.w;
    let phase = in.place.x * 0.31 + in.place.z * 0.23 + in.position.y;
    let gust = sin(time * 1.5 + phase) + 0.5 * sin(time * 3.7 + phase * 2.3);
    local += vec3<f32>(gust, -0.15 * abs(gust), 0.6 * gust) * in.position.w * in.place.w * 0.7;

    var out: VertexOutput;
    out.world = in.place.xyz + local;
    out.clip = globals.clip_from_world * vec4<f32>(out.world, 1.0);
    let n = in.normal.xyz;
    out.normal = vec3<f32>(n.x * turn.x - n.z * turn.y, n.y, n.x * turn.y + n.z * turn.x);
    out.color = in.color * in.look.z;
    out.leaf = in.normal.w;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let flat_normal = normalize(in.normal);
    var normal = flat_normal;
    let dx = dpdx(in.world);
    let dy = dpdy(in.world);
    let to_light = globals.to_light.xyz;
    let angle = dot(normal, to_light);
    // Leaves are lit all around, and shine when the sun is behind them.
    let facing = max(mix(angle, 0.5 + 0.5 * angle, in.leaf * 0.7), 0.0);
    var direct = 0.0;
    if facing > 0.0 {
        direct = facing * light_visibility(in.world, normal);
    }
    let view = normalize(in.world - globals.camera.xyz);
    let through = in.leaf * pow(max(dot(view, to_light), 0.0), 4.0) * 1.3;
    var color = in.color;
    if in.leaf == 0.0 && globals.lamps_used.w > 0.0 {
        // Trunks are brown and rocks grey. Bark runs upwards, which is along x in its texture.
        let brown = in.color.r > in.color.b * 1.6;
        let size = select(2.6, 1.0, brown);
        let turn = f32(brown);
        let p = mix(in.world, in.world.yxz, turn) / size;
        let n = mix(flat_normal, flat_normal.yxz, turn);
        let px = mix(dx, dx.yxz, turn) / size;
        let py = mix(dy, dy.yxz, turn) / size;
        let look = detail(select(ROCK_LAYER, BARK_LAYER, brown), p, n, px, py, 1.1);
        let grain = noise3(in.world * vec3<f32>(5.0, 2.5, 5.0));
        color *= look.tint * (0.75 + 0.5 * grain);
        normal = mix(look.normal, look.normal.yxz, turn);
        // Moss where it stays damp.
        color = mix(color, vec3<f32>(0.07, 0.12, 0.03), 0.55 * smoothstep(0.45, 0.8, normal.y) * smoothstep(0.45, 0.7, noise3(in.world * 1.7)));
    }
    let light = globals.light.rgb * direct * (1.0 + through) + ambient(normal) + lamp_light(in.world, normal);
    return vec4<f32>(dithered(with_fog(color * light, in.world), in.clip.xy), 1.0);
}
