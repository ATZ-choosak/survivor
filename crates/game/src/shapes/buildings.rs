//! Everything that the player builds.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

use glam::{Quat, Vec3};
use sim::{Building, BuildingKind, Condition, GameState, config};

use super::*;

impl Shapes {
    pub(super) fn building(&mut self, building: &Building, at: Vec3, state: &GameState, time: f32) {
        let worn = building.hp / building.kind.spec().max_hp;
        let casters = &mut self.casters;
        let Building {
            kind,
            condition,
            rotation,
            ..
        } = *building;
        building_blocks(kind, condition, rotation, at, &mut |mut block| {
            block.color *= 0.45 + 0.55 * worn;
            casters.push(block);
        });
        let active = building.is_active();
        match kind {
            BuildingKind::Torch => {
                let top = at + Vec3::Y * 1.62;
                self.fire(top, 0.55, FIRE_LIGHT, time);
                self.lamp(top + Vec3::Y * 0.15, 1.0, 12.0, FIRE_LIGHT, time);
            }
            BuildingKind::Campfire if active => {
                self.fire(at + Vec3::Y * 0.12, 1.15, FIRE_LIGHT, time);
                self.lamp(at + Vec3::Y * 0.8, 2.2, 18.0, FIRE_LIGHT, time);
            }
            BuildingKind::Forge => {
                let mouth = at + turn_of(rotation) * v(0.0, 0.42, -0.72);
                self.fire(mouth, 0.40, FIRE_LIGHT, time);
                self.lamp(mouth + Vec3::Y * 0.2, 0.9, 9.0, FIRE_LIGHT, time);
            }
            BuildingKind::PitchMoat if active => {
                for (x, z, size) in [
                    (-0.5, -0.4, 0.9),
                    (0.4, -0.5, 1.1),
                    (0.0, 0.1, 1.3),
                    (-0.5, 0.5, 1.0),
                    (0.5, 0.4, 0.8),
                ] {
                    self.fire(at + v(x, 0.02, z), size, FIRE_LIGHT, time + x * 7.0);
                }
                self.lamp(at + Vec3::Y * 0.9, 2.0, 15.0, FIRE_LIGHT, time);
            }
            BuildingKind::Bait => {
                self.lamp(at + Vec3::Y * 1.1, 0.5, 7.0, COLD_LIGHT, time);
            }
            BuildingKind::Spotlight if state.is_powered(building) => {
                let turn = turn_of(rotation);
                let head = at + turn * v(0.0, 1.65, -0.25);
                let halo = Pose::new(head, Vec2::NEG_Y).block(
                    Vec3::ZERO,
                    Vec3::splat(1.6),
                    v(0.9, 0.95, 1.0),
                );
                self.clear
                    .push(halo.shaped(Shape::Card).of(Material::Halo).glowing(1.2));
                // Lights the ground in front of it from above.
                self.lamps.push(Lamp {
                    at: at + turn * v(0.0, 3.2, -4.0),
                    brightness: 2.6,
                    color: v(0.85, 0.95, 1.0),
                    reach: config::SPOTLIGHT_RANGE + 3.0,
                });
            }
            BuildingKind::NoiseAlarm if active => {
                // Rings of sound.
                let ring = (time * 1.5).fract();
                for i in 0..16 {
                    let turn = Quat::from_rotation_y(i as f32 * TAU / 16.0);
                    let way = turn * Vec3::X * (0.5 + 2.5 * ring);
                    let mark = Pose { origin: at, turn };
                    let dot = mark.block(Vec3::ZERO, v(0.06, 0.04, 0.3), GOLD);
                    self.marks.push(Block {
                        center: at + way + Vec3::Y * 0.5,
                        ..dot.glowing(1.5 * (1.0 - ring))
                    });
                }
            }
            BuildingKind::Generator if active => {
                // Smoke puffs.
                for i in 0..4 {
                    let age = (time * 0.6 + i as f32 * 0.25).fract();
                    let place = turn_of(rotation) * v(0.45, 1.75 + age * 1.3, 0.35);
                    let puff = Pose::new(at, Vec2::NEG_Y).block(
                        place,
                        Vec3::splat(0.15 + 0.35 * age),
                        v(0.10, 0.10, 0.11),
                    );
                    self.clear.push(Block {
                        alpha: 0.35 * (1.0 - age),
                        ..puff.shaped(Shape::Ball)
                    });
                }
            }
            BuildingKind::Fence
            | BuildingKind::ThornFence
            | BuildingKind::SpikeTrap
            | BuildingKind::Campfire
            | BuildingKind::Bench
            | BuildingKind::CartographyTable
            | BuildingKind::Tripwire
            | BuildingKind::SteelTrap
            | BuildingKind::PitchMoat
            | BuildingKind::NoiseAlarm
            | BuildingKind::Tent
            | BuildingKind::Hammock
            | BuildingKind::Generator
            | BuildingKind::Spotlight => {}
        }
    }
}

