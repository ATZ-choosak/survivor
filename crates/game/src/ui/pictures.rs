//! The PNG files of the UI, decoded and packed into one texture at the start.

use std::{collections::HashMap, io::Cursor, sync::Arc, thread};

use egui::{
    Color32, ColorImage, Context, Id, Mesh, Pos2, Rect, Shape, TextureHandle, TextureId,
    TextureOptions, pos2, vec2,
};

macro_rules! files {
    ($folder:literal: $($name:literal)*) => {
        &[$((
            $name,
            include_bytes!(concat!("../../assets/", $folder, "/", $name, ".png")),
        )),*]
    };
}

/// Two pixels to a point.
const PIECES: &[(&str, &[u8])] = files!("ui": "alarm" "badge" "bar" "bar_fill" "body" "button" "button_down" "button_hover" "checkbox" "checkbox_on" "chip" "close" "crosshair" "dial_day" "dial_night" "gauge" "gauge_fill" "hit" "key" "label" "light" "logo" "sign" "sign_arrow" "needle_day" "needle_night" "panel" "panel_edge" "slot" "slot_hover" "slot_lit" "slot_ready" "socket" "socket_ring" "valve" "wound");
const ICONS: &[(&str, &[u8])] = files!("icons": "knife" "club" "machete" "cutlass" "bow" "arrow" "fish" "grilled_fish" "smoked_meat" "fish_soup" "stew" "building_foundation" "building_floor" "building_wall" "building_window_wall" "building_stone_wall" "building_half_wall" "building_doorway" "building_door" "building_stairs" "building_roof" "building_gable" "building_pillar" "building_bed" "antidote" "bandage" "bleeding" "bolt" "bone" "breath" "building_bait" "building_bench" "building_campfire" "building_cartography_table" "building_fence" "building_forge" "building_generator" "building_hammock" "building_noise_alarm" "building_pitch_moat" "building_spike_trap" "building_spotlight" "building_steel_trap" "building_tent" "building_thorn_fence" "building_torch" "building_tripwire" "canvas" "chart" "climbing_rope" "coal" "coconut" "cold" "compass" "crossbow" "crowbar" "engine" "fiber" "flare" "heart" "herb" "hunger" "iron" "iron_axe" "iron_hammer" "iron_ore" "iron_pickaxe" "iron_spear" "marker" "meal" "meat" "mind" "nails" "note" "phosphor_gland" "phosphor_torch" "plank" "plating" "poison" "pulley" "resin" "roast" "rope" "rudder" "sail" "scrap" "ship" "stamina" "stone" "stone_axe" "stone_hammer" "stone_pickaxe" "stone_spear" "thirst" "tonic" "torch" "venom_bolt" "venom_gland" "warm_coat" "warmth" "warning" "water" "water_bag" "windlass" "wood" "wooden_axe" "wooden_hammer" "wooden_pickaxe" "wooden_spear");
const SLATE: &[u8] = include_bytes!("../../assets/ui/slate.png");
/// Too large to share a texture with the others.
const PAPER: &[u8] = include_bytes!("../../assets/ui/paper.png");
/// Icons are never shown larger than this many pixels.
const ICON_SIDE: usize = 128;
/// Smaller copies of a picture end here.
const LEAST_SIDE: usize = 24;
const ATLAS_WIDTH: usize = 2048;
/// Empty pixels between pictures.
const GAP: usize = 2;
/// Points along one side of the slate tile.
const TILE: f32 = 128.0;

/// A picture that stretches in the middle and keeps its corners, which are `margin` points wide.
#[derive(Clone, Copy)]
pub struct Nine {
    pub name: &'static str,
    pub margin: f32,
}

/// Shadows and edges reach this many points past the shape that a picture shows.
const OUTSET: f32 = 1.5;

struct Image {
    size: [usize; 2],
    pixels: Vec<Color32>,
}

struct Level {
    texture: TextureId,
    pixels: [f32; 2],
    uv: Rect,
}

