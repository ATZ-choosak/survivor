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
    // Material, wear, glow, and metres that the texture covers.
    @location(5) @interpolate(flat) look: vec4<f32>,
    @location(6) @interpolate(flat) rotation: vec4<f32>,
    // The normal in the same directions as `local`.
    @location(7) local_normal: vec3<f32>,
    // Which direction was exchanged with x by `grain_first`: y or z.
    @location(8) @interpolate(flat) turned: vec2<f32>,
}

const KINDS = 32.0;
const WOOD = 1;
const STONE = 2;
const METAL = 3;
const CLOTH = 4;
const ROPE = 5;
const HIDE = 6;
const FLAME = 7;
const HALO = 8;
const WATER = 9;

fn rotate(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

// Turns the longest side to x. Doing it twice changes nothing.
fn grain_first(v: vec3<f32>, size: vec3<f32>) -> vec3<f32> {
    if size.y > size.x && size.y > size.z {
        return v.yxz;
    }
    if size.z >= size.x {
        return v.zyx;
    }
    return v;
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
        let along = grain_first(at, size);
        let own = fract(dot(in.center.xyz, vec3<f32>(3.17, 5.31, 7.73)));
        // Things in the hands move with the camera, so their place says nothing about them.
        let held = f32(distance(in.center.xyz, globals.camera.xyz) < 1.6);
        out.local = vec4<f32>(along, mix(own, fract(dot(size, vec3<f32>(31.0, 57.0, 91.0))), held));
    }
    out.clip = globals.clip_from_world * vec4<f32>(out.world, 1.0);
    out.normal = rotate(in.rotation, normalize(in.normal.xyz / max(size, vec3<f32>(1e-4))));
    out.color = vec4<f32>(in.color.rgb, in.half_size.w);
    out.shade = in.shade.r;
    // Small things show small patterns.
    let largest = max(size.x, max(size.y, size.z));
    var cover = clamp(largest * 0.9, 0.16, 1.1);
    if material == ROPE {
        cover = clamp(min(size.x, min(size.y, size.z)) * 7.0, 0.03, 0.5);
    }
    out.look = vec4<f32>(f32(material), fract(kind) * 2.0, in.center.w, cover);
    out.rotation = in.rotation;
    out.turned = abs(grain_first(vec3<f32>(1.0, 0.0, 0.0), size).yz);
    out.local_normal = grain_first(normalize(in.normal.xyz / max(size, vec3<f32>(1e-4))), size);
    return out;
}

struct Surface {
    color: vec3<f32>,
    rough: f32,
    metal: f32,
    // In the directions of `local`.
    normal: vec3<f32>,
}

