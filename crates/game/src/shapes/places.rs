//! What there is to explore under the open sky: the mouths of the ore caves and the old places.
//! And what falls from that sky.

use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use sim::{GameState, Landmark, LandmarkKind, config};
use worldgen::Heightmap;

use super::*;
use crate::burrows;

const OLD_STONE: Vec3 = v(0.235, 0.235, 0.195);
const MOSS: Vec3 = v(0.050, 0.072, 0.020);
/// Drops or flakes in the air around the camera, and the side of the cube that they are in.
const DROPS: usize = 2200;
const AROUND: f32 = 16.0;

fn chance(seed: i32, i: i32, kind: i32) -> f32 {
    burrows::random([seed, i, kind])
}

/// A landmark while it is drawn: every part of it stands on the ground.
pub(super) struct Spot<'a> {
    pub pose: Pose,
    map: &'a Heightmap,
    pub seed: i32,
}

impl Spot<'_> {
    /// On the ground at a place given as `(right, back)`, turned by an angle.
    pub fn stand(&self, right: f32, back: f32, turn: f32) -> Pose {
        let at = self.pose.origin + self.pose.turn * v(right, 0.0, back);
        Pose {
            origin: at.with_y(self.map.height_at(at.x, at.z)),
            turn: self.pose.turn * Quat::from_rotation_y(turn),
        }
    }

    pub fn own(&self, i: i32, kind: i32) -> f32 {
        chance(self.seed, i, kind)
    }
}

impl Shapes {
    pub(super) fn places(&mut self, state: &GameState, map: &Heightmap, eye: Vec3, time: f32) {
        let near = |at: Vec3| at.distance_squared(eye) < SIGHT * SIGHT;
        for (index, &mouth) in state.caverns.iter().enumerate() {
            if !near(mouth) {
                continue;
            }
            let to_ship = (state.shipyard.position - mouth).xz().normalize_or(Vec2::X);
            let ground = mouth.with_y(map.height_at(mouth.x, mouth.z));
            let pose = Pose::new(ground, to_ship);
            lairs::cave_mouth(&mut self.casters, &pose, index as i32 + 1);
            self.maw(&pose, eye, index as i32 + 1, time);
            // Ore shows in the rock, for those who know what to look for.
            for i in 0..9 {
                let own = |k| chance(index as i32, i, k);
                let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                let at = v(
                    side * (1.9 + 1.0 * own(1)),
                    0.3 + 1.9 * own(2),
                    -0.55 + 0.5 * own(3),
                );
                let color = if own(4) < 0.4 {
                    PITCH * 2.0
                } else {
                    RUST * 1.3
                };
                let lump = pose.joint(at, Quat::from_rotation_y(own(5) * TAU));
                let lump = lump.block(Vec3::ZERO, Vec3::splat(0.22 + 0.2 * own(6)), color);
                self.casters
                    .push(lump.shaped(Shape::Rock).metal().worn(0.4));
            }
        }
        for (index, landmark) in state.landmarks.iter().enumerate() {
            if near(landmark.position) {
                self.landmark(landmark, index as i32, map, time);
            }
            if landmark.kind == LandmarkKind::Beacon {
                self.far_beacon(landmark, time);
            }
        }
    }

    fn landmark(&mut self, landmark: &Landmark, seed: i32, map: &Heightmap, time: f32) {
        let spot = Spot {
            pose: Pose::new(landmark.position, landmark.facing),
            map,
            seed,
        };
        match landmark.kind {
            LandmarkKind::Shrine => self.shrine(&spot),
            LandmarkKind::Tower => self.tower(&spot),
            LandmarkKind::Camp => self.old_camp(&spot, time),
            LandmarkKind::StoneCircle => self.stone_circle(&spot),
            LandmarkKind::SunkenShip => self.sunken_ship(&spot),
            LandmarkKind::Village => self.village(&spot, time),
            // There is no chest up there.
            LandmarkKind::Beacon => return self.beacon(&spot, landmark, time),
        }
        let [right, back] = landmark.kind.chest();
        self.chest(&spot.stand(right, back, 0.0), landmark.searched);
    }

