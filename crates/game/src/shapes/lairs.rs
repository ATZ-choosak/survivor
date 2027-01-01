//! The closed places under the island: the ways in, what stands inside, and the mechanisms.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use sim::{GameState, Loot, Mark, NoteId, Plan, Puzzle, TILE, TILES, Tile, Zone, config};
use worldgen::Heightmap;

use super::*;
use crate::burrows;

const BRICK: Vec3 = v(0.25, 0.228, 0.18);
const CAVE_ROCK: Vec3 = v(0.17, 0.155, 0.145);
const PAPER: Vec3 = v(0.78, 0.68, 0.46);
const FLARE_COLOR: Vec3 = v(1.0, 0.16, 0.06);
const WATER: Vec3 = v(0.030, 0.085, 0.085);

/// Always the same for the same place.
fn chance(x: i32, z: i32, kind: i32) -> f32 {
    burrows::random([x, z, kind])
}

/// The nearest wall: its direction, and the point on it.
fn wall_at(plan: &Plan, at: Vec3) -> (Vec2, Vec3) {
    let closed = sim::Doors {
        gate: false,
        crack: false,
    };
    let (x, z) = plan.tile_at(at.xz());
    let half = TILE / 2.0;
    let mut best = (Vec2::NEG_Y, at.xz(), f32::INFINITY);
    for dz in -1..=1 {
        for dx in -1..=1 {
            let tile = (x + dx, z + dz);
            if plan.is_solid(tile, closed) {
                continue;
            }
            let middle = plan.centre(tile);
            for way in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
                let beyond = (tile.0 + way.x as i32, tile.1 + way.y as i32);
                if !plan.is_solid(beyond, closed) {
                    continue;
                }
                let along = way.perp();
                let aside = (at.xz() - middle).dot(along).clamp(-half, half);
                let point = middle + way * half + along * aside;
                let distance = point.distance(at.xz());
                if distance < best.2 {
                    best = (way, point, distance);
                }
            }
        }
    }
    let (way, point, _) = best;
    (way, Vec3::new(point.x, at.y, point.y))
}

/// Boulders around a black mouth. No two with another `seed` look alike.
pub(super) fn cave_mouth(casters: &mut Vec<Block>, pose: &Pose, seed: i32) {
    for i in 0..11 {
        let angle = PI * i as f32 / 10.0;
        let own = |k| chance(i, k, 3 + seed * 5);
        let at = v(-angle.cos() * 2.6, angle.sin() * 2.9 - 0.2, 0.5 * own(1));
        let size = v(1.9, 1.7, 2.6) * (0.8 + 0.5 * own(2));
        let turn = Quat::from_rotation_y(own(3) * 6.0);
        let turn = turn * Quat::from_rotation_x(own(4) * 2.0);
        let rock = pose.joint(at, turn);
        let rock = rock.block(Vec3::ZERO, size, CAVE_ROCK * (0.8 + 0.4 * own(5)));
        casters.push(rock.shaped(Shape::Rock).stone());
    }
    for i in 0..7 {
        let own = |k| chance(i, k, 4 + seed * 5);
        let at = v(-3.4 + 1.15 * i as f32, 0.4 + 1.2 * own(1), 2.2 + own(2));
        let size = v(2.4, 3.0, 2.4) * (0.8 + 0.5 * own(3));
        let rock = pose.joint(at, Quat::from_rotation_y(own(4) * 6.0));
        let rock = rock.block(Vec3::ZERO, size, CAVE_ROCK * 0.9);
        casters.push(rock.shaped(Shape::Rock).stone());
    }
    let dark = pose.block(v(0.0, 1.0, 0.9), v(4.0, 3.4, 0.1), PITCH * 0.3);
    casters.push(dark);
}

