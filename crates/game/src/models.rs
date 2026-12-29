//! Meshes made from formulas at load time: the simple shapes that blocks are drawn with, and
//! a few small things on the ground. Plain data, no GPU.

use std::f32::consts::{FRAC_PI_2, TAU};

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};

mod reef;

/// Must match the inputs of shaders/entity.wgsl.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Vertex {
    pub position: Vec3,
    /// How far the wind moves it, in metres.
    pub sway: f32,
    pub normal: Vec3,
    /// How much light shines through it, for leaves.
    pub leaf: f32,
    /// Linear RGB. A shade of grey for shapes, whose blocks bring the color.
    pub color: Vec3,
}

/// What a block looks like. Every shape fills the cube from -1 to 1, except for the hull, which
/// is in metres.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Cube,
    /// The next ones stand upright.
    Cylinder,
    /// Narrower at the top.
    Taper,
    Cone,
    Ball,
    Rock,
    /// The planks of the ship on both sides. Looks along -Z, with the keel at height 0.
    Hull,
    /// The planks that are missing while the ship is a wreck.
    Patch,
    /// Always turns to the camera.
    Card,
}

impl Shape {
    pub const ALL: [Self; 9] = [
        Self::Cube,
        Self::Cylinder,
        Self::Taper,
        Self::Cone,
        Self::Ball,
        Self::Rock,
        Self::Hull,
        Self::Patch,
        Self::Card,
    ];

    pub fn mesh(self) -> Mesh {
        let mut mesh = Mesh::default();
        match self {
            Self::Cube => cube(&mut mesh),
            Self::Cylinder => round(&mut mesh, 12, 1.0, 1.0),
            Self::Taper => round(&mut mesh, 10, 1.0, 0.6),
            Self::Cone => round(&mut mesh, 10, 1.0, 0.0),
            Self::Ball => ball(&mut mesh, 2, |way| way, true),
            Self::Rock => ball(&mut mesh, 2, |way| way * boulder(way), false),
            Self::Hull => hull(&mut mesh, false),
            Self::Patch => hull(&mut mesh, true),
            Self::Card => {
                let corner = |x: f32, y: f32| Vec3::new(x, y, 0.0);
                let corners = [
                    corner(-1.0, -1.0),
                    corner(1.0, -1.0),
                    corner(1.0, 1.0),
                    corner(-1.0, 1.0),
                ];
                mesh.quad(corners, Vec3::Z, Paint::new(Vec3::ONE));
            }
        }
        mesh
    }
}

#[derive(Debug, Default, Clone)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

#[derive(Debug, Clone, Copy)]
struct Paint {
    color: Vec3,
    sway: f32,
    leaf: f32,
}

impl Paint {
    const fn new(color: Vec3) -> Self {
        Self {
            color,
            sway: 0.0,
            leaf: 0.0,
        }
    }
}

impl Mesh {
    fn vertex(&mut self, position: Vec3, normal: Vec3, paint: Paint) -> u32 {
        self.vertices.push(Vertex {
            position,
            sway: paint.sway,
            normal: normal.normalize_or(Vec3::Y),
            leaf: paint.leaf,
            color: paint.color,
        });
        self.vertices.len() as u32 - 1
    }

    /// Counter-clockwise as seen from where the normals point.
    fn triangle(&mut self, corners: [u32; 3]) {
        let [a, b, c] = corners.map(|i| self.vertices[i as usize]);
        let face = (b.position - a.position).cross(c.position - a.position);
        let out = a.normal + b.normal + c.normal;
        let [a, b, c] = corners;
        if face.dot(out) >= 0.0 {
            self.indices.extend([a, b, c]);
        } else {
            self.indices.extend([a, c, b]);
        }
    }

    /// Corners in order around the edge.
    fn quad(&mut self, corners: [Vec3; 4], normal: Vec3, paint: Paint) {
        let [a, b, c, d] = corners.map(|at| self.vertex(at, normal, paint));
        self.triangle([a, b, c]);
        self.triangle([a, c, d]);
    }
}

