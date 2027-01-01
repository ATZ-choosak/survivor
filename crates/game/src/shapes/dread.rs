//! What makes a place uncanny: bones, charms on strings, mist, and eyes in the dark. And the homes
//! of those who hang such things up.

use std::f32::consts::{PI, TAU};

use sim::{Landmark, LandmarkKind};

use super::{places::Spot, *};
use crate::burrows;

const BLOOD: Vec3 = v(0.34, 0.035, 0.022);
const THATCH: Vec3 = v(0.17, 0.125, 0.060);
const CLAY: Vec3 = v(0.25, 0.165, 0.10);
const ICE: Vec3 = v(0.42, 0.60, 0.72);
const GHOST: Vec3 = v(0.25, 0.85, 1.0);
/// Mist and eyes are not worth drawing from further away.
const FELT: f32 = 60.0;

fn chance(seed: i32, i: i32, kind: i32) -> f32 {
    burrows::random([seed, i, kind])
}

/// Looks along -Z. As large as that of a man at size 1.
fn skull(casters: &mut Vec<Block>, at: &Pose, size: f32) {
    let bone = |offset: Vec3, wide: Vec3, shape: Shape| {
        let part = at.block(offset * size, wide * size, BONE);
        part.shaped(shape).stone().worn(0.2)
    };
    casters.push(bone(v(0.0, 0.02, 0.02), v(0.20, 0.21, 0.25), Shape::Ball));
    casters.push(bone(
        v(0.0, -0.055, -0.065),
        v(0.135, 0.09, 0.10),
        Shape::Cube,
    ));
    casters.push(bone(
        v(0.0, -0.125, -0.050),
        v(0.115, 0.035, 0.11),
        Shape::Cube,
    ));
    for side in [-1.0, 1.0] {
        let socket = v(side * 0.045, -0.005, -0.098) * size;
        let socket = at.block(socket, v(0.056, 0.052, 0.040) * size, PITCH);
        casters.push(socket.shaped(Shape::Ball));
    }
    let nose = at.block(
        v(0.0, -0.055, -0.112) * size,
        v(0.022, 0.034, 0.02) * size,
        PITCH,
    );
    casters.push(nose);
}

/// Sits against something behind it, and has done so for a long time.
pub(super) fn skeleton(casters: &mut Vec<Block>, pose: &Pose, seed: i32) {
    let own = |k| chance(seed, k, 31) - 0.5;
    let mut bone = |from: Vec3, to: Vec3, thick: f32| {
        let bar = pose.bar(from, to, thick, BONE * 0.9);
        casters.push(bar.shaped(Shape::Cylinder).stone().worn(0.3));
    };
    let (hip, neck) = (v(0.0, 0.10, 0.02), v(0.05 * own(1), 0.58, 0.22));
    bone(hip, neck, 0.05);
    bone(hip - Vec3::X * 0.13, hip + Vec3::X * 0.13, 0.09);
    bone(neck - Vec3::X * 0.19, neck + Vec3::X * 0.19, 0.04);
    for i in 0..4 {
        let middle = hip.lerp(neck, 0.45 + 0.14 * i as f32);
        let wide = 0.115 + 0.02 * i as f32;
        for side in [-1.0, 1.0] {
            let out = middle + v(side * wide, -0.02, -0.07);
            bone(middle, out, 0.022);
            bone(out, middle + v(side * 0.03, -0.04, -0.15), 0.022);
        }
    }
    for side in [-1.0, 1.0] {
        let knee = v(
            side * (0.17 + 0.1 * own(2)),
            0.16 + 0.25 * (own(3) * side).max(0.0),
            -0.36,
        );
        let foot = v(side * (0.16 + 0.2 * own(4)), 0.04, -0.74);
        bone(hip + Vec3::X * side * 0.1, knee, 0.055);
        bone(knee, foot, 0.045);
        let elbow = v(side * 0.27, 0.30, 0.10);
        bone(neck + Vec3::X * side * 0.18, elbow, 0.040);
        bone(elbow, v(side * 0.24, 0.05, -0.16), 0.034);
    }
    let tilt = Quat::from_rotation_z(0.9 * own(5)) * Quat::from_rotation_x(-0.45);
    skull(casters, &pose.joint(neck + v(0.0, 0.14, -0.05), tilt), 1.0);
}

