//! What grows on the sea floor.

use std::f32::consts::TAU;

use glam::{Quat, Vec3};

use super::{Mesh, Paint, chance, sphere};

/// A tube through these points, with a radius and a shade at each.
fn tube(mesh: &mut Mesh, points: &[(Vec3, f32, Vec3)], sides: u32, sway: f32) {
    let mut last: Option<Vec<u32>> = None;
    for (i, &(at, radius, color)) in points.iter().enumerate() {
        let next = points[(i + 1).min(points.len() - 1)].0;
        let along = (next - points[i.saturating_sub(1)].0).normalize_or(Vec3::Y);
        let turn = Quat::from_rotation_arc(Vec3::Y, along);
        let ring: Vec<u32> = (0..=sides)
            .map(|side| {
                let (sin, cos) = (side as f32 / sides as f32 * TAU).sin_cos();
                let out = turn * Vec3::new(cos, 0.0, sin);
                let paint = Paint {
                    color,
                    sway: sway * at.y,
                    leaf: 0.0,
                };
                mesh.vertex(at + out * radius, out + along * 0.2, paint)
            })
            .collect();
        if let Some(last) = last {
            for side in 0..sides as usize {
                mesh.triangle([last[side], last[side + 1], ring[side + 1]]);
                mesh.triangle([last[side], ring[side + 1], ring[side]]);
            }
        }
        last = Some(ring);
    }
}

/// Twigs that fork again and again, pale at their tips.
pub fn staghorn(mesh: &mut Mesh, detail: usize) {
    const BASE: Vec3 = Vec3::new(0.38, 0.19, 0.10);
    const TIP: Vec3 = Vec3::new(0.92, 0.72, 0.55);
    fn grow(mesh: &mut Mesh, from: Vec3, way: Vec3, depth: u32, id: u32, sides: u32) {
        let length = 0.20 + 0.10 * chance(81, id);
        let radius = 0.017 + 0.011 * depth as f32;
        let end = from + way * length;
        let bend = from.lerp(end, 0.5) + Vec3::Y * 0.015;
        let shade = |height: f32| BASE.lerp(TIP, (height * 1.25).clamp(0.0, 1.0).powi(2));
        let tip = if depth == 0 { 0.4 } else { 0.85 };
        let points = [
            (from, radius, shade(from.y)),
            (bend, radius * 0.92, shade(bend.y)),
            (end, radius * tip, shade(end.y + 0.1)),
        ];
        tube(mesh, &points, sides, 0.0);
        if depth == 0 {
            return;
        }
        for fork in 0..2 + u32::from(chance(82, id) < 0.4) {
            let own = id * 5 + fork + 1;
            let spin = Quat::from_axis_angle(way, (fork as f32 + chance(83, own)) * TAU / 2.5);
            let aside = way.any_orthonormal_vector();
            let way = (way + spin * aside * 0.75 + Vec3::Y * 0.25).normalize();
            grow(mesh, end - way * 0.01, way, depth - 1, own, sides);
        }
    }
    let (stems, depth, sides) = [(5, 2, 5), (4, 2, 3), (4, 1, 3)][detail];
    for stem in 0..stems {
        let turn = (stem as f32 + 0.6 * chance(84, stem)) / stems as f32 * TAU;
        let way = Vec3::new(turn.cos() * 0.8, 0.75, turn.sin() * 0.8).normalize();
        grow(
            mesh,
            way * 0.04 - Vec3::Y * 0.05,
            way,
            depth,
            stem + 1,
            sides,
        );
    }
}

/// A boulder with winding furrows.
pub fn brain(mesh: &mut Mesh, detail: usize) {
    sphere([3, 2, 1][detail], &mut |corners| {
        if corners.iter().all(|way| way.y < -0.35) {
            return;
        }
        let furrow = |way: Vec3| {
            let bend = (way.y * 7.0 + way.x * 3.0).sin() + (way.z * 6.0).cos();
            (way.x * 15.0 + way.z * 5.0 + 1.8 * bend).sin()
        };
        let corners = corners.map(|way| {
            let bump = furrow(way);
            let color =
                Vec3::new(0.36, 0.34, 0.13).lerp(Vec3::new(0.70, 0.64, 0.30), 0.5 + 0.5 * bump);
            let size = 0.42 * (1.0 + 0.035 * bump + 0.07 * (way.x * 2.0 + 1.0).sin());
            let at = way * size * Vec3::new(1.1, 0.8, 1.0) + Vec3::Y * 0.08;
            mesh.vertex(at, way, Paint::new(color))
        });
        mesh.triangle(corners);
    });
}