pub struct Pictures {
    /// One texture for the pieces and one for the icons. Held so that they stay loaded.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "dropping a handle frees its texture")
    )]
    atlases: [TextureHandle; 2],
    slate: TextureHandle,
    paper: TextureHandle,
    /// Every size of a picture, the largest first.
    levels: HashMap<&'static str, Vec<Level>>,
}

impl Pictures {
    /// Uploads all pictures once and keeps them with the context.
    pub fn install(context: &Context) {
        let pictures = Arc::new(Self::load(context));
        context.data_mut(|data| data.insert_temp(Id::NULL, pictures));
    }

    pub fn of(context: &Context) -> Arc<Self> {
        context
            .data(|data| data.get_temp::<Arc<Self>>(Id::NULL))
            .expect("installed with the UI")
    }

    fn load(context: &Context) -> Self {
        let mut levels = HashMap::new();
        let (icons, pieces) = decode_all().into_iter().partition(|(_, _, icon)| *icon);
        let atlases = [("pieces", pieces), ("icons", icons)]
            .map(|(name, pictures)| pack(context, name, pictures, &mut levels));
        let [slate, paper] = [SLATE, PAPER].map(|bytes| {
            let image = decode(bytes);
            ColorImage::new(image.size, image.pixels)
        });
        Self {
            atlases,
            slate: context.load_texture("slate", slate, TextureOptions::LINEAR_REPEAT),
            paper: context.load_texture("paper", paper, TextureOptions::LINEAR),
            levels,
        }
    }

    /// The smallest copy that is sharp when it is `width` pixels wide.
    fn level(&self, name: &str, width: f32) -> &Level {
        let levels = &self.levels[name];
        (levels.iter().rev())
            .find(|level| level.pixels[0] >= width * 0.8)
            .unwrap_or(&levels[0])
    }

    /// A whole picture, `turn` radians clockwise around its middle. White leaves its colors.
    pub fn picture(
        &self,
        context: &Context,
        name: &str,
        rect: Rect,
        turn: f32,
        tint: Color32,
    ) -> Shape {
        let level = self.level(name, rect.width() * context.pixels_per_point());
        let mut mesh = Mesh::with_texture(level.texture);
        mesh.add_rect_with_uv(rect, level.uv, tint);
        if turn != 0.0 {
            mesh.rotate(egui::emath::Rot2::from_angle(turn), rect.center());
        }
        Shape::mesh(mesh)
    }

    /// The sheet of paper, mirrored sideways and upside down as asked.
    pub fn paper(&self, rect: Rect, [x, y]: [bool; 2]) -> Shape {
        let mut uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        if x {
            std::mem::swap(&mut uv.min.x, &mut uv.max.x);
        }
        if y {
            std::mem::swap(&mut uv.min.y, &mut uv.max.y);
        }
        let mut mesh = Mesh::with_texture(self.paper.id());
        mesh.add_rect_with_uv(rect, uv, Color32::WHITE);
        Shape::mesh(mesh)
    }