/// A skull on a stake with rags below it.
fn stake(casters: &mut Vec<Block>, pose: &Pose, tall: f32, time: f32) {
    casters.push(
        pose.bar(Vec3::NEG_Y * 0.2, Vec3::Y * tall, 0.075, DARK_WOOD)
            .wood(),
    );
    let sway = 0.10 * (time * 1.7 + pose.origin.x).sin();
    for side in [-1.0, 1.0] {
        let turn = Quat::from_rotation_z(side * 0.16 + sway);
        let rag = pose.joint(v(side * 0.05, tall - 0.16, 0.0), turn);
        let rag = rag.block(v(0.0, -0.24, 0.0), v(0.11, 0.48, 0.015), BLOOD);
        casters.push(rag.cloth().worn(0.4));
    }
    skull(
        casters,
        &pose.joint(Vec3::Y * (tall + 0.10), Quat::IDENTITY),
        1.15,
    );
}

/// A string with bones that turn in the wind.
fn charm(casters: &mut Vec<Block>, at: &Pose, long: f32, seed: i32, time: f32) {
    let own = |k| chance(seed, k, 33);
    let swing = Quat::from_rotation_z(0.07 * (time * 1.1 + 9.0 * own(1)).sin())
        * Quat::from_rotation_x(0.06 * (time * 0.9 + 7.0 * own(2)).sin());
    let string = at.joint(Vec3::ZERO, swing);
    casters.push(
        string
            .bar(Vec3::ZERO, Vec3::NEG_Y * long, 0.014, ROPE * 0.5)
            .rope(),
    );
    for i in 1..4 {
        let y = -long * i as f32 / 3.4;
        let turn = Quat::from_rotation_y(time * 0.5 + i as f32 * 2.0);
        let (from, to) = (v(-0.09, 0.03, 0.0), v(0.09, -0.02, 0.0));
        let bone = string.joint(Vec3::Y * y, turn).bar(from, to, 0.03, BONE);
        casters.push(bone.shaped(Shape::Cylinder).stone());
    }
    if own(3) < 0.5 {
        let turn = Quat::from_rotation_y(0.6 * (time * 0.4 + 5.0 * own(4)).sin());
        skull(
            casters,
            &string.joint(Vec3::NEG_Y * (long + 0.08), turn),
            0.8,
        );
    }
}

/// From the ceiling, with a hook at its end.
pub(super) fn chain(casters: &mut Vec<Block>, top: &Pose, long: f32, time: f32) {
    let swing = Quat::from_rotation_z(0.035 * (time * 0.8 + top.origin.x).sin());
    let top = top.joint(Vec3::ZERO, swing);
    let links = (long / 0.13) as i32;
    for i in 0..links {
        let turn = Quat::from_rotation_y(if i % 2 == 0 { 0.0 } else { PI / 2.0 });
        let link = top.joint(Vec3::NEG_Y * 0.13 * (i as f32 + 0.5), turn);
        let link = link.block(Vec3::ZERO, v(0.075, 0.155, 0.022), RUST * 0.5);
        casters.push(link.metal().worn(0.8));
    }
    let end = -0.13 * links as f32;
    let (from, to) = (v(0.0, end, 0.0), v(0.10, end - 0.20, 0.0));
    casters.push(top.bar(from, to, 0.03, RUST * 0.6).metal().worn(0.7));
    casters.push(
        top.bar(to, to + v(0.05, 0.13, 0.0), 0.022, RUST * 0.6)
            .metal(),
    );
}

impl Shapes {
    /// A few candles in their own wax.
    fn candles(&mut self, pose: &Pose, seed: i32, color: Vec3, time: f32) {
        for i in 0..4 {
            let own = |k| chance(seed, i, k);
            let foot = v((own(1) - 0.5) * 0.5, 0.0, (own(2) - 0.5) * 0.4);
            let tall = 0.08 + 0.16 * own(3);
            let wax = pose.bar(foot, foot + Vec3::Y * tall, 0.055, CLOTH * 0.8);
            self.casters.push(wax.shaped(Shape::Cylinder).glowing(0.06));
            let top = pose.origin + pose.turn * (foot + Vec3::Y * tall);
            self.fire(top, 0.085, color, time + own(4) * 9.0);
        }
        self.lamp(pose.origin + Vec3::Y * 0.5, 0.45, 6.5, color, time);
    }

    /// Cold air that creeps out of a hole along the ground.
    fn breath(&mut self, pose: &Pose, wide: f32, color: Vec3, time: f32) {
        for i in 0..10 {
            let own = |k| chance(i, k, 34);
            let age = (time * 0.055 + i as f32 / 10.0).fract();
            let x = (own(1) - 0.5) * wide * (1.0 + age);
            let at = v(x, 0.30 + 0.25 * own(2), 0.4 - 5.5 * age);
            let size = Vec3::splat(1.1 + 2.2 * age);
            let mut puff = pose
                .block(at, size, color)
                .shaped(Shape::Card)
                .of(Material::Halo);
            puff.alpha = 0.20 * (age * PI).sin();
            self.clear.push(puff);
        }
    }