/// A flat fan of fine branches that sways as one.
pub fn fan(mesh: &mut Mesh, detail: usize) {
    const COLOR: Vec3 = Vec3::new(0.52, 0.10, 0.34);
    let (ribs, sides) = [(15, 3), (9, 3), (6, 3)][detail];
    for rib in 0..ribs {
        let lean = (rib as f32 + 0.5) / ribs as f32 * 2.0 - 1.0;
        let length = (0.95 - 0.35 * lean * lean) * (0.85 + 0.25 * chance(91, rib));
        let steps = [5, 4, 3][detail];
        let point = |t: f32| {
            let angle = lean * (0.35 + 0.85 * t);
            let wave = 0.035 * (t * 9.0 + rib as f32 * 2.0).sin();
            Vec3::new(
                angle.sin() * length * t + wave,
                angle.cos() * length * t,
                wave * 0.8,
            )
        };
        let points: Vec<_> = (0..=steps)
            .map(|step| {
                let t = step as f32 / steps as f32;
                let wide = [1.0, 1.5, 2.1][detail];
                (
                    point(t),
                    (0.017 - 0.011 * t) * wide,
                    COLOR * (0.7 + 0.8 * t),
                )
            })
            .collect();
        tube(mesh, &points, sides, 0.05);
        // Twigs that join the ribs into a net.
        for twig in 0..[4, 2, 0][detail] {
            let t = 0.35 + 0.17 * twig as f32;
            let side = if (rib + twig) % 2 == 0 { 1.0 } else { -1.0 };
            let from = point(t);
            let to = from + Vec3::new(side * 0.10, 0.09, 0.0);
            let shade = COLOR * (0.9 + 0.5 * t);
            tube(
                mesh,
                &[(from, 0.008, shade), (to, 0.004, shade * 1.2)],
                3,
                0.05,
            );
        }
    }
}

/// Hollow pipes side by side.
pub fn sponge(mesh: &mut Mesh, detail: usize) {
    const COLOR: Vec3 = Vec3::new(0.80, 0.47, 0.08);
    let sides = [9, 6, 4][detail];
    for pipe in 0..[6, 5, 3][detail] {
        let turn = pipe as f32 * 2.4;
        let out = 0.05 + 0.17 * (pipe as f32 / 6.0).sqrt();
        let foot = Vec3::new(turn.cos() * out, -0.05, turn.sin() * out);
        let high = 0.30 + 0.45 * chance(95, pipe);
        let wide = 0.055 + 0.03 * chance(96, pipe);
        let top = foot + Vec3::new(foot.x * 0.7, high, foot.z * 0.7);
        let middle = foot.lerp(top, 0.55);
        let points = [
            (foot, wide * 0.7, COLOR * 0.55),
            (middle, wide * 0.95, COLOR * 0.85),
            (top, wide * 1.1, COLOR * 1.15),
            (top + Vec3::Y * 0.012, wide * 0.8, COLOR * 1.2),
            (top - Vec3::Y * 0.10, wide * 0.5, COLOR * 0.08),
        ];
        // The last ring lies inside, so its walls look inwards.
        tube(mesh, &points[..4], sides, 0.0);
        let lid = Paint::new(COLOR * 0.07);
        let middle = mesh.vertex(top + Vec3::Y * 0.008, Vec3::Y, lid);
        let ring: Vec<u32> = (0..=sides)
            .map(|side| {
                let (sin, cos) = (side as f32 / sides as f32 * TAU).sin_cos();
                let at = top + Vec3::new(cos * wide * 0.82, 0.008, sin * wide * 0.82);
                mesh.vertex(at, Vec3::Y, lid)
            })
            .collect();
        for side in 0..sides as usize {
            mesh.triangle([middle, ring[side], ring[side + 1]]);
        }
    }
}

/// Long leaves that stand upright in the water.
pub struct Ribbons {
    count: [u32; 3],
    steps: [u32; 3],
    height: f32,
    width: f32,
    spread: f32,
    sway: f32,
    color: Vec3,
}

pub const KELP: Ribbons = Ribbons {
    count: [22, 12, 7],
    steps: [12, 7, 4],
    height: 3.4,
    width: 0.050,
    spread: 0.42,
    sway: 0.40,
    color: Vec3::new(0.27, 0.25, 0.045),
};
pub const SEAGRASS: Ribbons = Ribbons {
    count: [26, 16, 8],
    steps: [4, 3, 2],
    height: 0.55,
    width: 0.022,
    spread: 0.45,
    sway: 0.10,
    color: Vec3::new(0.10, 0.27, 0.07),
};

pub fn ribbons(mesh: &mut Mesh, detail: usize, look: &Ribbons) {
    let steps = look.steps[detail];
    for leaf in 0..look.count[detail] {
        let turn = chance(101, leaf) * TAU;
        let out = Vec3::new(turn.cos(), 0.0, turn.sin());
        let side = Vec3::new(-turn.sin(), 0.0, turn.cos());
        let foot = out * (look.spread * chance(102, leaf).sqrt());
        let height = look.height * (0.55 + 0.45 * chance(103, leaf));
        let shade = look.color * (0.75 + 0.5 * chance(104, leaf));
        let mut last: Option<[u32; 2]> = None;
        for step in 0..=steps {
            let t = step as f32 / steps as f32;
            let curl = (t * 11.0 + leaf as f32).sin() * 0.022 * look.height * t;
            let at = foot + out * (0.12 * height * t * t + curl) + Vec3::Y * (height * t);
            // Fewer leaves from afar are wider.
            let wide = look.width * [1.0, 1.4, 2.2][detail] * (1.0 - t * t) * (0.35 + 2.2 * t);
            let paint = Paint {
                color: shade * (0.65 + 0.7 * t),
                sway: look.sway * t * t,
                leaf: 0.8,
            };
            let normal = out + Vec3::Y * 0.3;
            let row = [
                mesh.vertex(at - side * wide, normal, paint),
                mesh.vertex(at + side * wide, normal, paint),
            ];
            if let Some([a, b]) = last {
                mesh.triangle([a, b, row[1]]);
                mesh.triangle([a, row[1], row[0]]);
            }
            last = Some(row);
        }
    }
}
