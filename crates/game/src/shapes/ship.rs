//! The ship on the beach and what lies around it.

use glam::{Quat, Vec2, Vec3};
use sim::{GameState, Node, RunState, ShipPart, ShipUpgrade, config};
use worldgen::Heightmap;

use super::*;
use crate::models::hull_point;

/// The keel lies on blocks this high.
const LIFT: f32 = 0.55;

impl Shapes {
    pub(super) fn ship(&mut self, state: &GameState, map: &Heightmap, time: f32) {
        let ship = &state.shipyard;
        let ground = Pose::new(ship.position, config::SHIP_FACING);
        let pose = ground.joint(Vec3::Y * LIFT, Quat::IDENTITY);
        let has = |part| ship.installed.contains(&part);
        let whole = ship.hp / config::SHIP_MAX_HP;
        // A battered hull is darker.
        let wood = WOOD * (0.65 + 0.35 * whole);
        let dark = DARK_WOOD * (0.65 + 0.35 * whole);
        // Height of the beach at a place beside the ship.
        let floor = |x: f32, z: f32| {
            let at = ground.origin + ground.turn * v(x, 0.0, z);
            map.height_at(at.x, at.z) - ground.origin.y
        };
        let casters = &mut self.casters;

        let planks = |shape| {
            pose.block(Vec3::ZERO, Vec3::splat(2.0), wood * 1.5)
                .shaped(shape)
        };
        casters.push(planks(Shape::Hull).wood());
        // Holes are closed plank by plank in reality, all together here.
        if whole > 0.8 {
            casters.push(planks(Shape::Patch).wood());
        }
        let point = |along: f32, up: f32, side: f32| {
            let at = hull_point(along, up);
            v(at.x * side, at.y, at.z)
        };
        // Keel, stem and stern post.
        for i in 0..8 {
            let (a, b) = (i as f32 / 8.0, (i + 1) as f32 / 8.0);
            let low = |t: f32| hull_point(t, 0.0).with_x(0.0) - Vec3::Y * 0.10;
            casters.push(pose.board(low(a), low(b), 0.26, 0.20, dark));
        }
        for i in 0..5 {
            let (a, b) = (i as f32 / 4.0, (i + 1) as f32 / 4.0);
            let front = |up: f32| hull_point(0.0, up).with_x(0.0) - Vec3::Z * 0.08;
            casters.push(pose.board(front(a), front(b), 0.28, 0.22, dark * 1.1));
        }
        for side in [-1.0, 1.0] {
            // Ribs that stand out above the planks, and rails along them.
            for i in 1..12 {
                let along = i as f32 / 12.0;
                let inside = |up: f32| point(along, up, side) - Vec3::X * side * 0.12;
                casters.push(pose.board(inside(0.45), inside(0.80), 0.12, 0.10, dark));
                let top = inside(1.0);
                let over = 0.18 + 0.26 * chance_of(i);
                casters.push(pose.board(inside(0.80), top + Vec3::Y * over, 0.12, 0.10, dark));
            }
            for i in 0..12 {
                let (a, b) = (i as f32 / 12.0, (i + 1) as f32 / 12.0);
                let rail = |t: f32, up: f32, out: f32| point(t, up, side) + Vec3::X * side * out;
                casters.push(pose.board(rail(a, 1.0, 0.03), rail(b, 1.0, 0.03), 0.09, 0.17, wood));
                casters.push(pose.board(
                    rail(a, 0.68, 0.05),
                    rail(b, 0.68, 0.05),
                    0.12,
                    0.09,
                    dark,
                ));
            }
        }
        // Closed at the stern, and beams and boards to stand on.
        for i in 0..6 {
            let up = 0.30 + 0.13 * i as f32;
            let end = point(1.0, up, 1.0);
            let from = end.with_x(-end.x);
            casters.push(pose.board(from, end, 0.24, 0.07, wood * (0.8 + 0.08 * i as f32)));
        }
        for i in 2..10 {
            let along = i as f32 / 11.0;
            let end = point(along, 0.62, 1.0);
            let from = end.with_x(-end.x + 0.1);
            let shade = wood * (0.75 + 0.1 * (i % 3) as f32);
            casters.push(pose.board(from, end - Vec3::X * 0.1, 0.05, 0.34, shade));
        }

        // The mast stands from the start; the parts appear as they are installed.
        let mast = v(0.0, 0.5, -0.5);
        let top = if has(ShipPart::Sail) { 7.0 } else { 3.4 };
        casters.push(
            pose.bar(mast, mast + Vec3::Y * top, 0.22, dark * 1.3)
                .wood(),
        );
        if has(ShipPart::Sail) {
            let billow = 0.10 * (time * 1.3).sin();
            for (y, wide, tall) in [(6.4, 3.0, 1.9), (4.35, 3.8, 1.9)] {
                let yard = mast + v(0.0, y, -0.1);
                let half = Vec3::X * wide / 2.0;
                casters.push(pose.bar(yard - half, yard + half, 0.12, dark).wood());
                // Bellied forward by the wind, in strips.
                for i in 0..5 {
                    let bulge = |t: f32| (t * std::f32::consts::PI).sin() * (0.35 + billow);
                    let (a, b) = (i as f32 / 5.0, (i + 1) as f32 / 5.0);
                    let from = yard - v(0.0, a * tall, bulge(a));
                    let to = yard - v(0.0, b * tall, bulge(b));
                    let along = to - from;
                    let turn = Quat::from_rotation_arc(Vec3::NEG_Y, along.normalize());
                    let strip = pose.joint((from + to) / 2.0, turn);
                    let size = v(wide * (0.92 - 0.04 * b), along.length() * 1.04, 0.03);
                    casters.push(strip.block(Vec3::ZERO, size, CLOTH).cloth());
                }
            }
            for side in [-1.0, 1.0] {
                for z in [-2.2, 1.6] {
                    let low = v(side * 1.2, 1.9, z);
                    casters.push(pose.bar(low, mast + Vec3::Y * 6.6, 0.03, ROPE).rope());
                }
            }
        }
        let mut at_part = |part: ShipPart, at: Vec3| {
            let place = pose.joint(at, Quat::IDENTITY);
            part_blocks(part, &place, &mut |block| casters.push(block));
        };
        if has(ShipPart::Rudder) {
            at_part(ShipPart::Rudder, v(0.0, 2.35, 2.5));
        }
        if has(ShipPart::Engine) {
            at_part(ShipPart::Engine, v(0.0, 1.55, 1.4));
        }
        if ship.upgrades.contains(&ShipUpgrade::Plating) {
            for side in [-1.0, 1.0] {
                for i in 2..9 {
                    let along = i as f32 / 10.0;
                    let out = Vec3::X * side * 0.07;
                    let low = point(along, 0.42, side) + out;
                    let high = point(along, 0.60, side) + out;
                    let plate = pose.board(low, high, 0.04, 0.75, METAL).metal().worn(0.35);
                    casters.push(plate);
                }
            }
        }
        if ship.upgrades.contains(&ShipUpgrade::Windlass) {
            let (from, to) = (v(-0.6, 1.75, -2.0), v(0.6, 1.75, -2.0));
            casters.push(pose.bar(from, to, 0.30, WOOD).wood());
            casters.push(
                pose.bar(from * 0.6, to * 0.6 + v(0.0, 0.7, -0.8), 0.36, ROPE)
                    .rope(),
            );
        }

        // Blocks under the keel and props against the sides.
        for z in [-2.4, -0.8, 0.8, 2.4] {
            let y = floor(0.0, z);
            let height = LIFT + 0.05 - y;
            casters.push(
                ground
                    .block(
                        v(0.0, y + height / 2.0, z),
                        v(1.5, height.max(0.1), 0.28),
                        dark,
                    )
                    .wood(),
            );
        }
        for side in [-1.0, 1.0] {
            for z in [-2.2, 0.0, 2.2] {
                let along = 0.5 + z / 8.2;
                let high = point(along, 0.60, side) + Vec3::Y * LIFT;
                let x = side * 2.35;
                let low = v(x, floor(x, z) - 0.1, z + 0.25);
                casters.push(ground.bar(low, high, 0.15, dark).wood());
            }
        }
        if ship.slipway {
            scaffold(&ground, &floor, casters);
        }
        litter(&ground, &floor, casters);
        if let RunState::Departing { .. } = state.run {
            let at = pose.origin + pose.turn * (mast + Vec3::Y * (top + 0.2));
            let lamp = Pose::new(at, Vec2::NEG_Y).block(Vec3::ZERO, Vec3::splat(0.3), GOLD);
            self.marks
                .push(lamp.shaped(Shape::Ball).glowing(3.0 + (time * 4.0).sin()));
            self.lamp(at, 1.6, 16.0, GOLD, time);
        }
    }
}