    /// Low and long, with bands of iron. Its lid is open once it is empty.
    fn chest(&mut self, pose: &Pose, open: bool) {
        let casters = &mut self.casters;
        let body = pose.block(Vec3::Y * 0.22, v(0.86, 0.44, 0.50), WOOD * 0.8);
        casters.push(body.wood().worn(0.15));
        let lean = if open { 1.9 } else { 0.0 };
        let lid = pose.joint(v(0.0, 0.45, 0.25), Quat::from_rotation_x(lean));
        for (y, deep) in [(0.05, 0.50), (0.13, 0.36)] {
            let part = lid.block(v(0.0, y, -0.25), v(0.88, 0.10, deep), WOOD * 0.9);
            casters.push(part.wood().worn(0.15));
        }
        for x in [-0.32, 0.32] {
            let band = pose.block(v(x, 0.22, 0.0), v(0.07, 0.45, 0.53), RUST * 0.7);
            casters.push(band.metal().worn(0.6));
            let band = lid.block(v(x, 0.10, -0.25), v(0.07, 0.19, 0.53), RUST * 0.7);
            casters.push(band.metal().worn(0.6));
        }
        if open {
            let dark = pose.block(Vec3::Y * 0.441, v(0.76, 0.01, 0.40), PITCH);
            casters.push(dark);
        } else {
            let lock = lid.block(v(0.0, 0.0, -0.52), v(0.12, 0.16, 0.05), GOLD * 0.7);
            casters.push(lock.metal().worn(0.2));
        }
    }

    /// Pillars around an altar with an idol, on a floor of slabs.
    fn shrine(&mut self, spot: &Spot) {
        let casters = &mut self.casters;
        let stone = |shade: f32| OLD_STONE * shade;
        for (i, (x, z)) in (0..6).flat_map(|x| (0..7).map(move |z| (x, z))).enumerate() {
            let i = i as i32;
            if spot.own(i, 1) < 0.22 {
                continue;
            }
            let at = (-3.4 + 1.36 * x as f32, -2.9 + 1.36 * z as f32);
            let slab = spot.stand(at.0, at.1, 0.10 * (spot.own(i, 2) - 0.5));
            let size = v(1.28, 0.26, 1.28);
            let slab = slab.block(Vec3::Y * 0.01, size, stone(0.75 + 0.35 * spot.own(i, 3)));
            casters.push(slab.stone().worn(0.35));
        }
        for (i, &([x, z], _)) in LandmarkKind::Shrine.solids().iter().take(6).enumerate() {
            let i = i as i32;
            let pose = spot.stand(x, z, 0.0);
            let base = pose.block(Vec3::Y * 0.1, v(1.05, 0.6, 1.05), stone(0.9));
            casters.push(base.stone().worn(0.4));
            // The last two still hold their beam.
            let drums = if i >= 4 {
                5
            } else {
                1 + (spot.own(i, 4) * 4.0) as i32
            };
            for drum in 0..drums {
                let y = 0.4 + 0.72 * drum as f32;
                let lean = 0.03 * (spot.own(i * 7 + drum, 5) - 0.5);
                let part = pose.joint(v(lean, y, lean), Quat::from_rotation_y(drum as f32));
                let shade = 0.8 + 0.4 * spot.own(i * 7 + drum, 6);
                let part = part.bar(Vec3::ZERO, Vec3::Y * 0.70, 0.74, stone(shade));
                casters.push(part.stone().worn(0.3));
            }
            if drums < 5 {
                // What fell off lies around.
                for k in 0..2 {
                    let away = Vec2::from_angle(spot.own(i * 5 + k, 7) * TAU) * 1.3;
                    let turn = spot.own(i * 5 + k, 8) * TAU;
                    let part = spot.stand(x + away.x, z + away.y, turn);
                    let part = part.bar(v(-0.35, 0.3, 0.0), v(0.35, 0.26, 0.0), 0.70, stone(0.85));
                    casters.push(part.stone().worn(0.5));
                }
            }
        }
        let (left, right) = (spot.stand(-3.2, 4.4, 0.0), spot.stand(3.2, 4.4, 0.0));
        let top = left.origin.y.max(right.origin.y) + 4.15 - spot.pose.origin.y;
        let beam = |y: f32, size: Vec3| {
            let block = spot.pose.block(v(0.0, y, 4.4), size, stone(0.95));
            block.stone().worn(0.35)
        };
        casters.push(beam(top, v(7.9, 0.6, 1.0)));
        casters.push(beam(top + 0.5, v(6.6, 0.4, 0.8)));
        let altar = spot.stand(0.0, 4.4, 0.0);
        let table = altar.block(Vec3::Y * 0.42, v(1.7, 1.0, 1.0), stone(1.05));
        casters.push(table.stone().worn(0.25));
        // The idol: a squat body, a large head and eyes of gold.
        let idol = altar.joint(Vec3::Y * 0.92, Quat::IDENTITY);
        let part = |at: Vec3, size: Vec3| idol.block(at, size, stone(0.8)).stone().worn(0.3);
        casters.push(part(v(0.0, 0.32, 0.0), v(0.62, 0.64, 0.46)));
        casters.push(part(v(0.0, 0.90, -0.02), v(0.80, 0.56, 0.58)));
        casters.push(part(v(0.0, 1.24, 0.0), v(0.52, 0.16, 0.44)));
        casters.push(part(v(0.0, 0.84, -0.32), v(0.16, 0.24, 0.12)));
        for side in [-1.0, 1.0] {
            casters.push(part(v(side * 0.38, 0.34, -0.12), v(0.16, 0.50, 0.30)));
            casters.push(part(v(side * 0.46, 0.92, 0.05), v(0.14, 0.34, 0.26)));
            let eye = idol.block(v(side * 0.19, 0.98, -0.30), Vec3::splat(0.13), GOLD);
            casters.push(eye.shaped(Shape::Ball).metal().glowing(0.25));
        }
        moss(casters, spot, 18, 4.6);
    }

