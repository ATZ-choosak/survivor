// Prepended to every other shader. Must match `Globals` in render/mod.rs.
struct Globals {
    view_proj: mat4x4<f32>,
    // World position in xyz.
    camera: vec4<f32>,
    // Unit vector towards the sun in xyz.
    to_sun: vec4<f32>,
    // Linear RGB, also the clear color and the fog color.
    sky: vec4<f32>,
    // x: metres between terrain samples, y: half the map size in metres.
    grid: vec4<f32>,
}

@group(0) @binding(0) var<uniform> globals: Globals;

const SUN_COLOR = vec3<f32>(1.0, 0.94, 0.82) * 1.25;
const SKY_LIGHT = vec3<f32>(0.30, 0.38, 0.50);
const GROUND_LIGHT = vec3<f32>(0.14, 0.13, 0.11);
// The fog is thin across the island and complete well before the edge of the water plane.
const FOG_DISTANCE = 2600.0;

fn lit(albedo: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let sun = max(dot(normal, globals.to_sun.xyz), 0.0);
    let ambient = mix(GROUND_LIGHT, SKY_LIGHT, normal.y * 0.5 + 0.5);
    return albedo * (SUN_COLOR * sun + ambient);
}

fn with_fog(color: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let depth = distance(world, globals.camera.xyz) / FOG_DISTANCE;
    return mix(globals.sky.rgb, color, exp(-depth * depth));
}
