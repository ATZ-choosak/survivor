// A flat opaque sea. Temporary until M4.
struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
}

// The square follows the camera and ends where the fog is long complete.
const HALF_SIZE = 12000.0;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOutput {
    let corner = vec2<f32>(vec2<u32>(index & 1u, index >> 1u)) * 2.0 - 1.0;
    let xz = globals.camera.xz + corner * HALF_SIZE;

    var out: VertexOutput;
    out.world = vec3<f32>(xz.x, 0.0, xz.y);
    out.clip = globals.view_proj * vec4<f32>(out.world, 1.0);
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let color = lit(vec3<f32>(0.02, 0.12, 0.19), vec3<f32>(0.0, 1.0, 0.0));
    return vec4<f32>(with_fog(color, in.world), 1.0);
}