    /// The stump of a round watchtower, open to the front.
    fn tower(&mut self, spot: &Spot) {
        const ROWS: i32 = 13;
        const AROUND: i32 = 22;
        let casters = &mut self.casters;
        let middle = v(0.0, 0.0, 2.3);
        let low = (LandmarkKind::Tower.solids().iter())
            .map(|&([x, z], _)| spot.stand(x, z, 0.0).origin.y)
            .fold(f32::INFINITY, f32::min);
        let base = low - spot.pose.origin.y - 0.3;
        for row in 0..ROWS {
            for i in 0..AROUND {
                let n = row * AROUND + i;
                let angle = (i as f32 + 0.5 * (row % 2) as f32) * TAU / AROUND as f32;
                // Zero is the front, where the door was.
                let front = angle.min(TAU - angle);
                if front < 0.52 && row < 6 {
                    continue;
                }
                // Broken off lower on one side.
                let left = 5.5 + 4.0 * (angle * 0.5).sin() + 3.5 * (angle + spot.seed as f32).cos();
                if row as f32 > left + 1.4 * spot.own(i, 1) {
                    continue;
                }
                let out = v(-angle.sin(), 0.0, -angle.cos());
                let at = middle + out * 2.75 + Vec3::Y * (base + 0.28 + 0.52 * row as f32);
                let turn = Quat::from_rotation_y(angle + 0.05 * (spot.own(n, 2) - 0.5));
                let deep = 0.62 + 0.10 * spot.own(n, 3);
                let shade = OLD_STONE * (0.72 + 0.45 * spot.own(n, 4));
                let brick = spot.pose.joint(at, turn);
                let brick = brick.block(Vec3::ZERO, v(0.80, 0.50, deep), shade);
                casters.push(brick.stone().worn(0.3));
            }
        }
        // Beams of the lost floor.
        for i in 0..4 {
            let x = -1.5 + spot.own(i, 5) * 0.2 + i as f32;
            let y = base + 3.6;
            let from = v(x, y, 2.3 + 2.3);
            let fallen = spot.own(i, 6) < 0.5;
            let to = if fallen {
                v(x * 0.6, base + 0.6, 1.2)
            } else {
                v(x, y, 2.3 - 1.0)
            };
            casters.push(spot.pose.bar(from, to, 0.17, DARK_WOOD * 0.9).wood());
        }
        for i in 0..16 {
            let away = Vec2::from_angle(spot.own(i, 7) * TAU) * (3.6 + 1.9 * spot.own(i, 8));
            let part = spot.stand(away.x, 2.3 + away.y, spot.own(i, 9) * TAU);
            let size = v(0.72, 0.5, 0.6) * (0.5 + 0.6 * spot.own(i, 10));
            let part = part.block(Vec3::Y * 0.08, size, OLD_STONE * 0.85);
            casters.push(part.stone().worn(0.5));
        }
        moss(casters, spot, 14, 5.0);
    }