    /// Something looks out of the dark. It blinks, and is gone when anyone comes near.
    fn watchers(&mut self, pose: &Pose, wide: f32, eye: Vec3, seed: i32, time: f32) {
        let away = eye.distance(pose.origin);
        let there = ((away - 6.0) / 3.0).clamp(0.0, 1.0) * ((40.0 - away) / 8.0).clamp(0.0, 1.0);
        if there <= 0.0 {
            return;
        }
        for i in 0..3 {
            // Each looks out for a while, and then from another place.
            let clock = time / (5.0 + i as f32) + chance(seed, i, 35);
            let (turn, part) = (clock.floor() as i32, clock.fract());
            let own = |k| chance(seed * 7 + i, turn, k);
            let blink = (part * 9.0).fract() > 0.08;
            if own(1) > 0.6 || !blink {
                continue;
            }
            let open = there * (part * PI).sin().min(0.4) / 0.4;
            let at = v((own(2) - 0.5) * wide, 0.5 + 1.1 * own(3), 0.0);
            for side in [-1.0, 1.0] {
                let ball = at + Vec3::X * side * 0.085;
                let ball = pose.block(ball, v(0.055, 0.040, 0.04), v(1.0, 0.55, 0.10));
                self.marks
                    .push(ball.shaped(Shape::Ball).glowing(2.2 * open));
            }
            let halo = pose.block(at, Vec3::splat(0.6), v(1.0, 0.40, 0.06));
            let halo = halo.shaped(Shape::Card).of(Material::Halo);
            self.clear.push(halo.glowing(0.10 * open));
        }
    }

    /// What others have left before the mouth of a cave as a warning.
    pub(super) fn maw(&mut self, pose: &Pose, eye: Vec3, seed: i32, time: f32) {
        if eye.distance(pose.origin) > FELT {
            return;
        }
        let own = |k| chance(seed, k, 36);
        let casters = &mut self.casters;
        // Teeth of stone above and below.
        for i in 0..7 {
            let own = |k| chance(seed * 9 + i, k, 37);
            let x = -1.35 + 0.45 * i as f32;
            let long = 0.45 + 0.6 * own(1) + 0.25 * (x.abs() / 1.35);
            let hang = pose.joint(v(x, 2.75 - 0.35 * x.abs(), 0.25), Quat::from_rotation_x(PI));
            let size = v(0.26, long, 0.26);
            let tooth = hang.block(Vec3::Y * long / 2.0, size, v(0.15, 0.14, 0.13));
            casters.push(tooth.shaped(Shape::Cone).stone());
            if x.abs() > 0.8 {
                let low = pose.block(v(x, 0.25, 0.1), v(0.3, 0.75, 0.3), v(0.15, 0.14, 0.13));
                casters.push(low.shaped(Shape::Cone).stone());
            }
        }
        for (i, x) in [-0.95, 0.15, 1.05].into_iter().enumerate() {
            let long = 0.35 + 0.35 * own(i as i32);
            let top = pose.joint(v(x, 2.5 - 0.25 * f32::abs(x), -0.15), Quat::IDENTITY);
            charm(casters, &top, long, seed * 5 + i as i32, time);
        }
        for side in [-1.0, 1.0] {
            let turn = Quat::from_rotation_y(-side * 0.25);
            let place = v(side * (2.3 + 0.3 * own(6)), 0.0, -2.6 - 0.5 * own(7));
            stake(
                casters,
                &pose.joint(place, turn),
                1.55 + 0.35 * own(8),
                time,
            );
        }
        let rest = pose.joint(v(1.55, 0.05, -1.25), Quat::from_rotation_y(0.9));
        skeleton(casters, &rest, seed);
        for i in 0..14 {
            let own = |k| chance(seed * 11 + i, k, 38);
            let at = v((own(1) - 0.5) * 3.4, 0.06, -0.3 - 3.0 * own(2));
            let bone = pose.joint(at, Quat::from_rotation_y(own(3) * TAU));
            if i < 3 {
                skull(
                    casters,
                    &bone.joint(Vec3::Y * 0.06, Quat::from_rotation_z(0.5)),
                    0.95,
                );
            } else {
                let (from, to) = (Vec3::NEG_X * 0.16, v(0.16, 0.03, 0.0));
                casters.push(
                    bone.bar(from, to, 0.04, BONE)
                        .shaped(Shape::Cylinder)
                        .stone(),
                );
            }
        }
        self.candles(
            &pose.joint(v(-1.45, 0.05, -1.0), Quat::IDENTITY),
            seed,
            GHOST,
            time,
        );
        self.breath(pose, 2.6, v(0.42, 0.50, 0.50), time);
        let hole = pose.joint(Vec3::Z * 0.72, Quat::IDENTITY);
        self.watchers(&hole, 2.0, eye, seed, time);
    }

