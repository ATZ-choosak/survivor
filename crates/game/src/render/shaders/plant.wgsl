// Trees, rocks and small plants.

// How much further than the others some small plants are seen at most. Must match meadow.rs.
const FURTHEST = 4.0;
// The first of the pictures that belong to the forest, see art.py.
const FIRST_SPRUCE = 9.0;
struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) @interpolate(flat) layer: f32,
    // Light that shines through, what an axe has opened, and what stays behind as a stump.
    @location(5) more: vec3<f32>,
    @location(6) @interpolate(flat) gone: f32,
    // Place in the plant, for a surface that falls together with it.
    @location(7) local: vec3<f32>,
    @location(8) rest_normal: vec3<f32>,
}

@vertex
fn vs_main(in: PlantVertex) -> VertexOutput {
    let form = form(in);
    var local = form.offset;
    let small = in.state.w >= 1.0;
    // Small plants shrink away at the end of their reach. Trees are tall and stay.
    if small && globals.lamps_used.z > 0.0 {
        let reach = globals.lamps_used.z * (1.0 + in.state.y * (FURTHEST - 1.0));
        let distance = distance(in.place.xyz, globals.camera.xyz);
        local *= 1.0 - smoothstep(0.75 * reach, reach, distance);
    }
    let time = globals.camera.w;
    let phase = in.place.x * 0.31 + in.place.z * 0.23 + in.position.y;
    let gust = sin(time * 1.5 + phase) + 0.5 * sin(time * 3.7 + phase * 2.3);
    local += vec3<f32>(gust, -0.15 * abs(gust), 0.6 * gust) * in.position.w * in.place.w * 0.7;

    var out: VertexOutput;
    out.world = in.place.xyz + local;
    out.clip = globals.clip_from_world * vec4<f32>(out.world, 1.0);
    out.normal = form.normal;
    out.color = vec4<f32>(in.color.rgb * in.turn.z, in.color.a);
    if in.look.z == CORAL {
        let own = hash(in.place.xz * 7.0);
        let color = out.color.rgb;
        // Whole patches turn towards another hue, single ones even more.
        let hue = own.x * 0.6 + value_noise(in.place.xz * 0.11) * 0.8;
        let gray = dot(color, vec3<f32>(0.5, 0.4, 0.1));
        // Orange, pink, violet and pale yellow, as reefs are.
        var other = vec3<f32>(1.60, 0.62, 0.25);
        other = mix(other, vec3<f32>(1.55, 0.42, 0.80), step(0.30, own.y));
        other = mix(other, vec3<f32>(0.80, 0.42, 1.45), step(0.60, own.y));
        other = mix(other, vec3<f32>(1.35, 1.15, 0.45), step(0.80, own.y));
        out.color = vec4<f32>(mix(color, other * gray * 1.35, smoothstep(0.35, 0.70, hue)), 0.0);
    }
    out.uv = in.look.xy;
    out.layer = in.look.z;
    out.more = vec3<f32>(in.normal.w, form.fresh, form.below);
    out.gone = select(in.state.w, 0.0, small);
    out.local = in.place.xyz + form.rest;
    out.rest_normal = form.rest_normal;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let flat_normal = normalize(in.normal);
    let dx = dpdx(in.world);
    let dy = dpdy(in.world);
    let lx = dpdx(in.local);
    let ly = dpdy(in.local);
    let ux = dpdx(in.uv);
    let uy = dpdy(in.uv);
    if in.more.z > 0.0 || hash(in.clip.xy).x < in.gone {
        discard;
    }
    if in.layer < PLAIN {
        // Bark runs upwards, which is along x in its texture.
        let bark = in.layer == BARK;
        var color = in.color.rgb;
        var rough = 0.9;
        var normal = flat_normal;
        if globals.lamps_used.w > 0.0 {
            let turn = f32(bark);
            let size = select(1.3, 1.9, bark);
            let p = mix(in.local, in.local.yxz, turn) / size;
            let rest = normalize(in.rest_normal);
            let n = mix(rest, rest.yxz, turn);
            let px = mix(lx, lx.yxz, turn) / size;
            let py = mix(ly, ly.yxz, turn) / size;
            // Ore is smoother than the rock around it.
            let look = detail(select(ROCK_LAYER, BARK_LAYER, bark), p, n, px, py, select(1.1 - 0.6 * in.color.a, 2.0, bark));
            color *= mix(look.tint, vec3<f32>(1.0), max(0.6 * in.color.a, 0.35 * f32(!bark)));
            rough = look.rough;
            normal = normalize(flat_normal + mix(look.normal, look.normal.yxz, turn) - rest);
        }
        if !bark && in.color.a == 0.0 && globals.mist.x > 0.0 {
            if globals.lamps_used.w > 0.0 {
                // The same stone once more, larger, with joints that split it into layers.
                let rest = normalize(in.rest_normal);
                let large = detail(ROCK_LAYER, in.local / 3.7 + 0.37, rest, lx / 3.7, ly / 3.7, 0.9);
                let joint = abs(noise3(in.local * vec3<f32>(0.55, 1.7, 0.55) + 3.0) - 0.5);
                color *= mix(vec3<f32>(1.0), large.tint, 0.5) * (1.0 - 0.65 * smoothstep(0.030, 0.0, joint));
                normal = normalize(normal + (large.normal - rest) * 0.8);
            }
            // Moss on what sees the sky, above the beach.
            let wide = noise3(in.local * 1.6);
            let fine = noise3(in.local * 11.0);
            let moss = smoothstep(0.52, 0.76, normal.y * 0.72 + (wide - 0.5) * 0.75 + (fine - 0.5) * 0.30)
                * smoothstep(5.5, 8.5, in.world.y) * (1.0 - smoothstep(85.0, 110.0, in.world.y));
            color = mix(color, vec3<f32>(0.075, 0.100, 0.024) * (0.50 + 1.2 * fine), moss * 0.90);
            rough = mix(rough, 0.95, moss);
        }
        if in.more.y > 0.35 {
            // Wood that has just been opened: pale, with fibres, and flat.
            var face = normalize(cross(dy, dx));
            face *= sign(dot(face, globals.camera.xyz - in.world));
            let fibre = noise3(in.local * vec3<f32>(60.0, 5.0, 60.0));
            let chop = noise3(in.local * vec3<f32>(9.0, 26.0, 9.0));
            color = vec3<f32>(0.62, 0.43, 0.22) * (0.62 + 0.30 * fibre + 0.25 * chop);
            normal = normalize(face + (vec3<f32>(fibre, chop, 0.5) - 0.5) * 0.35);
            rough = 0.8;
        }
        rough = mix(rough, 0.30, in.color.a);
        // Rusty iron mirrors in its own color, black coal like glass.
        let metal = in.color.a * smoothstep(0.05, 0.25, in.color.r) * 0.75;
        let lit = lighting(in.world, normal, flat_normal, color, rough, metal);
        return vec4<f32>(exposed(with_fog(lit, in.world)), 1.0);
    }
    let leaf = in.more.x;
    var color = in.color.rgb;
    var normal = flat_normal;
    if in.layer >= 0.0 {
        let layer = i32(in.layer);
        let texel = textureSampleGrad(leaf_colors, leaf_sampler, in.uv, layer, ux, uy);
        if texel.a < 0.5 {
            discard;
        }
        color *= 2.0 * texel.rgb;
        if in.layer < FIRST_SPRUCE && leaf > 0.0 {
            // What grows on the shore as well is duller and darker in the forest.
            let tame = mix(0.18, 0.62, smoothstep(4.5, 9.0, in.world.y));
            let gray = dot(color, vec3<f32>(0.25, 0.62, 0.13));
            color = mix(color, gray * vec3<f32>(0.92, 1.02, 0.42), tame) * (1.0 - 0.28 * tame);
        }
        // The directions in which the picture runs, from how it changes over the pixels.
        let bend = textureSampleGrad(leaf_normals, leaf_sampler, in.uv, layer, ux, uy).rg * 2.0 - 1.0;
        let side = sign(ux.x * uy.y - uy.x * ux.y);
        let along = (dx * uy.y - dy * ux.y) * side;
        let across = (dx * uy.x - dy * ux.x) * side;
        let scale = 0.8 / max(max(length(along), length(across)), 1e-9);
        normal = normalize(flat_normal + (along * bend.x + across * bend.y) * scale);
    }
    let to_light = globals.to_light.xyz;
    let angle = dot(normal, to_light);
    // Leaves are lit all around, and shine when the sun is behind them.
    let facing = max(mix(angle, 0.5 + 0.5 * angle, leaf * 0.7), 0.0);
    var direct = 0.0;
    if facing > 0.0 {
        direct = facing * light_visibility(in.world, flat_normal);
    }
    let view = normalize(in.world - globals.camera.xyz);
    let through = leaf * pow(max(dot(view, to_light), 0.0), 3.0) * 1.9;
    // They are waxy, which shows as pale spots towards the light.
    let glossy = leaf * f32(in.layer >= 0.0) * 0.05 * pow(max(dot(normal, normalize(to_light - view)), 0.0), 18.0);
    // What comes through has lost its blue.
    let light = globals.light.rgb * direct * (1.0 + through * vec3<f32>(1.25, 1.10, 0.40)) + ambient(normal) * (1.0 + 0.45 * leaf) + lamp_light(in.world, normal);
    let lit = color * light + globals.light.rgb * direct * glossy;
    return vec4<f32>(exposed(with_fog(lit, in.world)), 1.0);
}