impl Shapes {
    /// The ways down, where the wind has uncovered them.
    pub(super) fn entrances(&mut self, state: &GameState, map: &Heightmap, eye: Vec3, time: f32) {
        for lair in &state.lairs {
            let place = lair.entrance;
            let ground = |at: Vec3| at.with_y(map.height_at(at.x, at.z));
            let to_ship = (state.shipyard.position - place).xz().normalize_or(Vec2::X);
            let pose = Pose::new(ground(place), to_ship);
            let casters = &mut self.casters;
            match lair.zone {
                Zone::Beach | Zone::Forest => {
                    // The stern of a ship, thrown far inland, with a door between the ribs.
                    let old = WOOD * v(0.70, 0.74, 0.76);
                    for side in [-1.0f32, 1.0] {
                        for i in 0..6 {
                            let z = 0.2 + 0.95 * i as f32;
                            let low = v(side * 2.1, -0.4, z);
                            let mid = v(side * (2.5 - 0.10 * i as f32), 1.5, z);
                            let top = v(side * (1.7 - 0.10 * i as f32), 3.3 - 0.22 * i as f32, z);
                            casters.push(pose.bar(low, mid, 0.26, old * 0.6).wood());
                            casters.push(pose.bar(mid, top, 0.22, old * 0.65).wood());
                        }
                        for i in 0..9 {
                            let up = i as f32 / 9.0;
                            // Some boards have rotted away.
                            let long = 5.4 - 2.8 * chance(i, side as i32, 1);
                            let x = side * (2.3 + 0.35 * (up * PI).sin() - 0.55 * up);
                            let from = v(x, 0.15 + 3.0 * up, 0.0);
                            let to = from + v(-side * 0.5, -0.8 * up, long);
                            let shade = 0.75 + 0.4 * chance(i, side as i32, 2);
                            casters.push(pose.board(from, to, 0.36, 0.07, old * shade));
                        }
                    }
                    for i in 0..7 {
                        let z = 0.1 + 0.62 * i as f32;
                        let y = 3.25 - 0.15 * i as f32;
                        let shade = old * (0.7 + 0.3 * chance(i, 5, 1));
                        casters.push(pose.board(v(-1.7, y, z), v(1.7, y, z), 0.05, 0.56, shade));
                    }
                    let beam =
                        |x: f32| pose.bar(v(x, -0.3, -0.1), v(x, 2.6, -0.1), 0.28, old * 0.5);
                    casters.push(beam(-1.0).wood());
                    casters.push(beam(1.0).wood());
                    let (from, to) = (v(-1.9, 2.55, -0.1), v(1.9, 2.75, -0.1));
                    casters.push(pose.board(from, to, 0.42, 0.24, old * 0.6));
                    // It is dark behind the door.
                    let dark = pose.block(v(0.0, 1.2, 1.2), v(4.0, 2.7, 0.1), PITCH * 0.3);
                    casters.push(dark);
                    for side in [-1.0, 1.0] {
                        for i in 0..5 {
                            let y = 0.25 + 0.5 * i as f32;
                            let (from, to) = (v(side * 1.0, y, 0.0), v(side * 2.2, y, 0.1));
                            let shade = 0.7 + 0.4 * chance(i, 9, side as i32);
                            casters.push(pose.board(from, to, 0.46, 0.06, old * shade));
                        }
                    }
                    if !lair.open {
                        for (i, (low, high)) in [(0.35, 0.7), (1.0, 0.8), (1.5, 1.85), (2.2, 2.05)]
                            .into_iter()
                            .enumerate()
                        {
                            let (from, to) = (v(-1.25, low, -0.24), v(1.25, high, -0.24));
                            let shade = PALE_WOOD * (0.5 + 0.1 * i as f32);
                            casters.push(pose.board(from, to, 0.24, 0.06, shade));
                        }
                    }
                    let mast = pose.bar(v(1.3, 1.5, 3.5), v(4.2, 6.6, 5.2), 0.34, old * 0.7);
                    casters.push(mast.wood());
                    let sail = pose.joint(v(2.9, 3.7, 4.4), Quat::from_rotation_z(-0.5));
                    let sail = sail.joint(Vec3::ZERO, Quat::from_rotation_x(0.2));
                    let cloth = sail.block(Vec3::ZERO, v(2.6, 1.7, 0.03), CLOTH * 0.45);
                    casters.push(cloth.cloth().worn(0.5));
                }
                Zone::TidalCave => {
                    cave_mouth(casters, &pose, 0);
                    if !lair.open {
                        // Somebody has nailed it shut.
                        for (i, x) in [-1.2, -0.5, 0.25, 0.95].into_iter().enumerate() {
                            let lean = 0.25 * (i as f32 * 2.3).sin();
                            let (from, to) = (v(x, -0.2, -0.3), v(x + lean, 2.35, -0.15));
                            casters.push(pose.board(from, to, 0.30, 0.07, WOOD * 0.8));
                        }
                        let (from, to) = (v(-1.9, 1.5, -0.4), v(1.9, 1.2, -0.4));
                        casters.push(pose.board(from, to, 0.24, 0.08, DARK_WOOD));
                    }
                }
                // They have no lair.
                Zone::Caverns => {}
                Zone::Ruins => {
                    // A gate at the edge of a shaft.
                    let block = |at: Vec3, size: Vec3, i: i32| {
                        let shade = BRICK * (0.75 + 0.5 * chance(i, 6, 1));
                        pose.block(at, size, shade).stone().worn(0.4)
                    };
                    for side in [-1.0, 1.0] {
                        for i in 0..5 {
                            let wide = 0.95 - 0.02 * i as f32;
                            let shift = 0.06 * (chance(i, 7, side as i32) - 0.5);
                            let at = v(side * 1.7 + shift, 0.05 + 0.72 * i as f32, 0.0);
                            casters.push(block(at, v(wide, 0.70, wide), i));
                        }
                    }
                    casters.push(block(v(0.0, 3.62, 0.0), v(4.9, 0.62, 1.05), 9));
                    casters.push(block(v(0.2, 4.16, 0.0), v(3.2, 0.46, 0.9), 10));
                    for i in 0..12 {
                        let angle = i as f32 * TAU / 12.0;
                        let at = v(angle.cos() * 1.75, 0.10, 1.9 + angle.sin() * 1.75);
                        let stone = pose.joint(at, Quat::from_rotation_y(-angle));
                        let shade = BRICK * (0.7 + 0.5 * chance(i, 8, 1));
                        let stone = stone.block(Vec3::ZERO, v(0.55, 0.5, 0.86), shade);
                        casters.push(stone.stone().worn(0.5));
                    }
                    if lair.puzzle == Puzzle::Solved && !lair.open {
                        // Filled up by the fallen temple.
                        for i in 0..14 {
                            let own = |k| chance(i, k, 11) - 0.5;
                            let at = v(own(1) * 2.6, 0.3 + 0.5 * own(2), 1.9 + own(3) * 2.6);
                            let rock = pose.joint(at, Quat::from_rotation_y(own(4) * 6.0));
                            let size = Vec3::splat(1.0 + own(5));
                            let rock = rock.block(Vec3::ZERO, size, BRICK * 0.9);
                            casters.push(rock.shaped(Shape::Rock).stone());
                        }
                    } else {
                        let dark = pose.block(v(0.0, 0.16, 1.9), v(3.1, 0.02, 3.1), PITCH * 0.3);
                        casters.push(dark.shaped(Shape::Cylinder));
                        if lair.open {
                            // The climbing rope goes down.
                            let (top, edge) = (v(1.25, 1.0, 0.1), v(0.4, 0.45, 0.75));
                            casters.push(pose.bar(top, edge, 0.045, ROPE).rope());
                            let below = edge + v(0.0, -0.9, 0.35);
                            casters.push(pose.bar(edge, below, 0.045, ROPE).rope());
                        }
                    }
                    for (x, z, tall) in [(-3.6, 1.2, 2.3), (3.7, 2.4, 1.2), (-2.9, 4.4, 0.8)] {
                        let at = ground(pose.origin + pose.turn * v(x, 0.0, z));
                        let pillar = Pose::new(at, to_ship);
                        let (from, to) = (Vec3::NEG_Y * 0.3, Vec3::Y * tall);
                        casters.push(pillar.bar(from, to, 0.72, BRICK * 0.9).stone().worn(0.5));
                    }
                }
            }
            match lair.zone {
                Zone::Beach | Zone::Forest => self.haunt(&pose, eye, time),
                Zone::TidalCave => self.maw(&pose, eye, 0, time),
                Zone::Caverns => {}
                Zone::Ruins => self.jaws(&pose, eye, time),
            }
            // A faint light, so that it can be found at night.
            let lamp = pose.origin + pose.turn * v(0.0, 2.3, -0.4);
            if lair.open
                && state
                    .lair(lair.zone)
                    .is_some_and(|l| l.puzzle != Puzzle::Solved)
            {
                self.fire(lamp, 0.16, COLD_LIGHT, time);
                self.lamp(lamp, 0.35, 7.0, COLD_LIGHT, time);
            }
        }
    }