    /// Two torn tents around a cold fire.
    fn old_camp(&mut self, spot: &Spot, time: f32) {
        let casters = &mut self.casters;
        for (n, (x, z, turn)) in [(-3.0, 1.4, -0.7), (3.1, 0.6, 0.6)].into_iter().enumerate() {
            let tent = spot.stand(x, z, turn);
            let cloth = CLOTH * v(0.62, 0.60, 0.46) * (0.85 + 0.2 * n as f32);
            let (wide, long, tall) = (1.05, 1.35, 1.55);
            for end in [-long, long] {
                for side in [-1.0, 1.0] {
                    let (from, to) = (v(side * wide, 0.0, end), v(-side * 0.1, tall + 0.15, end));
                    casters.push(tent.bar(from, to, 0.06, WOOD).wood());
                }
            }
            let (from, to) = (v(0.0, tall, -long - 0.1), v(0.0, tall, long + 0.1));
            casters.push(tent.bar(from, to, 0.055, WOOD).wood());
            // Strips of canvas, some of which hang loose.
            for side in [-1.0f32, 1.0] {
                let slope = (tall * tall + wide * wide).sqrt();
                let lean = side * wide.atan2(tall);
                for i in 0..4 {
                    let own = spot.own(n as i32 * 20 + i + side as i32 * 4, 1);
                    let torn = if own < 0.25 { 0.45 } else { 1.0 };
                    let z = long * (-0.75 + 0.5 * i as f32);
                    let sway = 0.03 * (time * 1.3 + i as f32 + z).sin() * (1.5 - torn);
                    let top = tent.joint(v(0.0, tall, z), Quat::from_rotation_z(lean + sway));
                    let size = v(0.025, slope * torn, long * 0.52);
                    let strip = top.block(Vec3::NEG_Y * slope * torn / 2.0, size, cloth);
                    casters.push(strip.cloth().worn(0.35));
                }
            }
            let bed = tent.block(v(0.0, 0.06, 0.1), v(0.75, 0.12, 1.9), RUST * 0.6);
            casters.push(bed.cloth().worn(0.3));
            let roll = tent.bar(v(-0.32, 0.17, 0.9), v(0.32, 0.17, 0.9), 0.24, CLOTH * 0.7);
            casters.push(roll.cloth());
        }
        let fire = spot.stand(0.0, -0.4, 0.0);
        for i in 0..9 {
            let angle = i as f32 * TAU / 9.0;
            let at = v(angle.cos() * 0.62, 0.06, angle.sin() * 0.62);
            let size = v(0.30, 0.26, 0.26) * (0.8 + 0.5 * spot.own(i, 2));
            let rock = fire.joint(at, Quat::from_rotation_y(angle * 3.0));
            casters.push(
                rock.block(Vec3::ZERO, size, STONE * 0.7)
                    .shaped(Shape::Rock)
                    .stone(),
            );
        }
        let ash = fire.block(Vec3::Y * 0.02, v(1.0, 0.05, 1.0), PITCH * 3.0);
        casters.push(ash.shaped(Shape::Cylinder));
        for i in 0..4 {
            let way = Vec2::from_angle(i as f32 * 1.7) * 0.42;
            let (from, to) = (v(way.x, 0.05, way.y), v(-way.x * 0.4, 0.16, -way.y * 0.4));
            casters.push(fire.bar(from, to, 0.10, PITCH * 2.0).wood().worn(0.9));
        }
        for (i, (x, z, size)) in [(0.4, 4.0, 0.85), (1.0, 4.5, 0.6), (-0.4, 4.4, 0.55)]
            .into_iter()
            .enumerate()
        {
            let side = spot.stand(x, z, 0.5 + i as f32);
            let body = side.block(Vec3::Y * size * 0.45, Vec3::splat(size), WOOD * 0.85);
            casters.push(body.wood().worn(0.2));
            for y in [0.08, 0.84] {
                let rim = v(size * 1.05, 0.09, size * 1.05);
                let rim = side.block(Vec3::Y * size * y, rim, DARK_WOOD);
                casters.push(rim.wood());
            }
        }
        // A flag that can be seen from afar.
        let pole = spot.stand(-1.2, 4.6, 0.0);
        casters.push(
            pole.bar(v(0.0, -0.3, 0.0), v(0.15, 5.2, 0.0), 0.09, WOOD)
                .wood(),
        );
        for i in 0..5 {
            let wave = 0.22 * (time * 3.0 - i as f32 * 0.9).sin();
            let part = pole.joint(
                v(0.36 + 0.30 * i as f32, 4.75, 0.05 * wave),
                Quat::from_rotation_y(wave),
            );
            let size = v(0.33, 0.62 - 0.05 * i as f32, 0.02);
            casters.push(part.block(Vec3::ZERO, size, v(0.46, 0.07, 0.04)).cloth());
        }
    }

