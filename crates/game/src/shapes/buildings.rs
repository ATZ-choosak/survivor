//! Everything that the player builds.

use std::f32::consts::TAU;

use glam::{Quat, Vec3};
use sim::{Blueprint, Building, BuildingKind, Condition, GameState, Spot, config};

use super::*;

impl Shapes {
    pub(super) fn building(&mut self, building: &Building, at: Vec3, state: &GameState, time: f32) {
        let worn = building.hp / building.kind.spec().max_hp;
        let (kind, condition) = (building.kind, building.condition);
        let turn = turn_of(&building.spot);
        let pose = Pose { origin: at, turn };
        self.props.push(Placed {
            // Damage makes it darker.
            color: Vec3::splat(0.45 + 0.55 * worn),
            seed: seed(at),
            ..pose.prop(Prop::of_building(kind, condition))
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
                let mouth = at + turn * v(0.0, 0.42, -0.72);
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
                    let place = turn * v(0.45, 1.75 + age * 1.3, 0.35);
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
            | BuildingKind::Spotlight
            | BuildingKind::Foundation
            | BuildingKind::Floor
            | BuildingKind::Wall
            | BuildingKind::WindowWall
            | BuildingKind::StoneWall
            | BuildingKind::HalfWall
            | BuildingKind::Doorway
            | BuildingKind::Door
            | BuildingKind::Stairs
            | BuildingKind::Roof
            | BuildingKind::Gable
            | BuildingKind::Pillar
            | BuildingKind::Bed => {}
        }
    }
}

impl Shapes {
    /// What was brought stands there already, and the rest shows as a shade of itself.
    pub(super) fn blueprint(&mut self, blueprint: &Blueprint, at: Vec3, time: f32) {
        let prop = Prop::of_building(blueprint.kind, Condition::Ready);
        let pose = Pose {
            origin: at,
            turn: turn_of(&blueprint.spot),
        };
        let share = blueprint.progress();
        let cut = cut(blueprint.kind, prop, share);
        let base = Placed {
            seed: seed(at),
            cut,
            ..pose.prop(prop)
        };
        if share > 0.0 {
            self.props.push(base);
        }
        self.clear_props.push(Placed {
            color: PLANNED,
            alpha: 0.30 + 0.05 * (time * 2.0).sin(),
            glow: 0.45,
            ..base
        });
    }

    /// What is held up to be placed.
    pub(super) fn ghost(&mut self, ghost: &Ghost, map: &Heightmap) {
        let tint = match ghost.allowed {
            Ok(()) => v(0.10, 0.85, 0.25),
            Err(_) => v(0.95, 0.10, 0.06),
        };
        let at = foot(&ghost.spot, map);
        let turn = turn_of(&ghost.spot);
        self.clear_props.push(Placed {
            color: tint,
            alpha: 0.55,
            glow: 0.35,
            cut: Vec4::NEG_W,
            ..Pose { origin: at, turn }.prop(Prop::of_building(ghost.kind, Condition::Ready))
        });
        if ghost.spot.base.is_some() {
            return;
        }
        // Its outline, following the ground.
        let half = ghost.kind.half();
        for (local, size) in [
            (Vec2::new(0.0, -half.y), v(2.0 * half.x, 0.05, 0.06)),
            (Vec2::new(0.0, half.y), v(2.0 * half.x, 0.05, 0.06)),
            (Vec2::new(-half.x, 0.0), v(0.06, 0.05, 2.0 * half.y)),
            (Vec2::new(half.x, 0.0), v(0.06, 0.05, 2.0 * half.y)),
        ] {
            let place = ghost.spot.place(local);
            let ground = map.height_at(place.x, place.y);
            let edge = Pose {
                origin: v(place.x, ground + 0.06, place.y),
                turn,
            };
            self.clear.push(Block {
                alpha: 0.55,
                glow: 0.35,
                ..edge.block(Vec3::ZERO, size, tint)
            });
        }
    }
}

/// Chalk and moonlight.
const PLANNED: Vec3 = v(0.34, 0.62, 0.85);

/// The plane that ends the finished `share` of a model: upwards, or across what lies flat.
fn cut(kind: BuildingKind, prop: Prop, share: f32) -> Vec4 {
    /// Boards and stones are this much ahead of others or behind. Must match shaders/prop.wgsl.
    const SPREAD: f32 = 0.12;
    let (low, high) = prop.bounds();
    let (way, from, to) = match kind {
        BuildingKind::Foundation | BuildingKind::Floor => (Vec3::Z, low.z, high.z),
        _ if high.y - low.y < 0.5 => (Vec3::Z, low.z, high.z),
        // Some reach into the ground, where nobody sees them grow.
        _ => (Vec3::Y, low.y.max(-0.05), high.y),
    };
    let end = from - SPREAD + (to - from + 2.0 * SPREAD) * share;
    way.extend(end)
}

fn seed(at: Vec3) -> f32 {
    at.dot(v(3.17, 5.31, 7.73)).rem_euclid(1.0)
}

pub(super) fn turn_of(spot: &Spot) -> Quat {
    Quat::from_rotation_y(spot.yaw)
}

/// The middle of the underside of what stands there.
pub fn foot(spot: &Spot, map: &Heightmap) -> Vec3 {
    let Vec2 { x, y: z } = spot.middle;
    v(x, spot.base.unwrap_or_else(|| map.height_at(x, z)), z)
}
