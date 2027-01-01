//! Life in the sea that only decorates: shoals of fish, jellyfish, and what floats in the water.

use std::f32::consts::TAU;

use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use sim::{Animal, Mood};
use worldgen::Heightmap;

use super::*;
use crate::burrows;

/// Side of the squares of the sea that each have their own shoal, and how many around the
/// camera are looked at in each direction.
const SQUARE: f32 = 9.0;
const SQUARES: i32 = 4;
/// Specks in the water around the camera, and the side of the cube that they are in.
const SPECKS: i32 = 260;
const AROUND: f32 = 9.0;

struct Species {
    /// Width, height and length.
    size: Vec3,
    body: Vec3,
    band: Vec3,
    count: i32,
    speed: f32,
}

const SPECIES: [Species; 6] = [
    // Clownfish, blue tangs, yellow tangs, silver sardines, parrotfish and moorish idols.
    Species {
        size: v(0.05, 0.09, 0.17),
        body: v(0.85, 0.24, 0.03),
        band: v(0.85, 0.85, 0.82),
        count: 6,
        speed: 0.5,
    },
    Species {
        size: v(0.05, 0.16, 0.26),
        body: v(0.02, 0.10, 0.62),
        band: v(0.01, 0.01, 0.05),
        count: 9,
        speed: 0.8,
    },
    Species {
        size: v(0.04, 0.17, 0.21),
        body: v(0.85, 0.66, 0.03),
        band: v(0.90, 0.78, 0.25),
        count: 10,
        speed: 0.7,
    },
    Species {
        size: v(0.04, 0.07, 0.24),
        body: v(0.42, 0.50, 0.56),
        band: v(0.14, 0.24, 0.32),
        count: 22,
        speed: 1.5,
    },
    Species {
        size: v(0.11, 0.18, 0.44),
        body: v(0.05, 0.46, 0.42),
        band: v(0.72, 0.18, 0.36),
        count: 4,
        speed: 0.6,
    },
    Species {
        size: v(0.04, 0.20, 0.20),
        body: v(0.80, 0.78, 0.55),
        band: v(0.03, 0.03, 0.03),
        count: 5,
        speed: 0.5,
    },
];

/// Those that can be caught: a mullet and a bass.
const CATCH: [Species; 2] = [
    Species {
        size: v(0.10, 0.14, 0.56),
        body: v(0.17, 0.21, 0.22),
        band: v(0.24, 0.28, 0.28),
        count: 1,
        speed: 1.0,
    },
    Species {
        size: v(0.12, 0.19, 0.50),
        body: v(0.13, 0.14, 0.07),
        band: v(0.20, 0.18, 0.09),
        count: 1,
        speed: 1.0,
    },
];

fn chance(square: [i32; 2], id: i32) -> f32 {
    burrows::random([square[0], square[1], id])
}

impl Shapes {
    pub(super) fn sea_life(
        &mut self,
        session: &Session,
        camera: &Camera,
        map: &Heightmap,
        time: f32,
    ) {
        let state = session.state();
        let eye = camera.position;
        let sea = state.sea_at(eye);
        // From higher up they are too small to see.
        if eye.y > sea + 14.0 {
            return;
        }
        let middle = (eye.xz() / SQUARE).floor().as_ivec2();
        for (x, z) in (-SQUARES..=SQUARES).flat_map(|x| (-SQUARES..=SQUARES).map(move |z| (x, z))) {
            let square = [middle.x + x, middle.y + z];
            let own = |id| chance(square, id);
            let at = (Vec2::new(square[0] as f32, square[1] as f32)
                + 0.25
                + 0.5 * Vec2::new(own(1), own(2)))
                * SQUARE;
            let floor = map.height_at(at.x, at.y);
            let deep = sea - floor;
            if deep < 1.8 || at.distance(eye.xz()) > SQUARE * SQUARES as f32 {
                continue;
            }
            if own(3) < 0.70 {
                let high = 0.7 + (deep - 1.4).min(6.0) * own(4) * 0.8;
                let home = v(at.x, floor + high, at.y);
                self.shoal(square, home, sea, eye, map, time);
            }
            if deep > 4.0 && own(5) < 0.13 {
                let high = deep * (0.35 + 0.4 * own(6));
                self.jellyfish(v(at.x + 3.0, floor + high, at.y), own(7), time);
            }
        }
        if eye.y < sea {
            self.specks(eye, sea, time);
            self.bubbles(session, camera, sea, time);
        }
    }