    /// The gate of the temple is the mouth of a skull, with lights in its eyes.
    pub(super) fn jaws(&mut self, pose: &Pose, eye: Vec3, time: f32) {
        let stone = v(0.25, 0.228, 0.18);
        let casters = &mut self.casters;
        let head = pose.joint(v(0.0, 5.0, 0.2), Quat::from_rotation_x(-0.10));
        let part = |at: Vec3, size: Vec3, shade: f32, shape: Shape| {
            head.block(at, size, stone * shade)
                .shaped(shape)
                .stone()
                .worn(0.35)
        };
        casters.push(part(
            v(0.0, 0.45, 0.35),
            v(4.3, 3.1, 2.7),
            0.92,
            Shape::Ball,
        ));
        casters.push(part(
            v(0.0, 0.62, -0.72),
            v(3.2, 0.42, 0.7),
            0.85,
            Shape::Cube,
        ));
        casters.push(part(
            v(0.0, -0.85, -0.55),
            v(2.5, 0.55, 0.9),
            0.90,
            Shape::Cube,
        ));
        for side in [-1.0, 1.0] {
            casters.push(part(
                v(side * 1.45, -0.30, -0.45),
                v(0.75, 0.8, 0.9),
                0.95,
                Shape::Rock,
            ));
            let socket = head.block(v(side * 0.78, 0.08, -0.80), v(0.98, 0.88, 0.62), PITCH);
            casters.push(socket.shaped(Shape::Ball));
            // A horn of stone, one of them broken off.
            let long: f32 = if side < 0.0 { 1.0 } else { 0.45 };
            let (root, bend) = (v(side * 1.7, 1.2, 0.2), v(side * 2.6, 1.9, 0.0));
            let bar = head.bar(root, root.lerp(bend, long.max(0.7)), 0.55, stone * 0.85);
            casters.push(bar.stone().worn(0.4));
            if side < 0.0 {
                let tip = head.bar(bend, v(side * 2.75, 3.0, -0.2), 0.32, stone * 0.8);
                casters.push(tip.shaped(Shape::Taper).stone().worn(0.4));
            }
        }
        let nose = head.joint(v(0.0, -0.22, -0.95), Quat::IDENTITY);
        let nose = nose.block(Vec3::ZERO, v(0.34, 0.50, 0.3), PITCH);
        casters.push(nose.shaped(Shape::Cone));
        for i in 0..7 {
            let x = -1.08 + 0.36 * i as f32;
            let long = if i == 0 || i == 6 {
                1.15
            } else {
                0.55 + 0.15 * chance(i, 1, 39)
            };
            if i == 4 {
                continue;
            }
            let tooth = pose.joint(v(x, 3.55, -0.42), Quat::from_rotation_x(PI));
            let tooth = tooth.block(Vec3::Y * long / 2.0, v(0.30, long, 0.30), BONE * 0.55);
            casters.push(tooth.shaped(Shape::Cone).stone().worn(0.3));
        }
        // Nothing can be seen behind the teeth.
        let wall = pose.block(v(0.0, 1.7, 1.15), v(3.9, 3.9, 0.5), stone * 0.8);
        casters.push(wall.stone().worn(0.5));
        casters.push(pose.block(v(0.0, 1.9, 0.88), v(2.9, 3.4, 0.04), PITCH * 0.3));
        // Steps with the signs of old offerings.
        for i in 0..3 {
            let size = v(3.4 + 0.5 * i as f32, 0.30, 0.6);
            let at = v(0.0, 0.20 - 0.14 * i as f32, -0.65 - 0.5 * i as f32);
            casters.push(pose.block(at, size, stone * 0.85).stone().worn(0.5));
        }
        let stain = pose.block(v(0.1, 0.352, -0.66), v(0.9, 0.01, 0.5), BLOOD * 0.5);
        casters.push(stain.shaped(Shape::Cylinder));
        for (i, (x, z, turn)) in [(-1.25, -0.72, 0.3), (1.3, -0.70, -0.4), (0.9, -1.2, 0.2)]
            .into_iter()
            .enumerate()
        {
            let y = if i == 2 { 0.32 } else { 0.47 };
            skull(
                casters,
                &pose.joint(v(x, y, z), Quat::from_rotation_y(turn)),
                1.1,
            );
        }
        for side in [-1.0, 1.0] {
            let top = pose.joint(v(side * 1.05, 3.3, 0.1), Quat::IDENTITY);
            chain(casters, &top, 1.1 + 0.3 * side, time);
            stake(
                casters,
                &pose.joint(v(side * 3.3, 0.0, -3.1), Quat::IDENTITY),
                1.9,
                time,
            );
            let bowl = pose.joint(v(side * 2.55, 0.0, -1.35), Quat::IDENTITY);
            let foot = bowl.bar(Vec3::NEG_Y * 0.3, Vec3::Y * 0.95, 0.42, stone * 0.9);
            casters.push(foot.shaped(Shape::Taper).stone().worn(0.4));
            let cup = bowl.block(Vec3::Y * 1.05, v(0.72, 0.26, 0.72), stone * 0.7);
            casters.push(cup.shaped(Shape::Cylinder).stone().worn(0.4));
        }
        if eye.distance(pose.origin) > FELT * 2.0 {
            return;
        }
        for side in [-1.0, 1.0] {
            let flame = pose.origin + pose.turn * v(side * 2.55, 1.15, -1.35);
            self.fire(flame, 0.55, VENOM * v(0.5, 1.2, 1.0), time + side);
            let pulse = 0.55 + 0.45 * (time * 0.7).sin();
            let ember = head.block(v(side * 0.78, 0.06, -1.08), Vec3::splat(0.20), VENOM);
            self.marks
                .push(ember.shaped(Shape::Ball).glowing(1.2 + 1.6 * pulse));
            let halo = head.block(v(side * 0.78, 0.06, -1.2), Vec3::splat(1.5), VENOM);
            let halo = halo.shaped(Shape::Card).of(Material::Halo);
            self.clear.push(halo.glowing(0.05 + 0.07 * pulse));
        }
        let lamp = pose.origin + pose.turn * v(0.0, 1.9, -1.9);
        self.lamp(lamp, 0.9, 10.0, v(0.35, 0.95, 0.30), time);
        self.breath(
            &pose.joint(Vec3::Y * 0.2, Quat::IDENTITY),
            3.0,
            v(0.36, 0.48, 0.32),
            time,
        );
        let hole = pose.joint(v(0.0, 0.6, 0.78), Quat::IDENTITY);
        self.watchers(&hole, 1.8, eye, 77, time);
    }

