//! Everything on the island as a few coloured boxes. Plain data, no GPU.

use std::f32::consts::{PI, TAU};

use bytemuck::{Pod, Zeroable};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles, Vec4};
use sim::{
    Boss, BossAttack, BossKind, BossState, Building, BuildingKind, Enemy, EnemyKind, EnemyTarget,
    GameState, GridCell, Loot, Pickup, PlayerAction, ResourceKind, RunState, ShipPart, ToolKind,
    ToolTier, config,
};
use worldgen::Heightmap;

use crate::{
    camera::Camera,
    session::{Ghost, Session},
};

/// Most blocks in one frame. The buffer on the GPU has room for exactly this many.
pub const CAPACITY: usize = 6144;
/// Nothing smaller than a boss is drawn beyond this distance from the camera.
const SIGHT: f32 = 160.0;
/// Most torches that light their surroundings at the same time. Must match the array in
/// shaders/common.wgsl.
pub const TORCHES: usize = 8;

/// One box; also the instance format, which must match `Block` in shaders/entity.wgsl.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Block {
    pub center: Vec3,
    /// Light given off, as a factor on the color.
    pub glow: f32,
    pub half_size: Vec3,
    pub alpha: f32,
    /// A unit quaternion.
    pub rotation: Vec4,
    /// Linear RGB; w is unused.
    pub color: Vec4,
}

/// The boxes of one frame. Reuses its memory.
#[derive(Default)]
pub struct Shapes {
    /// Lit and casting shadows.
    pub casters: Vec<Block>,
    /// Drawn like the others, but without a shadow.
    pub marks: Vec<Block>,
    /// See-through, over everything else.
    pub clear: Vec<Block>,
    /// The nearest torches: position and brightness.
    pub torches: Vec<Vec4>,
    /// Whether a frame had more than [`CAPACITY`], so that it is reported once.
    overflowed: bool,
}

/// A place and direction for the parts of a model. Models look along -Z.
#[derive(Clone, Copy)]
struct Pose {
    origin: Vec3,
    turn: Quat,
}

impl Pose {
    /// Stands at `origin` and looks along `facing`, given as x and z.
    fn new(origin: Vec3, facing: Vec2) -> Self {
        Self {
            origin,
            turn: Quat::from_rotation_y((-facing.x).atan2(-facing.y)),
        }
    }

    /// The pose of a part that hangs on this one.
    fn joint(&self, offset: Vec3, turn: Quat) -> Self {
        Self {
            origin: self.origin + self.turn * offset,
            turn: self.turn * turn,
        }
    }

    fn block(&self, offset: Vec3, size: Vec3, color: Vec3) -> Block {
        Block {
            center: self.origin + self.turn * offset,
            glow: 0.0,
            half_size: size / 2.0,
            alpha: 1.0,
            rotation: self.turn.into(),
            color: color.extend(1.0),
        }
    }
}

impl Block {
    fn glowing(self, glow: f32) -> Self {
        Self { glow, ..self }
    }
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

const WOOD: Vec3 = v(0.26, 0.145, 0.065);
const DARK_WOOD: Vec3 = v(0.13, 0.072, 0.036);
const STONE: Vec3 = v(0.30, 0.29, 0.28);
const FIBER: Vec3 = v(0.20, 0.36, 0.07);
const METAL: Vec3 = v(0.32, 0.35, 0.39);
const RUST: Vec3 = v(0.36, 0.13, 0.05);
const CLOTH: Vec3 = v(0.72, 0.66, 0.52);
const GOLD: Vec3 = v(0.95, 0.60, 0.14);
const FLAME: Vec3 = v(1.0, 0.42, 0.08);
const DANGER: Vec3 = v(1.0, 0.13, 0.03);

impl Shapes {
    pub fn clear(&mut self) {
        self.casters.clear();
        self.marks.clear();
        self.clear.clear();
        self.torches.clear();
    }

    pub fn len(&self) -> usize {
        self.casters.len() + self.marks.len() + self.clear.len()
    }

