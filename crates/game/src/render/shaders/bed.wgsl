// What lies under the water. Prepended to the shaders of the sea and of the rivers.
struct Seabed {
    height: f32,
    slope: f32,
}

fn seabed(world: vec2<f32>) -> Seabed {
    let last = vec2<i32>(textureDimensions(heights)) - 1;
    let grid = clamp((world + globals.grid.y) / globals.grid.x, vec2<f32>(0.0), vec2<f32>(last));
    let cell = min(vec2<i32>(grid), last - 1);
    let f = grid - vec2<f32>(cell);
    let h00 = textureLoad(heights, cell, 0).r;
    let h10 = textureLoad(heights, cell + vec2<i32>(1, 0), 0).r;
    let h01 = textureLoad(heights, cell + vec2<i32>(0, 1), 0).r;
    let h11 = textureLoad(heights, cell + vec2<i32>(1, 1), 0).r;
    let gradient = vec2<f32>(mix(h10 - h00, h11 - h01, f.y), mix(h01 - h00, h11 - h10, f.x));
    return Seabed(
        mix(mix(h00, h10, f.x), mix(h01, h11, f.x), f.y),
        length(gradient) / globals.grid.x,
    );
}
