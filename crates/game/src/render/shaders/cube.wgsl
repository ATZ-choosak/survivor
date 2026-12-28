// A cube from 36 vertex indices, for shaders that draw blocks.

fn cube_axes(face: u32) -> vec3<u32> {
    let axis = face >> 1u;
    return vec3<u32>(axis, (axis + 1u) % 3u, (axis + 2u) % 3u);
}

// Corner of the cube from -1 to 1. Faces are counter-clockwise seen from outside.
fn cube_corner(index: u32) -> vec3<f32> {
    let face = index / 6u;
    let axes = cube_axes(face);
    let side = f32(face & 1u) * 2.0 - 1.0;
    // Two triangles: 0 1 2 and 2 1 3.
    let step = index % 6u;
    let i = select(step, array<u32, 3>(2u, 1u, 3u)[step % 3u], step >= 3u);
    var corner: vec3<f32>;
    corner[axes.x] = side;
    corner[axes.y] = f32(i & 1u) * 2.0 - 1.0;
    corner[axes.z] = (f32(i >> 1u) * 2.0 - 1.0) * side;
    return corner;
}

fn cube_normal(index: u32) -> vec3<f32> {
    let face = index / 6u;
    var normal = vec3<f32>(0.0);
    normal[cube_axes(face).x] = f32(face & 1u) * 2.0 - 1.0;
    return normal;
}

fn rotate(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}