    /// The part of a round picture that a clock hand has passed after `share` of a turn.
    pub fn sector(&self, name: &str, rect: Rect, share: f32, tint: Color32) -> Shape {
        let level = &self.levels[name][0];
        let uv = level.uv;
        let mut mesh = Mesh::with_texture(level.texture);
        let mut add = |way: egui::Vec2| {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: rect.center() + way * rect.size() / 2.0,
                uv: uv.center() + way * uv.size() / 2.0,
                color: tint,
            });
        };
        add(vec2(0.0, 0.0));
        let steps = (share.clamp(0.0, 1.0) * 48.0).ceil() as u32;
        for i in 0..=steps {
            let turn = std::f32::consts::TAU * share * i as f32 / steps.max(1) as f32;
            add(vec2(turn.sin(), -turn.cos()));
        }
        for i in 1..=steps {
            mesh.add_triangle(0, i, i + 1);
        }
        Shape::mesh(mesh)
    }

    pub fn nine(&self, context: &Context, nine: Nine, rect: Rect, tint: Color32) -> Shape {
        let rect = rect.expand(OUTSET);
        let whole = &self.levels[nine.name][0];
        // As if it were shown whole, at its own size.
        let level = self.level(
            nine.name,
            whole.pixels[0] / 2.0 * context.pixels_per_point(),
        );
        let margin = nine.margin.min(rect.width() / 2.0).min(rect.height() / 2.0);
        let share = |i: usize| {
            nine.margin * 2.0 / whole.pixels[i] * [level.uv.width(), level.uv.height()][i]
        };
        let lines = |from: f32, to: f32, by: f32| [from, from + by, to - by, to];
        let x = lines(rect.left(), rect.right(), margin);
        let y = lines(rect.top(), rect.bottom(), margin);
        let u = lines(level.uv.left(), level.uv.right(), share(0));
        let v = lines(level.uv.top(), level.uv.bottom(), share(1));
        let mut mesh = Mesh::with_texture(level.texture);
        for i in 0..16 {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: pos2(x[i % 4], y[i / 4]),
                uv: Pos2::new(u[i % 4], v[i / 4]),
                color: tint,
            });
        }
        for i in (0..12).filter(|i| i % 4 < 3) {
            mesh.add_triangle(i, i + 1, i + 4);
            mesh.add_triangle(i + 4, i + 1, i + 5);
        }
        Shape::mesh(mesh)
    }

    /// Slate without an edge.
    pub fn slate(&self, rect: Rect) -> Shape {
        let mut mesh = Mesh::with_texture(self.slate.id());
        let uv = Rect::from_min_size(Pos2::ZERO, rect.size() / TILE);
        mesh.add_rect_with_uv(rect, uv, Color32::WHITE);
        Shape::mesh(mesh)
    }
}

