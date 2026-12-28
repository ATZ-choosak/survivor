//! Enemies and bosses.

use std::f32::consts::TAU;

use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use sim::{
    Boss, BossAttack, BossKind, BossState, Enemy, EnemyKind, EnemyTarget, GameState, config,
};

use super::*;

impl Shapes {
    pub(super) fn enemy(&mut self, enemy: &Enemy, at: Vec3, state: &GameState, time: f32) {
        let target = match enemy.target {
            EnemyTarget::Player => state.player.position.xz(),
            EnemyTarget::Ship => state.shipyard.position.xz(),
            EnemyTarget::Building(id) => state
                .buildings
                .iter()
                .find(|building| building.id == id)
                .map_or(state.player.position.xz(), |b| b.cell.centre()),
        };
        let facing = (target - at.xz()).try_normalize().unwrap_or(Vec2::NEG_Y);
        // Right after a bite the body is still thrown forward.
        let since_bite = enemy.attack_cooldown_ticks as f32 / enemy.kind.attack_ticks() as f32;
        let lunge = ((since_bite - 0.7) / 0.3).clamp(0.0, 1.0);
        let pose = Pose::new(at + v(facing.x, 0.0, facing.y) * lunge * 0.45, facing);
        // Held by a trap, it only struggles.
        let pace = if enemy.held_ticks > 0 { 0.15 } else { 1.0 };
        let stride = (time * 9.0 + enemy.id.0 as f32).sin() * pace;
        match enemy.kind {
            EnemyKind::Crawler => {
                let hide = v(0.075, 0.062, 0.075);
                let body = Body {
                    height: 1.35,
                    build: 0.82,
                    hunch: 0.85,
                    arms: 1.15,
                    lunge,
                    stride,
                };
                self.stalker(&pose, body, hide);
                self.eyes(&pose, v(0.055, 1.17, -0.60), 0.045, v(1.0, 0.62, 0.08));
                self.shades.push((at + Vec3::Y * 0.75).extend(0.42));
            }
            EnemyKind::Brute => {
                let hide = v(0.105, 0.062, 0.055);
                let body = Body {
                    height: 2.0,
                    build: 1.55,
                    hunch: 0.60,
                    arms: 1.05,
                    lunge,
                    stride,
                };
                self.stalker(&pose, body, hide);
                self.eyes(&pose, v(0.085, 1.80, -0.72), 0.07, v(1.0, 0.25, 0.05));
                // A back full of spines.
                for (x, y, lean) in [(0.0, 1.95, 0.5), (0.28, 1.8, 0.7), (-0.28, 1.8, 0.7)] {
                    let spine = pose.joint(v(x, y, 0.12), Quat::from_rotation_x(lean));
                    let spine = spine.block(Vec3::Y * 0.2, v(0.14, 0.55, 0.14), BONE * 0.5);
                    self.casters.push(spine.shaped(Shape::Cone).stone());
                }
                self.shades.push((at + Vec3::Y * 1.1).extend(0.75));
            }
        }
        if enemy.venom_ticks > 0 {
            for i in 0..3 {
                let age = (time * 0.8 + i as f32 / 3.0).fract();
                let place = v((i as f32 * 2.1).sin() * 0.3, 0.8 + age, 0.0);
                let bubble = pose.block(place, Vec3::splat(0.09 * (1.0 - age) + 0.02), VENOM);
                self.marks.push(bubble.shaped(Shape::Ball).glowing(1.0));
            }
        }
    }

