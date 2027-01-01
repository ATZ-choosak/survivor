// How wood, stone, metal and cloth age. Shared by simple shapes and by props.
struct Surface {
    color: vec3<f32>,
    rough: f32,
    metal: f32,
    // In the directions of the detail it was made from.
    normal: vec3<f32>,
}

// `wear` runs from 0 to 1, `own` is different for every piece, and `d` is the place on the piece
// in metres.
fn weathered(layer: i32, base: vec3<f32>, texture: Detail, wear: f32, own: f32, d: vec3<f32>) -> Surface {
    let shade = 0.82 + 0.36 * own;
    switch layer {
        case PLANK_LAYER, BARK_LAYER, THATCH_LAYER: {
            // Weathered or charred.
            let char = smoothstep(1.05 - wear, 1.25 - wear, noise3(d * 7.0) + 0.25);
            let color = mix(base * texture.tint * shade, vec3<f32>(0.018, 0.015, 0.013), char * 0.9);
            return Surface(color, texture.rough, 0.0, texture.normal);
        }
        case ROCK_LAYER, CHIPPED_LAYER, MASONRY_LAYER: {
            // Chips show the fresh stone inside.
            let chip = smoothstep(1.0 - 0.45 * wear, 1.03 - 0.45 * wear, noise3(d * 24.0 + 3.0) + 0.12);
            let color = mix(base * texture.tint * shade, base * 1.7, chip);
            return Surface(color, texture.rough, 0.0, texture.normal);
        }
        case METAL_LAYER: {
            let worn = smoothstep(0.92 - 0.75 * wear, 1.10 - 0.70 * wear, noise3(d * 13.0) * 0.6 + noise3(d * 37.0) * 0.4 + 0.2);
            let rust = max(worn, smoothstep(0.55, 0.80, texture.rough) * 0.8);
            let red = mix(vec3<f32>(0.16, 0.055, 0.02), vec3<f32>(0.38, 0.15, 0.05), noise3(d * 50.0));
            let color = mix(base * texture.tint * 1.35, red, rust);
            return Surface(color, mix(texture.rough, 0.9, rust), 0.85 * (1.0 - rust), texture.normal);
        }
        case CLOTH_LAYER: {
            let color = base * texture.tint;
            return Surface(mix(color, color * 0.3, wear * noise3(d * 19.0)), texture.rough, 0.0, texture.normal);
        }
        default: {
            return Surface(base * texture.tint, texture.rough, 0.0, texture.normal);
        }
    }
}