fn chance_of(index: u32) -> f32 {
    crate::models::chance(3, index)
}

/// The slipway: a platform on posts along one side, with a ladder.
fn scaffold(ground: &Pose, floor: &dyn Fn(f32, f32) -> f32, casters: &mut Vec<Block>) {
    const DECK: f32 = 1.75;
    let bar = |from: Vec3, to: Vec3, thick: f32, shade: f32| {
        ground.bar(from, to, thick, WOOD * shade).wood()
    };
    let posts = [-3.0, -1.0, 1.0, 3.0];
    for (i, z) in posts.into_iter().enumerate() {
        for x in [2.1, 3.3] {
            let y = floor(x, z);
            let over = if x > 3.0 { 1.0 } else { 0.05 };
            casters.push(bar(v(x, y - 0.3, z), v(x, DECK + over, z), 0.16, 0.75));
        }
        casters.push(bar(
            v(1.95, DECK - 0.1, z),
            v(3.45, DECK - 0.1, z),
            0.13,
            0.9,
        ));
        if let Some(next) = posts.get(i + 1) {
            let (low, high) = (floor(3.3, z) + 0.2, DECK - 0.2);
            casters.push(bar(v(3.32, low, z), v(3.32, high, *next), 0.10, 0.85));
            casters.push(bar(v(3.38, high, z), v(3.38, low, *next), 0.10, 0.8));
            // The hand rope hangs through.
            let middle = v(3.3, DECK + 0.72, (z + next) / 2.0);
            for end in [z, *next] {
                let post = v(3.3, DECK + 0.9, end);
                casters.push(ground.bar(post, middle, 0.045, ROPE).rope());
            }
        }
    }
    for i in 0..5 {
        let x = 2.2 + 0.25 * i as f32;
        let shade = 0.8 + 0.12 * (i % 3) as f32;
        let (from, to) = (v(x, DECK, -3.3), v(x, DECK + 0.01, 3.3));
        let board = ground.board(from, to, 0.06, 0.22, PALE_WOOD * 0.7 * shade);
        casters.push(board);
    }
    let foot = floor(2.8, 4.6);
    for x in [2.5, 3.0] {
        let (from, to) = (v(x, foot, 4.5), v(x, DECK + 0.5, 3.3));
        casters.push(ground.bar(from, to, 0.08, WOOD).wood());
    }
    for i in 1..7 {
        let t = i as f32 / 7.0;
        let at = v(0.0, foot + (DECK + 0.5 - foot) * t, 4.5 - 1.2 * t);
        let (from, to) = (at + Vec3::X * 2.5, at + Vec3::X * 3.0);
        casters.push(ground.bar(from, to, 0.055, WOOD).wood());
    }
}