    /// Collects what the session shows from `camera`. `seconds` drives the animation.
    pub fn collect(
        &mut self,
        session: &Session,
        camera: &Camera,
        ghost: Option<&Ghost>,
        map: &Heightmap,
        seconds: f64,
        show_hands: bool,
    ) {
        self.clear();
        let state = session.state();
        // Precise enough for animation, and periods of whole seconds never jump.
        let time = (seconds % 3600.0) as f32;
        let near = |at: Vec3| at.distance_squared(camera.position) < SIGHT * SIGHT;

        // Marks lie on the ground or on the sea, whichever is higher.
        let sea = state.tide_level();
        let surface = |x: f32, z: f32| map.height_at(x, z).max(sea);

        self.ship(state, time);
        for (index, boss) in state.bosses.iter().enumerate() {
            self.boss(boss, session.boss_position(index), &surface, time);
        }
        for enemy in &state.enemies {
            let at = session.enemy_position(enemy);
            if near(at) {
                self.enemy(enemy, at, state, time);
            }
        }
        for building in &state.buildings {
            let at = on_ground(building.cell, map);
            if near(at) {
                self.building(building, at, time);
                if building.kind == BuildingKind::Torch {
                    let flicker = (time * 11.0 + at.x).sin() * (time * 7.0 + at.z).sin();
                    self.torches
                        .push((at + Vec3::Y * 1.75).extend(1.0 + 0.08 * flicker));
                }
            }
        }
        for pickup in &state.pickups {
            if near(pickup.position) {
                self.pickup(pickup, time);
            }
        }
        if let Some(ghost) = ghost {
            self.ghost(ghost, map);
        }
        if show_hands && !session.is_flying() {
            self.held_tool(camera, state);
        }

        let distance = |torch: &Vec4| torch.truncate().distance_squared(camera.position);
        self.torches
            .sort_unstable_by(|a, b| distance(a).total_cmp(&distance(b)));
        self.torches.truncate(TORCHES);
        self.fit();
    }

    /// Drops what does not fit into the buffer. Pickups come last, so they go first.
    fn fit(&mut self) {
        if self.len() <= CAPACITY {
            return;
        }
        if !self.overflowed {
            log::warn!("{} blocks, only {CAPACITY} are drawn", self.len());
            self.overflowed = true;
        }
        self.clear.truncate(CAPACITY);
        self.marks.truncate(CAPACITY - self.clear.len());
        self.casters
            .truncate(CAPACITY - self.clear.len() - self.marks.len());
    }

    fn ship(&mut self, state: &GameState, time: f32) {
        let ship = &state.shipyard;
        let pose = Pose::new(ship.position, Vec2::new(0.5, -0.8));
        let has = |part| ship.installed.contains(&part);
        // A battered hull is darker.
        let whole = ship.hp / config::SHIP_MAX_HP;
        let wood = WOOD * (0.45 + 0.55 * whole);
        let dark = DARK_WOOD * (0.45 + 0.55 * whole);
        let mut add = |x: f32, y: f32, z: f32, size: Vec3, color| {
            self.casters.push(pose.block(v(x, y, z), size, color));
        };
        // Keel, floor, sides in two strakes, bow and stern.
        add(0.0, 0.15, 0.0, v(0.35, 0.5, 7.0), dark);
        add(0.0, 0.40, 0.2, v(2.0, 0.16, 5.6), wood);
        for side in [-1.0, 1.0] {
            add(side * 1.05, 0.70, 0.2, v(0.16, 0.6, 5.6), wood);
            add(side * 1.25, 1.20, 0.2, v(0.16, 0.6, 5.9), dark);
            add(side * 0.62, 0.95, -3.05, v(0.16, 1.1, 1.3), wood);
            for z in [-1.8, -0.2, 1.4, 2.9] {
                add(side * 1.16, 0.95, z, v(0.12, 1.2, 0.16), dark);
            }
        }
        add(0.0, 1.0, -3.65, v(0.9, 1.3, 0.25), dark);
        add(0.0, 0.95, 3.10, v(2.3, 1.1, 0.18), wood);
        for z in [-1.2, 0.9] {
            add(0.0, 0.85, z, v(2.2, 0.10, 0.45), wood);
        }
        // The mast stands from the start; the parts appear as they are installed.
        add(0.0, 2.9, -0.4, v(0.2, 5.0, 0.2), dark);
        if has(ShipPart::Sail) {
            let billow = 0.04 * (time * 1.3).sin();
            add(0.0, 5.0, -0.42, v(3.4, 0.12, 0.12), dark);
            add(0.0, 4.15, -0.52 + billow, v(3.1, 1.6, 0.06), CLOTH);
            add(0.0, 2.75, -0.58 + billow, v(2.9, 1.3, 0.06), CLOTH);
        }
        if has(ShipPart::Rudder) {
            add(0.0, 0.55, 3.45, v(0.12, 1.3, 0.6), METAL);
            add(0.0, 1.55, 2.7, v(0.08, 0.08, 1.3), dark);
        }
        if has(ShipPart::Engine) {
            add(0.0, 0.85, 2.1, v(0.9, 0.75, 1.0), METAL);
            add(0.3, 1.55, 2.2, v(0.18, 0.9, 0.18), RUST);
        }
        if let RunState::Departing { .. } = state.run {
            let lamp = pose.block(v(0.0, 5.5, -0.4), Vec3::splat(0.3), GOLD);
            self.marks.push(lamp.glowing(3.0 + (time * 4.0).sin()));
        }
    }