    /// Standing stones, taller than a man, around a flat one.
    fn stone_circle(&mut self, spot: &Spot) {
        let casters = &mut self.casters;
        for (i, &([x, z], _)) in LandmarkKind::StoneCircle.solids().iter().enumerate() {
            let i = i as i32;
            let turn = x.atan2(z) + 0.3 * (spot.own(i, 1) - 0.5);
            let foot = spot.stand(x, z, turn);
            let lean = Quat::from_rotation_x(0.16 * (spot.own(i, 2) - 0.5))
                * Quat::from_rotation_z(0.20 * (spot.own(i, 3) - 0.5));
            let tall = 2.5 + 1.5 * spot.own(i, 4);
            let stone = foot.joint(Vec3::NEG_Y * 0.3, lean);
            let shade = OLD_STONE * (0.8 + 0.35 * spot.own(i, 5));
            for (y, wide) in [(0.30, 1.25), (0.62, 1.08)] {
                let size = v(wide, tall * 0.86, wide * 0.62);
                let part = stone.block(Vec3::Y * tall * y, size, shade);
                casters.push(part.shaped(Shape::Rock).stone().worn(0.2));
            }
            // Signs that still shine a little.
            for k in 0..5 {
                let angle = k as f32 * TAU / 5.0 + spot.own(i, 6);
                let at = v(
                    angle.cos() * 0.17,
                    tall * 0.55 + angle.sin() * 0.17,
                    -0.40 - 0.02 * spot.own(i, 7),
                );
                let sign = stone.block(at, v(0.05, 0.05, 0.10), COLD_LIGHT);
                self.marks.push(sign.glowing(0.5));
            }
        }
        let table = spot.stand(0.0, 0.0, 0.3);
        let slab = table.block(Vec3::NEG_Y * 0.10, v(2.8, 0.3, 2.4), OLD_STONE * 0.8);
        casters.push(slab.shaped(Shape::Cylinder).stone().worn(0.3));
        moss(casters, spot, 16, 5.2);
    }