/// Timber, tools and boards that lie around the ship.
fn litter(ground: &Pose, floor: &dyn Fn(f32, f32) -> f32, casters: &mut Vec<Block>) {
    let at = |x: f32, z: f32, up: f32| v(x, floor(x, z) + up, z);
    let pale = PALE_WOOD * 0.8;
    // A pile of boards.
    for row in 0..4 {
        for i in 0..4 {
            let x = -4.2 + 0.27 * i as f32 + 0.04 * (row % 2) as f32;
            let y = 0.06 + 0.12 * row as f32;
            let base = floor(-3.8, -2.4);
            let shift = 0.12 * chance_of(row * 4 + i);
            let (from, to) = (v(x, base + y, -3.5 + shift), v(x, base + y, -1.3 + shift));
            let shade = 0.75 + 0.45 * chance_of(row * 7 + i);
            casters.push(ground.board(from, to, 0.10, 0.24, pale * shade));
        }
    }
    // Boards left where they fell.
    for (from, to, lift, shade) in [
        ((-3.3, 1.2), (-5.0, 2.6), 0.10, 1.0),
        ((-5.2, 1.4), (-3.4, 2.5), 0.03, 0.8),
        ((-2.9, 4.0), (-1.0, 4.9), 0.03, 0.9),
        ((0.9, 5.0), (2.0, 6.4), 0.03, 1.1),
        ((-3.0, -4.4), (-1.6, -5.6), 0.03, 0.85),
    ] {
        let (from, to) = (at(from.0, from.1, lift), at(to.0, to.1, lift));
        casters.push(ground.board(from, to, 0.05, 0.24, pale * shade));
    }
    // An open toolbox with a hammer beside it.
    let place = at(-2.9, 0.5, 0.0);
    let toolbox = ground.joint(place, Quat::from_rotation_y(0.5));
    let steel = METAL * 0.6;
    for (offset, size) in [
        (v(0.0, 0.03, 0.0), v(0.60, 0.05, 0.30)),
        (v(0.0, 0.14, 0.15), v(0.60, 0.24, 0.03)),
        (v(0.0, 0.14, -0.15), v(0.60, 0.24, 0.03)),
        (v(0.30, 0.20, 0.0), v(0.03, 0.36, 0.30)),
        (v(-0.30, 0.20, 0.0), v(0.03, 0.36, 0.30)),
    ] {
        casters.push(toolbox.block(offset, size, steel).metal().worn(0.45));
    }
    let (from, to) = (v(-0.30, 0.36, 0.0), v(0.30, 0.36, 0.0));
    casters.push(toolbox.bar(from, to, 0.045, WOOD).wood());
    let hammer = ground.joint(at(-3.5, 0.9, 0.04), Quat::from_rotation_y(1.2));
    casters.push(hammer.bar(Vec3::ZERO, Vec3::X * 0.42, 0.045, WOOD).wood());
    casters.push(
        hammer
            .block(Vec3::X * 0.42, v(0.08, 0.08, 0.24), METAL)
            .metal(),
    );
}