    fn shoal(
        &mut self,
        square: [i32; 2],
        home: Vec3,
        sea: f32,
        eye: Vec3,
        map: &Heightmap,
        time: f32,
    ) {
        let own = |id| chance(square, id);
        let kind = &SPECIES[(own(10) * SPECIES.len() as f32) as usize % SPECIES.len()];
        let around = 1.6 + 2.6 * own(11);
        let way = if own(12) < 0.5 { -1.0 } else { 1.0 };
        for fish in 0..kind.count {
            let mine = |id| chance(square, 100 + fish * 8 + id);
            // Together, but not in step.
            let behind = 1.9 * mine(0);
            let radius = around * (0.8 + 0.4 * mine(1));
            let turn = way * (time * kind.speed / around - behind) + own(13) * TAU;
            let wobble = (time * (0.7 + 0.5 * mine(2)) + mine(3) * TAU).sin();
            let flat = home.xz() + Vec2::from_angle(turn) * radius * v2(1.35, 0.8);
            let mut at = v(
                flat.x,
                home.y + 1.1 * (mine(4) - 0.5) + 0.18 * wobble,
                flat.y,
            );
            at.y = at.y.max(map.height_at(at.x, at.z) + 0.35).min(sea - 0.35);
            // They give way to whoever comes close.
            let off = at - eye;
            let near = off.length();
            if near < 1.6 {
                at += off.normalize_or(Vec3::X) * (1.6 - near);
            }
            let facing = Vec2::from_angle(turn).perp() * way * v2(1.35, 0.8);
            let scale = 1.15 + 0.6 * mine(5);
            self.fish(
                kind,
                at,
                facing.normalize_or(Vec2::X),
                scale,
                time * 9.0 + mine(6) * TAU,
            );
        }
    }

    /// One that can be caught, with a pale belly and eyes.
    pub(super) fn game_fish(&mut self, animal: &Animal, at: Vec3, time: f32) {
        let own = animal.id.0 as f32 * 0.618;
        let kind = &CATCH[usize::from(own.fract() < 0.5)];
        let scale = 0.85 + 0.35 * (own * 1.7).fract();
        let beat = match animal.mood {
            Mood::Flee { .. } | Mood::Charge { .. } | Mood::Strike { .. } => 24.0,
            Mood::Graze { .. } | Mood::Roam { .. } | Mood::Threaten { .. } => 8.0,
        };
        let phase = time * beat + own * TAU;
        self.fish(kind, at, animal.facing, scale, phase);
        let body = Pose::new(at, animal.facing)
            .joint(Vec3::ZERO, Quat::from_rotation_y(0.10 * phase.sin()));
        let size = kind.size * scale;
        let under = v(0.0, size.y * -0.10, size.z * -0.02);
        let belly = body.block(under, size * v(0.94, 0.84, 0.90), v(0.46, 0.48, 0.45));
        self.marks.push(belly.shaped(Shape::Ball));
        for side in [-0.33, 0.33] {
            let eye = v(size.x * side, size.y * 0.09, size.z * -0.36);
            let eye = body.block(eye, Vec3::splat(size.y * 0.15), v(0.01, 0.01, 0.01));
            self.marks.push(eye.shaped(Shape::Ball));
        }
    }

    fn fish(&mut self, kind: &Species, at: Vec3, facing: Vec2, scale: f32, beat: f32) {
        let swing = beat.sin();
        let body = Pose::new(at, facing).joint(Vec3::ZERO, Quat::from_rotation_y(0.10 * swing));
        let size = kind.size * scale;
        let marks = &mut self.marks;
        marks.push(body.block(Vec3::ZERO, size, kind.body).shaped(Shape::Ball));
        let band = v(size.x * 1.06, size.y * 0.97, size.z * 0.26);
        marks.push(
            body.block(Vec3::NEG_Z * size.z * 0.14, band, kind.band)
                .shaped(Shape::Ball),
        );
        let tail = body.joint(Vec3::Z * size.z * 0.46, Quat::from_rotation_y(0.55 * swing));
        for up in [-1.0, 1.0] {
            let lobe = tail.joint(Vec3::ZERO, Quat::from_rotation_x(up * -0.6));
            let lobe_size = v(size.x * 0.22, size.y * 0.24, size.z * 0.36);
            let lobe = lobe.block(Vec3::Z * size.z * 0.14, lobe_size, kind.body * 0.9);
            marks.push(lobe.shaped(Shape::Ball));
        }
        let fin = v(size.x * 0.20, size.y * 0.42, size.z * 0.46);
        let fin = body.block(v(0.0, size.y * 0.42, size.z * 0.06), fin, kind.body * 0.8);
        marks.push(fin.shaped(Shape::Ball));
    }