/// Numbers from 0 to 1 that only depend on what is asked for.
pub fn chance(seed: u32, index: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9) ^ index.wrapping_mul(0x85EB_CA6B);
    x = (x ^ (x >> 15)).wrapping_mul(0x2C1B_3C6D);
    x = (x ^ (x >> 12)).wrapping_mul(0x297A_2D39);
    (x ^ (x >> 15)) as f32 / u32::MAX as f32
}

fn cube(mesh: &mut Mesh) {
    for axis in 0..3 {
        for side in [-1.0, 1.0] {
            let mut normal = Vec3::ZERO;
            normal[axis] = side;
            let (mut u, mut v) = (Vec3::ZERO, Vec3::ZERO);
            u[(axis + 1) % 3] = 1.0;
            v[(axis + 2) % 3] = 1.0;
            let corners = [-u - v, u - v, u + v, v - u].map(|at| at + normal);
            mesh.quad(corners, normal, Paint::new(Vec3::ONE));
        }
    }
}

/// A cylinder or cone along Y with these radii below and above.
fn round(mesh: &mut Mesh, sides: u32, below: f32, above: f32) {
    let paint = Paint::new(Vec3::ONE);
    let way = |i: u32| {
        let (sin, cos) = (i as f32 / sides as f32 * TAU).sin_cos();
        Vec3::new(cos, 0.0, sin)
    };
    let slope = Vec3::Y * ((below - above) / 2.0);
    for i in 0..sides {
        let (a, b) = (way(i), way(i + 1));
        let corners = [
            (a * below - Vec3::Y, a),
            (b * below - Vec3::Y, b),
            (b * above + Vec3::Y, b),
            (a * above + Vec3::Y, a),
        ];
        let [a0, b0, b1, a1] = corners.map(|(at, out)| mesh.vertex(at, out + slope, paint));
        mesh.triangle([a0, b0, b1]);
        if above > 0.0 {
            mesh.triangle([a0, b1, a1]);
        }
        for (y, radius) in [(-1.0, below), (1.0, above)] {
            if radius > 0.0 {
                let up = Vec3::Y * y;
                let corners = [up, a * radius + up, b * radius + up];
                let corners = corners.map(|at| mesh.vertex(at, up, paint));
                mesh.triangle(corners);
            }
        }
    }
}

/// A sphere of triangles that are split `splits` times, moved by `shape`.
fn ball(mesh: &mut Mesh, splits: u32, shape: impl Fn(Vec3) -> Vec3, smooth: bool) {
    let paint = Paint::new(Vec3::ONE);
    sphere(splits, &mut |corners: [Vec3; 3]| {
        let at = corners.map(&shape);
        let flat = (at[1] - at[0]).cross(at[2] - at[0]);
        let middle: Vec3 = corners.iter().sum();
        let flat = if flat.dot(middle) < 0.0 { -flat } else { flat };
        let mut place =
            |i: usize| mesh.vertex(at[i], if smooth { corners[i] } else { flat }, paint);
        let corners = [place(0), place(1), place(2)];
        mesh.triangle(corners);
    });
}

fn sphere(splits: u32, add: &mut dyn FnMut([Vec3; 3])) {
    for x in [-1.0, 1.0] {
        for y in [-1.0, 1.0] {
            for z in [-1.0, 1.0] {
                split([Vec3::X * x, Vec3::Y * y, Vec3::Z * z], splits, add);
            }
        }
    }
}

fn split([a, b, c]: [Vec3; 3], splits: u32, add: &mut dyn FnMut([Vec3; 3])) {
    if splits == 0 {
        add([a, b, c]);
        return;
    }
    let middle = |a: Vec3, b: Vec3| (a + b).normalize();
    let (ab, bc, ca) = (middle(a, b), middle(b, c), middle(c, a));
    for part in [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]] {
        split(part, splits - 1, add);
    }
}

