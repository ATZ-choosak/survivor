//! Enemies and bosses: what they are doing, and what surrounds them. How they look and move is in
//! figures.rs.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, Vec3Swizzles};
use sim::{
    Animal, AnimalKind, Boss, BossAttack, BossKind, BossState, Enemy, EnemyKind, EnemyTarget,
    GameState, Mood, Phantom, config,
};

use super::*;
use crate::figures::{Act, Bone, Clip, Look, Model, Who};

/// How long the second half of a bite takes, and the first one, in seconds.
const BITE: f32 = 0.4;
const WINDUP: f32 = 0.45;

impl Shapes {
    pub(super) fn enemy(&mut self, enemy: &Enemy, at: Vec3, state: &GameState, time: f32) {
        // Where it wants to go, and from how far away it bites.
        let (target, reach) = match enemy.target {
            EnemyTarget::Player => (state.player.position.xz(), 2.4),
            EnemyTarget::Ship => {
                let keel = sim::keel(state.shipyard.position.xz(), at.xz());
                (keel, config::SHIP_HULL + 2.0)
            }
            EnemyTarget::Building(id) => state
                .buildings
                .iter()
                .find(|building| building.id == id)
                .map_or((state.player.position.xz(), 2.4), |b| {
                    (b.cell.centre(), 2.8)
                }),
        };
        let facing = (target - at.xz()).try_normalize().unwrap_or(Vec2::NEG_Y);
        let left = enemy.attack_cooldown_ticks as f32 * config::TICK_SECONDS;
        let since = enemy.kind.attack_ticks() as f32 * config::TICK_SECONDS - left;
        let act = if enemy.held_ticks > 0 {
            Act::Play(Clip::Struggle)
        } else if left > 0.0 && since < BITE {
            Act::At(Clip::Swipe, 0.5 + 0.5 * since / BITE)
        } else if left < WINDUP && target.distance(at.xz()) < reach {
            Act::At(Clip::Swipe, 0.5 * (1.0 - left / WINDUP))
        } else {
            Act::Go { speed: 0.0 }
        };
        let (model, eyes, shade) = match enemy.kind {
            EnemyKind::Crawler => (Model::Crawler, v(1.0, 0.62, 0.08), v(0.0, 0.75, 0.42)),
            EnemyKind::Brute => (Model::Brute, v(1.0, 0.25, 0.05), v(0.0, 1.1, 0.75)),
        };
        let look = Look {
            // No two are alike.
            scale: 0.94 + 0.12 * (enemy.id.0 as f32 * 0.618).fract(),
            ..Look::default()
        };
        let who = Who::Enemy(enemy.id);
        let head = self.figures.show(who, model, at, facing, act, look);
        self.eyes(head, model, 0.42, eyes);
        self.shades.push((at + Vec3::Y * shade.y).extend(shade.z));
        if enemy.venom_ticks > 0 {
            let pose = Pose::new(at, facing);
            for i in 0..3 {
                let age = (time * 0.8 + i as f32 / 3.0).fract();
                let place = v((i as f32 * 2.1).sin() * 0.3, 0.8 + age, 0.0);
                let bubble = pose.block(place, Vec3::splat(0.09 * (1.0 - age) + 0.02), VENOM);
                self.marks.push(bubble.shaped(Shape::Ball).glowing(1.0));
            }
        }
    }

    pub(super) fn animal(&mut self, animal: &Animal, at: Vec3, state: &GameState) {
        let model = match animal.kind {
            AnimalKind::Deer => Model::Deer,
            AnimalKind::Boar => Model::Boar,
            AnimalKind::Shark => Model::Shark,
            AnimalKind::Turtle => Model::Turtle,
            AnimalKind::Goat => Model::Goat,
            AnimalKind::Bear => Model::Bear,
            AnimalKind::Wolf => Model::Wolf,
            AnimalKind::Alligator => Model::Alligator,
            AnimalKind::Fox => Model::Fox,
            AnimalKind::Rabbit => Model::Rabbit,
        };
        let act = match animal.mood {
            // It eats.
            Mood::Graze { .. } => Act::Look { speed: 0.0 },
            Mood::Roam { .. } | Mood::Flee { .. } => Act::Go { speed: 0.0 },
            Mood::Threaten { .. } if animal.kind.swims() => Act::Go { speed: 0.0 },
            Mood::Threaten { .. } => Act::Play(Clip::Charge),
            Mood::Charge { .. }
                if at.distance(state.player.position) < animal.kind.reach() + 0.5 =>
            {
                Act::Play(Clip::Swipe)
            }
            Mood::Charge { .. } => Act::Go { speed: 5.0 },
        };
        let look = Look {
            scale: 0.88 + 0.20 * (animal.id.0 as f32 * 0.618).fract(),
            ..Look::default()
        };
        self.figures
            .show(Who::Animal(animal.id), model, at, animal.facing, act, look);
        self.shades.push((at + Vec3::Y * 0.7).extend(0.5));
    }

    /// The glow of the air in front of the eyes.
    fn eyes(&mut self, head: Option<Bone>, model: Model, size: f32, color: Vec3) {
        let Some(head) = head else { return };
        let halo = Pose::new(head.place(model.eyes()), Vec2::NEG_Y).block(
            Vec3::ZERO,
            Vec3::splat(size),
            color,
        );
        self.clear
            .push(halo.shaped(Shape::Card).of(Material::Halo).glowing(0.25));
    }

