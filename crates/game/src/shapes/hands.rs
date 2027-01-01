//! What the player sees of themselves: two arms, what they hold and what they do with it.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{EulerRot, Mat3, Quat, Vec2, Vec3};
use sim::{PlayerAction, SupplyKind, ToolKind, ToolTier, config};

use super::*;
use crate::{
    figures::{HandClip, Model},
    gestures::Gesture,
};

/// How long a hand goes down with one thing and comes up with another, in seconds.
const CHANGE: f32 = 0.42;
/// Share of the movements of the hand at which a blow lands. See `movements` in
/// tools/blender/player_hand.py.
const HIT: f32 = 0.6;

/// What the hands held in the last frame, so that they can put it away.
#[derive(Debug, Default)]
pub(super) struct Holding {
    right: Change,
    left: Change,
    seconds: f64,
    /// How many strokes a swimmer has made, and how far the arms are out for them, from 0 to 1.
    strokes: f32,
    swims: f32,
}

#[derive(Debug, Default, Clone, Copy)]
struct Change {
    old: Option<ToolKind>,
    new: Option<ToolKind>,
    begin: f64,
}

impl Change {
    /// What is seen in the hand, and how far down the hand is, from 0 to 1.
    fn follow(&mut self, held: Option<ToolKind>, seconds: f64) -> (Option<ToolKind>, f32) {
        if held != self.new {
            // In the middle of another change it goes on with whatever is seen.
            let (seen, _) = self.at(seconds);
            *self = Self {
                old: seen,
                new: held,
                begin: seconds,
            };
        }
        self.at(seconds)
    }

    fn at(&self, seconds: f64) -> (Option<ToolKind>, f32) {
        let t = (seconds - self.begin) as f32 / CHANGE;
        if t < 0.4 {
            (self.old, smooth(0.0, 0.4, t))
        } else {
            (self.new, 1.0 - smooth(0.4, 1.0, t))
        }
    }
}