    /// The same for the door of the wreck.
    pub(super) fn haunt(&mut self, pose: &Pose, eye: Vec3, time: f32) {
        if eye.distance(pose.origin) > FELT {
            return;
        }
        let casters = &mut self.casters;
        skull(
            casters,
            &pose.joint(v(0.0, 2.80, -0.30), Quat::from_rotation_x(0.2)),
            1.7,
        );
        for (i, x) in [-1.5, -0.6, 0.7, 1.45].into_iter().enumerate() {
            let top = pose.joint(v(x, 2.55, -0.3), Quat::IDENTITY);
            charm(casters, &top, 0.4 + 0.12 * i as f32, 60 + i as i32, time);
        }
        let rest = pose.joint(v(-1.75, 0.0, -0.45), Quat::from_rotation_y(0.2));
        skeleton(casters, &rest, 5);
        self.candles(
            &pose.joint(v(1.6, 0.0, -0.8), Quat::IDENTITY),
            8,
            GHOST,
            time,
        );
        self.breath(pose, 2.2, v(0.42, 0.50, 0.50), time);
        let hole = pose.joint(Vec3::Z * 1.05, Quat::IDENTITY);
        self.watchers(&hole, 1.5, eye, 78, time);
    }

    /// Three huts around a carved post and a fire.
    pub(super) fn village(&mut self, spot: &Spot, time: f32) {
        for (n, &([x, z], radius)) in LandmarkKind::Village.solids()[1..4].iter().enumerate() {
            // The door looks at the fire.
            let turn = f32::atan2(x, z + 2.4);
            self.hut(
                &spot.stand(x, z, turn),
                radius,
                n as i32 + 4 * spot.seed,
                time,
            );
        }
        let casters = &mut self.casters;
        let post = spot.stand(0.0, 0.0, 0.0);
        casters.push(
            post.bar(Vec3::NEG_Y * 0.4, Vec3::Y * 4.3, 0.62, WOOD * 0.7)
                .wood(),
        );
        for (i, paint) in [BLOOD * 1.4, CLOTH * 0.7, WOOD].into_iter().enumerate() {
            let face = post.joint(Vec3::Y * (0.75 + 1.35 * i as f32), Quat::IDENTITY);
            let wide = 1.02 - 0.09 * i as f32;
            let part = |at: Vec3, size: Vec3, color: Vec3| face.block(at, size, color).wood();
            casters.push(part(Vec3::ZERO, v(wide, 1.18, wide * 0.86), WOOD * 0.85).worn(0.3));
            let front = -wide * 0.45;
            casters.push(part(v(0.0, 0.34, front), v(wide * 0.96, 0.20, 0.20), paint));
            casters.push(part(v(0.0, 0.02, front - 0.08), v(0.20, 0.46, 0.24), paint));
            casters.push(part(
                v(0.0, -0.38, front),
                v(wide * 0.74, 0.28, 0.14),
                PITCH,
            ));
            for k in 0..6 {
                let x = wide * (-0.30 + 0.12 * k as f32);
                let tooth = v(x, -0.38 + 0.07 * (k % 2) as f32, front - 0.08);
                casters.push(face.block(tooth, v(0.07, 0.15, 0.05), BONE).stone());
            }
            for side in [-1.0, 1.0] {
                let eye = v(side * wide * 0.27, 0.13, front - 0.02);
                casters.push(
                    face.block(eye, v(0.24, 0.20, 0.12), CLOTH)
                        .shaped(Shape::Ball),
                );
                let ball = face.block(
                    eye - Vec3::Z * 0.05,
                    v(0.09, 0.11, 0.06),
                    v(1.0, 0.35, 0.05),
                );
                casters.push(ball.shaped(Shape::Ball).glowing(0.8));
                let (root, tip) = (v(side * wide * 0.5, 0.1, 0.0), v(side * 1.0, 0.42, 0.0));
                if i == 1 {
                    casters.push(face.board(root, tip * v(1.5, 1.0, 1.0), 0.34, 0.07, paint));
                } else {
                    casters.push(face.bar(root, tip, 0.12, BONE).shaped(Shape::Taper).stone());
                }
            }
        }
        skull(casters, &post.joint(Vec3::Y * 4.52, Quat::IDENTITY), 2.1);
        // Lines with bones and rags from the post to the huts.
        for &([x, z], radius) in &LandmarkKind::Village.solids()[1..4] {
            let end = spot.stand(x, z, 0.0).origin + Vec3::Y * (2.2 * radius);
            let start = post.origin + Vec3::Y * 4.1;
            let line = |share: f32| start.lerp(end, share) - Vec3::Y * 1.9 * share * (1.0 - share);
            let world = Pose::new(Vec3::ZERO, Vec2::NEG_Y);
            for i in 0..7 {
                let (from, to) = (line(i as f32 / 7.0), line((i + 1) as f32 / 7.0));
                casters.push(world.bar(from, to, 0.025, ROPE * 0.7).rope());
                let swing = 0.25 * (time * 2.0 + i as f32 + x).sin();
                let flag = Pose::new(to, Vec2::new(z, -x).normalize_or(Vec2::X));
                let flag = flag.joint(Vec3::ZERO, Quat::from_rotation_x(swing));
                let color = if i % 2 == 0 { BLOOD } else { CLOTH * 0.5 };
                let flag = flag.block(v(0.0, -0.17, 0.0), v(0.02, 0.34, 0.20), color);
                casters.push(flag.cloth().worn(0.4));
            }
        }
        for &([x, z], _) in &LandmarkKind::Village.solids()[4..] {
            stake(casters, &spot.stand(x, z, 0.0), 2.1, time);
            for side in [-0.5, 0.5] {
                let low = spot.stand(x + side, z + 0.1, side);
                stake(casters, &low, 1.15 + 0.3 * side, time);
            }
        }
        // Hides and a pot by the fire.
        let fire = spot.stand(0.0, -2.4, 0.0);
        for i in 0..10 {
            let angle = i as f32 * TAU / 10.0;
            let at = v(angle.cos() * 0.75, 0.07, angle.sin() * 0.75);
            let rock = fire.joint(at, Quat::from_rotation_y(angle * 3.0));
            let rock = rock.block(Vec3::ZERO, v(0.34, 0.28, 0.30), STONE * 0.5);
            casters.push(rock.shaped(Shape::Rock).stone());
        }
        for i in 0..6 {
            let way = Vec2::from_angle(i as f32 * TAU / 6.0) * 0.5;
            let (from, to) = (v(way.x, 0.03, way.y), v(way.x * 0.1, 0.62, way.y * 0.1));
            casters.push(fire.bar(from, to, 0.11, PITCH * 3.0).wood().worn(0.7));
        }
        for (i, (x, z)) in [(-1.9, -3.2), (1.9, -3.0), (-1.7, -1.3)]
            .into_iter()
            .enumerate()
        {
            let hide = spot.stand(x, z, i as f32);
            let hide = hide.block(Vec3::Y * 0.03, v(1.2, 0.07, 0.8), THATCH * 0.8);
            casters.push(hide.hide().worn(0.3));
        }
        let at = fire.origin;
        self.fire(at + Vec3::Y * 0.1, 1.25, FIRE_LIGHT, time);
        self.lamp(at + Vec3::Y * 1.3, 1.6, 15.0, FIRE_LIGHT, time);
    }