    fn pickup(&mut self, pickup: &Pickup, time: f32) {
        // A direction of its own that never changes.
        let angle = pickup.id.0 as f32 * 2.4;
        let pose = Pose::new(pickup.position, Vec2::from_angle(angle));
        let mut add = |offset, size, color| self.casters.push(pose.block(offset, size, color));
        match pickup.loot {
            Loot::Resource { kind, .. } => match kind {
                ResourceKind::Wood => {
                    add(v(-0.13, 0.10, 0.0), v(0.20, 0.20, 1.1), WOOD);
                    add(v(0.13, 0.10, 0.06), v(0.20, 0.20, 1.0), DARK_WOOD * 1.4);
                    add(v(0.0, 0.27, -0.03), v(0.20, 0.18, 0.9), WOOD * 1.2);
                }
                ResourceKind::Stone => {
                    add(v(0.0, 0.16, 0.0), v(0.52, 0.34, 0.42), STONE);
                    add(v(0.30, 0.09, 0.16), v(0.28, 0.20, 0.26), STONE * 0.8);
                }
                ResourceKind::Fiber => {
                    for (x, z, height) in [
                        (0.0, 0.0, 0.8),
                        (0.14, 0.05, 0.6),
                        (-0.12, 0.09, 0.65),
                        (0.03, -0.14, 0.5),
                    ] {
                        add(v(x, height / 2.0, z), v(0.07, height, 0.07), FIBER);
                    }
                }
                ResourceKind::Scrap => {
                    add(v(0.0, 0.07, 0.0), v(0.55, 0.10, 0.40), METAL);
                    add(v(0.10, 0.17, 0.05), v(0.30, 0.10, 0.45), RUST);
                    add(v(-0.15, 0.22, -0.06), v(0.10, 0.34, 0.10), METAL);
                }
            },
            Loot::ShipPart(_) => {
                // Floats and shines, so that nobody walks past it.
                let turning = pose.joint(
                    Vec3::Y * (1.0 + 0.12 * (time * TAU / 4.0).sin()),
                    Quat::from_rotation_y(time * TAU / 6.0),
                );
                let core = turning.block(Vec3::ZERO, Vec3::splat(0.55), GOLD);
                self.casters.push(core.glowing(0.8));
                let beam = pose.block(Vec3::Y * 9.0, v(0.10, 16.0, 0.10), GOLD);
                self.marks.push(beam.glowing(1.5));
            }
        }
    }

    fn building(&mut self, building: &Building, at: Vec3, time: f32) {
        let worn = building.hp / building.kind.spec().max_hp;
        let casters = &mut self.casters;
        building_blocks(building.kind, building.rotation, at, &mut |mut block| {
            block.color *= 0.4 + 0.6 * worn;
            casters.push(block);
        });
        if building.kind == BuildingKind::Torch {
            let pose = Pose::new(at, Vec2::NEG_Y);
            for (phase, size) in [(0.0, 0.20), (2.0, 0.13)] {
                let lick = (time * 9.0 + phase + at.x).sin();
                let offset = v(0.03 * lick, 1.62 + phase * 0.09, 0.03 * lick);
                let flame = pose.block(offset, v(size, size * (1.6 + 0.3 * lick), size), FLAME);
                self.marks.push(flame.glowing(4.0));
            }
        }
    }