    pub(super) fn boss(
        &mut self,
        index: usize,
        boss: &Boss,
        at: Vec3,
        surface: &dyn Fn(f32, f32) -> f32,
        time: f32,
    ) {
        let mut alarm = 0.0;
        let act = match boss.state {
            BossState::Patrol { .. }
            | BossState::Chase
            | BossState::Stalk { .. }
            | BossState::Flee { .. } => Act::Go { speed: 0.0 },
            BossState::Search { .. } => Act::Look { speed: 0.0 },
            BossState::Telegraph { attack, ticks_left } => {
                let progress = 1.0 - telegraph_left(attack, ticks_left);
                alarm = 0.4 + 0.6 * progress;
                self.telegraph(boss, at, attack, progress, surface);
                match attack {
                    BossAttack::Swipe => Act::At(Clip::Swipe, 0.5 * progress),
                    BossAttack::Charge => Act::At(Clip::Charge, progress),
                    BossAttack::Slam => Act::At(Clip::Slam, 0.5 * progress),
                }
            }
            BossState::Attack { attack, ticks_left } => {
                alarm = 1.0;
                let done = 1.0 - ticks_left as f32 / attack.spec().attack_ticks as f32;
                match attack {
                    // The hit is over at once; its mark fades.
                    BossAttack::Swipe | BossAttack::Slam if done < 0.5 => {
                        self.telegraph(boss, at, attack, 1.0, surface);
                    }
                    BossAttack::Swipe | BossAttack::Slam | BossAttack::Charge => {}
                }
                match attack {
                    BossAttack::Swipe => Act::At(Clip::Swipe, 0.5 + 0.5 * done),
                    BossAttack::Charge => Act::Go { speed: 9.0 },
                    BossAttack::Slam => Act::At(Clip::Slam, 0.5 + 0.5 * done),
                }
            }
            BossState::Stagger { .. } => Act::Play(Clip::Stagger),
            BossState::Defeated => Act::Play(Clip::Die),
        };
        let (model, eyes) = match boss.kind {
            BossKind::WreckWarden => (Model::Warden, v(0.75, 1.0, 0.55)),
            BossKind::CoralGolem => (Model::Golem, v(0.25, 0.85, 1.0)),
            BossKind::IslandLord => (Model::Lord, v(1.0, 0.36, 0.06)),
        };
        let rage = if boss.is_raging() { 0.3 } else { 0.0 };
        let look = Look {
            glow: DANGER * (0.45 * alarm + rage),
            ..Look::default()
        };
        let who = Who::Boss(index);
        let head = self.figures.show(who, model, at, boss.facing, act, look);
        if boss.state == BossState::Defeated {
            return;
        }
        self.eyes(head, model, 1.1, eyes);
        self.shades.push((at + Vec3::Y * 1.6).extend(1.0));
        if let (BossState::Stagger { .. }, Some(head)) = (boss.state, head) {
            let above = Pose::new(head.place(model.eyes()) + Vec3::Y * 0.6, Vec2::NEG_Y);
            for i in 0..5 {
                let angle = time * 3.0 + i as f32 * TAU / 5.0;
                let offset = v(
                    angle.cos() * 0.6,
                    0.1 * (angle * 2.0).sin(),
                    angle.sin() * 0.6,
                );
                let star = above.block(offset, Vec3::splat(0.07), GOLD);
                self.marks.push(star.shaped(Shape::Ball).glowing(3.0));
            }
        }
    }

    /// What a mind near its end sees. It only stands there and stares.
    pub(super) fn phantom(&mut self, phantom: &Phantom, state: &GameState, time: f32) {
        let facing = (state.player.position - phantom.position).xz();
        let look = Look {
            scale: 0.92,
            fade: 0.35 + 0.30 * (time * 13.0).sin() * (time * 5.3).sin(),
            ..Look::default()
        };
        let act = Act::Look { speed: 0.0 };
        let facing = facing.normalize_or(Vec2::NEG_Y);
        let at = phantom.position;
        self.figures
            .show(Who::Phantom, Model::Lord, at, facing, act, look);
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
            let pose = Pose::new(place.with_y(ground + 0.05), facing.xz());
            let glow = if lit { 1.6 } else { 0.35 };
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
                    mark(way * reach, way, v(0.66, 0.02, 0.10), lit);
                }
                for side in [-1.0, 1.0] {
                    for i in 1..6 {
                        let way = direction(side);
                        mark(
                            way * (reach * i as f32 / 6.0),
                            way,
                            v(0.06, 0.02, 0.5),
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
                            v(0.07, 0.02, 0.85),
                            lit,
                        );
                        // Two bars that meet ahead: an arrow head every second metre.
                        if i % 2 == 0 {
                            let slanted = (ahead - across * side * 0.9).normalize();
                            let offset = along + across * (side * half * 0.35);
                            mark(offset, slanted, v(0.08, 0.02, 0.75), lit);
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
                ring(reach, 36, v(0.92, 0.02, 0.09), progress >= 1.0, &mut mark);
                // A second ring grows until it meets the first.
                ring(
                    0.8 + (reach - 0.8) * progress,
                    24,
                    v(0.50, 0.02, 0.06),
                    true,
                    &mut mark,
                );
            }
        }
    }
}

/// Share of the telegraph that is left, from 1 down to 0. A raging boss starts part way in.
fn telegraph_left(attack: BossAttack, ticks_left: u32) -> f32 {
    (ticks_left as f32 / attack.spec().telegraph_ticks as f32).min(1.0)
}
