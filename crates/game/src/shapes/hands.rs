//! What the player sees of themselves: two hands and what they hold.

use std::f32::consts::FRAC_PI_2;

use glam::{Quat, Vec3};
use sim::{PlayerAction, ToolKind, ToolTier, config};

use super::*;

const SKIN: Vec3 = v(0.52, 0.29, 0.175);
const SLEEVE: Vec3 = v(0.20, 0.16, 0.10);

impl Shapes {
    pub(super) fn hands(&mut self, camera: &Camera, session: &Session, time: f32) {
        let state = session.state();
        let player = &state.player;
        // Back first, then fast forward until the hit, then slowly back.
        let swing = match player.action {
            PlayerAction::Free => 0.0,
            PlayerAction::Dodge { .. } => -0.25,
            PlayerAction::Attack { ticks_left } => {
                let left = ticks_left as f32 / config::ATTACK_TICKS as f32;
                let hit = config::ATTACK_HIT_TICKS_LEFT as f32 / config::ATTACK_TICKS as f32;
                if left > hit {
                    (1.0 - left) / (1.0 - hit)
                } else {
                    left / hit
                }
            }
        };
        let speed = player.velocity.with_y(0.0).length() / config::WALK_SPEED;
        let sway = v((time * 5.0).sin() * 0.010, (time * 10.0).sin() * 0.009, 0.0) * speed.min(1.6)
            + Vec3::Y * 0.004 * (time * 1.7).sin();
        let view = Pose {
            origin: camera.position,
            turn: Quat::from_rotation_y(-camera.yaw) * Quat::from_rotation_x(camera.pitch),
        };

        let held = player.weapon();
        let tier = held
            .and_then(|tool| player.inventory.tools.get(&tool))
            .copied()
            .unwrap_or(ToolTier::Wood);
        let wear = held
            .and_then(|tool| player.inventory.condition(tool))
            .map_or(0.0, |condition| 1.0 - condition);
        // Where the right hand grips, and how the handle leans away from upright.
        let (grip, lean) = match held {
            Some(ToolKind::Axe | ToolKind::Pickaxe | ToolKind::Hammer) => (
                v(
                    0.33 - 0.10 * swing,
                    -0.30 + 0.08 * swing,
                    -0.66 - 0.12 * swing,
                ),
                Quat::from_rotation_x(-0.12 - 1.05 * swing)
                    * Quat::from_rotation_z(0.10 + 0.35 * swing),
            ),
            Some(ToolKind::Spear) => (
                v(
                    0.36 - 0.08 * swing,
                    -0.33 + 0.05 * swing,
                    -0.62 - 0.42 * swing,
                ),
                Quat::from_rotation_y(0.30 - 0.18 * swing)
                    * Quat::from_rotation_x(-1.05 - 0.25 * swing),
            ),
            Some(ToolKind::Crossbow) => (
                v(0.20, -0.25, -0.52 + 0.08 * swing),
                Quat::from_rotation_x(-0.25 + 0.10 * swing),
            ),
            Some(ToolKind::Torch | ToolKind::PhosphorTorch) | None => (
                v(
                    0.34 - 0.12 * swing,
                    -0.36 + 0.10 * swing,
                    -0.60 - 0.30 * swing,
                ),
                Quat::from_rotation_x(-0.35 - 0.5 * swing),
            ),
        };
        let right = view.joint(grip + sway, lean);
        self.hand(&right, 1.0);
        if let Some(tool) = held {
            tool_blocks(tool, tier, wear, &right, &mut |block| {
                self.marks.push(block)
            });
        }

        if let Some(light) = player.light {
            let turn = Quat::from_rotation_z(-0.12) * Quat::from_rotation_x(-0.10);
            let place = v(-0.36, -0.30, -0.70) + sway * v(-1.0, 1.0, 1.0);
            let left = view.joint(place, turn);
            self.hand(&left, -1.0);
            tool_blocks(light, ToolTier::Wood, 0.0, &left, &mut |block| {
                self.marks.push(block);
            });
            let color = match light {
                ToolKind::PhosphorTorch => COLD_LIGHT,
                _ => FIRE_LIGHT,
            };
            let top = left.origin + left.turn * (Vec3::Y * 0.36);
            self.fire(top, 0.26, color, time);
            // A little in front, so that the hands do not drown in it.
            let lamp = view.origin + view.turn * v(-0.4, 0.45, -1.5);
            self.lamp(lamp, 1.15, 15.0, color, time);
        } else if held == Some(ToolKind::Crossbow) {
            let left = right.joint(v(-0.02, 0.0, -0.34), Quat::from_rotation_x(-1.2));
            self.hand(&left, -1.0);
        }
    }