fn turn_of(rotation: u8) -> Quat {
    Quat::from_rotation_y(f32::from(rotation) * FRAC_PI_2)
}

/// A post whose top is cut to a point.
fn stake(pose: &Pose, foot: Vec3, top: Vec3, thick: f32, shade: f32, add: &mut dyn FnMut(Block)) {
    let along = (top - foot).normalize();
    let neck = top - along * 0.24;
    add(pose.bar(foot, neck, thick, WOOD * shade).wood());
    let tip = pose.bar(neck, top, thick, PALE_WOOD * shade);
    add(tip.shaped(Shape::Cone).wood());
}

pub(super) fn building_blocks(
    kind: BuildingKind,
    condition: Condition,
    rotation: u8,
    at: Vec3,
    add: &mut dyn FnMut(Block),
) {
    let pose = Pose {
        origin: at,
        turn: turn_of(rotation),
    };
    let spent = condition == Condition::Spent;
    match kind {
        BuildingKind::Fence => {
            // A palisade on both edges of its cell, because all of it is solid.
            for side in [-1.0, 1.0f32] {
                for i in 0..6 {
                    let x = -0.83 + 0.332 * i as f32;
                    let wild = ((i * 7) as f32 + side * 3.0).sin();
                    let foot = v(x, -0.3, side * 0.62);
                    let top = v(
                        x + 0.03 * wild,
                        1.55 + 0.10 * wild,
                        side * (0.62 + 0.03 * wild),
                    );
                    stake(&pose, foot, top, 0.17, 0.9 + 0.15 * wild, add);
                }
                for y in [0.45, 1.05] {
                    let (from, to) = (v(-1.0, y, side * 0.50), v(1.0, y + 0.03, side * 0.50));
                    add(pose.bar(from, to, 0.10, DARK_WOOD * 1.2).wood());
                    for x in [-0.66, 0.34] {
                        let knot = pose.block(v(x, y, side * 0.60), v(0.2, 0.13, 0.26), ROPE);
                        add(knot.shaped(Shape::Cylinder).rope());
                    }
                }
            }
        }
        BuildingKind::ThornFence => {
            // Crossed spikes on a beam.
            add(pose
                .bar(v(-1.0, 0.72, 0.0), v(1.0, 0.72, 0.0), 0.16, DARK_WOOD * 1.2)
                .wood());
            for i in 0..5 {
                let x = -0.8 + 0.4 * i as f32;
                for side in [-1.0, 1.0f32] {
                    let shift = side * 0.06;
                    let foot = v(x + shift, -0.1, side * 0.75);
                    let top = v(x + shift, 1.55, -side * 0.78);
                    stake(&pose, foot, top, 0.12, 0.85 + 0.1 * (i % 3) as f32, add);
                }
                add(pose
                    .block(v(x, 0.74, 0.0), v(0.13, 0.26, 0.26), ROPE)
                    .shaped(Shape::Ball)
                    .rope());
            }
        }
        BuildingKind::SpikeTrap => {
            for i in 0..5 {
                let z = -0.72 + 0.36 * i as f32;
                let (from, to) = (v(-0.95, 0.04, z), v(0.95, 0.04, z));
                add(pose.board(
                    from,
                    to,
                    0.07,
                    0.30,
                    DARK_WOOD * (1.0 + 0.2 * (i % 2) as f32),
                ));
            }
            for x in [-0.66_f32, -0.22, 0.22, 0.66] {
                for z in [-0.6_f32, 0.0, 0.6] {
                    let lean = v((x * 9.0).sin() * 0.08, 0.55, (z * 7.0 + x).cos() * 0.08);
                    let spike = pose.bar(v(x, 0.05, z), v(x, 0.0, z) + lean, 0.08, METAL);
                    add(spike.shaped(Shape::Cone).metal().worn(0.4));
                }
            }
        }
        BuildingKind::Torch => {
            add(pose
                .bar(v(0.0, -0.3, 0.0), v(0.0, 1.45, 0.0), 0.11, WOOD)
                .wood());
            add(pose
                .block(v(0.0, 1.50, 0.0), v(0.20, 0.30, 0.20), CLOTH * 0.25)
                .shaped(Shape::Taper)
                .cloth()
                .worn(0.8));
            for y in [1.40, 1.58] {
                let ring = pose.block(v(0.0, y, 0.0), v(0.21, 0.04, 0.21), METAL * 0.6);
                add(ring.shaped(Shape::Cylinder).metal());
            }
        }
        BuildingKind::Campfire => {
            for i in 0..11 {
                let turn = i as f32 * TAU / 11.0;
                let size = 0.26 + 0.06 * (i as f32 * 2.3).sin();
                let place = v(turn.cos() * 0.68, 0.07, turn.sin() * 0.68);
                let stone = pose.joint(place, Quat::from_rotation_y(turn * 3.0));
                let stone = stone.block(Vec3::ZERO, v(size * 1.2, size, size), STONE);
                add(stone.shaped(Shape::Rock).stone().worn(0.3));
            }
            let burnt = if spent { 1.0 } else { 0.55 };
            for i in 0..7 {
                let turn = i as f32 * TAU / 7.0;
                let foot = v(turn.cos() * 0.45, 0.05, turn.sin() * 0.45);
                let top = v(-turn.cos() * 0.05, 0.52, -turn.sin() * 0.05);
                add(pose.bar(foot, top, 0.10, WOOD).wood().worn(burnt));
            }
            let ash = pose.block(v(0.0, 0.02, 0.0), v(1.1, 0.06, 1.1), v(0.05, 0.045, 0.04));
            add(ash.shaped(Shape::Cylinder));
        }
        BuildingKind::Bench => {
            for i in 0..4 {
                let z = -0.42 + 0.28 * i as f32;
                let shade = 0.85 + 0.12 * (i % 3) as f32;
                let (from, to) = (v(-0.98, 0.92, z), v(0.98, 0.92, z));
                add(pose.board(from, to, 0.10, 0.27, PALE_WOOD * 0.75 * shade));
            }
            for x in [-0.78, 0.78] {
                for z in [-0.4, 0.4] {
                    add(pose
                        .bar(v(x, -0.1, z), v(x, 0.88, z), 0.13, DARK_WOOD * 1.3)
                        .wood());
                }
                add(pose
                    .bar(v(x, 0.3, -0.4), v(x, 0.3, 0.4), 0.09, DARK_WOOD)
                    .wood());
            }
            let (from, to) = (v(-0.9, 0.24, 0.0), v(0.9, 0.24, 0.0));
            add(pose.board(from, to, 0.05, 0.7, WOOD));
            // A saw, a vice, a coil of rope and a half-finished plank.
            let saw = pose.joint(v(0.45, 0.99, 0.12), Quat::from_rotation_y(0.5));
            add(saw
                .block(Vec3::ZERO, v(0.55, 0.015, 0.14), METAL * 1.3)
                .metal());
            add(saw
                .block(v(0.34, 0.01, 0.0), v(0.16, 0.05, 0.12), WOOD)
                .wood());
            add(pose
                .block(v(-0.80, 1.06, -0.3), v(0.16, 0.2, 0.26), METAL * 0.6)
                .metal()
                .worn(0.5));
            for i in 0..2 {
                let ring = pose.block(
                    v(-0.5, 1.0 + 0.06 * i as f32, 0.25),
                    v(0.32, 0.06, 0.32),
                    ROPE,
                );
                add(ring.shaped(Shape::Cylinder).rope());
            }
            let (from, to) = (v(-0.35, 1.0, -0.32), v(0.85, 1.0, -0.18));
            add(pose.board(from, to, 0.05, 0.2, PALE_WOOD));
            // The tool rack behind.
            let (from, to) = (v(-0.9, 1.62, 0.52), v(0.9, 1.62, 0.52));
            add(pose.board(from, to, 0.16, 0.05, WOOD));
            for x in [-0.85, 0.85] {
                add(pose
                    .bar(v(x, 0.9, 0.52), v(x, 1.72, 0.52), 0.08, WOOD)
                    .wood());
            }
            for (x, length) in [(-0.5, 0.42), (-0.1, 0.5), (0.35, 0.36)] {
                let (from, to) = (v(x, 1.62 - length, 0.46), v(x, 1.62, 0.46));
                add(pose.bar(from, to, 0.045, WOOD * 1.2).wood());
                let head = pose.block(from, v(0.20, 0.08, 0.05), METAL);
                add(head.metal().worn(0.2));
            }
        }
        BuildingKind::Forge => {
            // A furnace of rough stones with a mouth, a chimney and an anvil.
            for (i, y) in [0.14, 0.42, 0.70, 0.98].into_iter().enumerate() {
                for j in 0..7 {
                    let turn = -FRAC_PI_2 + (j as f32 + 1.0 + 0.5 * (i % 2) as f32) * TAU / 8.5;
                    let radius = 0.70 - 0.07 * i as f32;
                    let place = v(turn.cos() * radius, y, turn.sin() * radius);
                    let stone = pose.joint(place, Quat::from_rotation_y(-turn));
                    let shade = 0.75 + 0.35 * ((i * 5 + j * 3) as f32).sin().abs();
                    let stone = stone.block(Vec3::ZERO, v(0.42, 0.36, 0.58), STONE * shade);
                    add(stone.shaped(Shape::Rock).stone());
                }
            }
            add(pose
                .block(v(0.0, 0.55, 0.05), v(1.15, 1.1, 1.0), STONE * 0.35)
                .shaped(Shape::Cylinder)
                .stone());
            add(pose
                .block(v(0.0, 1.45, 0.15), v(0.62, 0.9, 0.62), STONE * 0.8)
                .shaped(Shape::Taper)
                .stone());
            add(pose
                .block(v(0.0, 0.40, -0.52), v(0.42, 0.42, 0.10), v(1.0, 0.25, 0.04))
                .shaped(Shape::Ball)
                .glowing(2.5));
            let lintel = pose.block(v(0.0, 0.74, -0.62), v(0.7, 0.18, 0.24), STONE);
            add(lintel.shaped(Shape::Rock).stone());
            let (from, to) = (v(0.78, -0.1, -0.62), v(0.78, 0.42, -0.62));
            add(pose.bar(from, to, 0.34, WOOD).wood());
            add(pose
                .block(v(0.78, 0.52, -0.62), v(0.16, 0.20, 0.26), METAL * 0.6)
                .metal());
            add(pose
                .block(v(0.78, 0.64, -0.62), v(0.22, 0.10, 0.48), METAL * 0.7)
                .metal());
        }
        BuildingKind::CartographyTable => {
            for i in 0..4 {
                let z = -0.48 + 0.32 * i as f32;
                let (from, to) = (v(-0.9, 0.90, z), v(0.9, 0.90, z));
                add(pose.board(from, to, 0.07, 0.31, WOOD * (0.9 + 0.1 * (i % 2) as f32)));
            }
            for x in [-0.75, 0.75] {
                add(pose
                    .bar(v(x, -0.1, -0.45), v(x, 0.88, 0.45), 0.09, DARK_WOOD)
                    .wood());
                add(pose
                    .bar(v(x, -0.1, 0.45), v(x, 0.88, -0.45), 0.09, DARK_WOOD)
                    .wood());
            }
            add(pose
                .block(v(0.05, 0.95, 0.0), v(1.15, 0.012, 0.8), CLOTH * 1.05)
                .cloth());
            let island = pose.block(v(0.0, 0.955, 0.05), v(0.5, 0.012, 0.36), FIBER);
            add(island.shaped(Shape::Cylinder));
            add(pose
                .bar(v(-0.75, 0.99, -0.35), v(-0.6, 0.99, 0.4), 0.09, CLOTH)
                .cloth());
            let brass = pose.block(v(0.62, 0.99, 0.25), v(0.2, 0.07, 0.2), GOLD * 0.7);
            add(brass.shaped(Shape::Cylinder).metal());
            let (from, to) = (v(0.58, 0.95, -0.3), v(0.75, 1.3, -0.28));
            add(pose
                .bar(from, to, 0.02, v(0.7, 0.7, 0.75))
                .shaped(Shape::Cone));
        }
        BuildingKind::Tripwire => {
            for x in [-0.85, 0.85] {
                stake(&pose, v(x, -0.2, 0.0), v(x, 0.75, 0.0), 0.09, 1.0, add);
            }
            let y = if spent { 0.03 } else { 0.34 };
            let (from, to) = (v(-0.85, 0.34, 0.0), v(0.85, y, 0.0));
            add(pose.bar(from, to, 0.02, ROPE).rope());
            // A bent branch full of splinters.
            let lean = if spent { 0.1 } else { 1.1 };
            for i in 0..7 {
                let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                let turn = Quat::from_rotation_z(side * lean)
                    * Quat::from_rotation_x(0.25 * i as f32 - 0.75);
                let branch = pose.joint(v(side * 0.7, 0.12, 0.1 * i as f32 - 0.3), turn);
                let sliver = branch.block(Vec3::Y * 0.22, v(0.05, 0.5, 0.05), PALE_WOOD);
                add(sliver.shaped(Shape::Cone).wood());
            }
            let log = pose.bar(v(-0.75, 0.08, 0.34), v(0.75, 0.08, 0.34), 0.13, DARK_WOOD);
            add(log.wood());
        }
        BuildingKind::SteelTrap => {
            let iron = METAL * 0.75;
            for i in 0..12 {
                let point = |i: i32, r: f32, y: f32| {
                    let (sin, cos) = (i as f32 * TAU / 12.0).sin_cos();
                    v(cos * r, y, sin * r)
                };
                add(pose
                    .bar(point(i, 0.55, 0.07), point(i + 1, 0.55, 0.07), 0.08, iron)
                    .metal()
                    .worn(0.4));
                // Closed jaws meet in the middle.
                let (r, y) = if spent { (0.12, 0.42) } else { (0.50, 0.32) };
                let tooth = pose.bar(point(i, 0.55, 0.07), point(i, r, y), 0.09, iron * 1.4);
                add(tooth.shaped(Shape::Cone).metal().worn(0.2));
            }
            add(pose
                .block(v(0.0, 0.05, 0.0), v(0.36, 0.05, 0.36), iron)
                .shaped(Shape::Cylinder)
                .metal());
            for i in 0..5 {
                let x = 0.62 + 0.09 * i as f32;
                let link = pose.block(v(x, 0.05, 0.0), v(0.11, 0.05, 0.07), iron);
                add(link.shaped(Shape::Ball).metal());
            }
        }
        BuildingKind::PitchMoat => {
            let pool = pose.block(v(0.0, 0.015, 0.0), v(1.9, 0.07, 1.9), PITCH);
            add(pool.shaped(Shape::Cylinder).metal());
            for (x, z, size) in [
                (0.75, 0.7, 0.7),
                (-0.75, 0.72, 0.6),
                (0.7, -0.75, 0.65),
                (-0.72, -0.7, 0.7),
            ] {
                let blot = pose.block(v(x, 0.01, z), v(size, 0.06, size), PITCH);
                add(blot.shaped(Shape::Cylinder).metal());
            }
            for i in 0..6 {
                let turn = i as f32 * 1.05;
                let at = v(turn.cos() * 0.92, 0.05, turn.sin() * 0.92);
                let twig = pose.bar(at, at + v(0.25, 0.10, -0.2 * turn.cos()), 0.05, DARK_WOOD);
                add(twig.wood().worn(if spent { 1.0 } else { 0.4 }));
            }
        }
        BuildingKind::NoiseAlarm => {
            for x in [-0.88, 0.88] {
                stake(&pose, v(x, -0.2, 0.0), v(x, 1.0, 0.0), 0.08, 1.0, add);
            }
            let (left, right, low) = (v(-0.88, 0.75, 0.0), v(0.88, 0.75, 0.0), v(0.0, 0.62, 0.0));
            add(pose.bar(left, low, 0.02, ROPE).rope());
            add(pose.bar(low, right, 0.02, ROPE).rope());
            for i in 0..5 {
                let x = -0.6 + 0.3 * i as f32;
                let y = 0.62 + 0.13 * (x / 0.88).abs();
                add(pose
                    .bar(v(x, y, 0.0), v(x, y - 0.12, 0.0), 0.012, ROPE)
                    .rope());
                let can = pose.joint(
                    v(x, y - 0.21, 0.0),
                    Quat::from_rotation_z(0.2 * (i as f32).sin()),
                );
                let can = can.block(Vec3::ZERO, v(0.13, 0.18, 0.13), METAL * 1.1);
                add(can
                    .shaped(Shape::Cylinder)
                    .metal()
                    .worn(0.3 + 0.15 * i as f32));
            }
        }
        BuildingKind::Bait => {
            stake(&pose, v(0.0, -0.2, 0.0), v(0.0, 1.35, 0.0), 0.10, 0.9, add);
            add(pose
                .bar(v(-0.4, 0.95, 0.0), v(0.4, 1.0, 0.0), 0.08, BONE)
                .stone());
            for (x, y, size) in [(0.0, 1.08, 0.30), (-0.36, 0.78, 0.18), (0.36, 0.82, 0.2)] {
                let sac = pose.block(v(x, y, -0.06), Vec3::splat(size), PHOSPHOR);
                add(sac.shaped(Shape::Ball).glowing(2.0));
            }
            for i in 0..5 {
                let turn = i as f32 * 1.3;
                let at = v(turn.cos() * 0.4, 0.05, turn.sin() * 0.4);
                add(pose.bar(at, at + v(0.2, 0.03, 0.15), 0.06, BONE).stone());
            }
        }
        BuildingKind::Tent => {
            let ridge = 1.75;
            for z in [-0.95, 0.95] {
                for side in [-1.0, 1.0] {
                    let foot = v(side * 1.05, -0.1, z);
                    add(pose
                        .bar(foot, v(-side * 0.08, ridge + 0.12, z), 0.08, WOOD)
                        .wood());
                }
            }
            let (from, to) = (v(0.0, ridge, -1.05), v(0.0, ridge, 1.05));
            add(pose.bar(from, to, 0.08, WOOD).wood());
            for side in [-1.0, 1.0f32] {
                let slope = (1.0f32 / 1.7).atan();
                let sheet = pose.joint(
                    v(side * 0.52, ridge * 0.5 + 0.02, 0.0),
                    Quat::from_rotation_z(side * slope),
                );
                add(sheet.block(Vec3::ZERO, v(0.03, 1.98, 1.95), CLOTH).cloth());
            }
            let back = pose.joint(v(0.0, 0.62, 0.92), Quat::from_rotation_z(FRAC_PI_4));
            add(back
                .block(Vec3::ZERO, v(1.05, 1.05, 0.03), CLOTH * 0.8)
                .cloth());
            let bed = pose.block(
                v(0.0, 0.06, 0.1),
                v(0.8, 0.10, 1.6),
                CLOTH * v(0.45, 0.55, 0.75),
            );
            add(bed.cloth());
        }
        BuildingKind::Hammock => {
            for x in [-0.95, 0.95] {
                add(pose
                    .bar(v(x, -0.3, 0.0), v(x * 1.05, 1.5, 0.0), 0.13, WOOD)
                    .wood());
            }
            let point = |t: f32| {
                v(
                    -0.95 + 1.9 * t,
                    1.25 - 0.75 * (t * std::f32::consts::PI).sin().max(0.0),
                    0.0,
                )
            };
            for i in 0..8 {
                let (a, b) = (point(i as f32 / 8.0), point((i + 1) as f32 / 8.0));
                if (1..7).contains(&i) {
                    let along = b - a;
                    let turn = Quat::from_rotation_arc(Vec3::X, along.normalize());
                    let strip = pose.joint((a + b) / 2.0, turn);
                    let size = v(along.length() * 1.06, 0.03, 0.75);
                    add(strip
                        .block(Vec3::ZERO, size, CLOTH * v(0.95, 0.75, 0.6))
                        .cloth());
                } else {
                    for z in [-0.25, 0.0, 0.25] {
                        let (from, to) = if i == 0 {
                            (a, b + Vec3::Z * z)
                        } else {
                            (a + Vec3::Z * z, b)
                        };
                        add(pose.bar(from, to, 0.025, ROPE).rope());
                    }
                }
            }
        }
        BuildingKind::Generator => {
            let red = v(0.30, 0.07, 0.04);
            add(pose
                .block(v(0.0, 0.12, 0.0), v(1.5, 0.12, 0.9), METAL * 0.5)
                .metal()
                .worn(0.4));
            add(pose
                .block(v(-0.25, 0.60, 0.0), v(0.85, 0.85, 0.75), red)
                .metal()
                .worn(0.5));
            let (from, to) = (v(0.18, 0.58, 0.0), v(0.72, 0.58, 0.0));
            add(pose.bar(from, to, 0.62, METAL * 0.6).metal().worn(0.3));
            for x in [0.3, 0.45, 0.6] {
                let (from, to) = (v(x - 0.02, 0.58, 0.0), v(x + 0.02, 0.58, 0.0));
                add(pose.bar(from, to, 0.68, METAL * 0.4).metal());
            }
            add(pose
                .bar(v(-0.45, 1.0, 0.35), v(-0.45, 1.65, 0.35), 0.13, RUST)
                .metal()
                .worn(0.9));
            add(pose
                .block(v(-0.25, 1.12, -0.1), v(0.6, 0.22, 0.4), red * 0.7)
                .metal()
                .worn(0.3));
            let color = if spent {
                v(0.5, 0.03, 0.02)
            } else {
                v(0.05, 0.8, 0.15)
            };
            let light = pose.block(v(-0.25, 0.82, -0.39), Vec3::splat(0.08), color);
            add(light.shaped(Shape::Ball).glowing(2.0));
        }
        BuildingKind::Spotlight => {
            for i in 0..3 {
                let turn = i as f32 * TAU / 3.0 + 0.5;
                let foot = v(turn.cos() * 0.55, -0.05, turn.sin() * 0.55);
                add(pose
                    .bar(foot, v(0.0, 1.35, 0.0), 0.06, METAL * 0.6)
                    .metal()
                    .worn(0.4));
            }
            let head = pose.joint(v(0.0, 1.6, -0.05), Quat::from_rotation_x(FRAC_PI_2 - 0.35));
            let drum = head.block(Vec3::ZERO, v(0.5, 0.42, 0.5), METAL * 0.7);
            add(drum.shaped(Shape::Cylinder).metal().worn(0.3));
            let glass = head.block(v(0.0, -0.22, 0.0), v(0.44, 0.03, 0.44), v(0.8, 0.85, 0.9));
            add(glass.shaped(Shape::Cylinder).glowing(0.5));
        }
    }
}
