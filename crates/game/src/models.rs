//! Meshes made from formulas at load time: the simple shapes that blocks are drawn with, and
//! the plants. Plain data, no GPU.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bytemuck::{Pod, Zeroable};
use glam::{Quat, Vec2, Vec3};

/// Must match the inputs of shaders/entity.wgsl and shaders/plant.wgsl.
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

    /// A round stem through `points` with a radius at each.
    fn tube(&mut self, points: &[(Vec3, f32)], sides: u32, paint: impl Fn(f32) -> Paint) {
        let mut last = Vec::new();
        for (i, &(at, radius)) in points.iter().enumerate() {
            let before = points[i.saturating_sub(1)].0;
            let after = points[(i + 1).min(points.len() - 1)].0;
            let along = (after - before).normalize_or(Vec3::Y);
            let across = along.any_orthonormal_vector();
            let other = along.cross(across);
            let paint = paint(i as f32 / (points.len() - 1) as f32);
            let ring: Vec<u32> = (0..sides)
                .map(|side| {
                    let (sin, cos) = (side as f32 / sides as f32 * TAU).sin_cos();
                    let out = across * cos + other * sin;
                    self.vertex(at + out * radius, out, paint)
                })
                .collect();
            for side in 0..last.len() {
                let next = (side + 1) % last.len();
                self.triangle([last[side], last[next], ring[next]]);
                self.triangle([last[side], ring[next], ring[side]]);
            }
            last = ring;
        }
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

/// Everything that grows, and the rocks. Each has a mesh per level of detail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plant {
    Palm,
    LeaningPalm,
    Tree,
    TallTree,
    Boulder,
    Stump,
    Grass,
    Fern,
    BroadLeaf,
    Bush,
    Creeper,
    Pebbles,
}

/// Near, middle and far.
pub const DETAILS: usize = 3;

impl Plant {
    pub const ALL: [Self; 12] = [
        Self::Palm,
        Self::LeaningPalm,
        Self::Tree,
        Self::TallTree,
        Self::Boulder,
        Self::Stump,
        Self::Grass,
        Self::Fern,
        Self::BroadLeaf,
        Self::Bush,
        Self::Creeper,
        Self::Pebbles,
    ];