    /// The front half of a ship that broke on the reef, with its mast beside it.
    fn sunken_ship(&mut self, spot: &Spot) {
        let casters = &mut self.casters;
        let old = v(0.30, 0.25, 0.16);
        // Everything leans with the hull.
        let hull = spot.pose.joint(
            v(0.0, -0.25, 0.0),
            Quat::from_euler(glam::EulerRot::XYZ, 0.06, 0.0, 0.13),
        );
        // Half the width of the hull at a place along it, and its height there.
        let wide = |z: f32| 1.75 * (1.0 - ((-z - 0.6) / 3.9).clamp(0.0, 1.0).powf(2.4)).sqrt();
        let rim = |z: f32| 1.75 + 0.9 * ((-z - 1.0) / 3.4).clamp(0.0, 1.0).powi(2);
        let point = |z: f32, up: f32, side: f32| {
            let round = (up * std::f32::consts::FRAC_PI_2).sin().powf(0.7);
            v(side * wide(z) * round, rim(z) * up * up.sqrt(), z)
        };
        let keel = hull.board(v(0.0, 0.0, -4.2), v(0.0, 0.0, 3.2), 0.30, 0.26, old * 0.8);
        casters.push(keel.worn(0.6));
        let stem = hull.bar(v(0.0, 0.0, -4.2), v(0.0, 3.2, -4.75), 0.28, old * 0.8);
        casters.push(stem.wood().worn(0.6));
        for rib in 0..11 {
            let z = -3.7 + 0.66 * rib as f32;
            for side in [-1.0, 1.0] {
                // Behind, only stumps are left.
                let id = rib * 2 + i32::from(side > 0.0);
                let left = if z > 1.6 {
                    0.35 + 0.5 * spot.own(id, 41)
                } else {
                    1.12
                };
                for step in 0..4 {
                    let (from, to) = (step as f32 / 4.0, (step + 1) as f32 / 4.0);
                    if from * 1.12 >= left {
                        continue;
                    }
                    let end = (to * 1.12).min(left);
                    let bar = hull.bar(point(z, from * 1.12, side), point(z, end, side), 0.15, old);
                    casters.push(bar.wood().worn(0.5));
                }
            }
        }
        for strake in 1..9 {
            let up = strake as f32 / 8.5;
            for part in 0..5 {
                for side in [-1.0, 1.0] {
                    let id = strake * 10 + part * 2 + i32::from(side > 0.0);
                    if spot.own(id, 42) < 0.26 {
                        continue;
                    }
                    let (from, to) = (-4.0 + 1.1 * part as f32, -2.93 + 1.1 * part as f32);
                    let (a, b) = (point(from, up, side), point(to, up, side));
                    let shade = old * (0.8 + 0.6 * spot.own(id, 43)) * v(0.9, 1.08, 0.95);
                    let along = b - a;
                    // As steep as the hull is there.
                    let out =
                        point(from, (up + 0.08).min(1.0), side) - point(from, up - 0.08, side);
                    let axis = along.normalize_or(Vec3::Z);
                    let rise = (out - axis * out.dot(axis)).normalize_or(Vec3::Y);
                    let turn =
                        Quat::from_mat3(&glam::Mat3::from_cols(axis, rise, axis.cross(rise)));
                    let plank = hull.joint((a + b) / 2.0, turn);
                    let size = v(along.length() * 1.02, 0.27, 0.06);
                    casters.push(plank.block(Vec3::ZERO, size, shade).wood().worn(0.55));
                }
            }
        }
        // What is left of the deck, around the hatch above the chest.
        for board in 0..7 {
            let z = -3.4 + 0.30 * board as f32;
            let half = wide(z) * 0.94;
            let y = rim(z) * 0.82;
            let to = half * if board > 4 { 0.1 } else { 1.0 };
            let shade = old * (0.9 + 0.5 * spot.own(board, 44));
            let deck = hull.joint(v((to - half) / 2.0, y, z), Quat::IDENTITY);
            casters.push(
                deck.block(Vec3::ZERO, v(half + to, 0.06, 0.27), shade)
                    .wood()
                    .worn(0.6),
            );
        }
        // The mast has fallen over the side.
        let foot = spot.stand(0.6, -1.4, 0.0);
        let mast = foot.bar(v(0.0, 1.5, 0.0), v(4.6, 0.25, 2.4), 0.26, old * 0.9);
        casters.push(mast.wood().worn(0.5));
        let yard = spot.stand(4.4, 0.6, 0.5);
        casters.push(
            yard.bar(v(-1.5, 0.2, 0.0), v(1.6, 0.35, 0.3), 0.15, old)
                .wood(),
        );
        let anchor = spot.stand(-2.9, -4.2, 0.7);
        let iron = |bar: Block| bar.metal().worn(1.0);
        casters.push(iron(anchor.bar(
            v(0.0, 0.05, 0.0),
            v(0.2, 1.3, 0.3),
            0.12,
            RUST,
        )));
        casters.push(iron(anchor.bar(
            v(0.0, 0.05, 0.0),
            v(-0.55, 0.45, 0.0),
            0.12,
            RUST,
        )));
        casters.push(iron(anchor.bar(
            v(0.0, 0.05, 0.0),
            v(0.55, 0.40, 0.1),
            0.12,
            RUST,
        )));
        casters.push(iron(anchor.bar(
            v(-0.2, 1.15, 0.27),
            v(0.55, 1.2, 0.27),
            0.09,
            RUST,
        )));
        // Loose planks and cargo.
        for i in 0..12 {
            let at = (6.0 * spot.own(i, 45) - 3.0, 1.8 + 3.6 * spot.own(i, 46));
            let pose = spot.stand(at.0, at.1, spot.own(i, 47) * TAU);
            let long = 0.7 + 1.3 * spot.own(i, 48);
            let block = if i % 4 == 0 {
                pose.bar(v(-0.4, 0.22, 0.0), v(0.4, 0.26, 0.0), 0.55, old * 1.2)
            } else {
                pose.block(Vec3::Y * 0.04, v(long, 0.06, 0.22), old * 1.3)
            };
            casters.push(block.wood().worn(0.6));
        }
        // Life has moved in.
        for i in 0..26 {
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let z = -3.8 + 4.6 * spot.own(i, 50);
            let at = point(z, 0.35 + 0.65 * spot.own(i, 51), side * 1.03);
            let color = [
                v(0.55, 0.16, 0.10),
                v(0.62, 0.40, 0.10),
                v(0.30, 0.12, 0.34),
            ];
            let size = Vec3::splat(0.10 + 0.16 * spot.own(i, 52));
            let lump = hull.block(at, size, color[i as usize % 3]);
            casters.push(lump.shaped(Shape::Rock).hide());
        }
        moss(casters, spot, 14, 5.0);
    }