/// Distance from the middle of a boulder to its surface.
fn boulder(way: Vec3) -> f32 {
    let bumps = (way.x * 3.1 + 0.4).sin() * (way.y * 2.7 + 1.9).cos()
        + 0.6 * (way.z * 5.3 + way.x * 2.0).sin()
        + 0.4 * (way.y * 7.1 - way.z * 3.0).sin();
    0.88 + 0.10 * bumps
}

/// Half the length of the hull. The bow is a little further away than the stern.
pub const HULL_HALF_LENGTH: f32 = 4.1;

/// A point on the outside of the starboard side: `along` runs from the bow at 0 to the stern at
/// 1, `up` from the keel at 0 to the rail at 1.
pub fn hull_point(along: f32, up: f32) -> Vec3 {
    // Fine at the bow, full in the middle, and cut off at the stern.
    let full = (1.0 - (1.0 - along).powf(2.6)).powf(0.75) * (1.0 - 0.35 * along.powi(4));
    let half_width = 1.5 * full;
    let rail = 1.75 + 2.1 * (1.0 - along).powf(2.6) + 0.75 * along.powf(3.5);
    let keel = 0.9 * (1.0 - along).powf(5.0) + 0.25 * along.powf(5.0);
    let turn = up * FRAC_PI_2;
    let width = turn.sin().powf(0.75) * (0.92 + 0.08 * up);
    // The stem leans forward.
    let rake = 0.75 * (1.0 - along).powf(6.0) * up;
    Vec3::new(
        half_width * width + 0.05,
        keel + (rail - keel) * (1.0 - turn.cos()).powf(0.85),
        -HULL_HALF_LENGTH + 2.0 * HULL_HALF_LENGTH * along - rake,
    )
}

fn hull(mesh: &mut Mesh, patches: bool) {
    const STRAKES: u32 = 11;
    const LENGTHS: u32 = 5;
    const STEPS: u32 = 5;
    for side in [-1.0, 1.0] {
        for strake in 0..STRAKES {
            for length in 0..LENGTHS {
                let id = strake * LENGTHS + length + if side > 0.0 { 100 } else { 0 };
                // Holes where storms have hit hardest.
                let missing = (4..=9).contains(&strake)
                    && (1..LENGTHS).contains(&length)
                    && chance(17, id) < 0.24;
                if missing != patches {
                    continue;
                }
                // Neighbouring strakes have their joints in different places.
                let shift = (strake % 3) as f32 / 3.0;
                let edge = |i: u32| ((i as f32 - shift) / (LENGTHS as f32 - 1.0)).clamp(0.0, 1.0);
                let (from, to) = (edge(length), edge(length + 1));
                if to - from < 0.01 {
                    continue;
                }
                let low = strake as f32 / STRAKES as f32;
                let high = (strake as f32 + 1.0) / STRAKES as f32;
                let shade = 0.70 + 0.45 * chance(5, id);
                let paint = Paint::new(Vec3::splat(if patches { shade * 1.35 } else { shade }));
                let mirrored = |p: Vec3| Vec3::new(p.x * side, p.y, p.z);
                for step in 0..STEPS {
                    let at = |i: u32| {
                        let t = from + (to - from) * i as f32 / STEPS as f32;
                        // A narrow gap between the ends.
                        t.clamp(from + 0.0015, to - 0.0015)
                    };
                    let (a, b) = (at(step), at(step + 1));
                    let out = |along: f32, up: f32| {
                        let along = along.clamp(0.02, 0.98);
                        let up = up.clamp(0.04, 0.96);
                        let forward = hull_point(along + 0.01, up) - hull_point(along - 0.01, up);
                        let rise = hull_point(along, up + 0.03) - hull_point(along, up - 0.03);
                        let out = rise.cross(forward);
                        let out = if out.x < 0.0 { -out } else { out };
                        out.normalize_or(Vec3::X)
                    };
                    // Every plank overlaps the one below it.
                    let lift = [
                        (a, low, 0.045),
                        (b, low, 0.045),
                        (b, high, 0.0),
                        (a, high, 0.0),
                    ];
                    let corners = lift.map(|(along, up, thick)| {
                        let normal = out(along, up);
                        (hull_point(along, up) + normal * thick, normal)
                    });
                    let outer = corners.map(|(p, n)| mesh.vertex(mirrored(p), mirrored(n), paint));
                    mesh.triangle([outer[0], outer[1], outer[2]]);
                    mesh.triangle([outer[0], outer[2], outer[3]]);
                    let dark = Paint::new(paint.color * 0.7);
                    let inner = corners
                        .map(|(p, n)| mesh.vertex(mirrored(p - n * 0.06), -mirrored(n), dark));
                    mesh.triangle([inner[0], inner[1], inner[2]]);
                    mesh.triangle([inner[0], inner[2], inner[3]]);
                    // The lower edge, whose shadow makes the planks stand out.
                    let edge = [
                        corners[0].0,
                        corners[1].0,
                        corners[1].0 - corners[1].1 * 0.10,
                        corners[0].0 - corners[0].1 * 0.10,
                    ];
                    mesh.quad(edge.map(mirrored), Vec3::NEG_Y, dark);
                }
            }
        }
    }
}