    /// A bell that opens and closes, and threads that trail below it.
    fn jellyfish(&mut self, home: Vec3, own: f32, time: f32) {
        let beat = (time * 1.6 + own * TAU).sin();
        let drift = v(
            (time * 0.11 + own * 9.0).sin(),
            0.5 * (time * 0.23 + own * 5.0).sin(),
            0.0,
        );
        let pose = Pose::new(home + drift, Vec2::from_angle(own * TAU));
        let size = 0.34 + 0.30 * own;
        let color = v(0.75, 0.42, 0.70).lerp(v(0.35, 0.62, 0.90), own);
        let bell = v(
            size * (1.0 + 0.14 * beat),
            size * (0.62 - 0.12 * beat),
            size * (1.0 + 0.14 * beat),
        );
        let mut glow = |block: Block, alpha: f32| {
            let mut block = block.glowing(0.35);
            block.alpha = alpha;
            self.clear.push(block);
        };
        for i in 0..7 {
            let turn = Vec2::from_angle(i as f32 / 7.0 * TAU) * size * 0.34;
            let mut from = v(turn.x, -0.05, turn.y);
            for step in 0..3 {
                let wave = (time * 1.3 - step as f32 * 0.9 + i as f32).sin() * 0.06;
                let to = from + v(wave, -size * 0.55, wave * 0.6);
                glow(pose.bar(from, to, 0.012, color * 0.8), 0.45);
                from = to;
            }
        }
        glow(
            pose.block(Vec3::ZERO, bell * 0.55, color * 1.3)
                .shaped(Shape::Ball),
            0.45,
        );
        glow(
            pose.block(Vec3::ZERO, bell, color).shaped(Shape::Ball),
            0.32,
        );
    }

    /// Without them, clear water would look like air.
    fn specks(&mut self, eye: Vec3, sea: f32, time: f32) {
        let half = AROUND / 2.0;
        for i in 0..SPECKS {
            let own = |id| chance([i, 991], id);
            let sway = (time * (0.2 + 0.3 * own(4)) + own(5) * TAU).sin();
            let place = v(
                own(1) * AROUND + 0.35 * sway,
                own(2) * AROUND - time * 0.03,
                own(3) * AROUND + 0.25 * sway,
            );
            let offset = (place - eye + half).rem_euclid(Vec3::splat(AROUND)) - half;
            let at = eye + offset;
            let edge = 1.0 - (offset.length() / half).powi(2);
            if edge <= 0.0 || offset.length() < 0.5 || at.y > sea - 0.05 {
                continue;
            }
            let size = 0.004 + 0.008 * own(6) * own(6);
            let speck = Pose::new(at, Vec2::NEG_Y).block(
                Vec3::ZERO,
                Vec3::splat(size),
                v(0.55, 0.68, 0.62),
            );
            let mut speck = speck.shaped(Shape::Ball).glowing(0.08);
            speck.alpha = edge * 0.6;
            self.clear.push(speck);
        }
    }

    /// The breath of a diver, now and then.
    fn bubbles(&mut self, session: &Session, camera: &Camera, sea: f32, time: f32) {
        if session.is_flying() {
            return;
        }
        let forward = camera.forward().with_y(0.0).normalize_or(Vec3::NEG_Z);
        for i in 0..16 {
            let own = |id| chance([i, 992], id);
            // Every few seconds a cloud of them.
            let age = time.rem_euclid(4.0) - 0.5 * own(1);
            if !(0.0..2.4).contains(&age) {
                continue;
            }
            let side = forward.cross(Vec3::Y);
            let sway = 0.05 * (age * 9.0 + own(2) * TAU).sin();
            let at = camera.position
                + forward * (0.55 + 0.35 * own(3))
                + side * (0.5 * (own(4) - 0.5) + sway)
                + Vec3::Y * (age * (0.55 + 0.35 * own(5)) - 0.28);
            if at.y > sea {
                continue;
            }
            let size = 0.010 + 0.022 * own(6);
            let bubble = Pose::new(at, Vec2::NEG_Y).block(
                Vec3::ZERO,
                Vec3::splat(size),
                v(0.75, 0.90, 0.95),
            );
            let mut bubble = bubble.shaped(Shape::Ball).glowing(0.15);
            bubble.alpha = 0.40;
            self.clear.push(bubble);
        }
    }
}

const fn v2(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}