    /// A gaunt creature on two bent legs with long arms and claws.
    fn stalker(&mut self, pose: &Pose, body: Body, hide: Vec3) {
        let Body {
            height,
            build,
            hunch,
            arms,
            lunge,
            stride,
        } = body;
        let casters = &mut self.casters;
        let mut limb = |from: Vec3, to: Vec3, thick: f32, shade: f32| {
            // Thick at the start, thin at the end.
            let bar = pose.bar(to, from, thick * build, hide * shade);
            casters.push(Block {
                rotation: (Quat::from_vec4(bar.rotation)
                    * Quat::from_rotation_x(std::f32::consts::PI))
                .into(),
                ..bar.shaped(Shape::Taper).hide()
            });
        };
        let hips = v(0.0, height * 0.48, 0.10);
        let chest = v(0.0, height * 0.80, -0.26 * hunch);
        let head = chest + v(0.0, height * 0.10, -0.26 * hunch - 0.10 * lunge);
        for side in [-1.0, 1.0f32] {
            let step = side * stride;
            let hip = hips + v(side * 0.12 * build, 0.0, 0.0);
            let foot = v(
                side * 0.17 * build,
                0.05 + 0.10 * step.max(0.0),
                0.05 - 0.26 * step,
            );
            let knee = (hip + foot) / 2.0 + v(side * 0.04, 0.06, -0.16);
            limb(hip, knee, 0.20, 0.9);
            limb(knee, foot, 0.13, 0.8);
            limb(foot + Vec3::Z * 0.05, foot - v(0.0, 0.03, 0.20), 0.11, 0.7);

            let shoulder = chest + v(side * 0.24 * build, 0.03, 0.0);
            let reach = height * 0.32 * arms;
            let swing = 0.16 * step;
            // Claws go for the throat in a bite.
            let elbow = shoulder + v(side * 0.12, -reach * (0.8 - 0.5 * lunge), -0.10 + swing);
            let hand = elbow
                + v(
                    -side * 0.05,
                    -reach * (0.75 - 1.1 * lunge),
                    -0.20 - 0.35 * lunge + swing,
                );
            limb(shoulder, elbow, 0.15, 1.1);
            limb(elbow, hand, 0.115, 1.0);
            for finger in [-1.0, 0.0, 1.0] {
                let tip = hand + v(finger * 0.055, -0.13, -0.08);
                limb(hand, tip, 0.045, 0.55);
            }
        }
        limb(chest, hips, 0.42, 1.0);
        let mut lump = |at: Vec3, size: Vec3, shade: f32| {
            let block = pose.block(at, size, hide * shade);
            self.casters.push(block.shaped(Shape::Ball).hide());
        };
        lump(chest, v(0.50 * build, 0.42 * build, 0.42 * build), 1.1);
        lump(hips, v(0.32 * build, 0.28 * build, 0.28 * build), 0.9);
        // The neck, the skull and a jaw that opens.
        let size = 0.24 + 0.05 * build;
        lump((chest + head) / 2.0, Vec3::splat(size * 0.85), 1.0);
        lump(head, v(size * 0.82, size, size * 1.15), 1.25);
        let jaw = head + v(0.0, -size * (0.38 + 0.25 * lunge), -size * 0.32);
        lump(jaw, v(size * 0.55, size * 0.22, size * 0.75), 0.8);
        for side in [-1.0, 1.0] {
            let ear = pose.joint(
                head + v(side * size * 0.40, size * 0.40, size * 0.15),
                Quat::from_rotation_z(-side * 0.7) * Quat::from_rotation_x(0.7),
            );
            let ear = ear.block(
                Vec3::Y * 0.06,
                v(0.06, 0.24, 0.05) * build.sqrt(),
                hide * 0.8,
            );
            self.casters.push(ear.shaped(Shape::Cone).hide());
        }
    }

    fn eyes(&mut self, pose: &Pose, at: Vec3, size: f32, color: Vec3) {
        for side in [-1.0, 1.0] {
            let eye = pose.block(v(side * at.x, at.y, at.z), Vec3::splat(size), color);
            self.marks.push(eye.shaped(Shape::Ball).glowing(5.0));
        }
        let halo = pose.block(at.with_x(0.0), Vec3::splat(size * 9.0), color);
        self.clear
            .push(halo.shaped(Shape::Card).of(Material::Halo).glowing(0.25));
    }