/// Small things on the ground that are not worth a model of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Small {
    Creeper,
    Pebbles,
    Staghorn,
    BrainCoral,
    FanCoral,
    Sponge,
    Kelp,
    Seagrass,
}

impl Small {
    /// In the order of [`crate::flora::Plant`].
    pub const ALL: [Self; 8] = [
        Self::Creeper,
        Self::Pebbles,
        Self::Staghorn,
        Self::BrainCoral,
        Self::FanCoral,
        Self::Sponge,
        Self::Kelp,
        Self::Seagrass,
    ];

    /// The surface in shaders/plant_form.wgsl.
    pub fn surface(self) -> f32 {
        match self {
            Self::Creeper | Self::Kelp | Self::Seagrass => -1.0,
            Self::Pebbles => -3.0,
            Self::Staghorn | Self::BrainCoral | Self::FanCoral | Self::Sponge => -4.0,
        }
    }

    /// `detail` is 0 for the finest mesh and 2 for the simplest.
    pub fn mesh(self, detail: usize) -> Mesh {
        let mut mesh = Mesh::default();
        match self {
            Self::Staghorn => reef::staghorn(&mut mesh, detail),
            Self::BrainCoral => reef::brain(&mut mesh, detail),
            Self::FanCoral => reef::fan(&mut mesh, detail),
            Self::Sponge => reef::sponge(&mut mesh, detail),
            Self::Kelp => reef::ribbons(&mut mesh, detail, &reef::KELP),
            Self::Seagrass => reef::ribbons(&mut mesh, detail, &reef::SEAGRASS),
            Self::Creeper => {
                for i in 0..[14, 8, 5][detail] {
                    let turn = chance(61, i) * TAU;
                    let out = 0.1 + 0.6 * chance(62, i);
                    let at = Vec3::new(turn.cos() * out, 0.03, turn.sin() * out);
                    let color = Vec3::new(0.10, 0.27, 0.05) * (0.8 + 0.5 * chance(63, i));
                    broad_leaf(&mut mesh, at, turn * 3.0, 0.35, 0.16, color);
                }
            }
            Self::Pebbles => {
                for i in 0..[5, 3, 2][detail] {
                    let turn = chance(71, i) * TAU;
                    let out = 0.5 * chance(72, i);
                    let at = Vec3::new(turn.cos() * out, 0.0, turn.sin() * out);
                    let size = 0.05 + 0.10 * chance(73, i);
                    let color =
                        Vec3::splat(0.22 + 0.16 * chance(74, i)) * Vec3::new(1.05, 1.0, 0.9);
                    let paint = Paint::new(color);
                    sphere(1, &mut |corners| {
                        let place = corners.map(|way| {
                            at + way * boulder(way + at) * size * Vec3::new(1.3, 0.7, 1.0)
                        });
                        let normal: Vec3 = corners.iter().sum();
                        let corners = place.map(|p| mesh.vertex(p, normal, paint));
                        mesh.triangle(corners);
                    });
                }
            }
        }
        mesh
    }
}

