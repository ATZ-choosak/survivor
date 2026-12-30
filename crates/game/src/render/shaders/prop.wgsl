// Buildings, items and parts of the ship. Must match `Vertex` and `Placed` in props.rs.
struct Vertex {
    @location(0) position: vec4<f32>, // w: distance along a pennant
    @location(1) normal: vec4<f32>,
    @location(2) color: vec4<f32>,    // w: light given off, as a factor on the color
    @location(3) uv: vec2<f32>,
    @location(4) look: vec4<f32>,     // layer / 255, wear, a number of its own
    @location(5) at: vec4<f32>,       // w: light given off by all of it
    @location(6) turn: vec4<f32>,
    @location(7) tint: vec4<f32>,     // w: alpha
    @location(8) state: vec3<f32>,    // wear, seed, and how far a pennant is in its movement
    @location(9) cut: vec4<f32>,      // where a half-finished building ends
}

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) uv: vec2<f32>,
    // In the space of the model.
    @location(4) local: vec3<f32>,
    // Layer, wear, a number of its own.
    @location(5) @interpolate(flat) look: vec3<f32>,
    @location(6) @interpolate(flat) alpha: f32,
    // How far beyond the end of the finished part.
    @location(7) beyond: f32,
}

const NO_PICTURE = 255;

fn rotate(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

// Must match shaders/prop_shadow.wgsl.
fn flutter(along: f32, phase: f32) -> f32 {
    return 0.055 * (cos(phase - 5.3 * along) - cos(phase));
}

@vertex
fn vs_main(in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let local = in.position.xyz + vec3<f32>(0.0, 0.0, flutter(in.position.w, in.state.z));
    out.world = in.at.xyz + rotate(in.turn, local);
    out.clip = globals.clip_from_world * vec4<f32>(out.world, 1.0);
    out.normal = rotate(in.turn, in.normal.xyz);
    out.color = vec4<f32>(in.color.rgb * in.tint.rgb, in.color.a + in.at.w);
    let layer = round(in.look.x * 255.0);
    var wear = in.look.y;
    if i32(layer) == METAL_LAYER {
        wear = max(wear, in.state.x);
    }
    out.look = vec3<f32>(layer, wear, fract(in.look.z + in.state.y));
    if in.tint.a < 1.0 {
        // The preview of a building has one color.
        out.color = vec4<f32>(in.tint.rgb, in.at.w);
        out.look.x = f32(NO_PICTURE);
    }
    out.uv = in.uv;
    out.local = in.position.xyz;
    out.alpha = in.tint.a;
    // Whole boards and stones are ahead of others. Must match shaders/prop_shadow.wgsl.
    out.beyond = dot(in.cut.xyz, in.position.xyz) - in.cut.w + (in.look.z - 0.5) * 0.24 * length(in.cut.xyz);
    return out;
}

// The picture on the surface, bent as the UV map lies on it.
fn picture(layer: i32, in: VertexOutput, normal: vec3<f32>, right: vec3<f32>, down: vec3<f32>, dx: vec2<f32>, dy: vec2<f32>) -> Detail {
    let texel = textureSampleGrad(surface_colors, surface_sampler, in.uv, layer, dx, dy);
    let bend = textureSampleGrad(surface_normals, surface_sampler, in.uv, layer, dx, dy).rg * 2.0 - 1.0;
    // Which ways the picture runs in the world, from its changes between pixels.
    let a = cross(down, normal);
    let b = cross(normal, right);
    let side = sign(dot(right, a));
    let along = (a * dx.x + b * dy.x) * side;
    let across = (a * dx.y + b * dy.y) * side;
    let turned = along * (bend.x * inverseSqrt(max(dot(along, along), 1e-20)))
        + across * (bend.y * inverseSqrt(max(dot(across, across), 1e-20)));
    return Detail(texel.rgb * 2.0, texel.a, normalize(normal + turned));
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let right = dpdx(in.world);
    let down = dpdy(in.world);
    let dx = dpdx(in.uv);
    let dy = dpdy(in.uv);
    if (in.beyond > 0.0) == (in.alpha >= 1.0) {
        discard;
    }
    let flat_normal = normalize(in.normal);
    let layer = i32(in.look.x);
    var look = Surface(in.color.rgb, 0.7, 0.0, flat_normal);
    let distance = distance(in.world, globals.camera.xyz);
    if globals.lamps_used.w > 0.0 && distance < 60.0 {
        if layer == NO_PICTURE {
            look.rough = 0.6;
        } else {
            let texture = picture(layer, in, flat_normal, right, down, dx, dy);
            look = weathered(layer, in.color.rgb, texture, in.look.y, in.look.z, in.local + in.look.z * 13.7);
            look.color = mix(look.color, in.color.rgb, smoothstep(40.0, 60.0, distance));
        }
    }
    // The newest part still shines a little.
    let fresh = in.color.a + select(0.0, 1.6 * smoothstep(0.05, 0.0, abs(in.beyond)), in.alpha < 1.0);
    let color = lighting(in.world, look.normal, flat_normal, look.color, look.rough, look.metal) + look.color * fresh;
    // Premultiplied, which changes nothing for solid ones.
    return vec4<f32>(exposed(with_fog(color, in.world)) * in.alpha, in.alpha);
}