/// A part of the ship around its middle.
pub(super) fn part_blocks(part: ShipPart, pose: &Pose, add: &mut dyn FnMut(Block)) {
    match part {
        ShipPart::Rudder => {
            // The wheel.
            let point = |angle: f32, radius: f32| {
                let (sin, cos) = angle.sin_cos();
                v(cos * radius, sin * radius, 0.0)
            };
            for i in 0..12 {
                let angle = |i: i32| i as f32 * std::f32::consts::TAU / 12.0;
                let (from, to) = (point(angle(i), 0.38), point(angle(i + 1), 0.38));
                add(pose.bar(from, to, 0.075, WOOD).wood());
            }
            for i in 0..4 {
                let end = point(i as f32 * std::f32::consts::FRAC_PI_4, 0.56);
                add(pose.bar(-end, end, 0.045, WOOD * 1.3).wood());
            }
            add(pose
                .block(Vec3::ZERO, v(0.16, 0.16, 0.14), GOLD * 0.7)
                .shaped(Shape::Ball)
                .metal());
            add(pose
                .bar(v(0.0, -0.75, 0.10), v(0.0, -0.05, 0.10), 0.13, DARK_WOOD)
                .wood());
        }
        ShipPart::Sail => {
            let (from, to) = (v(-0.6, 0.0, 0.0), v(0.6, 0.0, 0.0));
            add(pose.bar(from, to, 0.34, CLOTH).cloth());
            for x in [-0.35, 0.0, 0.35] {
                add(pose
                    .bar(v(x - 0.03, 0.0, 0.0), v(x + 0.03, 0.0, 0.0), 0.37, ROPE)
                    .rope());
            }
        }
        ShipPart::Engine => {
            add(pose
                .block(Vec3::ZERO, v(0.55, 0.48, 0.85), METAL * 0.75)
                .metal()
                .worn(0.4));
            for z in [-0.26, 0.0, 0.26] {
                let (from, to) = (v(0.0, 0.2, z), v(0.0, 0.42, z));
                add(pose.bar(from, to, 0.2, METAL * 0.55).metal().worn(0.3));
            }
            let (from, to) = (v(0.33, 0.1, 0.3), v(0.33, 0.85, 0.3));
            add(pose.bar(from, to, 0.12, RUST).metal().worn(0.9));
            let (from, to) = (v(0.0, -0.05, -0.55), v(0.0, -0.05, -0.42));
            add(pose.bar(from, to, 0.42, METAL * 0.5).metal());
        }
    }
}