fn broad_leaf(mesh: &mut Mesh, from: Vec3, turn: f32, up: f32, length: f32, color: Vec3) {
    let out = Vec3::new(turn.cos(), 0.0, turn.sin());
    let side = Vec3::new(-turn.sin(), 0.0, turn.cos());
    let point = |t: f32| from + (out * t + Vec3::Y * (up * 1.5 * t - up * 1.25 * t * t)) * length;
    let widths = [0.02, 0.17, 0.25, 0.20, 0.0];
    let mut last: Option<[u32; 3]> = None;
    for (i, width) in widths.into_iter().enumerate() {
        let t = i as f32 / (widths.len() - 1) as f32;
        let paint = |shade: f32| Paint {
            color: color * shade * (0.7 + 0.5 * t),
            sway: 0.06 * t * length,
            leaf: 0.7,
        };
        let across = side * (width * length);
        // Folded along the middle.
        let lift = Vec3::Y * (width * length * 0.45);
        let row = [
            mesh.vertex(point(t) - across + lift, Vec3::Y + side * 0.6, paint(1.1)),
            mesh.vertex(point(t), Vec3::Y, paint(0.75)),
            mesh.vertex(point(t) + across + lift, Vec3::Y - side * 0.6, paint(1.1)),
        ];
        if let Some(last) = last {
            for i in 0..2 {
                mesh.triangle([last[i], last[i + 1], row[i + 1]]);
                mesh.triangle([last[i], row[i + 1], row[i]]);
            }
        }
        last = Some(row);
    }
}

/// A stable direction for something that stands at a place.
pub fn turn_at(at: Vec2) -> f32 {
    chance(at.x.to_bits(), at.y.to_bits()) * TAU
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(name: &str, mesh: &Mesh, limit: usize) {
        assert!(
            !mesh.indices.is_empty() && mesh.indices.len().is_multiple_of(3),
            "{name}"
        );
        assert!(
            mesh.indices.len() / 3 <= limit,
            "{name}: {}",
            mesh.indices.len() / 3
        );
        assert!(
            mesh.indices
                .iter()
                .all(|i| (*i as usize) < mesh.vertices.len())
        );
        for vertex in &mesh.vertices {
            assert!(
                vertex.position.is_finite() && vertex.normal.is_normalized(),
                "{name}"
            );
            assert!(vertex.color.min_element() >= 0.0, "{name}");
        }
    }

    #[test]
    fn shapes_are_closed_enough_and_fill_their_cube() {
        for shape in Shape::ALL {
            let mesh = shape.mesh();
            check(&format!("{shape:?}"), &mesh, 4000);
            if matches!(shape, Shape::Hull | Shape::Patch) {
                continue;
            }
            let largest = (mesh.vertices.iter())
                .map(|v| v.position.abs().max_element())
                .fold(0.0, f32::max);
            assert!((0.85..=1.1).contains(&largest), "{shape:?}: {largest}");
        }
    }

    #[test]
    fn small_things_get_cheaper_with_distance() {
        for small in Small::ALL {
            let counts = [0, 1, 2].map(|detail| {
                let mesh = small.mesh(detail);
                check(&format!("{small:?}"), &mesh, 1300);
                mesh.indices.len()
            });
            assert!(counts.is_sorted_by(|a, b| a > b), "{small:?}: {counts:?}");
        }
    }

    #[test]
    fn the_hull_is_symmetrical_and_as_long_as_it_says() {
        let mesh = Shape::Hull.mesh();
        let side = |sign: f32| {
            (mesh.vertices.iter())
                .map(|v| v.position.x * sign)
                .fold(0.0, f32::max)
        };
        assert!((side(1.0) - side(-1.0)).abs() < 0.1);
        let ends = mesh.vertices.iter().map(|v| v.position.z.abs());
        let end = ends.fold(0.0, f32::max);
        assert!(
            (HULL_HALF_LENGTH..HULL_HALF_LENGTH + 1.0).contains(&end),
            "{end}"
        );
    }
}