    /// Round, of clay, with a tall roof of straw.
    fn hut(&mut self, pose: &Pose, radius: f32, seed: i32, time: f32) {
        const SIDES: i32 = 14;
        let casters = &mut self.casters;
        let tall = 1.55;
        let wide = TAU * radius / SIDES as f32 * 1.06;
        for i in 0..SIDES {
            // Zero is the door.
            let angle = i as f32 * TAU / SIDES as f32;
            let side = pose.joint(Vec3::ZERO, Quat::from_rotation_y(angle));
            let own = chance(seed, i, 41);
            if i == 0 {
                let dark = side.block(v(0.0, 0.6, -radius * 0.86), v(wide, 1.9, 0.05), PITCH * 0.4);
                casters.push(dark);
                skull(
                    casters,
                    &side.joint(v(0.0, 1.66, -radius - 0.12), Quat::IDENTITY),
                    1.4,
                );
                continue;
            }
            let wall = side.block(
                v(0.0, tall / 2.0 - 0.3, -radius),
                v(wide, tall + 0.6, 0.14),
                CLAY * (0.8 + 0.3 * own),
            );
            casters.push(wall.stone().worn(0.25));
            let post = side.joint(v(wide / 2.0, 0.0, -radius), Quat::IDENTITY);
            let post = post.bar(Vec3::NEG_Y * 0.5, Vec3::Y * (tall + 0.1), 0.10, DARK_WOOD);
            casters.push(post.wood());
            if i % 3 == 1 {
                // Painted signs.
                for (y, size) in [(0.9, v(0.34, 0.06, 0.02)), (0.9, v(0.06, 0.34, 0.02))] {
                    let sign = side.block(v(0.0, y, -radius - 0.075), size, BLOOD * 1.2);
                    casters.push(sign);
                }
            }
        }
        // Three layers, each with loose ends.
        for (i, (y, size, high)) in [(1.25, 1.42, 1.5), (1.95, 1.08, 1.5), (2.65, 0.70, 1.5)]
            .into_iter()
            .enumerate()
        {
            let size = v(radius * 2.0 * size, high, radius * 2.0 * size);
            let straw = THATCH * (0.85 + 0.15 * i as f32);
            let cone = pose.block(Vec3::Y * (y + high / 2.0), size, straw);
            casters.push(cone.shaped(Shape::Cone).hide().worn(0.3));
            for k in 0..22 {
                let angle = (k as f32 + 0.5 * i as f32) * TAU / 22.0;
                let end = pose.joint(Vec3::Y * y, Quat::from_rotation_y(angle));
                let out = size.x * 0.5;
                let long = 0.25 + 0.25 * chance(seed + k, i as i32, 42);
                let (from, to) = (v(0.0, 0.30, -out * 0.80), v(0.0, -long, -out * 1.04));
                casters.push(end.board(from, to, 0.24, 0.05, straw * 0.9).hide());
            }
        }
        for side in [-1.0, 1.0] {
            let (from, to) = (v(-side * 0.1, 3.8, 0.0), v(side * 0.55, 4.75, 0.0));
            casters.push(pose.bar(from, to, 0.07, DARK_WOOD).wood());
        }
        let charm_at = pose.joint(v(0.55, 1.35, -radius * 1.3), Quat::IDENTITY);
        charm(casters, &charm_at, 0.55, seed + 90, time);
    }