    /// Rain, which is snow high up. The drops stand still in the world while the camera moves
    /// among them.
    pub(super) fn weather(&mut self, state: &GameState, camera: &Camera, time: f32) {
        let eye = camera.position;
        let acid = state.is_raining();
        let showering = state.is_showering();
        // Flakes always drift around the peaks.
        let snow =
            ((eye.y - config::TREE_LINE) / (config::SNOW_LINE - config::TREE_LINE)).clamp(0.0, 1.0);
        let share: f32 = if showering || acid { 1.0 } else { snow * 0.45 };
        let count = (DROPS as f32 * share) as usize;
        let half = AROUND / 2.0;
        // A share of the drops has turned into flakes on the way up.
        for i in 0..count {
            let own = |k| chance(i as i32, 77, k);
            let flake = own(4) < snow;
            let (speed, drift) = if flake { (1.5, 1.6) } else { (15.0, 1.3) };
            let sway = if flake {
                0.5 * (time * (0.6 + own(5)) + own(6) * TAU).sin()
            } else {
                0.0
            };
            // Full turns only, so that nothing jumps when the time starts again.
            let place = v(
                own(1) * AROUND + time * drift + sway,
                own(2) * AROUND - time * speed * (0.8 + 0.4 * own(5)),
                own(3) * AROUND + sway * 0.7,
            );
            let offset = (place - eye + half).rem_euclid(Vec3::splat(AROUND)) - half;
            let pose = Pose::new(eye + offset, Vec2::NEG_Y);
            // Nothing pops up at the edge.
            let edge = 1.0 - (offset.length() / half).powi(4);
            if edge <= 0.0 || offset.length() < 1.3 {
                continue;
            }
            let mut drop = if flake {
                let size = 0.018 + 0.022 * own(7);
                pose.block(Vec3::ZERO, Vec3::splat(size), Vec3::splat(0.85))
                    .shaped(Shape::Ball)
            } else {
                let long = 0.55 + 0.45 * own(7);
                let lean = Quat::from_rotation_z((drift / speed).atan());
                let color = if acid {
                    v(0.42, 0.55, 0.12)
                } else {
                    v(0.55, 0.62, 0.70)
                };
                pose.joint(Vec3::ZERO, lean)
                    .block(Vec3::ZERO, v(0.009, long, 0.009), color)
            };
            drop.alpha = edge * if flake { 0.9 } else { 0.34 };
            drop.glow = if flake { 0.12 } else { 0.05 };
            self.clear.push(drop);
        }
    }
}

/// Cushions of moss on whatever lies around.
fn moss(casters: &mut Vec<Block>, spot: &Spot, count: i32, reach: f32) {
    for i in 0..count {
        let way = Vec2::from_angle(spot.own(i, 21) * TAU) * reach * spot.own(i, 22).sqrt();
        let part = spot.stand(way.x, 1.0 + way.y, spot.own(i, 23) * PI);
        let size = v(0.46, 0.13, 0.36) * (0.5 + 0.9 * spot.own(i, 24));
        let shade = MOSS * (0.7 + 0.6 * spot.own(i, 25));
        let part = part.block(Vec3::NEG_Y * 0.015, size, shade);
        casters.push(part.shaped(Shape::Rock).hide());
    }
}