    fn ghost(&mut self, ghost: &Ghost, map: &Heightmap) {
        let tint = match ghost.allowed {
            Ok(()) => v(0.10, 0.85, 0.25),
            Err(_) => v(0.95, 0.10, 0.06),
        };
        let clear = &mut self.clear;
        let at = on_ground(ghost.cell, map);
        let mut add = |mut block: Block| {
            block.color = tint.extend(1.0);
            block.alpha = 0.55;
            block.glow = 0.35;
            clear.push(block);
        };
        building_blocks(ghost.kind, ghost.rotation, at, &mut add);
        // The cell itself, following the ground at its corners.
        let half = config::BUILDING_CELL / 2.0;
        for (x, z, size) in [
            (0.0, -half, v(2.0 * half, 0.05, 0.06)),
            (0.0, half, v(2.0 * half, 0.05, 0.06)),
            (-half, 0.0, v(0.06, 0.05, 2.0 * half)),
            (half, 0.0, v(0.06, 0.05, 2.0 * half)),
        ] {
            let ground = map.height_at(at.x + x, at.z + z);
            let edge = Pose::new(Vec3::new(at.x + x, ground + 0.06, at.z + z), Vec2::NEG_Y);
            add(edge.block(Vec3::ZERO, size, tint));
        }
    }

    fn enemy(&mut self, enemy: &Enemy, at: Vec3, state: &GameState, time: f32) {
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
        let lunge = ((since_bite - 0.7) / 0.3).clamp(0.0, 1.0) * 0.45;
        let pose = Pose::new(at + v(facing.x, 0.0, facing.y) * lunge, facing);
        let stride = (time * 12.0 + enemy.id.0 as f32).sin();
        match enemy.kind {
            EnemyKind::Crawler => {
                let shell = v(0.13, 0.055, 0.15);
                let mut add = |offset, size, color| {
                    self.casters.push(pose.block(offset, size, color));
                };
                add(v(0.0, 0.42, 0.05), v(0.62, 0.32, 0.85), shell);
                add(v(0.0, 0.62, 0.15), v(0.40, 0.14, 0.50), shell * 1.6);
                add(v(0.0, 0.44, -0.52), v(0.40, 0.28, 0.32), shell * 1.3);
                for (i, (x, z)) in [(-1.0, -0.25), (1.0, -0.25), (-1.0, 0.35), (1.0, 0.35)]
                    .into_iter()
                    .enumerate()
                {
                    let step = if i % 3 == 0 { stride } else { -stride };
                    let foot = v(x * 0.45, 0.20 + 0.05 * step, z + 0.10 * step);
                    add(foot, v(0.13, 0.42, 0.13), shell * 0.7);
                }
                self.eyes(&pose, v(0.11, 0.50, -0.69), 0.08, v(0.4, 1.0, 0.2));
            }
            EnemyKind::Brute => {
                let hide = v(0.17, 0.085, 0.06);
                let mut add = |offset, size, color| {
                    self.casters.push(pose.block(offset, size, color));
                };
                add(v(0.0, 1.25, 0.0), v(1.05, 0.95, 0.65), hide);
                add(v(0.0, 1.62, 0.18), v(1.25, 0.35, 0.50), hide * 0.7);
                add(v(0.0, 1.85, -0.28), v(0.45, 0.42, 0.45), hide * 1.4);
                for side in [-1.0, 1.0] {
                    let step = side * stride;
                    add(
                        v(side * 0.30, 0.40, 0.18 * step),
                        v(0.32, 0.85, 0.36),
                        hide * 0.8,
                    );
                    add(
                        v(side * 0.72, 1.05, -0.12 - 0.2 * step),
                        v(0.30, 1.10, 0.34),
                        hide * 1.2,
                    );
                }
                self.eyes(&pose, v(0.11, 1.92, -0.51), 0.09, v(1.0, 0.25, 0.05));
            }
        }
    }