    pub(super) fn boss(
        &mut self,
        boss: &Boss,
        at: Vec3,
        surface: &dyn Fn(f32, f32) -> f32,
        time: f32,
    ) {
        // How the body is held: lean forward, right arm and left arm raised, in radians.
        let breathe = 0.04 * (time * 2.0).sin();
        let (mut lean, mut right, mut left) = (0.0, 0.15 + breathe, 0.15 + breathe);
        let mut alarm = 0.0;
        let stride = match boss.state {
            BossState::Patrol { .. } | BossState::Chase => (time * 5.0).sin() * 0.35,
            BossState::Telegraph { attack, ticks_left } => {
                let progress = 1.0 - telegraph_left(attack, ticks_left);
                alarm = 0.4 + 0.6 * progress;
                match attack {
                    BossAttack::Swipe => right = 0.4 + 2.0 * progress,
                    BossAttack::Charge => lean = 0.55 * progress,
                    BossAttack::Slam => {
                        right = 3.0 * progress;
                        left = 3.0 * progress;
                    }
                }
                self.telegraph(boss, at, attack, progress, surface);
                0.0
            }
            BossState::Attack { attack, ticks_left } => {
                alarm = 1.0;
                let done = 1.0 - ticks_left as f32 / attack.spec().attack_ticks as f32;
                match attack {
                    BossAttack::Swipe => right = 2.2 - 2.6 * (done * 2.0).min(1.0),
                    BossAttack::Charge => lean = 0.6,
                    BossAttack::Slam => {
                        lean = 0.35;
                        right = 0.6;
                        left = 0.6;
                    }
                }
                match attack {
                    // The hit is over at once; its mark fades.
                    BossAttack::Swipe | BossAttack::Slam if done < 0.5 => {
                        self.telegraph(boss, at, attack, 1.0, surface);
                    }
                    BossAttack::Swipe | BossAttack::Slam => {}
                    BossAttack::Charge => {}
                }
                if attack == BossAttack::Charge {
                    (time * 16.0).sin() * 0.7
                } else {
                    0.0
                }
            }
            BossState::Stagger { .. } => {
                lean = 0.75;
                right = -0.2;
                left = -0.2;
                let above = Pose::new(at + Vec3::Y * 3.1, Vec2::NEG_Y);
                for i in 0..4 {
                    let angle = time * 3.0 + i as f32 * TAU / 4.0;
                    let offset = v(
                        angle.cos() * 0.8,
                        0.1 * (angle * 2.0).sin(),
                        angle.sin() * 0.8,
                    );
                    let star = above
                        .block(offset, Vec3::splat(0.2), GOLD)
                        .shaped(Shape::Ball);
                    self.marks.push(star.glowing(2.0));
                }
                0.0
            }
            BossState::Defeated => {
                // A heap on the ground.
                let pose = Pose::new(at, boss.facing);
                let color = body_color(boss.kind) * 0.5;
                for (offset, size) in [
                    (v(0.0, 0.3, 0.0), v(1.9, 0.7, 1.4)),
                    (v(0.6, 0.6, -0.5), v(0.8, 0.6, 0.7)),
                    (v(-0.8, 0.25, 0.7), v(1.0, 0.5, 0.6)),
                ] {
                    self.casters
                        .push(pose.block(offset, size, color).shaped(Shape::Rock).stone());
                }
                return;
            }
        };

        let main = body_color(boss.kind);
        let glow = if boss.is_raging() { 0.25 } else { 0.0 };
        let warm = |color: Vec3| color.lerp(DANGER, 0.45 * alarm);
        let pose = Pose::new(at, boss.facing);
        let hips = pose.joint(Vec3::Y * 1.15, Quat::from_rotation_x(-lean));
        let skin = |block: Block| match boss.kind {
            BossKind::WreckWarden => block.wood(),
            BossKind::CoralGolem | BossKind::IslandLord => block.stone(),
        };
        let mut add = |block: Block| self.casters.push(skin(block));
        for side in [-1.0f32, 1.0] {
            let leg = pose.joint(
                v(side * 0.42, 1.15, 0.0),
                Quat::from_rotation_x(side * stride),
            );
            let part = |pose: &Pose, at: Vec3, size: Vec3, color: Vec3| pose.block(at, size, color);
            let rock = |block: Block| block.shaped(Shape::Rock);
            let taper = |block: Block| block.shaped(Shape::Taper);
            add(taper(part(
                &leg,
                v(0.0, -0.55, 0.0),
                v(0.62, 1.2, 0.66),
                main * 0.75,
            )));
            add(rock(part(
                &leg,
                v(0.0, -1.0, -0.08),
                v(0.66, 0.4, 0.85),
                main * 0.65,
            )));
            let raised = if side > 0.0 { right } else { left };
            let arm = hips.joint(
                v(side * 1.05, 1.25, 0.0),
                Quat::from_rotation_x(raised - side * stride * 0.6),
            );
            add(rock(part(
                &arm,
                Vec3::ZERO,
                v(0.75, 0.7, 0.8),
                warm(main * 1.1),
            )));
            add(taper(part(
                &arm,
                v(0.0, -0.75, 0.0),
                v(0.55, 1.4, 0.6),
                warm(main * 0.9),
            )));
            add(rock(part(
                &arm,
                v(0.0, -1.5, 0.0),
                v(0.78, 0.7, 0.8),
                warm(main * 1.2),
            )));
            for finger in [-1.0, 0.0, 1.0] {
                let claw = arm.joint(
                    v(finger * 0.2, -1.88, -0.12),
                    Quat::from_rotation_x(std::f32::consts::PI),
                );
                add(claw
                    .block(Vec3::ZERO, v(0.13, 0.35, 0.13), BONE)
                    .shaped(Shape::Cone));
            }
        }
        add(hips
            .block(v(0.0, 0.80, 0.0), v(1.75, 1.6, 1.25), warm(main))
            .shaped(Shape::Rock)
            .glowing(glow));
        add(hips
            .block(v(0.0, 0.10, 0.0), v(1.1, 0.8, 0.9), main * 0.8)
            .shaped(Shape::Rock));
        add(hips
            .block(v(0.0, 1.8, -0.2), v(0.8, 0.85, 0.85), warm(main * 1.25))
            .shaped(Shape::Rock));
        add(hips
            .block(v(0.0, 1.52, -0.42), v(0.6, 0.22, 0.5), main * 0.7)
            .shaped(Shape::Rock));
        match boss.kind {
            BossKind::WreckWarden => {
                // Ribs of a ship across the chest and a broken mast on its back.
                for (y, wide, shade) in [(1.15_f32, 1.7, 1.2), (0.85, 1.85, 0.9), (0.55, 1.6, 1.1)]
                {
                    let tilt = Quat::from_rotation_z((y * 9.0).sin() * 0.14);
                    let plank = hips.joint(v(0.0, y, -0.62), tilt);
                    add(plank.block(Vec3::ZERO, v(wide, 0.22, 0.10), WOOD * shade));
                }
                add(hips.bar(v(0.45, 0.6, 0.6), v(0.75, 3.1, 0.9), 0.24, DARK_WOOD));
                add(hips.bar(v(-0.1, 2.3, 0.8), v(1.4, 2.6, 0.8), 0.12, WOOD));
                let sail = hips.joint(v(0.65, 1.95, 0.85), Quat::from_rotation_z(0.2));
                self.casters.push(
                    sail.block(Vec3::ZERO, v(1.1, 0.8, 0.03), CLOTH * 0.5)
                        .cloth(),
                );
            }
            BossKind::CoralGolem => {
                for (x, z, lean, height) in [
                    (0.6, 0.2, -0.4, 0.9),
                    (-0.65, 0.1, 0.5, 0.8),
                    (0.2, 0.45, -0.1, 1.2),
                    (-0.25, 0.3, 0.2, 1.0),
                    (0.0, -0.1, 0.0, 0.7),
                ] {
                    let color = v(0.80, 0.22, 0.18);
                    let branch = hips.joint(v(x, 1.45, z), Quat::from_rotation_z(lean));
                    let stem = branch.block(Vec3::Y * height / 2.0, v(0.2, height, 0.2), color);
                    add(stem.shaped(Shape::Taper));
                    for side in [-1.0, 1.0] {
                        let from = Vec3::Y * height * 0.55;
                        let to = v(side * 0.28, height * 0.95, 0.0);
                        add(branch.bar(from, to, 0.09, color * 1.2));
                    }
                }
            }
            BossKind::IslandLord => {
                for side in [-1.0, 1.0] {
                    let horn = hips.joint(
                        v(side * 0.32, 2.1, -0.1),
                        Quat::from_rotation_z(-side * 0.45) * Quat::from_rotation_x(-0.3),
                    );
                    let tip = v(0.2, 1.0, 0.2);
                    self.casters.push(
                        horn.block(Vec3::Y * 0.4, tip, GOLD)
                            .shaped(Shape::Cone)
                            .metal(),
                    );
                    let guard =
                        hips.block(v(side * 1.0, 1.5, 0.0), v(0.85, 0.35, 0.95), GOLD * 0.8);
                    self.casters
                        .push(guard.shaped(Shape::Ball).metal().worn(0.4));
                }
                let mask = hips.block(v(0.0, 0.95, -0.6), v(0.6, 0.6, 0.15), GOLD);
                self.casters.push(mask.shaped(Shape::Ball).metal());
            }
        }
        self.eyes(&hips, v(0.17, 1.90, -0.58), 0.13, DANGER);
        self.shades.push((at + Vec3::Y * 1.6).extend(1.0));
    }