/// Puts pictures and their smaller copies into one texture, and notes where they are.
fn pack(
    context: &Context,
    texture: &str,
    pictures: Vec<(&'static str, Image, bool)>,
    levels: &mut HashMap<&'static str, Vec<Level>>,
) -> TextureHandle {
    let mut copies = Vec::new();
    for (name, image, _) in pictures {
        copies.extend(sizes(image).into_iter().map(|image| (name, image)));
    }
    // The highest first, in rows. Of one picture the larger copies stay before the smaller.
    copies.sort_by_key(|(_, image)| std::cmp::Reverse(image.size[1]));
    let mut places = Vec::with_capacity(copies.len());
    let (mut x, mut y, mut row) = (0, 0, 0);
    for (_, image) in &copies {
        let [w, h] = image.size;
        if x + w > ATLAS_WIDTH {
            (x, y, row) = (0, y + row, 0);
        }
        places.push([x, y]);
        x += w + GAP;
        row = row.max(h + GAP);
    }
    let size = [ATLAS_WIDTH, y + row];
    let mut atlas = vec![Color32::TRANSPARENT; size[0] * size[1]];
    for ((_, image), [x, y]) in copies.iter().zip(&places) {
        for (i, line) in image.pixels.chunks_exact(image.size[0]).enumerate() {
            let at = (y + i) * size[0] + x;
            atlas[at..at + line.len()].copy_from_slice(line);
        }
    }
    let atlas = ColorImage::new(size, atlas);
    let atlas = context.load_texture(texture, atlas, TextureOptions::LINEAR);
    let share = |x: usize, y: usize| pos2(x as f32 / size[0] as f32, y as f32 / size[1] as f32);
    for ((name, image), [x, y]) in copies.iter().zip(places) {
        let [w, h] = image.size;
        levels.entry(*name).or_default().push(Level {
            texture: atlas.id(),
            pixels: [w as f32, h as f32],
            uv: Rect::from_min_max(share(x, y), share(x + w, y + h)),
        });
    }
    atlas
}

/// Every picture with its name and whether it is an icon, on a few threads because every start waits for them.
fn decode_all() -> Vec<(&'static str, Image, bool)> {
    const THREADS: usize = 4;
    let icon = |bytes| {
        let mut image = decode(bytes);
        while image.size[0] > ICON_SIDE {
            image = half(&image);
        }
        image
    };
    let decode_some = move |part: usize| {
        let pieces = PIECES.iter().map(|(name, bytes)| (*name, *bytes, false));
        let icons = ICONS.iter().map(|(name, bytes)| (*name, *bytes, true));
        (pieces.chain(icons).skip(part).step_by(THREADS))
            .map(|(name, bytes, small)| {
                (name, if small { icon(bytes) } else { decode(bytes) }, small)
            })
            .collect::<Vec<_>>()
    };
    thread::scope(|scope| {
        let parts = [0, 1, 2, 3].map(|part| scope.spawn(move || decode_some(part)));
        (parts.into_iter())
            .flat_map(|part| part.join().expect("the files are part of the program"))
            .collect()
    })
}

/// A PNG file of any kind.
fn decode(bytes: &[u8]) -> Image {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut reader = decoder.read_info().expect("a PNG file");
    let mut data = vec![0; reader.output_buffer_size().expect("a small picture")];
    let info = reader.next_frame(&mut data).expect("a whole PNG file");
    let grey = info.color_type == png::ColorType::GrayscaleAlpha;
    let pixels = data[..info.buffer_size()]
        .chunks_exact(if grey { 2 } else { 4 })
        .map(|p| match *p {
            [v, a] => Color32::from_rgba_unmultiplied(v, v, v, a),
            [r, g, b, a] => Color32::from_rgba_unmultiplied(r, g, b, a),
            _ => unreachable!("two or four values in a pixel"),
        })
        .collect();
    Image {
        size: [info.width as usize, info.height as usize],
        pixels,
    }
}

/// The picture and its smaller copies, because egui has no mipmaps.
fn sizes(image: Image) -> Vec<Image> {
    let mut sizes = vec![image];
    while let Some(last) = sizes.last()
        && last.size.iter().all(|side| side / 2 >= LEAST_SIDE)
    {
        let next = half(last);
        sizes.push(next);
    }
    sizes
}

fn half(image: &Image) -> Image {
    let [w, h] = image.size.map(|side| side / 2);
    let mut pixels = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let at = 2 * y * image.size[0] + 2 * x;
            let four = [at, at + 1, at + image.size[0], at + image.size[0] + 1]
                .map(|i| image.pixels[i].to_array());
            let [r, g, b, a] = std::array::from_fn(|i| {
                let sum: u16 = four.iter().map(|pixel| u16::from(pixel[i])).sum();
                ((sum + 2) / 4) as u8
            });
            pixels.push(Color32::from_rgba_premultiplied(r, g, b, a));
        }
    }
    Image {
        size: [w, h],
        pixels,
    }
}

#[cfg(test)]
pub fn has(name: &str) -> bool {
    ICONS.iter().any(|(other, _)| *other == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_file_is_used_and_fits_into_the_atlas() {
        for (folder, files) in [("ui", PIECES), ("icons", ICONS)] {
            let path = format!("{}/assets/{folder}", env!("CARGO_MANIFEST_DIR"));
            let count = std::fs::read_dir(path).unwrap().count();
            assert_eq!(
                count,
                files.len() + if folder == "ui" { 2 } else { 0 },
                "{folder}"
            );
        }
        let context = Context::default();
        let pictures = Pictures::load(&context);
        let count = PIECES.len() + ICONS.len();
        assert_eq!(pictures.levels.len(), count, "no name is in both folders");
        // More than egui takes before the first frame.
        for atlas in &pictures.atlases {
            assert!(atlas.resolution()[1] <= 2048, "{:?}", atlas.resolution());
        }
        for (name, levels) in &pictures.levels {
            assert!(
                levels.is_sorted_by(|a, b| a.pixels[0] > b.pixels[0]),
                "{name}"
            );
        }
    }

    #[test]
    fn small_copies_are_the_mean_of_the_large_ones() {
        let pixels = [0, 40, 80, 120].map(Color32::from_gray).to_vec();
        let small = half(&Image {
            size: [2, 2],
            pixels,
        });
        assert_eq!(small.size, [1, 1]);
        assert_eq!(small.pixels, [Color32::from_gray(60)]);
    }
}