impl Shapes {
    /// What is left of another ship: ribs, boards and a mast in the sand.
    pub(super) fn wreck(&mut self, node: &Node, index: usize) {
        let random = |k: u32| crate::models::chance(k, index as u32);
        let facing = Vec2::from_angle(random(1) * std::f32::consts::TAU);
        let pose = Pose::new(node.position, facing);
        let pose = pose.joint(Vec3::NEG_Y * 0.1, Quat::from_rotation_z(0.12));
        let casters = &mut self.casters;
        let old = WOOD * v(0.75, 0.78, 0.80);
        casters.push(pose.board(v(0.0, 0.08, -1.5), v(0.0, 0.05, 1.5), 0.22, 0.24, old * 0.7));
        if !node.stands() {
            // Taken apart; only the keel lies there.
            return;
        }
        for i in 0..5 {
            let z = -1.2 + 0.6 * i as f32;
            for side in [-1.0, 1.0] {
                let high = 0.75 + 0.7 * random(10 + i * 2 + u32::from(side > 0.0));
                let bend = v(side * 0.75, 0.30, z);
                casters.push(pose.bar(v(0.0, 0.1, z), bend, 0.14, old * 0.8).wood());
                let top = v(side * (0.75 + 0.18 * high), 0.30 + high, z);
                casters.push(pose.bar(bend, top, 0.12, old * 0.85).wood());
            }
        }
        for (i, y) in [0.42, 0.68].into_iter().enumerate() {
            let shade = old * (0.9 + 0.2 * i as f32);
            let (from, to) = (v(0.86, y, -1.4), v(0.86, y + 0.04, 0.9));
            casters.push(pose.board(from, to, 0.23, 0.05, shade));
        }
        let (from, to) = (v(-0.86, 0.45, -0.3), v(-0.90, 0.40, 1.5));
        casters.push(pose.board(from, to, 0.23, 0.05, old));
        casters.push(
            pose.bar(v(-0.9, 0.05, -1.3), v(0.9, 1.0, 0.5), 0.13, old)
                .wood(),
        );
        let sheet = pose.joint(v(0.1, 0.34, 0.6), Quat::from_rotation_x(0.35));
        casters.push(
            sheet
                .block(Vec3::ZERO, v(0.9, 0.04, 0.8), CLOTH * 0.7)
                .cloth(),
        );
        let iron = pose.block(v(-0.35, 0.28, -0.7), v(0.45, 0.4, 0.45), RUST * 1.2);
        casters.push(iron.metal().worn(1.0));
    }
}
