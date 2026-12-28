struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
}

@vertex
fn vs_main(
    @location(0) grid_index: vec2<u32>,
    @location(1) height: f32,
    @location(2) normal_xz: vec2<f32>,
) -> VertexOutput {
    let xz = vec2<f32>(grid_index) * globals.grid.x - globals.grid.y;
    let world = vec3<f32>(xz.x, height, xz.y);
    // Terrain normals always point up, so y follows from x and z.
    let y = sqrt(max(1.0 - dot(normal_xz, normal_xz), 0.0));

    var out: VertexOutput;
    out.clip = globals.clip_from_world * vec4<f32>(world, 1.0);
    out.world = world;
    out.normal = vec3<f32>(normal_xz.x, y, normal_xz.y);
    return out;
}

const SAND = vec3<f32>(0.56, 0.44, 0.25);
const GRASS = vec3<f32>(0.09, 0.20, 0.045);
const ROCK = vec3<f32>(0.17, 0.155, 0.14);
const PEAK = vec3<f32>(0.62, 0.64, 0.67);

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let normal = normalize(in.normal);
    let height = in.world.y;

    // Sand reaches a little above high tide.
    var albedo = mix(SAND, GRASS, smoothstep(2.2, 3.6, height));
    albedo = mix(albedo, PEAK, smoothstep(82.0, 96.0, height));
    // Steep ground is bare rock at any height: from about 32 to 42 degrees.
    albedo = mix(ROCK, albedo, smoothstep(0.74, 0.85, normal.y));

    // Slopes that face away from the light need no shadow, and lookups there are unreliable.
    let facing = max(dot(normal, globals.to_light.xyz), 0.0);
    var direct = 0.0;
    if facing > 0.0 {
        direct = facing * light_visibility(in.world, normal);
    }
    let light = globals.light.rgb * direct + ambient(normal) + torch_light(in.world, normal);
    let color = albedo * light;
    return vec4<f32>(dithered(with_fog(color, in.world), in.clip.xy), 1.0);
}