    fn eyes(&mut self, pose: &Pose, at: Vec3, size: f32, color: Vec3) {
        for side in [-1.0, 1.0] {
            let eye = pose.block(v(side * at.x, at.y, at.z), Vec3::splat(size), color);
            self.marks.push(eye.glowing(2.5));
        }
    }

    fn boss(&mut self, boss: &Boss, at: Vec3, surface: &dyn Fn(f32, f32) -> f32, time: f32) {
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
                    let star = above.block(offset, Vec3::splat(0.2), GOLD);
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
                    self.casters.push(pose.block(offset, size, color));
                }
                return;
            }
        };

        let main = body_color(boss.kind);
        let glow = if boss.is_raging() { 0.25 } else { 0.0 };
        let warm = |color: Vec3| color.lerp(DANGER, 0.45 * alarm);
        let pose = Pose::new(at, boss.facing);
        let hips = pose.joint(Vec3::Y * 1.15, Quat::from_rotation_x(-lean));
        let mut add = |block: Block| self.casters.push(block);
        for side in [-1.0f32, 1.0] {
            let leg = pose.joint(
                v(side * 0.42, 1.15, 0.0),
                Quat::from_rotation_x(side * stride),
            );
            add(leg.block(v(0.0, -0.6, 0.0), v(0.5, 1.25, 0.55), main * 0.75));
            let raised = if side > 0.0 { right } else { left };
            let arm = hips.joint(
                v(side * 1.05, 1.25, 0.0),
                Quat::from_rotation_x(raised - side * stride * 0.6),
            );
            add(arm.block(v(0.0, -0.65, 0.0), v(0.45, 1.5, 0.5), warm(main * 0.9)));
            add(arm.block(v(0.0, -1.5, 0.0), v(0.62, 0.5, 0.65), warm(main * 1.2)));
        }
        add(hips
            .block(v(0.0, 0.75, 0.0), v(1.6, 1.4, 1.0), warm(main))
            .glowing(glow));
        add(hips.block(v(0.0, 1.8, -0.15), v(0.75, 0.7, 0.75), warm(main * 1.25)));
        match boss.kind {
            BossKind::WreckWarden => {
                // Planks across the chest and a broken mast on its back.
                add(hips.block(v(0.0, 0.9, -0.55), v(1.8, 0.25, 0.12), WOOD));
                add(hips.block(v(0.1, 0.45, -0.55), v(1.7, 0.22, 0.12), DARK_WOOD));
                add(hips.block(v(0.45, 1.6, 0.65), v(0.22, 2.4, 0.22), DARK_WOOD));
                add(hips.block(v(0.45, 2.2, 0.65), v(1.3, 0.14, 0.14), WOOD));
            }
            BossKind::CoralGolem => {
                for (x, y, z, height) in [
                    (0.6, 1.7, 0.2, 0.9),
                    (-0.65, 1.65, 0.1, 0.7),
                    (0.2, 1.7, 0.45, 1.1),
                    (-0.2, 2.4, 0.0, 0.6),
                ] {
                    let color = v(0.80, 0.24, 0.20);
                    add(hips.block(v(x, y, z), v(0.2, height, 0.2), color));
                }
            }
            BossKind::IslandLord => {
                for side in [-1.0, 1.0] {
                    add(hips.block(v(side * 0.35, 2.4, -0.1), v(0.16, 0.8, 0.16), GOLD));
                    add(hips.block(v(side * 1.0, 1.45, 0.0), v(0.7, 0.3, 0.8), GOLD * 0.8));
                }
            }
        }
        self.eyes(&hips, v(0.19, 1.88, -0.55), 0.14, DANGER);
    }

    /// Marks on the ground where an attack will land. They fill up until it does.
    fn telegraph(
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

    /// The best weapon in the player's right hand, thrust forward by an attack.
    fn held_tool(&mut self, camera: &Camera, state: &GameState) {
        let thrust = match state.player.action {
            PlayerAction::Free => 0.0,
            PlayerAction::Dodge { .. } => -0.25,
            PlayerAction::Attack { ticks_left } => {
                let left = ticks_left as f32 / config::ATTACK_TICKS as f32;
                let hit = config::ATTACK_HIT_TICKS_LEFT as f32 / config::ATTACK_TICKS as f32;
                // Fast forward until the hit, then slowly back.
                if left > hit {
                    (1.0 - left) / (1.0 - hit)
                } else {
                    left / hit
                }
            }
        };
        let view = Quat::from_rotation_y(-camera.yaw) * Quat::from_rotation_x(camera.pitch);
        let hand = Pose {
            origin: camera.position + view * v(0.36, -0.34, -0.80 - 0.45 * thrust),
            turn: view * Quat::from_rotation_x(0.12 - 0.10 * thrust) * Quat::from_rotation_y(0.10),
        };
        let mut add = |offset, size, color| self.marks.push(hand.block(offset, size, color));
        let skin = v(0.42, 0.24, 0.15);
        add(v(0.0, 0.0, 0.0), v(0.085, 0.085, 0.10), skin);
        add(
            v(0.02, -0.05, 0.20),
            v(0.095, 0.095, 0.30),
            v(0.10, 0.14, 0.22),
        );
        if let Some(tier) = state.player.inventory.tools.get(&ToolKind::Spear) {
            let tip = match tier {
                ToolTier::Wood => DARK_WOOD,
                ToolTier::Stone => STONE,
                ToolTier::Metal => METAL * 1.4,
            };
            add(v(0.0, 0.03, -0.25), v(0.028, 0.028, 1.1), WOOD);
            add(v(0.0, 0.03, -0.87), v(0.055, 0.025, 0.18), tip);
        }
    }
}

