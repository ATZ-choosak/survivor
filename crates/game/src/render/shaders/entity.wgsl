// Boxes with one flat color each. Must match `Block` in shapes.rs.
struct Block {
    @location(0) center: vec4<f32>,    // w: light given off, as a factor on the color
    @location(1) half_size: vec4<f32>, // w: alpha
    @location(2) rotation: vec4<f32>,
    @location(3) color: vec4<f32>,
}

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) @interpolate(flat) normal: vec3<f32>,
    @location(2) @interpolate(flat) color: vec4<f32>,
    @location(3) @interpolate(flat) glow: f32,
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32, block: Block) -> VertexOutput {
    let corner = cube_corner(index);
    var out: VertexOutput;
    out.world = block.center.xyz + rotate(block.rotation, corner * block.half_size.xyz);
    out.clip = globals.clip_from_world * vec4<f32>(out.world, 1.0);
    out.normal = rotate(block.rotation, cube_normal(index));
    out.color = vec4<f32>(block.color.rgb, block.half_size.w);
    out.glow = block.center.w;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let facing = max(dot(in.normal, globals.to_light.xyz), 0.0);
    var direct = 0.0;
    if facing > 0.0 {
        direct = facing * light_visibility(in.world, in.normal);
    }
    let light = globals.light.rgb * direct + ambient(in.normal) + torch_light(in.world, in.normal);
    let color = in.color.rgb * (light + in.glow);
    // Premultiplied, which changes nothing for solid blocks.
    return vec4<f32>(dithered(with_fog(color, in.world), in.clip.xy) * in.color.a, in.color.a);
}