    /// Everything inside a lair or an ore cave except for its walls.
    pub(super) fn lair(&mut self, plan: &Plan, state: &GameState, time: f32) {
        let zone = plan.zone;
        self.furnish(plan, time);
        // An ore cave has no doors and nothing to solve.
        let puzzle = state.lair(zone).map_or(Puzzle::Solved, |lair| lair.puzzle);
        if let Some(lair) = state.lair(zone) {
            self.doors(plan, lair.doors());
        }
        let ceiling = plan.base + burrows::height(zone);
        for (mark, at) in plan.marks() {
            let (wall, foot) = wall_at(plan, at);
            // Looks away from the wall.
            let pose = Pose::new(at, -wall);
            match mark {
                Mark::Entry => self.way_out(zone, &pose, ceiling - at.y, time),
                Mark::Device(index) => {
                    let pose = Pose::new(foot - v(wall.x, 0.0, wall.y) * 0.42, -wall);
                    self.device(&pose, index, puzzle, time);
                }
                Mark::Hoist => self.hoist(plan, &pose, puzzle, ceiling, time),
                Mark::Part => self.held_part(zone, state, puzzle, at, ceiling, time),
                Mark::Den => self.den(at),
                Mark::Lamp => self.light(zone, foot, wall, time),
                Mark::Note(_) => {}
            }
        }
        if zone == Zone::TidalCave {
            // One sheet of water over the whole cave; the walls hide the rest.
            let sea = state.sea_at(plan.mark(Mark::Entry));
            let middle = plan.origin() + Vec2::splat(TILES as f32 * TILE / 2.0);
            let wave = 0.012 * (time * 1.3).sin();
            let sheet = Block {
                alpha: 0.72,
                ..Pose::new(Vec3::new(middle.x, sea + wave, middle.y), Vec2::NEG_Y)
                    .block(
                        Vec3::ZERO,
                        v(TILES as f32 * TILE, 0.01, TILES as f32 * TILE),
                        WATER,
                    )
                    .of(Material::Water)
            };
            self.clear.push(sheet);
        }
        for rock in &state.rocks {
            let left = rock.ticks_left as f32 / config::ROCKFALL_TICKS as f32;
            // Dust and a shadow first, then the fall.
            let fall = (left / 0.45).min(1.0);
            let high = burrows::height(zone) * fall * fall;
            let seed = (rock.at.x * 10.0) as i32;
            let turn = Quat::from_rotation_x(left * 9.0) * Quat::from_rotation_z(left * 5.0);
            for i in 0..4 {
                let own = |k| chance(seed, i, k) - 0.5;
                let offset = v(own(1) * 1.5, high + 0.3 + own(2) * 0.5, own(3) * 1.5);
                let rock = Pose::new(rock.at, Vec2::NEG_Y).joint(offset, turn);
                let size = Vec3::splat(0.75 + 0.5 * own(4));
                let rock = rock.block(Vec3::ZERO, size, BRICK * 0.9);
                self.casters.push(rock.shaped(Shape::Rock).stone());
            }
            for i in 0..14 {
                let own = |k| chance(seed + 7, i, k);
                let age = (own(1) + (1.0 - left) * 1.5).fract();
                let up = burrows::height(zone) * (1.0 - age);
                let offset = v((own(2) - 0.5) * 2.0, up, (own(3) - 0.5) * 2.0);
                let grit = Pose::new(rock.at, Vec2::NEG_Y);
                let grit = grit.block(offset, Vec3::splat(0.03 + 0.05 * own(4)), BRICK);
                self.marks.push(grit.shaped(Shape::Rock).stone());
            }
            let shade = Pose::new(rock.at + Vec3::Y * 0.05, Vec2::NEG_Y);
            let wide = config::ROCKFALL_RADIUS * 2.0;
            let shade = shade.block(Vec3::ZERO, v(wide, 0.02, wide), PITCH);
            self.clear.push(Block {
                alpha: 0.25 + 0.35 * (1.0 - left),
                ..shade.shaped(Shape::Cylinder)
            });
        }
    }

