//! What the player sees of themselves: two hands and what they hold.

use std::f32::consts::FRAC_PI_2;

use glam::{Quat, Vec3};
use sim::{PlayerAction, ToolKind, ToolTier, config};

use super::*;
use crate::figures::Model;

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
                    let t = (1.0 - left) / (1.0 - hit);
                    // Reaches back before it comes down with all its weight.
                    if t < 0.45 {
                        -0.42 * (t / 0.45 * FRAC_PI_2).sin()
                    } else {
                        -0.42 + 1.42 * ((t - 0.45) / 0.55).powi(2)
                    }
                } else {
                    // Sticks for a moment where it hit.
                    ((left / hit) * 1.25).min(1.0).powf(1.5)
                }
            }
        };
        let speed = player.velocity.with_y(0.0).length() / config::WALK_SPEED;
        let sway = v((time * 5.0).sin() * 0.010, (time * 10.0).sin() * 0.009, 0.0) * speed.min(1.6)
            + Vec3::Y * 0.004 * (time * 1.7).sin();
        // Cold and fear shake them, each direction at its own pace.
        let tremble = player.vitals.tremble() * 0.006;
        let shaking = v(
            (time * 61.0).sin() + (time * 37.0).sin(),
            (time * 53.0).sin() + (time * 41.0).cos(),
            0.0,
        );
        let sway = sway + shaking * tremble;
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
        self.hand(&right, Model::RightHand);
        if let Some(tool) = held {
            match Model::of_tool(tool, tier) {
                Some(model) => {
                    let Pose { origin, turn } = right;
                    self.figures.rigid(model, origin, turn, wear);
                }
                None => self.prop_marks.extend(tool_prop(tool).map(|prop| Placed {
                    wear,
                    ..right.prop(prop)
                })),
            }
        }

        if let Some(light) = player.light {
            let turn = Quat::from_rotation_z(-0.12) * Quat::from_rotation_x(-0.10);
            let place = v(-0.36, -0.30, -0.70) + sway * v(-1.0, 1.0, 1.0);
            let left = view.joint(place, turn);
            self.hand(&left, Model::LeftHand);
            self.prop_marks
                .extend(tool_prop(light).map(|prop| left.prop(prop)));
            let color = match light {
                ToolKind::PhosphorTorch => COLD_LIGHT,
                _ => FIRE_LIGHT,
            };
            let top = left.origin + left.turn * (Vec3::Y * 0.36);
            self.fire(top, 0.26, color, time);
            // A little in front, so that the hands do not drown in it.
            let lamp = view.origin + view.turn * v(-0.4, 0.45, -1.5);
            self.lamp(lamp, 1.35, 17.0, color, time);
        } else if held == Some(ToolKind::Crossbow) {
            let left = right.joint(v(-0.02, 0.0, -0.34), Quat::from_rotation_x(-1.2));
            self.hand(&left, Model::LeftHand);
        }
    }

    /// A hand around a handle that runs along +Y through the origin of the pose.
    fn hand(&mut self, pose: &Pose, model: Model) {
        self.figures.rigid(model, pose.origin, pose.turn, 0.0);
    }
}

/// Tools that are a [`Prop`]. Their handle runs along +Y, gripped at the origin, and they look
/// along -Z.
fn tool_prop(tool: ToolKind) -> Option<Prop> {
    match tool {
        // These are figures; see [`Model::of_tool`].
        ToolKind::Axe | ToolKind::Pickaxe | ToolKind::Hammer | ToolKind::Spear => None,
        ToolKind::Crossbow => Some(Prop::Crossbow),
        ToolKind::Torch => Some(Prop::Torch),
        ToolKind::PhosphorTorch => Some(Prop::PhosphorTorch),
    }
}