    /// `detail` is 0 for the finest mesh.
    pub fn mesh(self, detail: usize) -> Mesh {
        let mut mesh = Mesh::default();
        match self {
            Self::Palm => palm(&mut mesh, detail, 7.2, 0.9, 1),
            Self::LeaningPalm => palm(&mut mesh, detail, 6.2, 2.8, 2),
            Self::Tree => tree(&mut mesh, detail, 4.6, 2.5, 3),
            Self::TallTree => tree(&mut mesh, detail, 7.0, 2.9, 4),
            Self::Boulder => {
                let grey = Vec3::new(0.27, 0.25, 0.22);
                let splits = [3, 2, 1][detail];
                for (at, size, turn) in [
                    (Vec3::new(0.0, 0.35, 0.0), Vec3::new(1.0, 0.95, 0.85), 0.0),
                    (Vec3::new(0.75, 0.10, 0.35), Vec3::new(0.5, 0.45, 0.55), 1.9),
                ] {
                    let turn = Quat::from_rotation_y(turn);
                    sphere(splits, &mut |corners| {
                        let place = corners.map(|way| at + turn * (way * boulder(way) * size));
                        let normal = (place[1] - place[0]).cross(place[2] - place[0]);
                        let out = turn * corners.iter().sum::<Vec3>();
                        let normal = if normal.dot(out) < 0.0 {
                            -normal
                        } else {
                            normal
                        };
                        let low = (place[0].y * 0.7).clamp(-0.3, 0.3);
                        let paint = Paint::new(grey * (0.95 + low));
                        let corners = place.map(|p| mesh.vertex(p, normal, paint));
                        mesh.triangle(corners);
                    });
                }
            }
            Self::Stump => {
                let bark = Paint::new(Vec3::new(0.12, 0.075, 0.04));
                let ring = [(-0.2, 0.36), (0.0, 0.30), (0.42, 0.24)];
                let ring = ring.map(|(y, r)| (Vec3::Y * y, r));
                mesh.tube(&ring, 9, |_| bark);
                let wood = Paint::new(Vec3::new(0.50, 0.33, 0.17));
                let top = |i: u32| {
                    let (sin, cos) = (i as f32 / 9.0 * TAU).sin_cos();
                    Vec3::new(cos * 0.24, 0.42, sin * 0.24)
                };
                for i in 0..9 {
                    let corners = [Vec3::Y * 0.43, top(i), top(i + 1)];
                    let corners = corners.map(|p| mesh.vertex(p, Vec3::Y, wood));
                    mesh.triangle(corners);
                }
            }
            Self::Grass => {
                for i in 0..[16, 9, 5][detail] {
                    let turn = chance(21, i) * TAU;
                    let way = Vec3::new(turn.cos(), 0.0, turn.sin());
                    let base = way * (0.05 + 0.30 * chance(22, i));
                    let height = 0.28 + 0.42 * chance(23, i);
                    let tint = 0.75 + 0.5 * chance(24, i);
                    let color = Vec3::new(0.135, 0.25, 0.045) * tint;
                    let bend = way * height * (0.25 + 0.4 * chance(25, i));
                    let wide = 0.016 + 0.05 * detail as f32 * 0.4;
                    blade(&mut mesh, base, base + Vec3::Y * height + bend, wide, color);
                }
            }
            Self::Fern => {
                for i in 0..[9, 6, 4][detail] {
                    let turn = i as f32 * 2.4;
                    let rise = 0.75 + 0.5 * chance(31, i);
                    let color = Vec3::new(0.06, 0.20, 0.035) * (0.8 + 0.5 * chance(32, i));
                    let pairs = [11, 6, 3][detail];
                    let length = 0.95 + 0.35 * chance(33, i);
                    frond(
                        &mut mesh,
                        Vec3::Y * 0.05,
                        turn,
                        rise,
                        length,
                        0.24,
                        pairs,
                        color,
                    );
                }
            }
            Self::BroadLeaf => {
                for i in 0..[9, 7, 4][detail] {
                    let turn = i as f32 * 2.4;
                    let up = 0.5 + 0.6 * chance(41, i);
                    let length = 0.7 + 0.5 * chance(42, i);
                    let color = Vec3::new(0.05, 0.21, 0.05) * (0.7 + 0.7 * chance(43, i));
                    broad_leaf(&mut mesh, Vec3::Y * 0.1, turn, up, length, color);
                }
            }
            Self::Bush => {
                let color = Vec3::new(0.055, 0.17, 0.035);
                for i in 0..3 {
                    let turn = i as f32 * 2.1;
                    let at = Vec3::new(turn.cos() * 0.4, 0.45 + 0.15 * i as f32, turn.sin() * 0.4);
                    crown(
                        &mut mesh,
                        detail,
                        at,
                        0.62,
                        [70, 28, 0][detail],
                        50 + i,
                        color,
                    );
                }
            }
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

/// One blade of grass that ends in a point.
fn blade(mesh: &mut Mesh, from: Vec3, to: Vec3, half_width: f32, color: Vec3) {
    let along = to - from;
    let across = along.cross(Vec3::Y).normalize_or(Vec3::X) * half_width;
    let middle = from + along * 0.55 + Vec3::Y * along.length() * 0.10;
    let paint = |shade: f32, sway: f32| Paint {
        color: color * shade,
        sway,
        leaf: 0.6,
    };
    // Lit like the ground it grows on, which hides that it is only a few triangles.
    let normal = Vec3::Y + across * 4.0;
    let low = paint(0.45, 0.0);
    let half = paint(0.9, 0.03);
    let a = mesh.vertex(from - across, normal, low);
    let b = mesh.vertex(from + across, normal, low);
    let c = mesh.vertex(middle + across * 0.8, normal, half);
    let d = mesh.vertex(middle - across * 0.8, normal, half);
    let tip = mesh.vertex(to, normal, paint(1.3, 0.08));
    mesh.triangle([a, b, c]);
    mesh.triangle([a, c, d]);
    mesh.triangle([d, c, tip]);
}

/// A leaf with a stem in the middle and a row of leaflets on either side.
#[expect(clippy::too_many_arguments, reason = "they only describe one leaf")]
fn frond(
    mesh: &mut Mesh,
    from: Vec3,
    turn: f32,
    rise: f32,
    length: f32,
    width: f32,
    pairs: u32,
    color: Vec3,
) {
    let out = Vec3::new(turn.cos(), 0.0, turn.sin());
    let side = Vec3::new(-turn.sin(), 0.0, turn.cos());
    // Goes up first and then hangs down under its own weight.
    let point = |t: f32| {
        let fall = t * t * (0.55 + rise * 0.75);
        from + (out * (t - 0.12 * t * t) + Vec3::Y * (rise * t - fall)) * length
    };
    let paint = |t: f32, shade: f32| Paint {
        color: color * shade * (0.7 + 0.5 * t),
        sway: 0.10 * t * t * length,
        leaf: 0.8,
    };
    let stem = Vec3::new(1.5, 1.05, 0.9);
    let steps = (pairs / 2).max(3);
    let thick = 0.012 * length;
    for i in 0..steps {
        let (a, b) = (i as f32 / steps as f32, (i + 1) as f32 / steps as f32);
        let (from, to) = (point(a), point(b));
        let wide = |t: f32| side * (thick * (1.15 - t));
        let mut low = paint(a, 1.0);
        low.color *= stem;
        let mut high = paint(b, 1.0);
        high.color *= stem;
        let corners = [
            mesh.vertex(from - wide(a), Vec3::Y, low),
            mesh.vertex(from + wide(a), Vec3::Y, low),
            mesh.vertex(to + wide(b), Vec3::Y, high),
            mesh.vertex(to - wide(b), Vec3::Y, high),
        ];
        mesh.triangle([corners[0], corners[1], corners[2]]);
        mesh.triangle([corners[0], corners[2], corners[3]]);
    }
    for i in 0..pairs {
        let t = 0.14 + 0.86 * (i as f32 + 0.5) / pairs as f32;
        let along = (point((t + 0.05).min(1.0)) - point(t - 0.05)).normalize();
        let up = side.cross(along).normalize();
        let up = if up.y < 0.0 { -up } else { up };
        // Longest a third of the way out.
        let reach = width * length * (PI * (0.12 + 0.86 * t)).sin().powf(0.6);
        // They touch when there are many, and close the gaps when there are few.
        let half = 0.62 * length * 0.86 / pairs as f32;
        for way in [-1.0, 1.0] {
            let root = point(t);
            let droop = 0.45 + 0.25 * chance(pairs, i);
            let tip = root + (side * way * 0.9 + along * 0.55 - up * droop) * reach;
            let shade = 0.85 + 0.35 * chance(pairs + 7, i * 2 + u32::from(way > 0.0));
            let normal = up + side * way * 0.35;
            let corners = [
                mesh.vertex(root - along * half, normal, paint(t, shade * 0.8)),
                mesh.vertex(root + along * half, normal, paint(t, shade * 0.8)),
                mesh.vertex(tip, normal - Vec3::Y * 0.3, paint(t, shade * 1.15)),
            ];
            mesh.triangle(corners);
        }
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

fn palm(mesh: &mut Mesh, detail: usize, height: f32, lean: f32, seed: u32) {
    let trunk = |t: f32| {
        Vec3::new(
            lean * t * t,
            height * t - 0.4 * (1.0 - t),
            0.25 * (t * 3.0).sin(),
        )
    };
    let sides = [9, 6, 3][detail];
    let rings = [26, 8, 2][detail];
    let points: Vec<_> = (0..=rings)
        .map(|i| {
            let t = i as f32 / rings as f32;
            // Every old leaf has left a ring.
            let bump = if detail == 0 && i % 2 == 0 { 1.12 } else { 1.0 };
            let foot = 0.10 * (1.0 - t).powi(8);
            (trunk(t), (0.17 - 0.06 * t + foot) * bump)
        })
        .collect();
    mesh.tube(&points, sides, |t| {
        let ring = if ((t * rings as f32) as u32).is_multiple_of(2) {
            1.0
        } else {
            0.78
        };
        Paint {
            color: Vec3::new(0.27, 0.205, 0.14) * ring,
            sway: 0.12 * t * t,
            leaf: 0.0,
        }
    });
    let top = trunk(1.0);
    let fronds = [17, 13, 8][detail];
    let first = mesh.vertices.len();
    for i in 0..fronds {
        let turn = i as f32 * 2.399 + chance(seed, i) * 0.3;
        // The young ones stand up, the old ones hang down.
        let age = i as f32 / fronds as f32;
        let rise = 1.25 - 1.55 * age;
        let green = Vec3::new(0.075, 0.20, 0.035).lerp(Vec3::new(0.21, 0.22, 0.06), age * age);
        let length = 2.7 + 0.6 * chance(seed + 9, i);
        let pairs = [20, 9, 3][detail];
        frond(mesh, top, turn, rise, length, 0.27, pairs, green);
    }
    for vertex in &mut mesh.vertices[first..] {
        vertex.sway += 0.12;
    }
    if detail == 0 {
        for i in 0..5 {
            let turn = i as f32 * TAU / 5.0;
            let at = top + Vec3::new(turn.cos() * 0.2, -0.22, turn.sin() * 0.2);
            let paint = Paint {
                sway: 0.12,
                ..Paint::new(Vec3::new(0.16, 0.12, 0.04))
            };
            sphere(1, &mut |corners| {
                let corners = corners.map(|way| mesh.vertex(at + way * 0.13, way, paint));
                mesh.triangle(corners);
            });
        }
    }
}

fn tree(mesh: &mut Mesh, detail: usize, height: f32, spread: f32, seed: u32) {
    let bark = |t: f32| Paint {
        color: Vec3::new(0.105, 0.075, 0.05) * (0.8 + 0.4 * t),
        sway: 0.03 * t,
        leaf: 0.0,
    };
    let sides = [9, 6, 3][detail];
    let foot = Vec3::Y * -0.4;
    let knee = Vec3::new(0.18, height * 0.45, 0.10);
    let head = Vec3::new(-0.05, height, 0.0);
    let stem = [
        (foot, 0.60),
        (Vec3::new(0.03, 0.35, 0.0), 0.36),
        (knee, 0.27),
        (head, 0.15),
    ];
    mesh.tube(&stem, sides, bark);
    let blobs = [8, 6, 3][detail];
    for i in 0..blobs {
        let turn = i as f32 * 2.4;
        let out = spread
            * if i == 0 {
                0.0
            } else {
                0.62 + 0.25 * chance(seed, i)
            };
        let up =
            height + spread * (0.45 - 0.55 * chance(seed + 3, i)) + if i == 0 { 0.7 } else { 0.0 };
        let at = Vec3::new(turn.cos() * out, up, turn.sin() * out);
        if detail < 2 && i > 0 {
            let start = knee.lerp(head, 0.3 + 0.6 * chance(seed + 5, i));
            mesh.tube(
                &[
                    (start, 0.12),
                    (start.lerp(at, 0.55) - Vec3::Y * 0.2, 0.08),
                    (at, 0.03),
                ],
                5,
                bark,
            );
        }
        let size =
            spread * (0.50 + 0.16 * chance(seed + 7, i)) * if detail == 2 { 1.35 } else { 1.0 };
        let tint = 0.75 + 0.55 * chance(seed + 11, i);
        let color = Vec3::new(0.05, 0.155, 0.03) * tint;
        let leaves = [150, 42, 0][detail];
        crown(mesh, detail, at, size, leaves, seed * 31 + i, color);
    }
}

/// A round mass of leaves: a dark core with leaves standing out of it.
fn crown(mesh: &mut Mesh, detail: usize, at: Vec3, size: f32, leaves: u32, seed: u32, color: Vec3) {
    let flat = Vec3::new(1.0, 0.72, 1.0);
    let splits = if detail == 0 { 2 } else { 1 };
    let core = if leaves == 0 { 1.0 } else { 0.80 };
    let paint = |way: Vec3, shade: f32, sway: f32| Paint {
        // Little light gets in from below.
        color: color * shade * (0.62 + 0.55 * way.y),
        sway,
        leaf: 0.55,
    };
    sphere(splits, &mut |corners| {
        let corners = corners.map(|way| {
            let bumps = 1.0 + 0.16 * (way.x * 5.0 + seed as f32).sin() * (way.z * 6.0).cos();
            let place = at + way * flat * size * core * bumps;
            mesh.vertex(place, way, paint(way, 0.75, 0.06))
        });
        mesh.triangle(corners);
    });
    for i in 0..leaves {
        // Evenly over the whole sphere.
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / leaves as f32;
        let turn = i as f32 * 2.399 + seed as f32;
        let ring = (1.0 - y * y).sqrt();
        let way = Vec3::new(ring * turn.cos(), y, ring * turn.sin());
        let wild = |k: u32| chance(seed + k, i) - 0.5;
        let along = (way * 0.6 + Vec3::new(wild(1), wild(2) - 0.25, wild(3)) * 1.9).normalize();
        let across = along.cross(way + Vec3::splat(0.01)).normalize_or(Vec3::X);
        let length =
            size * (0.24 + 0.16 * chance(seed + 4, i)) * if detail == 1 { 1.7 } else { 1.0 };
        let root = at + way * flat * size * (0.74 + 0.22 * chance(seed + 5, i));
        let shade = 0.8 + 0.9 * chance(seed + 6, i);
        let half = across * length * 0.30;
        let normal = way + across * 0.2;
        let corners = [
            mesh.vertex(root, normal, paint(way, shade * 0.8, 0.07)),
            mesh.vertex(
                root + along * length * 0.45 + half,
                normal,
                paint(way, shade, 0.09),
            ),
            mesh.vertex(
                root + along * length,
                normal,
                paint(way, shade * 1.15, 0.11),
            ),
            mesh.vertex(
                root + along * length * 0.45 - half,
                normal,
                paint(way, shade, 0.09),
            ),
        ];
        mesh.triangle([corners[0], corners[1], corners[2]]);
        mesh.triangle([corners[0], corners[2], corners[3]]);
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
    fn plants_get_cheaper_with_distance() {
        for plant in Plant::ALL {
            let count = |detail| plant.mesh(detail).indices.len() / 3;
            for detail in 0..DETAILS {
                check(&format!("{plant:?} {detail}"), &plant.mesh(detail), 4000);
            }
            assert!(count(1) <= count(0) && count(2) <= count(1), "{plant:?}");
            assert!(count(2) <= 260, "{plant:?}: {}", count(2));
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