    /// The great fire on the summit, or the wood for it under the snow.
    pub(super) fn beacon(&mut self, spot: &Spot, landmark: &Landmark, time: f32) {
        let snow = Vec3::splat(0.80);
        let pyre = spot.stand(0.0, 0.0, 0.0);
        let casters = &mut self.casters;
        for (y, wide) in [(0.0, 2.5), (0.42, 2.1)] {
            let ring = pyre.block(Vec3::Y * (y + 0.05), v(wide, 0.55, wide), STONE * 0.75);
            casters.push(ring.shaped(Shape::Cylinder).stone().worn(0.5));
        }
        for i in 0..12 {
            let angle = i as f32 * TAU / 12.0 + 0.3;
            let low = Vec2::from_angle(angle) * (0.95 - 0.06 * (i % 3) as f32);
            let top = Vec2::from_angle(angle + 0.25) * 0.16;
            let tall = 2.5 + 0.5 * spot.own(i, 51);
            let (from, to) = (v(low.x, 0.5, low.y), v(top.x, tall, top.y));
            let burnt = if landmark.searched {
                PITCH * 4.0
            } else {
                DARK_WOOD
            };
            casters.push(pyre.bar(from, to, 0.17, burnt).wood().worn(0.4));
        }
        // An iron cage holds it together.
        for i in 0..6 {
            let way = Vec2::from_angle(i as f32 * TAU / 6.0);
            let (from, to) = (
                v(way.x * 1.08, 0.4, way.y * 1.08),
                v(way.x * 0.7, 2.1, way.y * 0.7),
            );
            casters.push(pyre.bar(from, to, 0.06, RUST * 0.6).metal().worn(0.9));
        }
        let ruin = spot.stand(-4.4, 2.6, 0.9);
        let ice = ruin.block(Vec3::Y * 0.8, v(2.1, 2.7, 1.9), ICE);
        casters.push(ice.shaped(Shape::Rock).stone().worn(0.0));
        let sitting = ruin.joint(v(0.0, 0.0, -1.2), Quat::IDENTITY);
        skeleton(casters, &sitting, 3);
        for i in 0..16 {
            let way = Vec2::from_angle(spot.own(i, 52) * TAU) * (4.6 + 3.4 * spot.own(i, 53));
            let tall = 0.5 + 1.7 * spot.own(i, 54) * spot.own(i, 55);
            let spike = spot.stand(way.x, way.y, 0.0);
            let lean = Quat::from_rotation_z(0.5 * (spot.own(i, 56) - 0.5));
            let spike = spike.joint(Vec3::NEG_Y * 0.2, lean);
            let size = v(0.16 + 0.2 * tall, tall + 0.3, 0.16 + 0.2 * tall);
            let spike = spike.block(Vec3::Y * tall / 2.0, size, ICE);
            casters.push(spike.shaped(Shape::Cone).stone().worn(0.0));
        }
        let mast = spot.stand(3.8, 3.4, 0.0);
        casters.push(
            mast.bar(Vec3::NEG_Y * 0.4, v(0.2, 6.4, 0.0), 0.16, WOOD * 0.7)
                .wood(),
        );
        casters.push(
            mast.bar(v(-1.0, 4.9, 0.0), v(1.3, 5.2, 0.0), 0.10, WOOD * 0.7)
                .wood(),
        );
        for i in 0..6 {
            let wave = 0.35 * (time * 4.0 - i as f32 * 0.9).sin();
            let part = v(0.45 + 0.34 * i as f32, 5.9 - 0.03 * i as f32, 0.10 * wave);
            let part = mast.joint(part, Quat::from_rotation_y(wave));
            let size = v(0.37, 0.85 - 0.09 * i as f32, 0.02);
            casters.push(part.block(Vec3::ZERO, size, BLOOD * 1.3).cloth().worn(0.4));
        }
        // What the last ones brought up here.
        for (i, (x, z)) in [(2.4, -1.8), (3.1, -1.2), (-2.6, -1.6)]
            .into_iter()
            .enumerate()
        {
            let box_ = spot.stand(x, z, 0.5 + i as f32);
            casters.push(
                box_.block(Vec3::Y * 0.28, Vec3::splat(0.62), WOOD * 0.7)
                    .wood(),
            );
            if !landmark.searched {
                casters.push(box_.block(Vec3::Y * 0.62, v(0.66, 0.10, 0.66), snow));
            }
        }
        if landmark.searched {
            self.lamp(pyre.origin + Vec3::Y * 3.0, 3.0, 32.0, FIRE_LIGHT, time);
            return;
        }
        for i in 0..7 {
            let way = Vec2::from_angle(i as f32 * 2.4) * 0.14 * i as f32;
            let lump = pyre.block(
                v(way.x, 2.5 - 0.22 * i as f32, way.y),
                v(0.7, 0.24, 0.6),
                snow,
            );
            casters.push(lump.shaped(Shape::Rock));
        }
    }

