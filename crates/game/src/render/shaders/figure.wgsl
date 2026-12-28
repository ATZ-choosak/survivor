// Creatures and hands that bend. Must match `Vertex`, `Bone` and `Instance` in figures.rs.
struct Bone {
    turn: vec4<f32>,
    // Scale in w.
    shift: vec4<f32>,
}

@group(1) @binding(0) var<storage, read> bones: array<Bone>;
@group(1) @binding(1) var skin_colors: texture_2d_array<f32>;
@group(1) @binding(2) var skin_normals: texture_2d_array<f32>;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) joints: vec4<u32>,
    @location(5) weights: vec4<f32>,
    @location(6) first_bone_and_skin: vec2<u32>,
    @location(7) fade: vec2<f32>,
    @location(8) glow: vec4<f32>,
}

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) @interpolate(flat) skin: u32,
    // Share of the pixels left out in w.
    @location(5) @interpolate(flat) glow: vec4<f32>,
    // How worn it is, and 1 for a tool.
    @location(6) @interpolate(flat) tool: vec2<f32>,
}

fn rotate(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

@vertex
fn vs_main(in: Vertex) -> VertexOutput {
    var world = vec3<f32>(0.0);
    var normal = vec3<f32>(0.0);
    var tangent = vec3<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        let weight = in.weights[i];
        if weight > 0.0 {
            let bone = bones[in.first_bone_and_skin.x + in.joints[i]];
            world += weight * (rotate(bone.turn, in.position * bone.shift.w) + bone.shift.xyz);
            normal += weight * rotate(bone.turn, in.normal.xyz);
            tangent += weight * rotate(bone.turn, in.tangent.xyz);
        }
    }
    var out: VertexOutput;
    out.clip = globals.clip_from_world * vec4<f32>(world, 1.0);
    out.world = world;
    out.normal = normal;
    out.tangent = vec4<f32>(tangent, in.tangent.w);
    out.uv = in.uv;
    out.skin = in.first_bone_and_skin.y;
    out.glow = vec4<f32>(in.glow.rgb, in.fade.x);
    out.tool = vec2<f32>(in.fade.y, in.glow.w);
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let texel = textureSample(skin_colors, surface_sampler, in.uv, in.skin);
    let bend = textureSample(skin_normals, surface_sampler, in.uv, in.skin).rg * 2.0 - 1.0;
    if in.glow.a > 0.0 && hash(in.clip.xy).x < in.glow.a {
        discard;
    }
    let flat_normal = normalize(in.normal);
    let along = normalize(in.tangent.xyz - flat_normal * dot(flat_normal, in.tangent.xyz) + vec3<f32>(1e-5));
    let across = cross(flat_normal, along) * sign(in.tangent.w);
    let up = sqrt(max(1.0 - dot(bend, bend), 0.05));
    let normal = normalize(along * bend.x + across * bend.y + flat_normal * up);
    var base = texel.rgb;
    var rough = texel.a;
    var metal = 0.0;
    if in.tool.y > 0.0 {
        metal = 1.0 - smoothstep(0.40, 0.52, rough);
        // Used up from the edges inwards: scratched, dirty and in the end rusty.
        let grime = noise3(vec3<f32>(in.uv * 90.0, 3.0)) * 0.6 + noise3(vec3<f32>(in.uv * 260.0, 9.0)) * 0.4;
        let worn = smoothstep(1.0 - 0.75 * in.tool.x, 1.15 - 0.65 * in.tool.x, grime + 0.15);
        let dirt = mix(base * 0.45, vec3<f32>(0.20, 0.075, 0.028), metal);
        base = mix(base, dirt, worn);
        rough = mix(rough, 0.9, worn);
        metal *= 0.85 * (1.0 - worn);
    }
    var color = lighting(in.world, normal, flat_normal, base, rough, metal);
    color += texel.rgb * in.glow.rgb;
    // So little roughness stands for light given off, as by eyes.
    let bright = (1.0 - smoothstep(0.03, 0.12, texel.a)) * (1.0 - in.tool.y);
    color += texel.rgb * (bright * 5.0);
    return vec4<f32>(dithered(with_fog(color, in.world), in.clip.xy), 1.0);
}
