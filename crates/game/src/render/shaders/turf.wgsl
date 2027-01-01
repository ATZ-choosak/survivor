// Blades of grass around the camera. Nothing about them is stored: the number of an instance
// says in which tile of a repeating pattern it stands, and noise says the rest.
struct TurfVertex {
    @location(0) position: vec4<f32>, // w: metres that the wind moves it
    @location(1) normal: vec4<f32>,   // w: light that shines through
    @location(2) color: vec4<f32>,
    @location(3) look: vec3<f32>,
}

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) leaf: f32,
}

// 1 where a building or the ship stands, one texel per cell of this many metres. The middle is the origin.
@group(1) @binding(0) var covered: texture_2d<u32>;

// Must match render/turf.rs.
const TILE = 5.0;
const TILES = 20;
const TUFTS = 256u;
const COVER_CELL = 0.5;
// Tufts further away than the reach are not in the pattern.
const NOWHERE = vec4<f32>(0.0, 0.0, -1.0, 1.0);

fn height_at(at: vec2<f32>) -> f32 {
    let last = vec2<i32>(textureDimensions(heights)) - 2;
    let p = (at + globals.grid.y) / globals.grid.x;
    let cell = clamp(vec2<i32>(floor(p)), vec2<i32>(0), last);
    let f = clamp(p - vec2<f32>(cell), vec2<f32>(0.0), vec2<f32>(1.0));
    let h00 = textureLoad(heights, cell, 0).r;
    let h10 = textureLoad(heights, cell + vec2<i32>(1, 0), 0).r;
    let h01 = textureLoad(heights, cell + vec2<i32>(0, 1), 0).r;
    let h11 = textureLoad(heights, cell + vec2<i32>(1, 1), 0).r;
    // The two triangles of the terrain mesh.
    if f.x + f.y <= 1.0 {
        return h00 + (h10 - h00) * f.x + (h01 - h00) * f.y;
    }
    return h11 + (h01 - h11) * (1.0 - f.x) + (h10 - h11) * (1.0 - f.y);
}

fn is_covered(at: vec2<f32>) -> bool {
    let size = vec2<i32>(textureDimensions(covered));
    let cell = vec2<i32>(floor(at / COVER_CELL)) + size / 2;
    if any(cell < vec2<i32>(0)) || any(cell >= size) {
        return false;
    }
    return textureLoad(covered, cell, 0).r > 0u;
}

@vertex
fn vs_main(in: TurfVertex, @builtin(instance_index) instance: u32) -> VertexOutput {
    var out: VertexOutput;
    out.clip = NOWHERE;
    let reach = globals.view_forward.w;
    let slot = i32(instance / TUFTS);
    let number = instance % TUFTS;
    // Of all tiles that share this slot, the one next to the camera.
    let column = vec2<i32>(slot % TILES, slot / TILES);
    let here = vec2<i32>(floor(globals.camera.xz / TILE));
    let first = here - TILES / 2;
    let tile = first + (((column - first) % TILES) + TILES) % TILES;
    // The places in a scattered order, so that the first ones thin it out evenly.
    let place = (number * 37u) % TUFTS;
    let within = vec2<f32>(f32(place % 16u), f32(place / 16u));
    let world_cell = vec2<f32>(tile) * 16.0 + within;
    let random = hash(world_cell);
    let more = hash(world_cell + 913.0);
    let at = (world_cell + random.xy) * TILE / 16.0;

    let height = height_at(at);
    let away = distance(vec3<f32>(at.x, height, at.y), globals.camera.xyz);
    // Must match `share` in render/turf.rs.
    let share = min(1.1 - 1.1 * away / reach, 1.0);
    let rank = f32(number) / f32(TUFTS);
    var size = smoothstep(0.0, 0.12, share - rank);
    if size <= 0.0 {
        return out;
    }
    let e = globals.grid.x;
    let normal = normalize(vec3<f32>(height - height_at(at + vec2<f32>(e, 0.0)), e, height - height_at(at + vec2<f32>(0.0, e))));
    let ground = ground_at(at, height, normal.y);
    let grown = ground.green * (1.0 - ground.steep) * (1.0 - 0.94 * ground.bare) * (1.0 - ground.snow) * (1.0 - smoothstep(-0.55, -0.3, river_depth(at)));
    size *= smoothstep(random.z * 0.75, random.z * 0.75 + 0.25, grown);
    if size <= 0.02 || is_covered(at + 0.3) || is_covered(at - 0.3) || is_covered(at + vec2<f32>(0.3, -0.3)) || is_covered(at + vec2<f32>(-0.3, 0.3)) {
        return out;
    }
    // Higher in some places than in others.
    size *= (0.55 + 1.05 * value_noise(at * 0.30 + 17.0) + 0.35 * more.x) * mix(1.0, 1.35, smoothstep(4.0, 9.0, height));
    let angle = more.y * 6.2831853;
    let c = cos(angle);
    let s = sin(angle);
    var p = in.position.xyz;
    p = vec3<f32>(p.x * c - p.z * s, p.y * size, p.x * s + p.z * c);
    // Gusts run over the meadow as waves.
    let time = globals.camera.w;
    let wave = sin(time * 1.4 - at.x * 0.35 - at.y * 0.22 + 2.0 * value_noise(at * 0.1));
    let gust = 0.55 + 0.9 * wave + 0.35 * sin(time * 4.3 + at.x * 2.1 + at.y * 1.7 + in.position.y);
    p += vec3<f32>(gust, -0.25 * abs(gust), 0.6 * gust) * in.position.w * size;
    // Follows the slope.
    let foot = p.xz;
    p.y -= (normal.x * foot.x + normal.z * foot.y) / normal.y;

    out.world = vec3<f32>(at.x, height, at.y) + p;
    out.clip = globals.clip_from_world * vec4<f32>(out.world, 1.0);
    let turned = vec3<f32>(in.normal.x * c - in.normal.z * s, in.normal.y, in.normal.x * s + in.normal.z * c);
    out.normal = normalize(mix(turned, normal, 0.6));
    let tone = 0.80 + 0.40 * more.z;
    // Fades into the ground, which is all that is left further away.
    out.color = ground.grass * mix(vec3<f32>(1.0), in.color.rgb * 2.0 * tone, smoothstep(1.0, 0.55, away / reach));
    out.leaf = in.normal.w;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let normal = normalize(in.normal);
    let to_light = globals.to_light.xyz;
    let facing = max(mix(dot(normal, to_light), 0.6, 0.35), 0.0);
    let direct = facing * light_visibility(in.world, normal);
    let view = normalize(in.world - globals.camera.xyz);
    let through = in.leaf * pow(max(dot(view, to_light), 0.0), 4.0) * 1.2;
    let light = globals.light.rgb * direct * (1.0 + through) + ambient(normal) + lamp_light(in.world, normal);
    return vec4<f32>(exposed(with_fog(in.color * light, in.world)), 1.0);
}