    /// Ribs, pillars or dripstones along the walls.
    fn furnish(&mut self, plan: &Plan, time: f32) {
        let open = sim::Doors {
            gate: true,
            crack: true,
        };
        let tall = burrows::height(plan.zone);
        // Every ore cave has stones of its own.
        let salt = plan.cavern().map_or(0, |index| 50 * (index as i32 + 1));
        for z in 0..TILES as i32 {
            for x in 0..TILES as i32 {
                if plan.is_solid((x, z), open) {
                    continue;
                }
                let middle = plan.centre((x, z));
                let own = |k| chance(x, z, k + salt);
                let floor = plan.floor_at(middle);
                let pose = Pose::new(Vec3::new(middle.x, floor, middle.y), Vec2::NEG_Y);
                let sides = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y];
                let walls = sides
                    .into_iter()
                    .filter(|s| plan.is_solid((x + s.x as i32, z + s.y as i32), open));
                let casters = &mut self.casters;
                if own(20) < 0.10
                    && let Some(side) = walls.clone().next()
                {
                    // Others were here before.
                    let out = v(side.x, 0.0, side.y);
                    let rest = Pose::new(pose.origin + out * 0.50, -side);
                    dread::skeleton(casters, &rest, x * 31 + z);
                }
                let hangs = match plan.zone {
                    Zone::Beach | Zone::Forest | Zone::Ruins => 0.12,
                    Zone::TidalCave | Zone::Caverns => 0.0,
                };
                if own(21) < hangs {
                    let high = plan.base - floor + tall - 0.1;
                    let top = pose.joint(v(0.5, high, 0.4), Quat::from_rotation_y(own(22) * TAU));
                    dread::chain(casters, &top, 0.5 + 0.9 * own(23), time);
                }
                match plan.zone {
                    Zone::Beach | Zone::Forest => {
                        for side in walls {
                            // A frame of the ship on every wall, bent inwards above.
                            let out = v(side.x, 0.0, side.y);
                            let along = v(-side.y, 0.0, side.x) * 0.95;
                            let foot = out * 0.93 + along;
                            let bend = foot + Vec3::Y * (tall - 0.7);
                            casters.push(pose.bar(foot, bend, 0.17, DARK_WOOD * 0.75).wood());
                            let top = bend - out * 0.55 + Vec3::Y * 0.65;
                            casters.push(pose.bar(bend, top, 0.15, DARK_WOOD * 0.7).wood());
                        }
                        if z % 2 == 0 {
                            let y = tall - 0.10;
                            let beam =
                                pose.block(v(0.0, y, 0.0), v(2.0, 0.2, 0.18), DARK_WOOD * 0.6);
                            casters.push(beam.wood());
                        }
                        // Cargo that broke loose.
                        if own(1) < 0.10 {
                            let turn = Quat::from_rotation_y(own(2) * TAU);
                            let crate_ = pose.joint(v(0.6, 0.27, 0.6), turn);
                            let side = 0.42 + 0.2 * own(3);
                            let block = crate_.block(Vec3::ZERO, Vec3::splat(side), WOOD * 0.6);
                            casters.push(block.wood().worn(0.1));
                        } else if own(1) > 0.92 {
                            let (from, to) = (v(-0.6, 0.0, 0.5), v(-0.6, 0.78, 0.5));
                            casters.push(pose.bar(from, to, 0.52, WOOD * 0.65).wood());
                            for y in [0.14, 0.62] {
                                let hoop = v(-0.6, y, 0.5);
                                let hoop = pose.bar(hoop, hoop + Vec3::Y * 0.06, 0.55, RUST);
                                casters.push(hoop.metal().worn(0.9));
                            }
                        }
                    }
                    Zone::TidalCave | Zone::Caverns => {
                        for i in 0..3 {
                            let own = |k| chance(x * 3 + i, z, k + salt);
                            if own(1) > 0.55 {
                                continue;
                            }
                            let at = v((own(2) - 0.5) * 1.6, 0.0, (own(3) - 0.5) * 1.6);
                            let long = 0.35 + 1.3 * own(4) * own(4);
                            // The ceiling of the deep places hangs higher over the floor.
                            let top = plan.base - floor + tall + 0.3;
                            let stone = pose.joint(at + Vec3::Y * top, Quat::from_rotation_x(PI));
                            let stone = stone.block(
                                Vec3::Y * (long / 2.0),
                                v(0.16 + 0.12 * long, long + 0.3, 0.16 + 0.12 * long),
                                CAVE_ROCK * 1.1,
                            );
                            casters.push(stone.shaped(Shape::Cone).stone());
                        }
                        // Stones and weeds at the foot of the walls.
                        for side in walls {
                            let out = v(side.x, 0.0, side.y);
                            let at = out * 0.8 + v(-side.y, 0.0, side.x) * (own(5) - 0.5) * 1.4;
                            let size = v(0.7, 0.5, 0.6) * (0.5 + 0.9 * own(6));
                            let rock = pose.joint(at, Quat::from_rotation_y(own(7) * TAU));
                            let rock = rock.block(Vec3::ZERO, size, CAVE_ROCK * 0.95);
                            casters.push(rock.shaped(Shape::Rock).stone());
                            if own(8) < 0.35 && plan.zone == Zone::TidalCave {
                                for i in 0..5 {
                                    let sway = 0.06 * (time * 1.1 + i as f32).sin();
                                    let from = at + v(0.08 * i as f32 - 0.16, 0.1, 0.0) - out * 0.2;
                                    let to = from + v(sway, 0.45 + 0.1 * i as f32, sway);
                                    let weed = pose.bar(from, to, 0.035, v(0.05, 0.11, 0.05));
                                    casters.push(weed.hide());
                                }
                            }
                        }
                    }
                    Zone::Ruins => {
                        for side in walls {
                            let out = v(side.x, 0.0, side.y);
                            let along = v(-side.y, 0.0, side.x);
                            if (x + z) % 2 == 0 {
                                // Half a pillar with foot and head.
                                let at = out * 0.98;
                                let shade = BRICK * (0.85 + 0.25 * own(9));
                                let size = v(0.62, tall, 0.62);
                                let shaft = pose.block(at + Vec3::Y * tall / 2.0, size, shade);
                                casters.push(shaft.stone().worn(0.35));
                                for y in [0.16, tall - 0.2] {
                                    let ring = v(0.80, 0.36, 0.80);
                                    let ring = pose.block(at + Vec3::Y * y, ring, shade * 0.9);
                                    casters.push(ring.stone().worn(0.5));
                                }
                            } else if own(10) < 0.4 {
                                let at = out * 0.72 + along * (own(11) - 0.5) + Vec3::Y * 0.12;
                                let size = v(0.55, 0.36, 0.45) * (0.6 + 0.7 * own(12));
                                let rock = pose.joint(at, Quat::from_rotation_y(own(13) * TAU));
                                let rock = rock.block(Vec3::ZERO, size, BRICK * 0.85);
                                casters.push(rock.stone().worn(0.6));
                            }
                        }
                    }
                }
            }
        }
    }

    /// What still blocks the way at the gate and the crack.
    fn doors(&mut self, plan: &Plan, doors: sim::Doors) {
        let tall = burrows::height(plan.zone);
        for z in 0..TILES as i32 {
            for x in 0..TILES as i32 {
                let closed = match plan.tile(x, z) {
                    Tile::Gate => !doors.gate,
                    Tile::Crack => !doors.crack,
                    Tile::Rock | Tile::Hall | Tile::Low | Tile::Niche => false,
                };
                if !closed {
                    continue;
                }
                let middle = plan.centre((x, z));
                let floor = plan.floor_at(middle);
                let pose = Pose::new(Vec3::new(middle.x, floor, middle.y), Vec2::X);
                let casters = &mut self.casters;
                match plan.zone {
                    Zone::Beach | Zone::Forest => {
                        for i in 0..5 {
                            let at = v(-0.8 + 0.4 * i as f32, tall / 2.0, 0.0);
                            let shade = WOOD * (0.55 + 0.25 * chance(x, z, i));
                            casters.push(pose.block(at, v(0.39, tall, 0.5), shade).wood());
                        }
                        for y in [0.5, 1.5, 2.5] {
                            let band = pose.block(v(0.0, y, 0.0), v(2.0, 0.16, 0.6), RUST);
                            casters.push(band.metal().worn(0.8));
                        }
                    }
                    Zone::TidalCave | Zone::Caverns => {
                        // Loose stones with dark gaps in between.
                        for i in 0..22 {
                            let own = |k| chance(x * 31 + i, z, k) - 0.5;
                            let at = v(own(1) * 2.0, tall * (0.5 + own(2)), own(3) * 0.8);
                            let turn = Quat::from_rotation_y(own(4) * 6.0);
                            let rock = pose.joint(at, turn);
                            let size = v(1.1, 0.9, 1.0) * (1.0 + 0.6 * own(5));
                            let shade = CAVE_ROCK * (1.5 + own(6) * 0.5);
                            let rock = rock.block(Vec3::ZERO, size, shade);
                            casters.push(rock.shaped(Shape::Rock).stone().worn(0.5));
                        }
                    }
                    Zone::Ruins => {
                        let slab = pose.block(
                            Vec3::Y * tall / 2.0,
                            v(2.02, tall, 0.6),
                            BRICK * v(0.75, 0.8, 0.85),
                        );
                        casters.push(slab.stone().worn(0.2));
                        // The seal: rings that shine a little.
                        for (radius, count) in [(0.75, 16), (0.42, 10)] {
                            for i in 0..count {
                                let angle = i as f32 * TAU / count as f32;
                                let at = v(angle.cos() * radius, 1.6 + angle.sin() * radius, 0.0);
                                let mark = pose.joint(at, Quat::from_rotation_z(angle));
                                let mark = mark.block(Vec3::ZERO, v(0.05, 0.12, 0.66), GOLD);
                                self.marks.push(mark.glowing(0.35));
                            }
                        }
                    }
                }
            }
        }
    }

    /// Up to the light of day.
    fn way_out(&mut self, zone: Zone, pose: &Pose, tall: f32, time: f32) {
        let casters = &mut self.casters;
        let day = v(0.55, 0.75, 1.0);
        match zone {
            Zone::Beach | Zone::Forest | Zone::Ruins => {
                // A ladder or the rope, below a hole that the sky shines through.
                if zone == Zone::Ruins {
                    let top = Vec3::Y * tall;
                    let sway = v(0.05 * (time * 0.9).sin(), 0.4, 0.0);
                    casters.push(pose.bar(sway, top, 0.05, ROPE).rope());
                } else {
                    for x in [-0.28, 0.28] {
                        let (from, to) = (v(x, 0.0, 0.1), v(x, tall, 0.7));
                        casters.push(pose.bar(from, to, 0.08, WOOD).wood());
                    }
                    for i in 1..10 {
                        let up = i as f32 / 10.0;
                        let at = v(0.0, tall * up, 0.1 + 0.6 * up);
                        let (from, to) = (at - Vec3::X * 0.28, at + Vec3::X * 0.28);
                        casters.push(pose.bar(from, to, 0.05, WOOD * 1.1).wood());
                    }
                }
                let hole = pose.block(v(0.0, tall - 0.03, 0.4), v(1.3, 0.04, 1.3), day);
                self.marks.push(hole.shaped(Shape::Cylinder).glowing(0.8));
            }
            Zone::TidalCave | Zone::Caverns => {
                let hole = pose.block(v(0.0, 1.3, 0.95), v(2.0, 2.8, 0.1), day);
                self.marks.push(hole.shaped(Shape::Ball).glowing(0.8));
            }
        }
        // It breathes a little light into the dark.
        self.lamps.push(Lamp {
            at: pose.origin + Vec3::Y * (tall - 0.8),
            brightness: 0.5,
            color: day,
            reach: 9.0,
        });
    }

    /// Dial, valve or switch, on a post in front of the wall.
    fn device(&mut self, pose: &Pose, index: usize, puzzle: Puzzle, time: f32) {
        let casters = &mut self.casters;
        let face = pose.joint(v(0.0, 1.25, 0.05), Quat::IDENTITY);
        match puzzle {
            Puzzle::Dials { .. } | Puzzle::Hoist | Puzzle::Hoisting { .. } => {
                // A brass dial with a mark for each number, and a pointer.
                let number = match puzzle {
                    Puzzle::Dials { set } => set[index],
                    _ => 1,
                };
                let board = face.block(v(0.0, 0.0, 0.12), v(0.62, 0.72, 0.12), DARK_WOOD);
                casters.push(board.wood());
                let post = pose.block(v(0.0, 0.45, 0.14), v(0.16, 0.95, 0.12), DARK_WOOD);
                casters.push(post.wood());
                let turned = Quat::from_rotation_x(FRAC_PI_2);
                let plate = face.joint(v(0.0, 0.0, 0.04), turned);
                let plate = plate.block(Vec3::ZERO, v(0.5, 0.05, 0.5), GOLD * 0.7);
                casters.push(plate.shaped(Shape::Cylinder).metal().worn(0.06));
                let way = |i: u8| {
                    let angle = f32::from(i) * TAU / f32::from(config::DIAL_MAX);
                    v(-angle.sin(), angle.cos(), 0.0)
                };
                for i in 0..config::DIAL_MAX {
                    // As many notches as the number says.
                    for k in 0..=i {
                        let aside =
                            way(i).cross(Vec3::Z) * 0.022 * (f32::from(k) - f32::from(i) / 2.0);
                        let at = way(i) * 0.20 + aside + Vec3::NEG_Z * 0.01;
                        let lit = i + 1 == number;
                        let notch =
                            face.block(at, Vec3::splat(0.014), if lit { GOLD } else { PITCH });
                        let glow = if lit { 2.0 } else { 0.0 };
                        self.marks.push(notch.shaped(Shape::Ball).glowing(glow));
                    }
                }
                let tip = way(number.saturating_sub(1)) * 0.155 + Vec3::NEG_Z * 0.03;
                let hand = face.bar(Vec3::NEG_Z * 0.03, tip, 0.035, METAL * 0.5);
                casters.push(hand.shaped(Shape::Cone).metal());
            }
            Puzzle::Valves { .. } | Puzzle::Draining { .. } | Puzzle::Solved => {
                let done = match puzzle {
                    Puzzle::Valves { .. } => 0.0,
                    _ => 1.0,
                };
                let spin = done * time * 0.6;
                casters.push(
                    pose.bar(v(0.0, -0.2, 0.25), v(0.0, 2.9, 0.25), 0.26, RUST)
                        .metal()
                        .worn(0.9),
                );
                for y in [0.35, 1.25, 2.2] {
                    let ring = pose.bar(v(0.0, y - 0.05, 0.25), v(0.0, y + 0.05, 0.25), 0.36, RUST);
                    casters.push(ring.metal().worn(0.7));
                }
                let axle = face.bar(v(0.0, 0.0, 0.2), v(0.0, 0.0, -0.16), 0.07, METAL);
                casters.push(axle.metal().worn(0.6));
                let wheel = face.joint(v(0.0, 0.0, -0.14), Quat::from_rotation_z(spin));
                let red = v(0.42, 0.06, 0.03);
                let point = |i: i32| {
                    let (sin, cos) = (i as f32 * FRAC_PI_4).sin_cos();
                    v(cos * 0.26, sin * 0.26, 0.0)
                };
                for i in 0..8 {
                    casters.push(
                        wheel
                            .bar(point(i), point(i + 1), 0.045, red)
                            .metal()
                            .worn(0.4),
                    );
                }
                for i in 0..4 {
                    casters.push(wheel.bar(point(i), -point(i), 0.03, red).metal().worn(0.4));
                }
                // One to three stripes tell them apart.
                for i in 0..=index {
                    let y = 1.62 + 0.09 * i as f32;
                    let stripe = pose.bar(v(0.0, y, 0.25), v(0.0, y + 0.045, 0.25), 0.29, CLOTH);
                    self.marks.push(stripe.glowing(0.25));
                }
            }
            Puzzle::Switches { .. } | Puzzle::Unsealed | Puzzle::Collapsing { .. } => {
                let on = match puzzle {
                    Puzzle::Switches { on } => on[index],
                    _ => true,
                };
                let base = pose.block(v(0.0, 0.5, 0.1), v(0.62, 1.05, 0.55), BRICK * 0.9);
                casters.push(base.stone().worn(0.3));
                let slab = pose.block(v(0.0, 1.06, 0.1), v(0.8, 0.14, 0.72), BRICK * 1.1);
                casters.push(slab.stone().worn(0.3));
                let lean = if on { -0.75 } else { 0.75 };
                let lever = pose.joint(v(0.0, 1.10, 0.1), Quat::from_rotation_x(lean));
                casters.push(lever.bar(Vec3::ZERO, Vec3::Y * 0.48, 0.055, METAL).metal());
                let (color, glow) = if on { (GOLD, 2.0) } else { (GOLD * 0.35, 0.0) };
                let knob = lever.block(Vec3::Y * 0.52, Vec3::splat(0.13), color);
                casters.push(knob.shaped(Shape::Ball).metal().glowing(glow));
                if on {
                    self.lamp(lever.origin + Vec3::Y * 0.6, 0.35, 5.0, GOLD, time);
                }
            }
        }
    }

    /// The winch, and its chain over the hatch.
    fn hoist(&mut self, plan: &Plan, pose: &Pose, puzzle: Puzzle, ceiling: f32, time: f32) {
        let working = matches!(puzzle, Puzzle::Hoisting { .. });
        let casters = &mut self.casters;
        for x in [-0.42, 0.42] {
            let (from, to) = (v(x, 0.0, 0.35), v(x, 1.0, 0.0));
            casters.push(pose.bar(from, to, 0.12, DARK_WOOD).wood());
            let (from, to) = (v(x, 0.0, -0.35), v(x, 1.0, 0.0));
            casters.push(pose.bar(from, to, 0.12, DARK_WOOD).wood());
        }
        let spin = if working { time * 4.0 } else { 0.4 };
        let drum = pose.joint(Vec3::Y * 0.95, Quat::from_rotation_x(spin));
        casters.push(
            drum.bar(v(-0.4, 0.0, 0.0), v(0.4, 0.0, 0.0), 0.3, WOOD)
                .wood(),
        );
        for i in 0..6 {
            let x = -0.25 + 0.1 * i as f32;
            let turn = drum.bar(v(x, 0.0, 0.0), v(x + 0.06, 0.0, 0.0), 0.36, ROPE);
            casters.push(turn.rope());
        }
        let missing = matches!(puzzle, Puzzle::Dials { .. } | Puzzle::Hoist);
        if !missing {
            // The gears that the player has brought.
            let gear = drum.bar(v(0.5, 0.0, 0.0), v(0.58, 0.0, 0.0), 0.56, METAL);
            casters.push(gear.metal());
            let crank = drum.bar(v(-0.52, 0.0, 0.0), v(-0.52, 0.38, 0.0), 0.05, METAL);
            casters.push(crank.metal());
        }
        let hatch = plan.mark(Mark::Part);
        let world = Pose::new(Vec3::ZERO, Vec2::NEG_Y);
        let pulley = hatch.with_y(ceiling - 0.35);
        let rope = world.bar(pose.origin + Vec3::Y, pulley, 0.04, ROPE);
        casters.push(rope.rope());
        let wheel = world.block(pulley, v(0.12, 0.34, 0.34), METAL * 0.7);
        casters.push(wheel.metal().worn(0.5));
    }

    /// The stolen part, as long as it cannot be taken.
    fn held_part(
        &mut self,
        zone: Zone,
        state: &GameState,
        puzzle: Puzzle,
        at: Vec3,
        ceiling: f32,
        time: f32,
    ) {
        let Some(part) = zone.part() else { return };
        let world = Pose::new(at, Vec2::NEG_Y);
        let lying = (state.pickups.iter()).any(|p| p.loot == Loot::ShipPart(part));
        let casters = &mut self.casters;
        let props = &mut self.props;
        let mut show = |pose: Pose| props.push(pose.prop(Prop::of_part(part)));
        match puzzle {
            Puzzle::Dials { .. } | Puzzle::Hoist | Puzzle::Hoisting { .. } => {
                let up = match puzzle {
                    Puzzle::Hoisting { ticks_left } => {
                        1.0 - ticks_left as f32 / config::HOIST_TICKS as f32
                    }
                    _ => 0.0,
                };
                show(world.joint(Vec3::Y * 0.6, Quat::from_rotation_z(0.4)));
                // Wreckage lies on it, until the hoist has lifted it.
                let load = world.joint(
                    Vec3::Y * (up * 1.5),
                    Quat::from_rotation_y(0.08 * (time * 1.5).sin() * up),
                );
                for i in 0..9 {
                    let own = |k| chance(i, k, 21) - 0.5;
                    let from = v(own(1) * 2.4, 0.5 + 0.12 * i as f32, own(2) * 2.4 - 0.9);
                    let to = v(own(3) * 2.4, 0.3 + 0.14 * i as f32, own(4) * 2.4 + 0.9);
                    let shade = WOOD * (0.65 + 0.4 * own(5));
                    casters.push(load.board(from, to, 0.08, 0.30, shade));
                }
                let hook = v(0.0, 1.4, 0.0);
                let chain = Vec3::Y * (ceiling - 0.35 - at.y - up * 1.5);
                casters.push(load.bar(hook, chain, 0.045, ROPE).rope());
            }
            Puzzle::Valves { .. } | Puzzle::Draining { .. } => {
                // It lies on the floor of the flooded chamber.
                show(world.joint(Vec3::Y * 0.3, Quat::from_rotation_y(0.7)));
                let mast = world.bar(v(-2.2, 0.2, -0.6), v(1.9, 0.5, 0.9), 0.24, WOOD);
                casters.push(mast.wood());
            }
            Puzzle::Switches { .. }
            | Puzzle::Unsealed
            | Puzzle::Collapsing { .. }
            | Puzzle::Solved => {
                if zone == Zone::Ruins {
                    let base = world.block(Vec3::Y * 0.2, v(1.5, 0.45, 1.5), BRICK);
                    casters.push(base.stone().worn(0.3));
                    if !lying && matches!(puzzle, Puzzle::Switches { .. }) {
                        show(world.joint(Vec3::Y * 0.7, Quat::IDENTITY));
                    }
                }
            }
        }
    }

    /// Bones of those who came before.
    fn den(&mut self, at: Vec3) {
        for i in 0..16 {
            let own = |k| chance(i, k, 31);
            let angle = own(1) * TAU;
            let place = v(angle.cos(), 0.0, angle.sin()) * (0.5 + 1.5 * own(2));
            let pose = Pose::new(at, Vec2::NEG_Y)
                .joint(place + Vec3::Y * 0.05, Quat::from_rotation_y(own(3) * TAU));
            let old = BONE * (0.45 + 0.3 * own(5));
            if i % 5 == 0 {
                let skull = pose.block(Vec3::Y * 0.08, v(0.17, 0.19, 0.22), old);
                self.casters.push(skull.shaped(Shape::Ball).stone());
                for x in [-0.04, 0.04] {
                    let hole = pose.block(v(x, 0.09, -0.10), Vec3::splat(0.05), PITCH);
                    self.casters.push(hole.shaped(Shape::Ball));
                }
            } else {
                let half = 0.12 + 0.14 * own(4);
                let bone = pose.bar(Vec3::X * -half, Vec3::X * half, 0.04, old);
                self.casters.push(bone.stone());
            }
        }
    }

    fn light(&mut self, zone: Zone, at: Vec3, wall: Vec2, time: f32) {
        // Far enough from the wall for each kind.
        let away = match zone {
            Zone::Beach | Zone::Forest => 0.35,
            Zone::TidalCave | Zone::Caverns => 0.65,
            Zone::Ruins => 0.80,
        };
        let at = at - v(wall.x, 0.0, wall.y) * away;
        let pose = Pose::new(at, -wall);
        let world = Pose::new(at, Vec2::NEG_Y);
        match zone {
            Zone::Beach | Zone::Forest => {
                // A lantern on a hook, which swings as if the ship were still at sea.
                let hook = v(0.0, 2.55, 0.25);
                self.casters.push(
                    pose.bar(v(0.0, 2.6, 0.5), hook, 0.05, RUST)
                        .metal()
                        .worn(0.8),
                );
                let swing = Quat::from_rotation_x(0.12 * (time * 1.3 + at.x).sin());
                let lantern = pose.joint(hook, swing);
                let casters = &mut self.casters;
                casters.push(
                    lantern
                        .bar(Vec3::ZERO, v(0.0, -0.2, 0.0), 0.015, METAL)
                        .metal(),
                );
                for y in [-0.22, -0.50] {
                    let lid = lantern.block(Vec3::Y * y, v(0.20, 0.05, 0.20), RUST);
                    casters.push(lid.shaped(Shape::Cylinder).metal().worn(0.6));
                }
                for (x, z) in [(-0.08, 0.0), (0.08, 0.0), (0.0, -0.08), (0.0, 0.08)] {
                    let (from, to) = (v(x, -0.5, z), v(x, -0.22, z));
                    casters.push(lantern.bar(from, to, 0.014, METAL).metal());
                }
                let flame = lantern.origin + lantern.turn * v(0.0, -0.46, 0.0);
                self.fire(flame, 0.17, FIRE_LIGHT, time);
                let lamp = lantern.origin + lantern.turn * v(0.0, -0.3, -0.35);
                self.lamp(lamp, 0.9, 11.0, FIRE_LIGHT, time);
            }
            Zone::TidalCave | Zone::Caverns => {
                // Mushrooms that shine by themselves.
                for i in 0..9 {
                    let own = |k| chance((at.x * 7.0) as i32 + i, (at.z * 7.0) as i32, k);
                    let foot = v((own(1) - 0.5) * 1.1, 0.0, (own(2) - 0.5) * 1.1);
                    let tall = 0.14 + 0.34 * own(3);
                    let top = foot + v((own(4) - 0.5) * 0.1, tall, 0.0);
                    let stem = world.bar(foot, top, 0.035, v(0.35, 0.50, 0.42));
                    self.casters.push(stem.hide().glowing(0.25));
                    let wide = 0.12 + 0.20 * own(5);
                    let cap = world.block(top, v(wide, wide * 0.55, wide), PHOSPHOR);
                    let pulse = 1.0 + 0.25 * (time * 0.8 + i as f32).sin();
                    self.casters
                        .push(cap.shaped(Shape::Ball).glowing(0.9 * pulse));
                }
                let halo = world.block(Vec3::Y * 0.35, Vec3::splat(2.6), COLD_LIGHT);
                self.clear
                    .push(halo.shaped(Shape::Card).of(Material::Halo).glowing(0.10));
                self.lamps.push(Lamp {
                    at: at + Vec3::Y * 0.9,
                    brightness: 0.55,
                    color: COLD_LIGHT,
                    reach: 11.0,
                });
            }
            Zone::Ruins => {
                // A bowl of fire on a foot of stone.
                let casters = &mut self.casters;
                let foot = world.bar(Vec3::ZERO, Vec3::Y * 0.8, 0.34, BRICK);
                casters.push(foot.shaped(Shape::Taper).stone().worn(0.3));
                let bowl = world.joint(Vec3::Y * 0.92, Quat::from_rotation_x(PI));
                let bowl = bowl.block(Vec3::ZERO, v(0.8, 0.34, 0.8), METAL * 0.35);
                casters.push(bowl.shaped(Shape::Taper).metal().worn(0.5));
                let coals = world.block(Vec3::Y * 1.08, v(0.62, 0.08, 0.62), v(1.0, 0.22, 0.03));
                casters.push(coals.shaped(Shape::Rock).glowing(1.4));
                self.fire(at + Vec3::Y * 1.05, 0.62, FIRE_LIGHT, time);
                self.lamp(at + Vec3::Y * 1.7, 1.2, 12.0, FIRE_LIGHT, time);
            }
        }
    }

    /// Written pages that nobody has picked up yet.
    pub(super) fn pages(&mut self, state: &GameState, map: &Heightmap, eye: Vec3, time: f32) {
        if state.lairs.is_empty() {
            return;
        }
        for note in NoteId::ALL {
            let Some(place) = state.note_place(note) else {
                continue;
            };
            if state.notes.contains(&note) || place.xz().distance(eye.xz()) > 70.0 {
                continue;
            }
            let at = place.with_y(collision::height(map, state, place.x, place.z));
            let turn = Vec2::from_angle(note as u8 as f32 * 1.7);
            let pose = Pose::new(at, turn);
            // On top of a small crate, held by a stone.
            let side = pose.block(Vec3::Y * 0.2, v(0.5, 0.46, 0.42), WOOD * 0.75);
            self.casters.push(side.wood().worn(0.3));
            for y in [0.05, 0.36] {
                let rim = pose.block(Vec3::Y * y, v(0.54, 0.07, 0.46), DARK_WOOD);
                self.casters.push(rim.wood());
            }
            for (i, turn) in [0.25, -0.1].into_iter().enumerate() {
                let y = 0.440 + 0.006 * i as f32;
                let page = pose.joint(Vec3::Y * y, Quat::from_rotation_y(turn));
                let page = page.block(Vec3::ZERO, v(0.22, 0.005, 0.30), PAPER);
                self.casters.push(page.cloth().glowing(0.10));
            }
            let stone = pose.block(v(0.07, 0.465, 0.09), v(0.09, 0.05, 0.07), STONE);
            self.casters.push(stone.shaped(Shape::Rock).stone());
            let pulse = 0.05 + 0.03 * (time * 2.0).sin();
            let halo = pose.block(Vec3::Y * 0.5, Vec3::splat(0.9), PAPER);
            let halo = halo.shaped(Shape::Card).of(Material::Halo);
            self.clear.push(halo.glowing(pulse));
        }
    }

    pub(super) fn flares(&mut self, state: &GameState, time: f32) {
        for (i, flare) in state.flares.iter().enumerate() {
            let pose = Pose::new(flare.position, Vec2::from_angle(i as f32 * 2.4));
            let stick = pose.bar(
                v(0.0, 0.03, 0.12),
                v(0.0, 0.05, -0.12),
                0.035,
                v(0.4, 0.05, 0.03),
            );
            self.casters.push(stick);
            // It dies down in its last seconds.
            let left = (flare.ticks_left as f32 * config::TICK_SECONDS / 3.0).min(1.0);
            let top = flare.position + pose.turn * v(0.0, 0.06, -0.14);
            self.fire(top, 0.30 * (0.4 + 0.6 * left), FLARE_COLOR, time * 1.7);
            let lamp = flare.position + Vec3::Y * 0.8;
            let reach = config::FLARE_LIGHT + 3.0;
            self.lamp(lamp, 1.6 * left, reach, FLARE_COLOR, time * 2.0);
        }
    }
}