    /// A hand around a handle that runs along +Y through the middle; `side` is 1 for the right.
    fn hand(&mut self, pose: &Pose, side: f32) {
        let marks = &mut self.marks;
        let m = |x: f32, y: f32, z: f32| v(x * side, y, z);
        let mut round = |at: Vec3, size: Vec3, shade: f32| {
            let block = pose.block(at, size, SKIN * shade);
            marks.push(block.shaped(Shape::Ball).of(Material::Skin));
        };
        // Back of the hand and the ball of the thumb.
        round(m(0.040, -0.002, 0.012), v(0.052, 0.112, 0.085), 1.0);
        round(m(0.020, -0.022, 0.036), v(0.056, 0.085, 0.050), 1.03);
        // Fingers go around the handle from behind it.
        for i in 0..4 {
            let y = 0.042 - 0.0275 * i as f32;
            let long = [0.98, 1.05, 1.0, 0.86][i];
            let joints = [
                m(0.046, y, -0.022),
                m(0.014, y - 0.002, -0.046 * long),
                m(-0.026, y - 0.004, -0.034 * long),
                m(-0.038, y - 0.006, 0.004),
            ];
            for (j, pair) in joints.windows(2).enumerate() {
                let thick = 0.0275 - 0.002 * j as f32;
                let bone = pose.bar(pair[0], pair[1], thick, SKIN);
                marks.push(bone.of(Material::Skin));
                let knuckle = pose.block(pair[1], Vec3::splat(thick * 1.04), SKIN * 0.97);
                marks.push(knuckle.shaped(Shape::Ball).of(Material::Skin));
            }
        }
        // The thumb lies across the front.
        let thumb = [
            m(0.030, 0.012, 0.045),
            m(0.002, 0.042, 0.043),
            m(-0.026, 0.056, 0.030),
        ];
        for pair in thumb.windows(2) {
            marks.push(
                pose.bar(pair[0], pair[1], 0.031, SKIN * 1.04)
                    .of(Material::Skin),
            );
            let knuckle = pose.block(pair[1], Vec3::splat(0.031), SKIN * 1.04);
            marks.push(knuckle.shaped(Shape::Ball).of(Material::Skin));
        }
        let nail = pose.block(m(-0.031, 0.060, 0.044), v(0.016, 0.014, 0.008), SKIN * 1.35);
        marks.push(nail.shaped(Shape::Ball));
        // Wrist and forearm, down to a rolled-up sleeve.
        let wrist = m(0.048, -0.045, 0.045);
        let elbow = m(0.170, -0.300, 0.300);
        let arm = pose.bar(elbow, wrist, 0.094, SKIN * 0.98);
        marks.push(arm.shaped(Shape::Taper).of(Material::Skin));
        let knob = pose.block(wrist, Vec3::splat(0.060), SKIN);
        marks.push(knob.shaped(Shape::Ball).of(Material::Skin));
        let cuff = wrist.lerp(elbow, 0.62);
        marks.push(pose.bar(cuff, elbow, 0.115, SLEEVE).cloth());
    }
}