    /// Marks on the ground where an attack will land. They fill up until it does.
    pub(super) fn telegraph(
        &mut self,
        boss: &Boss,
        at: Vec3,
        attack: BossAttack,
        progress: f32,
        surface: &dyn Fn(f32, f32) -> f32,
    ) {
        let ahead = v(boss.facing.x, 0.0, boss.facing.y);
        let across = v(-boss.facing.y, 0.0, boss.facing.x);
        let mut mark = |offset: Vec3, facing: Vec3, size: Vec3, lit: bool| {
            let place = at + offset;
            // The slope of the ground barely matters for marks this short.
            let ground = surface(place.x, place.z).max(place.y - 1.5);
            let pose = Pose::new(place.with_y(ground + 0.12), facing.xz());
            let glow = if lit { 3.0 } else { 0.9 };
            self.marks
                .push(pose.block(Vec3::ZERO, size, DANGER).glowing(glow));
        };
        match attack {
            BossAttack::Swipe => {
                let reach = attack.spec().reach;
                let half_angle = config::ATTACK_ARC_COS.acos();
                let direction = |angle: f32| {
                    ahead * (angle * half_angle).cos() + across * (angle * half_angle).sin()
                };
                // The mark sweeps from the raised arm to the other side.
                for i in 0..=12 {
                    let angle = 1.0 - i as f32 / 6.0;
                    let way = direction(angle);
                    let lit = progress >= i as f32 / 12.0;
                    mark(way * reach, way, v(0.62, 0.10, 0.22), lit);
                }
                for side in [-1.0, 1.0] {
                    for i in 1..6 {
                        let way = direction(side);
                        mark(
                            way * (reach * i as f32 / 6.0),
                            way,
                            v(0.12, 0.08, 0.5),
                            true,
                        );
                    }
                }
            }
            BossAttack::Charge => {
                let length = config::BOSS_CHARGE_SPEED
                    * attack.spec().attack_ticks as f32
                    * config::TICK_SECONDS;
                let half = config::BOSS_RADIUS;
                let steps = length as u32;
                for i in 1..=steps {
                    let along = ahead * i as f32;
                    let lit = progress >= i as f32 / steps as f32;
                    for side in [-1.0, 1.0] {
                        mark(
                            along + across * (side * half),
                            ahead,
                            v(0.12, 0.10, 0.8),
                            lit,
                        );
                        // Two bars that meet ahead: an arrow head every second metre.
                        if i % 2 == 0 {
                            let slanted = (ahead - across * side * 0.9).normalize();
                            let offset = along + across * (side * half * 0.35);
                            mark(offset, slanted, v(0.16, 0.10, 0.75), lit);
                        }
                    }
                }
            }
            BossAttack::Slam => {
                let reach = attack.spec().reach;
                let ring =
                    |radius: f32,
                     count: u32,
                     size: Vec3,
                     lit: bool,
                     mark: &mut dyn FnMut(Vec3, Vec3, Vec3, bool)| {
                        for i in 0..count {
                            let angle = i as f32 * TAU / count as f32;
                            let way = v(angle.cos(), 0.0, angle.sin());
                            mark(way * radius, way, size, lit);
                        }
                    };
                ring(reach, 36, v(0.80, 0.12, 0.20), progress >= 1.0, &mut mark);
                // A second ring grows until it meets the first.
                ring(
                    0.8 + (reach - 0.8) * progress,
                    24,
                    v(0.45, 0.08, 0.12),
                    true,
                    &mut mark,
                );
            }
        }
    }
}

/// Proportions of an enemy and how it moves right now.
#[derive(Clone, Copy)]
struct Body {
    height: f32,
    /// Thickness of everything.
    build: f32,
    /// How far it leans forward.
    hunch: f32,
    /// Length of the arms.
    arms: f32,
    /// From 0 to 1 in a bite.
    lunge: f32,
    /// From -1 to 1 with every step.
    stride: f32,
}

fn body_color(kind: BossKind) -> Vec3 {
    match kind {
        BossKind::WreckWarden => v(0.13, 0.12, 0.085),
        BossKind::CoralGolem => v(0.30, 0.19, 0.20),
        BossKind::IslandLord => v(0.17, 0.16, 0.18),
    }
}

/// Share of the telegraph that is left, from 1 down to 0. A raging boss starts part way in.
fn telegraph_left(attack: BossAttack, ticks_left: u32) -> f32 {
    (ticks_left as f32 / attack.spec().telegraph_ticks as f32).min(1.0)
}