fn surface(material: i32, base: vec3<f32>, in: VertexOutput, dx: vec3<f32>, dy: vec3<f32>) -> Surface {
    // Every block shows another part of the texture.
    let p = in.local.xyz / in.look.w + in.local.w * vec3<f32>(13.7, 5.3, 8.9);
    let n = normalize(in.local_normal);
    let wear = in.look.y;
    let own = 0.82 + 0.36 * in.local.w;
    let d = in.local.xyz + in.local.w * 13.7;
    switch material {
        case WOOD: {
            let wood = detail(PLANK_LAYER, p, n, dx, dy, 1.0);
            // Weathered or charred.
            let char = smoothstep(1.05 - wear, 1.25 - wear, noise3(d * 7.0) + 0.25);
            let color = mix(base * wood.tint * own, vec3<f32>(0.018, 0.015, 0.013), char * 0.9);
            return Surface(color, wood.rough, 0.0, wood.normal);
        }
        case STONE: {
            let small = in.look.w < 0.3;
            let stone = detail(select(ROCK_LAYER, CHIPPED_LAYER, small), p, n, dx, dy, 1.0);
            // Chips show the fresh stone inside.
            let chip = smoothstep(1.0 - 0.45 * wear, 1.03 - 0.45 * wear, noise3(d * 24.0 + 3.0) + 0.12);
            let color = mix(base * stone.tint * own, base * 1.7, chip);
            return Surface(color, stone.rough, 0.0, stone.normal);
        }
        case METAL: {
            let metal = detail(METAL_LAYER, p, n, dx, dy, 1.0);
            let worn = smoothstep(0.92 - 0.75 * wear, 1.10 - 0.70 * wear, noise3(d * 13.0) * 0.6 + noise3(d * 37.0) * 0.4 + 0.2);
            let rust = max(worn, smoothstep(0.55, 0.80, metal.rough) * 0.8);
            let red = mix(vec3<f32>(0.16, 0.055, 0.02), vec3<f32>(0.38, 0.15, 0.05), noise3(d * 50.0));
            let color = mix(base * metal.tint * 1.35, red, rust);
            return Surface(color, mix(metal.rough, 0.9, rust), 0.85 * (1.0 - rust), metal.normal);
        }
        case CLOTH: {
            let cloth = detail(CLOTH_LAYER, p, n, dx, dy, 1.0);
            let color = base * cloth.tint;
            return Surface(mix(color, color * 0.3, wear * noise3(d * 19.0)), cloth.rough, 0.0, cloth.normal);
        }
        case ROPE: {
            let rope = detail(ROPE_LAYER, p, n, dx, dy, 1.0);
            return Surface(base * rope.tint, rope.rough, 0.0, rope.normal);
        }
        case HIDE: {
            let hide = detail(HIDE_LAYER, p, n, dx, dy, 1.0);
            return Surface(base * hide.tint, hide.rough, 0.0, hide.normal);
        }
        default: {
            return Surface(base, 0.6, 0.0, n);
        }
    }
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

// Still water in the dark, which shows lamps and hides what lies deep.
fn pool(in: VertexOutput, up: vec3<f32>) -> vec4<f32> {
    let time = globals.camera.w;
    let at = in.world * 1.6;
    let near = 1.0 - smoothstep(6.0, 30.0, distance(in.world, globals.camera.xyz));
    let ripples = vec3<f32>(
        noise3(at + vec3<f32>(time * 0.35, time * 0.4, 0.0)) - 0.5,
        0.0,
        noise3(at + vec3<f32>(40.0, time * 0.45, time * 0.3)) - 0.5,
    ) + 0.5 * vec3<f32>(noise3(at * 3.1 + time * 0.6) - 0.5, 0.0, noise3(at * 3.3 - time * 0.5) - 0.5);
    let normal = normalize(up + ripples * 0.22 * near);
    let view = normalize(globals.camera.xyz - in.world);
    let mirror = 0.04 + 0.96 * pow(1.0 - max(dot(normal, view), 0.0), 5.0);
    let alpha = clamp(in.color.a + mirror * 0.4, 0.0, 0.96);
    let lamps = lamp_light_and_shine(in.world, normal, view, 0.16);
    let color = in.color.rgb * (lamps.light + ambient(normal)) * alpha + lamps.shine * 0.05
        + ambient(reflect(-view, normal)) * mirror;
    return vec4<f32>(dithered(color, in.clip.xy), alpha);
}

@fragment
fn fs_main(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let dx = dpdx(in.local.xyz) / in.look.w;
    let dy = dpdy(in.local.xyz) / in.look.w;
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
    let flat_normal = normalize(in.normal);
    if material == WATER {
        return pool(in, flat_normal);
    }
    var normal = flat_normal;
    var look = Surface(in.color.rgb, 0.7, 0.0, flat_normal);
    let distance = distance(in.world, globals.camera.xyz);
    if globals.lamps_used.w > 0.0 && distance < 60.0 {
        look = surface(material, in.color.rgb, in, dx, dy);
        look.color = mix(look.color, in.color.rgb, smoothstep(40.0, 60.0, distance));
        // Only the change is turned, because the block may be longer in one direction.
        let bend = look.normal - normalize(in.local_normal);
        var offset = bend;
        if in.turned.x > 0.5 {
            offset = bend.yxz;
        } else if in.turned.y > 0.5 {
            offset = bend.zyx;
        }
        normal = normalize(flat_normal + rotate(in.rotation, offset));
    }
    let base = look.color * in.shade;
    let color = lighting(in.world, normal, flat_normal, base, look.rough, look.metal) + base * in.look.z;
    // Premultiplied, which changes nothing for solid blocks.
    return vec4<f32>(dithered(with_fog(color, in.world), in.clip.xy) * in.color.a, in.color.a);
}
