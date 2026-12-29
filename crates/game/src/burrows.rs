//! The insides of the lairs and ore caves as meshes, made from their plans at load time. Plain data, no GPU.

use std::collections::HashMap;

use glam::{Vec2, Vec3};
use sim::{Doors, Plan, TILE, TILES, Tile, Zone};

use crate::{
    models::{Mesh, Vertex},
    shapes::Texture,
};

/// Pieces along the side of a tile.
const PIECES: i32 = 4;
const STEP: f32 = TILE / PIECES as f32;

/// How the walls of a lair look.
struct Style {
    /// From the floor to the ceiling, in metres.
    tall: f32,
    /// How far nature has bent everything.
    rough: f32,
    /// Texture, metres that it covers, and color of floor, walls and ceiling.
    faces: [(Texture, f32, Vec3); 3],
    /// Whether edges are round rather than sharp.
    round: bool,
}

/// From the floor to the ceiling of a lair, in metres.
pub fn height(zone: Zone) -> f32 {
    style(zone).tall
}

fn style(zone: Zone) -> Style {
    let v = Vec3::new;
    match zone {
        // The hull of a wreck.
        Zone::Beach | Zone::Forest => Style {
            tall: 3.3,
            rough: 0.05,
            faces: [
                (Texture::Plank, 1.5, v(0.150, 0.098, 0.060)),
                (Texture::Plank, 2.0, v(0.165, 0.105, 0.062)),
                (Texture::Plank, 1.7, v(0.100, 0.066, 0.042)),
            ],
            round: false,
        },
        Zone::TidalCave | Zone::Caverns => Style {
            tall: 4.6,
            rough: 0.42,
            faces: [
                (Texture::Rock, 2.6, v(0.180, 0.160, 0.130)),
                (Texture::Rock, 3.4, v(0.165, 0.155, 0.150)),
                (Texture::Rock, 4.2, v(0.110, 0.108, 0.110)),
            ],
            round: true,
        },
        Zone::Ruins => Style {
            tall: 5.0,
            rough: 0.07,
            faces: [
                (Texture::Chipped, 3.6, v(0.200, 0.185, 0.155)),
                (Texture::Masonry, 3.4, v(0.250, 0.228, 0.180)),
                (Texture::Masonry, 4.6, v(0.120, 0.112, 0.095)),
            ],
            round: false,
        },
    }
}

/// All doors open; what closes them is drawn as blocks.
const OPEN: Doors = Doors {
    gate: true,
    crack: true,
};

pub fn mesh(plan: &Plan) -> Mesh {
    let style = style(plan.zone);
    let mut maker = Maker {
        plan,
        style,
        mesh: Mesh::default(),
        shared: HashMap::new(),
    };
    let origin = plan.origin();
    let at = |x: i32, z: i32| origin + Vec2::new(x as f32, z as f32) * STEP;
    for z in 0..TILES as i32 {
        for x in 0..TILES as i32 {
            if plan.is_solid((x, z), OPEN) {
                continue;
            }
            let (x0, z0) = (x * PIECES, z * PIECES);
            for j in z0..z0 + PIECES {
                for i in x0..x0 + PIECES {
                    let square = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
                    let square = square.map(|(i, j)| at(i, j));
                    maker.quad(0, Vec3::Y, square.map(|p| (p, 0.0)));
                    maker.quad(2, Vec3::NEG_Y, square.map(|p| (p, 1.0)));
                }
            }
            let low = plan.tile(x, z) == Tile::Low;
            let rows = ((maker.style.tall + if low { 1.4 } else { 0.0 }) / STEP).ceil() as i32;
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                if !plan.is_solid((x + dx, z + dz), OPEN) {
                    continue;
                }
                let inward = -Vec3::new(dx as f32, 0.0, dz as f32);
                for i in 0..PIECES {
                    let side = |i: i32| {
                        at(
                            x0 + if dx == 0 { i } else { (dx + 1) / 2 * PIECES },
                            z0 + if dz == 0 { i } else { (dz + 1) / 2 * PIECES },
                        )
                    };
                    let (a, b) = (side(i), side(i + 1));
                    for row in 0..rows {
                        let [low, high] = [row, row + 1].map(|r| r as f32 / rows as f32);
                        maker.quad(1, inward, [(a, low), (b, low), (b, high), (a, high)]);
                    }
                }
            }
        }
    }
    for vertex in &mut maker.mesh.vertices {
        vertex.normal = vertex.normal.normalize_or(Vec3::Y);
    }
    maker.mesh
}

struct Maker<'a> {
    plan: &'a Plan,
    style: Style,
    mesh: Mesh,
    /// Corners that have been made, by their place in millimetres and the side they are on.
    shared: HashMap<([i32; 3], u8), u32>,
}