/// A tool whose handle runs along +Y, gripped at the origin. It looks along -Z.
pub(super) fn tool_blocks(
    tool: ToolKind,
    tier: ToolTier,
    wear: f32,
    pose: &Pose,
    add: &mut dyn FnMut(Block),
) {
    let handle = |from: f32, to: f32, thick: f32| {
        pose.bar(Vec3::Y * from, Vec3::Y * to, thick, WOOD * 1.1)
            .wood()
            .worn(wear * 0.4)
    };
    let head = |block: Block| match tier {
        ToolTier::Wood => Block {
            color: PALE_WOOD * 0.8,
            ..block.wood().worn(wear * 0.6)
        },
        ToolTier::Stone => Block {
            color: STONE * 1.25,
            ..block.stone().worn(wear)
        },
        ToolTier::Metal => Block {
            color: METAL * 1.3,
            ..block.metal().worn(wear)
        },
    };
    let wrap = |y: f32, wide: f32| {
        pose.block(Vec3::Y * y, v(wide, 0.016, wide), ROPE)
            .shaped(Shape::Cylinder)
            .rope()
    };
    match tool {
        ToolKind::Axe => {
            // A stone or blade split into the handle and lashed on crosswise.
            add(handle(-0.20, 0.30, 0.044));
            let y = 0.235;
            // The butt of the head, then the blade, which gets wide and thin.
            let butt = pose.block(v(0.022, y, 0.0), v(0.085, 0.075, 0.062), STONE);
            add(head(butt.shaped(Shape::Rock)));
            let blade = pose.joint(v(-0.058, y, 0.0), Quat::from_rotation_z(-FRAC_PI_2));
            let (shape, edge) = match tier {
                ToolTier::Metal => (Shape::Taper, 0.150),
                ToolTier::Wood | ToolTier::Stone => (Shape::Rock, 0.175),
            };
            let size = v(edge, 0.150, 0.046);
            add(head(blade.block(Vec3::ZERO, size, STONE).shaped(shape)));
            let rim = pose.block(v(-0.118, y, 0.0), v(0.052, edge * 1.08, 0.020), STONE);
            add(head(rim.shaped(Shape::Ball)));
            for i in 0..4 {
                add(wrap(0.140 + 0.013 * i as f32, 0.052));
            }
            for side in [-1.0, 1.0] {
                for z in [-0.036, 0.036] {
                    let (from, to) = (v(-0.030 * side, 0.185, z), v(0.030 * side, 0.288, z));
                    add(pose.bar(from, to, 0.013, ROPE).rope());
                }
            }
        }
        ToolKind::Pickaxe => {
            add(handle(-0.20, 0.30, 0.042));
            for side in [-1.0, 1.0] {
                let (from, to) = (v(0.0, 0.25, 0.0), v(side * 0.21, 0.19, 0.0));
                let spike = pose.bar(from, to, 0.055, STONE);
                add(head(spike.shaped(Shape::Cone)));
            }
            add(head(pose.block(
                v(0.0, 0.25, 0.0),
                v(0.08, 0.06, 0.06),
                STONE,
            )));
            for i in 0..4 {
                add(wrap(0.195 + 0.014 * i as f32, 0.050));
            }
        }
        ToolKind::Hammer => {
            add(handle(-0.18, 0.24, 0.038));
            let (from, to) = (v(-0.085, 0.235, 0.0), v(0.045, 0.235, 0.0));
            add(head(pose.bar(from, to, 0.062, METAL)));
            let (from, to) = (v(0.045, 0.235, 0.0), v(0.125, 0.225, 0.0));
            add(head(pose.bar(from, to, 0.046, METAL).shaped(Shape::Cone)));
            add(head(pose.bar(
                v(-0.10, 0.235, 0.0),
                v(-0.085, 0.235, 0.0),
                0.075,
                METAL,
            )));
        }
        ToolKind::Spear => {
            add(handle(-0.75, 0.72, 0.034));
            let blade = |y: f32, tall: f32, wide: f32, flat: f32| {
                pose.block(Vec3::Y * y, v(wide, tall, flat), STONE)
                    .shaped(Shape::Cone)
            };
            add(head(blade(0.86, 0.26, 0.085, 0.026)));
            let low = pose.joint(Vec3::Y * 0.70, Quat::from_rotation_x(std::f32::consts::PI));
            add(head(
                low.block(Vec3::ZERO, v(0.085, 0.06, 0.026), STONE)
                    .shaped(Shape::Cone),
            ));
            for i in 0..7 {
                add(wrap(0.58 + 0.015 * i as f32, 0.043));
            }
            add(pose
                .bar(v(0.018, 0.585, 0.0), v(0.045, 0.49, 0.03), 0.009, ROPE)
                .rope());
        }
        ToolKind::Crossbow => {
            let stock = |y: f32, z: f32, size: Vec3| pose.block(v(0.0, y, z), size, WOOD).wood();
            add(stock(0.055, -0.14, v(0.045, 0.045, 0.62)));
            add(stock(0.02, 0.17, v(0.045, 0.10, 0.14)));
            add(pose
                .bar(v(0.0, -0.09, 0.02), v(0.0, 0.04, 0.0), 0.036, WOOD)
                .wood());
            for side in [-1.0, 1.0] {
                let middle = v(side * 0.15, 0.06, -0.41);
                let tip = v(side * 0.26, 0.06, -0.33);
                let limb =
                    |from: Vec3, to: Vec3, thick: f32| pose.bar(from, to, thick, METAL).metal();
                add(limb(v(0.0, 0.06, -0.43), middle, 0.030).worn(wear));
                add(limb(middle, tip, 0.022).worn(wear));
                add(pose.bar(tip, v(0.0, 0.085, -0.12), 0.006, CLOTH));
            }
            add(pose
                .bar(v(0.0, 0.088, -0.12), v(0.0, 0.088, -0.45), 0.012, PALE_WOOD)
                .wood());
            let (from, to) = (v(0.0, 0.088, -0.45), v(0.0, 0.088, -0.50));
            add(pose.bar(from, to, 0.022, METAL).shaped(Shape::Cone).metal());
        }
        ToolKind::Torch | ToolKind::PhosphorTorch => {
            add(handle(-0.22, 0.24, 0.042));
            let rag = pose.block(Vec3::Y * 0.28, v(0.080, 0.15, 0.080), CLOTH * 0.22);
            add(rag.shaped(Shape::Taper).cloth().worn(0.9));
            for i in 0..3 {
                add(wrap(0.205 + 0.05 * i as f32, 0.075));
            }
            let (color, glow) = match tool {
                ToolKind::PhosphorTorch => (PHOSPHOR, 1.5),
                _ => (v(1.0, 0.25, 0.03), 2.0),
            };
            let ember = pose.block(Vec3::Y * 0.345, v(0.062, 0.045, 0.062), color);
            add(ember.shaped(Shape::Ball).glowing(glow));
        }
    }
}