fn smooth(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 0 before `a`, 1 from `b` to `c`, and 0 again after `d`.
fn hump([a, b, c, d]: [f32; 4], x: f32) -> f32 {
    smooth(a, b, x) * (1.0 - smooth(c, d, x))
}

/// One arm in front of the camera.
#[derive(Clone, Copy)]
struct Arm {
    /// Where the hand closes around a handle that runs along its +Y. The fingers point along -Z.
    at: Vec3,
    turn: Quat,
    elbow: Vec3,
    clip: HandClip,
    /// How far it is in the clip. Those that repeat go on by themselves.
    phase: Option<f32>,
}

impl Arm {
    fn go(&mut self, at: Vec3, turn: Quat, share: f32) {
        self.at = self.at.lerp(at, share);
        self.turn = self.turn.slerp(turn, share);
    }

    fn does(&mut self, clip: HandClip, phase: Option<f32>) {
        (self.clip, self.phase) = (clip, phase);
    }

    /// Out of sight at 1.
    fn sink(&mut self, share: f32) {
        self.at += v(0.0, -0.48, 0.10) * share;
        self.turn = Quat::from_rotation_x(-0.5 * share) * self.turn;
    }
}

/// Something in a hand that is not a tool.
#[derive(Clone, Copy)]
struct Held {
    prop: Prop,
    offset: Vec3,
    turn: Quat,
}

const RIGHT_ELBOW: Vec3 = Vec3::new(0.40, -0.60, -0.16);
const LEFT_ELBOW: Vec3 = Vec3::new(-0.40, -0.60, -0.16);

impl Shapes {
    pub(super) fn hands(&mut self, camera: &Camera, session: &Session, time: f32) {
        let state = session.state();
        let player = &state.player;
        let seconds = session.seconds();
        // Arms that swim cannot hold on to everything.
        let free = player.action == PlayerAction::Free;
        let strokes = player.swimming && free && session.gestures().current().is_none();
        let kept = player
            .weapon()
            .filter(|tool| !strokes || matches!(tool, ToolKind::Spear | ToolKind::Crossbow));
        let (held, right_down, light, left_down, stroke, swims) = {
            let Holding {
                right,
                left,
                seconds: last,
                strokes: done,
                swims,
            } = &mut self.holding;
            let step = (seconds - *last).clamp(0.0, 0.1) as f32;
            // One a second and a half at full speed, and slowly to stay afloat.
            *done += step * (0.30 + 0.17 * player.velocity.length());
            let wanted = if strokes { 1.0 } else { 0.0 };
            *swims += (wanted - *swims) * (1.0 - (-7.0 * step).exp());
            if !(0.0..2.0).contains(&(seconds - *last)) {
                // Another game.
                let still = |tool| Change {
                    old: tool,
                    new: tool,
                    begin: f64::NEG_INFINITY,
                };
                (*right, *left) = (still(kept), still(player.light));
                *swims = wanted;
            }
            *last = seconds;
            let (held, right) = right.follow(kept, seconds);
            let (light, left) = left.follow(player.light, seconds);
            (held, right, light, left, *done, *swims)
        };

        // Back first, then fast forward until the hit, then slowly back.
        let mut blow = None;
        let swing = match player.action {
            PlayerAction::Free => 0.0,
            PlayerAction::Dodge { .. } => -0.25,
            PlayerAction::Attack { ticks_left } => {
                let left = ticks_left as f32 / config::ATTACK_TICKS as f32;
                let hit = config::ATTACK_HIT_TICKS_LEFT as f32 / config::ATTACK_TICKS as f32;
                if left > hit {
                    let t = (1.0 - left) / (1.0 - hit);
                    blow = Some(t * HIT);
                    // Reaches back before it comes down with all its weight.
                    if t < 0.45 {
                        -0.42 * (t / 0.45 * FRAC_PI_2).sin()
                    } else {
                        -0.42 + 1.42 * ((t - 0.45) / 0.55).powi(2)
                    }
                } else {
                    blow = Some(1.0 - (1.0 - HIT) * left / hit);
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

        let mut right = right_arm(held, swing, blow);
        right.sink(right_down);
        let mut left = left_arm(light, held);
        left.sink(left_down);
        // The left hand is only there when it has something to do.
        let mut left_seen = light.is_some() || held == Some(ToolKind::Crossbow);
        let (mut tool, mut other) = (held, None);
        if swims > 0.02 {
            let speed = (player.velocity.length() / 1.6).min(1.0);
            let arm = swimming(stroke, speed);
            if held.is_none() {
                let phase = right.phase;
                right.go(arm.at, arm.turn, swims);
                right.elbow = right.elbow.lerp(arm.elbow, swims);
                right.does(HandClip::Idle, phase);
            }
            if light.is_none() && held != Some(ToolKind::Crossbow) {
                left = mirrored_arm(arm);
                left.sink(1.0 - swims);
                left_seen = true;
            }
        }

        if let Some((gesture, t)) = session.gestures().current() {
            match gesture {
                Gesture::Drink(kind) => {
                    let (seen, down) = swapped(t);
                    right = Arm {
                        elbow: v(0.46, -0.46, -0.14),
                        ..arm(v(0.17, -0.25, -0.46), Quat::from_rotation_y(0.35))
                    };
                    right.does(HandClip::Hold, None);
                    let lips = hump([0.24, 0.38, 0.68, 0.80], t);
                    let sip = 0.07 * (t * 34.0).sin() * hump([0.38, 0.42, 0.62, 0.68], t);
                    let tilted = Quat::from_rotation_x(0.95 + 0.35 * smooth(0.38, 0.66, t) + sip);
                    right.go(
                        v(0.050, -0.135, -0.32),
                        tilted * Quat::from_rotation_y(0.75),
                        lips,
                    );
                    right.sink(down);
                    if seen {
                        tool = None;
                        other = Some(match kind {
                            SupplyKind::Antidote => held_up(Prop::Antidote),
                            SupplyKind::Tonic => held_up(Prop::Tonic),
                            SupplyKind::Water
                            | SupplyKind::Meal
                            | SupplyKind::Roast
                            | SupplyKind::GrilledFish
                            | SupplyKind::SmokedMeat
                            | SupplyKind::FishSoup
                            | SupplyKind::Stew
                            | SupplyKind::Bandage
                            | SupplyKind::Bolt
                            | SupplyKind::VenomBolt
                            | SupplyKind::Flare
                            | SupplyKind::Marker => held_up(Prop::Cup),
                        });
                    } else {
                        right = Arm {
                            clip: right_arm(held, 0.0, None).clip,
                            ..right_arm(held, 0.0, None)
                        };
                        right.sink(down);
                    }
                }
                Gesture::Eat(kind) => {
                    let (seen, down) = swapped(t);
                    if !seen {
                        right = right_arm(held, 0.0, None);
                    } else {
                        tool = None;
                        // Three bites.
                        let bite = (((t - 0.30) / 0.46 * 3.0 * PI).sin().abs())
                            * hump([0.28, 0.33, 0.74, 0.80], t);
                        let stick = match kind {
                            SupplyKind::Roast => Some(Prop::Roast),
                            SupplyKind::GrilledFish => Some(Prop::GrilledFish),
                            SupplyKind::SmokedMeat => Some(Prop::SmokedMeat),
                            SupplyKind::Meal
                            | SupplyKind::FishSoup
                            | SupplyKind::Stew
                            | SupplyKind::Antidote
                            | SupplyKind::Tonic
                            | SupplyKind::Water
                            | SupplyKind::Bandage
                            | SupplyKind::Bolt
                            | SupplyKind::VenomBolt
                            | SupplyKind::Flare
                            | SupplyKind::Marker => None,
                        };
                        if let Some(stick) = stick {
                            right = arm(v(0.17, -0.235, -0.50), Quat::from_rotation_x(0.35));
                            right.does(HandClip::Grip, None);
                            let turn = Quat::from_rotation_x(0.75) * Quat::from_rotation_z(0.55);
                            right.go(v(0.085, -0.195, -0.37), turn, bite);
                            other = Some(held_up(stick));
                        } else {
                            // The palm carries the bowl from below.
                            let up = Quat::from_rotation_z(-FRAC_PI_2);
                            right = arm(v(0.12, -0.215, -0.50), Quat::from_rotation_y(0.75) * up);
                            right.does(HandClip::Cradle, None);
                            right.go(v(0.05, -0.18, -0.37), right.turn, bite);
                            let back = right.turn.inverse();
                            let tilt = Quat::from_rotation_x(0.10 + 0.45 * bite);
                            other = Some(Held {
                                prop: match kind {
                                    SupplyKind::FishSoup => Prop::Soup,
                                    SupplyKind::Stew => Prop::Stew,
                                    SupplyKind::Meal
                                    | SupplyKind::Roast
                                    | SupplyKind::GrilledFish
                                    | SupplyKind::SmokedMeat
                                    | SupplyKind::Antidote
                                    | SupplyKind::Tonic
                                    | SupplyKind::Water
                                    | SupplyKind::Bandage
                                    | SupplyKind::Bolt
                                    | SupplyKind::VenomBolt
                                    | SupplyKind::Flare
                                    | SupplyKind::Marker => Prop::Bowl,
                                },
                                offset: back * (Vec3::Y * -0.012),
                                turn: back * tilt,
                            });
                        }
                    }
                    right.sink(down);
                }
                Gesture::Wrap => {
                    let (seen, down) = swapped(t);
                    if !seen {
                        right = right_arm(held, 0.0, None);
                    } else {
                        tool = None;
                        // The left forearm lies across the view, and the roll goes around it.
                        left_seen = true;
                        left = Arm {
                            elbow: v(-0.42, -0.27, -0.46),
                            ..arm(v(0.10, -0.145, -0.56), Quat::from_rotation_y(-1.25))
                        };
                        left.does(HandClip::Cradle, None);
                        let round = smooth(0.26, 0.76, t);
                        let a = round * TAU * 3.0 - 0.6;
                        let along = v(-0.045 - 0.055 * round, -0.175, -0.525);
                        let around = v(0.0, a.sin() * 0.095, a.cos() * 0.095);
                        right = arm(along + around + v(0.035, 0.0, 0.03), wrist_turn(0.55, 0.2));
                        right.does(HandClip::Pinch, None);
                        other = Some(Held {
                            prop: Prop::Bandage,
                            offset: v(-0.045, 0.01, -0.035),
                            turn: Quat::from_rotation_z(FRAC_PI_2),
                        });
                        left.sink(down);
                    }
                    right.sink(down);
                    if seen {
                        self.dressing(&view, &left, sway, smooth(0.26, 0.76, t));
                    }
                }
                Gesture::Throw => {
                    // It has just left the hand.
                    let turn = Quat::from_rotation_x(-0.9);
                    let mut thrown = arm(v(0.16, -0.06, -0.50), Quat::from_rotation_x(0.2));
                    thrown.does(HandClip::Throw, Some(0.3 + 0.7 * t));
                    thrown.go(v(0.05, -0.34, -0.66), turn, smooth(0.0, 0.42, t));
                    thrown.sink(smooth(0.45, 0.70, t));
                    if t < 0.70 {
                        tool = None;
                        right = thrown;
                    } else {
                        right.sink(1.0 - smooth(0.70, 1.0, t));
                    }
                }
                Gesture::Take => {
                    let reach = hump([0.0, 0.42, 0.52, 1.0], t);
                    if light.is_none() && held != Some(ToolKind::Crossbow) {
                        left_seen = true;
                        left = arm(v(-0.30, -0.62, -0.40), wrist_turn(-0.5, 0.7));
                        left.does(HandClip::Take, Some(t));
                        left.go(v(-0.045, -0.25, -0.66), wrist_turn(-0.25, 0.9), reach);
                    } else if held.is_none() {
                        right.does(HandClip::Take, Some(t));
                        right.go(v(0.045, -0.25, -0.66), wrist_turn(0.25, -0.9), reach);
                    } else {
                        // Both are full, so it is only a nod.
                        right.at += v(-0.05, -0.05, -0.07) * reach;
                    }
                }
                Gesture::Scoop => {
                    let (seen, down) = swapped(t);
                    if seen {
                        tool = None;
                        let up = Quat::from_rotation_z(-FRAC_PI_2);
                        right = arm(v(0.10, -0.40, -0.52), Quat::from_rotation_y(0.9) * up);
                        right.does(HandClip::Cradle, None);
                        let lips = hump([0.30, 0.48, 0.68, 0.80], t);
                        let turn = Quat::from_rotation_x(0.55) * right.turn;
                        right.go(v(0.045, -0.165, -0.27), turn, lips);
                    } else {
                        right = right_arm(held, 0.0, None);
                    }
                    right.sink(down);
                }
                Gesture::Hammer => {
                    let owned = player.inventory.tools.contains_key(&ToolKind::Hammer);
                    let (seen, down) = swapped(t);
                    let swapping = held != Some(ToolKind::Hammer);
                    let knock = |a: f32| hump([a, a + 0.12, a + 0.13, a + 0.22], t);
                    let blows = 0.75 * (knock(0.26) + knock(0.50));
                    if owned && (seen || !swapping) {
                        tool = Some(ToolKind::Hammer);
                        right = right_arm(tool, blows, None);
                    } else if seen {
                        tool = None;
                        right = right_arm(None, blows, Some(0.5));
                    } else {
                        right = right_arm(held, 0.0, None);
                    }
                    if swapping {
                        right.sink(down);
                    }
                }
            }
        }

        let tier = tool
            .and_then(|tool| player.inventory.tools.get(&tool))
            .copied()
            .unwrap_or(ToolTier::Wood);
        let wear = tool
            .and_then(|tool| player.inventory.condition(tool))
            .map_or(0.0, |condition| 1.0 - condition);
        let pose = self.arm(&view, &right, sway, Model::RightHand);
        if let Some(tool) = tool {
            match Model::of_tool(tool, tier) {
                Some(model) => self.figures.rigid(model, pose.origin, pose.turn, wear),
                None => self.prop_marks.extend(tool_prop(tool).map(|prop| Placed {
                    wear,
                    ..pose.prop(prop)
                })),
            }
        }
        if let Some(Held { prop, offset, turn }) = other {
            self.prop_marks.push(pose.joint(offset, turn).prop(prop));
        }

        let mirrored = sway * v(-1.0, 1.0, 1.0);
        let bows = tool == Some(ToolKind::Crossbow);
        let left_sway = if light.is_none() && bows {
            sway
        } else {
            mirrored
        };
        let wrapping = matches!(session.gestures().current(), Some((Gesture::Wrap, _)));
        let both = left_seen && (light.is_some() || bows || held != Some(ToolKind::Crossbow));
        if both {
            let pose = self.arm(&view, &left, left_sway, Model::LeftHand);
            if let Some(light) = light
                && left.clip == HandClip::Grip
            {
                self.prop_marks
                    .extend(tool_prop(light).map(|prop| pose.prop(prop)));
                let color = light_color(light);
                self.fire(
                    pose.origin + pose.turn * (Vec3::Y * 0.36),
                    0.26,
                    color,
                    time,
                );
            }
        }
        if let Some(light) = player.light {
            // A little in front, so that the hands do not drown in it.
            let lamp = view.origin + view.turn * v(-0.4, 0.45, -1.5);
            let strength = if wrapping { 0.9 } else { 1.35 };
            self.lamp(lamp, strength, 17.0, light_color(light), time);
        }
    }

    /// Cloth around the forearm, more and more of it.
    fn dressing(&mut self, view: &Pose, left: &Arm, sway: Vec3, share: f32) {
        if share <= 0.0 {
            return;
        }
        let pose = view.joint(left.at + sway * v(-1.0, 1.0, 1.0), left.turn);
        let elbow = view.origin + view.turn * left.elbow;
        let [from, way] = crate::figures::wrist(Model::LeftHand, pose.origin, pose.turn, elbow);
        let back = pose.turn.inverse();
        let (from, way) = (back * (from - pose.origin), back * way);
        let band = pose.bar(
            from + way * 0.030,
            from + way * (0.035 + 0.055 * share),
            0.079,
            v(0.80, 0.76, 0.66),
        );
        self.marks.push(band.of(Material::Cloth));
    }

    fn arm(&mut self, view: &Pose, arm: &Arm, sway: Vec3, model: Model) -> Pose {
        let pose = view.joint(arm.at + sway, arm.turn);
        let elbow = view.origin + view.turn * (arm.elbow + sway * 0.5);
        self.figures
            .hand(model, pose.origin, pose.turn, elbow, arm.clip, arm.phase);
        pose
    }
}

/// The right arm of a swimmer: it reaches ahead, sweeps out and back, and comes in below the chest.
/// `speed` runs from 0, treading water, to 1.
fn swimming(strokes: f32, speed: f32) -> Arm {
    // When, where the hand is, and how far it is turned outwards and rolled with the palm down.
    const KEYS: [(f32, Vec3, f32, f32); 5] = [
        (0.00, v(0.075, -0.17, -0.74), 0.10, 1.75),
        (0.24, v(0.090, -0.17, -0.76), 0.02, 1.95),
        (0.52, v(0.460, -0.21, -0.52), -0.75, 2.05),
        (0.74, v(0.270, -0.36, -0.36), 0.40, 1.10),
        (1.00, v(0.075, -0.17, -0.74), 0.10, 1.75),
    ];
    let t = strokes.rem_euclid(1.0);
    let next = KEYS.iter().position(|key| key.0 > t).unwrap_or(4).max(1);
    let (from, to) = (KEYS[next - 1], KEYS[next]);
    let share = smooth(from.0, to.0, t);
    let mix = |a: f32, b: f32| a + (b - a) * share;
    let turned = |inwards: f32, roll: f32| Quat::from_euler(EulerRot::YXZ, inwards, 0.05, roll);
    let mut moving = arm(
        from.1.lerp(to.1, share),
        turned(mix(from.2, to.2), mix(from.3, to.3)),
    );
    // Small circles keep the head above the water.
    let round = Vec2::from_angle(strokes * TAU * 1.6);
    let still = v(
        0.33 + 0.07 * round.x,
        -0.36 + 0.02 * round.y,
        -0.50 + 0.05 * round.y,
    );
    moving.go(still, turned(-0.15, 1.55 + 0.25 * round.x), 1.0 - speed);
    moving.elbow = v(0.46, -0.52, -0.08);
    moving
}

/// The same movement of the other arm.
fn mirrored_arm(right: Arm) -> Arm {
    let flip = v(-1.0, 1.0, 1.0);
    let [x, y, z, w] = right.turn.to_array();
    Arm {
        at: right.at * flip,
        turn: Quat::from_xyzw(x, -y, -z, w),
        elbow: right.elbow * flip,
        ..right
    }
}

/// Whether a hand has already put away what it held, for the length of a gesture, and how far down
/// it is while it changes over.
fn swapped(t: f32) -> (bool, f32) {
    let down = hump([0.0, 0.11, 0.12, 0.24], t) + hump([0.76, 0.87, 0.88, 1.0], t);
    ((0.115..0.875).contains(&t), down.min(1.0))
}

fn arm(at: Vec3, turn: Quat) -> Arm {
    Arm {
        at,
        turn,
        elbow: if at.x < 0.0 { LEFT_ELBOW } else { RIGHT_ELBOW },
        clip: HandClip::Idle,
        phase: None,
    }
}

/// Turns the hand inwards and rolls it, as seen by the player.
fn wrist_turn(inwards: f32, roll: f32) -> Quat {
    Quat::from_euler(EulerRot::YXZ, inwards, -0.15, roll)
}

/// Where the right hand grips, and how the handle leans away from upright.
fn right_arm(held: Option<ToolKind>, swing: f32, blow: Option<f32>) -> Arm {
    let (at, turn) = match held {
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
        Some(ToolKind::Torch | ToolKind::PhosphorTorch) => (
            v(
                0.34 - 0.12 * swing,
                -0.36 + 0.10 * swing,
                -0.60 - 0.30 * swing,
            ),
            Quat::from_rotation_x(-0.35 - 0.5 * swing),
        ),
        None => (
            v(
                0.29 - 0.19 * swing.max(0.0),
                -0.31 + 0.11 * swing.max(0.0),
                -0.56 - 0.24 * swing,
            ),
            Quat::from_euler(EulerRot::YXZ, 0.35, -0.30, 0.55 - 0.45 * swing.abs()),
        ),
    };
    let mut right = arm(at, turn);
    match held {
        Some(ToolKind::Crossbow) => {
            let shot = blow.map(|_| HandClip::Shoot);
            right.does(shot.unwrap_or(HandClip::Aim), blow);
        }
        Some(_) => right.does(blow.map_or(HandClip::Grip, |_| HandClip::Swing), blow),
        None => right.does(blow.map_or(HandClip::Idle, |_| HandClip::Punch), blow),
    }
    right
}

/// Holds a light up, or a crossbow from below.
fn left_arm(light: Option<ToolKind>, held: Option<ToolKind>) -> Arm {
    if light.is_none() && held == Some(ToolKind::Crossbow) {
        let stock = right_arm(held, 0.0, None);
        // The palm looks up, the thumb forward, and the fingers to the right.
        let under = Quat::from_mat3(&Mat3::from_cols(Vec3::Y, Vec3::NEG_Z, Vec3::NEG_X));
        let mut left = arm(
            stock.at + stock.turn * v(0.0, 0.055, -0.30),
            stock.turn * under,
        );
        left.elbow = v(-0.34, -0.62, -0.20);
        left.does(HandClip::Hold, None);
        return left;
    }
    let turn = Quat::from_rotation_z(-0.12) * Quat::from_rotation_x(-0.10);
    let mut left = arm(v(-0.36, -0.30, -0.70), turn);
    left.does(HandClip::Grip, None);
    left
}

fn held_up(prop: Prop) -> Held {
    Held {
        prop,
        offset: Vec3::ZERO,
        turn: Quat::IDENTITY,
    }
}

fn light_color(light: ToolKind) -> Vec3 {
    match light {
        ToolKind::PhosphorTorch => COLD_LIGHT,
        ToolKind::Torch
        | ToolKind::Axe
        | ToolKind::Pickaxe
        | ToolKind::Spear
        | ToolKind::Hammer
        | ToolKind::Crossbow => FIRE_LIGHT,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hand_puts_one_thing_away_before_it_shows_the_next() {
        let axe = Some(ToolKind::Axe);
        let spear = Some(ToolKind::Spear);
        let mut change = Change {
            old: axe,
            new: axe,
            begin: f64::NEG_INFINITY,
        };
        assert_eq!(change.follow(axe, 1.0), (axe, 0.0));
        let half = f64::from(CHANGE) / 2.0;
        assert_eq!(change.follow(spear, 2.0).0, axe);
        let (seen, down) = change.follow(spear, 2.0 + half);
        assert_eq!(seen, spear);
        assert!(down > 0.5);
        assert_eq!(change.follow(spear, 3.0), (spear, 0.0));
    }
}