impl Maker<'_> {
    /// `corners` are places with their share of the way from the floor to the ceiling.
    fn quad(&mut self, face: usize, normal: Vec3, corners: [(Vec2, f32); 4]) {
        let side = if self.style.round {
            // The texture still changes from the floor to the wall.
            face as u8
        } else {
            let axis = normal.abs().max_position() as u8;
            axis * 2 + u8::from(normal.element_sum() > 0.0)
        };
        let [a, b, c, d] = corners.map(|(at, share)| self.corner(face, side, at, share));
        // Before anything is bent, because a bent corner may lean the other way.
        let [p, q, r, _] = corners.map(|(at, share)| Vec3::new(at.x, share, at.y));
        let out = (q - p).cross(r - p);
        let corners = if out.dot(normal) >= 0.0 {
            [a, b, c, a, c, d]
        } else {
            [a, c, b, a, d, c]
        };
        for triangle in corners.as_chunks::<3>().0 {
            let [a, b, c] = triangle.map(|i| i as usize);
            let vertices = &mut self.mesh.vertices;
            let p = vertices[a].position;
            // As long as the area, so that large triangles count for more.
            let out = (vertices[b].position - p).cross(vertices[c].position - p);
            for corner in [a, b, c] {
                vertices[corner].normal += out;
            }
        }
        self.mesh.indices.extend(corners);
    }

    fn corner(&mut self, face: usize, side: u8, at: Vec2, share: f32) -> u32 {
        let floor = self.plan.floor_at(at);
        let ceiling = self.plan.base + self.style.tall;
        let place = Vec3::new(at.x, floor + (ceiling - floor) * share, at.y);
        let key = ((place * 1000.0).round().as_ivec3().to_array(), side);
        if let Some(index) = self.shared.get(&key) {
            return *index;
        }
        let (texture, cover, color) = self.style.faces[face];
        // Corners are dark, because little light gets there.
        let up = place.y - floor;
        let deep = match face {
            1 => up.min(ceiling - place.y),
            _ => self.wall_distance(at),
        };
        let shade = 1.0 - 0.55 * (-deep / 0.45).exp();
        let index = self.mesh.vertices.len() as u32;
        self.mesh.vertices.push(Vertex {
            position: place + self.bend(place, up),
            sway: texture as u8 as f32,
            normal: Vec3::ZERO,
            leaf: cover,
            color: color * shade,
        });
        self.shared.insert(key, index);
        index
    }

    /// Depends on nothing but the place, so that everything still fits together.
    fn bend(&self, at: Vec3, above_floor: f32) -> Vec3 {
        let wave = |scale: f32, seed: f32| {
            Vec3::from([0.0, 37.0, 71.0].map(|own| noise(at * scale + seed + own) - 0.5)) * 2.0
        };
        let bend = (wave(0.55, 3.0) + wave(1.7, 19.0) * 0.4) * self.style.rough;
        // The floor has to stay where the feet are.
        let free = (above_floor / 1.2).min(1.0);
        Vec3::new(bend.x, bend.y * (free * 1.6 + 0.1), bend.z)
    }

    fn wall_distance(&self, at: Vec2) -> f32 {
        let (x, z) = self.plan.tile_at(at);
        let mut nearest = 9.0f32;
        for dz in -1..=1 {
            for dx in -1..=1 {
                let tile = (x + dx, z + dz);
                if self.plan.is_solid(tile, OPEN) {
                    let offset = (at - self.plan.centre(tile)).abs() - TILE / 2.0;
                    nearest = nearest.min(offset.max(Vec2::ZERO).length());
                }
            }
        }
        nearest
    }
}

/// Smooth, from 0 to 1.
fn noise(at: Vec3) -> f32 {
    let cell = at.floor();
    let part = at - cell;
    let part = part * part * (3.0 - 2.0 * part);
    let corner = |x: i32, y: i32, z: i32| {
        let [x, y, z] = (cell.as_ivec3() + glam::IVec3::new(x, y, z)).to_array();
        random([x, y, z])
    };
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let row = |y, z| mix(corner(0, y, z), corner(1, y, z), part.x);
    let layer = |z| mix(row(0, z), row(1, z), part.y);
    mix(layer(0), layer(1), part.z)
}

/// From 0 to 1, always the same for the same numbers.
pub fn random([x, y, z]: [i32; 3]) -> f32 {
    let mut v = (x as u32).wrapping_mul(73_856_093)
        ^ (y as u32).wrapping_mul(19_349_663)
        ^ (z as u32).wrapping_mul(83_492_791);
    v = v.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    v = ((v >> ((v >> 28) + 4)) ^ v).wrapping_mul(277_803_737);
    ((v >> 22) ^ v) as f32 / u32::MAX as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_lair_is_closed_and_leaves_room_to_walk() {
        for plan in sim::plans() {
            let zone = (plan.zone, plan.cavern());
            let mesh = mesh(plan);
            assert!(mesh.vertices.len() < 60_000, "{zone:?}");
            // Places, whatever side they belong to.
            let mut edges: HashMap<([i32; 3], [i32; 3]), i32> = HashMap::new();
            let key = |i: u32| {
                let at = mesh.vertices[i as usize].position;
                (at * 100.0).round().as_ivec3().to_array()
            };
            for triangle in mesh.indices.as_chunks::<3>().0 {
                for i in 0..3 {
                    let (a, b) = (key(triangle[i]), key(triangle[(i + 1) % 3]));
                    *edges.entry((a.min(b), a.max(b))).or_default() += 1;
                }
            }
            // The deep places of the cave meet others with walls of another number of rows.
            let open = edges.values().filter(|count| **count == 1).count();
            assert!(
                open * 100 < edges.len(),
                "{zone:?}: {open} of {}",
                edges.len()
            );
            for vertex in &mesh.vertices {
                let at = vertex.position;
                let floor = plan.floor_at(Vec2::new(at.x, at.z));
                assert!(at.is_finite() && vertex.normal.is_normalized());
                let deep = Vec2::new(at.x, at.z) - plan.origin();
                assert!(deep.min_element() > -1.0 && deep.max_element() < 49.0);
                assert!(at.y > floor - 0.4, "{zone:?}: a hole in the floor");
            }
        }
    }
}