fn body_color(kind: BossKind) -> Vec3 {
    match kind {
        BossKind::WreckWarden => v(0.16, 0.20, 0.17),
        BossKind::CoralGolem => v(0.42, 0.20, 0.22),
        BossKind::IslandLord => v(0.24, 0.22, 0.26),
    }
}

/// Share of the telegraph that is left, from 1 down to 0. A raging boss starts part way in.
fn telegraph_left(attack: BossAttack, ticks_left: u32) -> f32 {
    (ticks_left as f32 / attack.spec().telegraph_ticks as f32).min(1.0)
}

fn on_ground(cell: GridCell, map: &Heightmap) -> Vec3 {
    let centre = cell.centre();
    Vec3::new(centre.x, map.height_at(centre.x, centre.y), centre.y)
}

fn building_blocks(kind: BuildingKind, rotation: u8, at: Vec3, add: &mut dyn FnMut(Block)) {
    let pose = Pose {
        origin: at,
        turn: Quat::from_rotation_y(f32::from(rotation) * PI / 2.0),
    };
    match kind {
        BuildingKind::Fence => {
            // It fills its cell, so it is a stack of logs as deep as it is wide.
            for (layer, y) in [0.16, 0.48, 0.80].into_iter().enumerate() {
                for offset in [-0.72, 0.0, 0.72] {
                    let shade = WOOD * (0.85 + 0.12 * layer as f32 + 0.08 * offset);
                    let (at, size) = if layer % 2 == 0 {
                        (v(0.0, y, offset), v(1.96, 0.30, 0.30))
                    } else {
                        (v(offset, y, 0.0), v(0.30, 0.30, 1.96))
                    };
                    add(pose.block(at, size, shade));
                }
            }
            // Pointed out to both sides.
            for (x, side) in [(-0.4, -1.0), (0.4, -1.0), (-0.4, 1.0), (0.4, 1.0f32)] {
                let stake = pose.joint(v(x, 0.62, side * 0.72), Quat::from_rotation_x(side * 0.6));
                add(stake.block(Vec3::ZERO, v(0.13, 1.25, 0.13), DARK_WOOD));
            }
        }
        BuildingKind::SpikeTrap => {
            add(pose.block(v(0.0, 0.03, 0.0), v(1.8, 0.14, 1.8), DARK_WOOD));
            for x in [-0.6, 0.0, 0.6] {
                for z in [-0.6, 0.0, 0.6] {
                    let spike = pose.joint(v(x, 0.28, z), Quat::from_rotation_z(0.18));
                    add(spike.block(Vec3::ZERO, v(0.09, 0.50, 0.09), METAL));
                }
            }
        }
        BuildingKind::Torch => {
            add(pose.block(v(0.0, 0.65, 0.0), v(0.13, 1.7, 0.13), DARK_WOOD));
            add(pose.block(v(0.0, 1.47, 0.0), v(0.22, 0.16, 0.22), METAL * 0.6));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        scenes::{self, Scene},
        world::{Generated, World},
    };
    use std::sync::LazyLock;

    static WORLD: LazyLock<World> = LazyLock::new(|| Generated::new(1).unwrap().world);

    fn shapes(session: &Session) -> Shapes {
        let map = &WORLD.map;
        let mut shapes = Shapes::default();
        let ghost = session.ghost(map);
        shapes.collect(session, &session.view(map), ghost.as_ref(), map, 1.0, true);
        shapes
    }

    fn arranged(scene: Scene) -> Session {
        let mut session = Session::new(&WORLD.map, &WORLD.sites, None);
        scenes::arrange(&mut session, &WORLD.map, scene);
        session
    }

    #[test]
    fn every_scene_fits_and_is_finite() {
        for scene in Scene::ALL {
            let shapes = shapes(&arranged(scene));
            assert!(shapes.len() < CAPACITY / 2, "{scene:?}: {}", shapes.len());
            for block in shapes
                .casters
                .iter()
                .chain(&shapes.marks)
                .chain(&shapes.clear)
            {
                assert!(block.center.is_finite() && block.half_size.min_element() > 0.0);
                assert!((block.rotation.length() - 1.0).abs() < 1e-3);
            }
        }
    }

    #[test]
    fn models_look_where_they_face() {
        for facing in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::new(0.6, -0.8)] {
            let pose = Pose::new(Vec3::ZERO, facing);
            let nose = pose.block(Vec3::NEG_Z, Vec3::ONE, WOOD).center;
            assert!(nose.distance(v(facing.x, 0.0, facing.y)) < 1e-5);
        }
    }

    #[test]
    fn telegraphs_reach_as_far_as_the_attacks() {
        let boss_at = |attack| {
            let mut session = arranged(Scene::Swipe);
            session.arrange(|state, _| {
                state.bosses[0].state = BossState::Telegraph {
                    attack,
                    ticks_left: 8,
                }
            });
            session
        };
        for (attack, reach) in [
            (BossAttack::Swipe, BossAttack::Swipe.spec().reach),
            (BossAttack::Slam, BossAttack::Slam.spec().reach),
            (
                BossAttack::Charge,
                config::BOSS_CHARGE_SPEED
                    * BossAttack::Charge.spec().attack_ticks as f32
                    * config::TICK_SECONDS,
            ),
        ] {
            let session = boss_at(attack);
            let boss = &session.state().bosses[0];
            let mut shapes = Shapes::default();
            shapes.telegraph(boss, boss.position, attack, 0.5, &|x, z| {
                WORLD.map.height_at(x, z)
            });
            let offsets = shapes
                .marks
                .iter()
                .map(|mark| (mark.center - boss.position).xz());
            let furthest = offsets.clone().map(Vec2::length).fold(0.0, f32::max);
            assert!((furthest - reach).abs() < 0.25, "{attack:?}: {furthest}");
            let behind = offsets.clone().any(|o| o.dot(boss.facing) < -0.5);
            assert_eq!(behind, attack == BossAttack::Slam, "{attack:?}");
        }
    }

    #[test]
    fn a_huge_camp_still_fits_the_buffer() {
        let mut session = arranged(Scene::Enemies);
        session.arrange(|state, _| {
            let middle = GridCell::containing(state.player.position.x, state.player.position.z);
            for x in -30..30 {
                for z in -30..30 {
                    let id = state.allocate_id();
                    state.buildings.push(Building {
                        id,
                        kind: BuildingKind::Torch,
                        cell: GridCell {
                            x: middle.x + x,
                            z: middle.z + z,
                        },
                        rotation: 0,
                        hp: 30.0,
                    });
                }
            }
        });
        let shapes = shapes(&session);
        assert_eq!(shapes.len(), CAPACITY);
        assert_eq!(shapes.torches.len(), TORCHES);
        let distance = |t: &Vec4| t.truncate().distance(session.state().player.position);
        assert!(shapes.torches.iter().all(|t| distance(t) < 6.0));
    }
}