    /// The fire on the summit is seen from the whole island. So is the cold light that is there
    /// before it.
    pub(super) fn far_beacon(&mut self, landmark: &Landmark, time: f32) {
        let at = landmark.position + Vec3::Y * 1.2;
        let world = Pose::new(at, Vec2::NEG_Y);
        let halo = |up: f32, size: f32, color: Vec3, glow: f32| {
            let halo = world.block(Vec3::Y * up, Vec3::splat(size), color);
            halo.shaped(Shape::Card).of(Material::Halo).glowing(glow)
        };
        if landmark.searched {
            self.fire(at, 4.2, FIRE_LIGHT, time);
            self.clear.push(halo(5.0, 46.0, FIRE_LIGHT, 0.10));
            for i in 0..12 {
                let age = (time * 0.06 + i as f32 / 12.0).fract();
                let drift = v(
                    7.0 * age * age,
                    4.0 + 26.0 * age,
                    2.0 * (i as f32).sin() * age,
                );
                let size = Vec3::splat(2.5 + 9.0 * age);
                let puff = world.block(drift, size, Vec3::splat(0.11));
                let mut puff = puff.shaped(Shape::Card).of(Material::Halo);
                puff.alpha = 0.35 * (1.0 - age) * (age * 6.0).min(1.0);
                self.clear.push(puff);
            }
        } else {
            let pulse = 0.7 + 0.3 * (time * 0.8).sin();
            self.clear.push(halo(2.0, 9.0, GHOST, 0.05 * pulse));
        }
    }
}
