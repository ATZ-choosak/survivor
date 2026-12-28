// Simple shapes with procedural surfaces. Must match `Block` in shapes.rs and `Vertex` in
// models.rs.
struct Vertex {
    @location(0) position: vec4<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) shade: vec3<f32>,
    @location(3) center: vec4<f32>,    // w: light given off, as a factor on the color
    @location(4) half_size: vec4<f32>, // w: alpha
    @location(5) rotation: vec4<f32>,
    @location(6) color: vec4<f32>,     // w: shape * KINDS + material + wear / 2
}

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) @interpolate(flat) color: vec4<f32>,
    // On the surface in metres, with x along the grain; w is different for every block.
    @location(3) local: vec4<f32>,
    @location(4) shade: f32,
    // Material, wear and glow.
    @location(5) @interpolate(flat) look: vec3<f32>,
}

const KINDS = 32.0;
const WOOD = 1;
const STONE = 2;
const METAL = 3;
const CLOTH = 4;
const ROPE = 5;
const SKIN = 6;
const HIDE = 7;
const FLAME = 8;
const HALO = 9;

fn rotate(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

@vertex
fn vs_main(in: Vertex) -> VertexOutput {
    let kind = in.color.w % KINDS;
    let material = i32(floor(kind));
    let size = in.half_size.xyz;
    let at = in.position.xyz * size;

    var out: VertexOutput;
    if material == FLAME || material == HALO {
        // Faces the camera; a flame stays upright.
        let right = normalize(globals.view_right.xyz);
        var up = normalize(globals.view_up.xyz);
        var towards = vec3<f32>(0.0);
        if material == FLAME {
            up = normalize(up * 0.15 + vec3<f32>(0.0, 1.0, 0.0));
            towards = normalize(globals.camera.xyz - in.center.xyz) * 0.02;
        }
        out.world = in.center.xyz + right * at.x + up * at.y + towards;
        out.local = vec4<f32>(in.position.xy, 0.0, fract(in.center.x * 0.37 + in.center.z * 0.71));
    } else {
        out.world = in.center.xyz + rotate(in.rotation, at);
        // The grain runs along the longest side.
        var along = at;
        if size.y > size.x && size.y > size.z {
            along = at.yxz;
        } else if size.z >= size.x {
            along = at.zyx;
        }
        let own = fract(dot(in.center.xyz, vec3<f32>(3.17, 5.31, 7.73)));
        // Things in the hands move with the camera, so their place says nothing about them.
        let held = f32(distance(in.center.xyz, globals.camera.xyz) < 1.6);
        out.local = vec4<f32>(along, mix(own, fract(dot(size, vec3<f32>(31.0, 57.0, 91.0))), held));
    }
    out.clip = globals.clip_from_world * vec4<f32>(out.world, 1.0);
    out.normal = rotate(in.rotation, normalize(in.normal.xyz / max(size, vec3<f32>(1e-4))));
    out.color = vec4<f32>(in.color.rgb, in.half_size.w);
    out.shade = in.shade.r;
    out.look = vec3<f32>(f32(material), fract(kind) * 2.0, in.center.w);
    return out;
}

struct Surface {
    color: vec3<f32>,
    // Bends the normal, along the grain and across it.
    shine: f32,
}

fn surface(material: i32, base: vec3<f32>, local: vec4<f32>, wear: f32) -> Surface {
    let p = local.xyz + local.w * 13.7;
    switch material {
        case WOOD: {
            // Long fibres, a few knots, and a different shade for every piece.
            let fibre = noise3(p * vec3<f32>(2.2, 46.0, 46.0));
            let rings = noise3(p * vec3<f32>(0.9, 13.0, 13.0));
            let spots = noise3(p * vec3<f32>(4.0, 9.0, 9.0));
            var color = base * (0.55 + 0.45 * fibre + 0.40 * rings) * (0.82 + 0.36 * local.w);
            color = mix(color, base * 0.35, smoothstep(0.78, 0.92, spots) * 0.8);
            // Cracks.
            color *= 1.0 - 0.6 * smoothstep(0.80, 0.90, noise3(p * vec3<f32>(1.3, 30.0, 30.0) + 7.0));
            // Weathered or charred.
            let char = smoothstep(1.05 - wear, 1.25 - wear, noise3(p * 7.0) + 0.25);
            return Surface(mix(color, vec3<f32>(0.018, 0.015, 0.013), char * 0.9), 0.05);
        }
        case STONE: {
            let big = noise3(p * 6.0);
            let fine = noise3(p * 31.0);
            var color = base * (0.62 + 0.45 * big + 0.35 * fine);
            // Chips show the fresh stone inside.
            let chip = smoothstep(1.0 - 0.45 * wear, 1.03 - 0.45 * wear, noise3(p * 24.0 + 3.0) + 0.12);
            color = mix(color, base * 1.7, chip);
            return Surface(color, 0.06);
        }
        case METAL: {
            let brushed = noise3(p * vec3<f32>(9.0, 90.0, 90.0));
            var color = base * (0.80 + 0.35 * brushed);
            let rust = smoothstep(0.92 - 0.75 * wear, 1.10 - 0.70 * wear, noise3(p * 13.0) * 0.6 + noise3(p * 37.0) * 0.4 + 0.2);
            let red = mix(vec3<f32>(0.16, 0.055, 0.02), vec3<f32>(0.38, 0.15, 0.05), noise3(p * 50.0));
            color = mix(color, red, rust);
            return Surface(color, 0.9 * (1.0 - rust));
        }
        case CLOTH: {
            let weave = sin(p.x * 420.0) * sin((p.y + p.z) * 420.0);
            let stains = noise3(p * 3.0) * 0.6 + noise3(p * 11.0) * 0.4;
            var color = base * (0.72 + 0.45 * stains) * (1.0 + 0.10 * weave * fade_detail(400.0));
            color = mix(color, color * 0.3, wear * noise3(p * 19.0));
            return Surface(color, 0.02);
        }
        case ROPE: {
            // Twisted strands.
            let strand = 0.5 + 0.5 * sin(p.x * 260.0 + atan2(p.y, p.z) * 2.0 + (p.y + p.z) * 180.0);
            return Surface(base * (0.55 + 0.6 * mix(0.5, strand, fade_detail(260.0)) + 0.2 * noise3(p * 60.0)), 0.03);
        }
        case SKIN: {
            let blotch = noise3(p * 26.0);
            let pores = noise3(p * 330.0);
            var color = base * (0.86 + 0.16 * blotch + 0.14 * pores);
            // Redder where it is thin.
            color.r *= 1.0 + 0.10 * noise3(p * 14.0 + 5.0);
            return Surface(color, 0.18);
        }
        case HIDE: {
            let folds = abs(noise3(p * vec3<f32>(7.0, 12.0, 12.0)) - 0.5) * 2.0;
            let warts = smoothstep(0.62, 0.80, noise3(p * 27.0));
            return Surface(base * (0.45 + 0.75 * folds + 0.55 * warts), 0.35);
        }
        default: {
            return Surface(base, 0.04);
        }
    }
}

// Below 1 where details of this many waves per metre are smaller than a pixel.
var<private> pixel_size: f32;
fn fade_detail(frequency: f32) -> f32 {
    return clamp(1.6 - pixel_size * frequency * 0.7, 0.0, 1.0);
}

fn flame(at: vec2<f32>, seed: f32, tint: vec3<f32>) -> vec4<f32> {
    let time = globals.camera.w + seed * 40.0;
    let y = at.y * 0.5 + 0.5;
    // Turbulence rises and gets wider on its way.
    let rising = vec2<f32>(at.x * 1.6, y * 1.7 - time * 1.65);
    let big = value_noise(rising * 1.7 + seed * 31.0) - 0.5;
    let small = value_noise(rising * vec2<f32>(4.6, 3.6) + 11.0) - 0.5;
    let x = at.x + (big * 0.85 + small * 0.35) * y;
    // A drop shape: round below, licking tongues above.
    let width = 0.52 * pow(max(1.0 - y, 0.0), 0.62) * smoothstep(-0.02, 0.22, y) * 1.25;
    let ragged = width * (1.0 + small * 1.5 * y);
    let body = 1.0 - smoothstep(ragged * 0.25, max(ragged, 0.001), abs(x));
    let heat = body * (1.0 - smoothstep(0.45, 1.0, y + big * 0.5));
    let edge = tint * vec3<f32>(1.3, 0.75, 0.5);
    let hot = mix(tint * 1.6, vec3<f32>(1.0, 0.92, 0.62), 0.55);
    var color = mix(edge, tint * 2.2, smoothstep(0.05, 0.45, heat));
    color = mix(color, hot * 2.4, smoothstep(0.45, 0.95, heat));
    // Blue at the very bottom, where it burns cleanly.
    color = mix(color, vec3<f32>(0.10, 0.18, 0.9), 0.5 * (1.0 - smoothstep(0.06, 0.2, y)) * smoothstep(0.1, 0.5, body));
    let strength = smoothstep(0.02, 0.35, heat);
    return vec4<f32>(color * strength, strength * 0.55);
}

@fragment
fn fs_main(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    pixel_size = length(fwidth(in.world));
    let material = i32(in.look.x);
    if material == FLAME {
        let fire = flame(in.local.xy, in.local.w, in.color.rgb);
        return fire * in.color.a;
    }
    if material == HALO {
        // Light scattered by the damp air. Added to what is behind it.
        let d = length(in.local.xy);
        let soft = pow(max(1.0 - d, 0.0), 2.6);
        // Weak in daylight.
        let night = 1.0 - clamp(globals.sky_light.b * 2.2, 0.0, 0.85);
        return vec4<f32>(in.color.rgb * (in.look.z * soft * night), 0.0);
    }
    let normal = normalize(in.normal);
    var look = Surface(in.color.rgb, 0.04);
    let distance = distance(in.world, globals.camera.xyz);
    if globals.lamps_used.w > 0.0 && distance < 45.0 {
        look = surface(material, in.color.rgb, in.local, in.look.y);
        look.color = mix(look.color, in.color.rgb, smoothstep(25.0, 45.0, distance));
    }
    let base = look.color * in.shade;

    let to_light = globals.to_light.xyz;
    let facing = max(dot(normal, to_light), 0.0);
    var direct = 0.0;
    if facing > 0.0 {
        direct = facing * light_visibility(in.world, normal);
    }
    let view = normalize(globals.camera.xyz - in.world);
    let halfway = normalize(view + to_light);
    let shine = look.shine * pow(max(dot(normal, halfway), 0.0), 38.0) * direct * 1.6;
    // Metal mirrors a little of the sky, everything else has a faint rim.
    let rim = pow(1.0 - max(dot(normal, view), 0.0), 4.0) * (0.05 + 0.4 * look.shine);
    let light = globals.light.rgb * direct + ambient(normal) + lamp_light(in.world, normal);
    var color = base * (light + in.look.z) + globals.light.rgb * shine + globals.sky_light.rgb * rim * 0.6;
    if material == SKIN {
        // Light that went through the skin comes out red.
        color += base * vec3<f32>(0.5, 0.12, 0.06) * (globals.light.rgb * 0.22 + lamp_light(in.world, view) * 0.25);
    }
    // Premultiplied, which changes nothing for solid blocks.
    return vec4<f32>(dithered(with_fog(color, in.world), in.clip.xy) * in.color.a, in.color.a);
}
