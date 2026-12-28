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
    out.clip = globals.view_proj * vec4<f32>(world, 1.0);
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

    return vec4<f32>(with_fog(lit(albedo, normal), in.world), 1.0);
}
