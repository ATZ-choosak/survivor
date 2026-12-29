//! Everything on the island except for ground and plants, as a few simple shapes. Plain data,
//! no GPU.

mod buildings;
mod creatures;
mod hands;
mod lairs;
mod places;
mod sea;
mod ship;

use bytemuck::{Pod, Zeroable};
use glam::{Quat, Vec2, Vec3, Vec4};
use sim::{Condition, GridCell, Loot, NodeKind, Pickup, ResourceKind, config};
use worldgen::Heightmap;

use crate::{
    camera::Camera,
    collision,
    felling::{Chip, Flying},
    figures::Figures,
    models::Shape,
    session::{Ghost, Session},
};

/// Most blocks in one frame. The buffer on the GPU has room for exactly this many.
pub const CAPACITY: usize = 16384;
/// Nothing smaller than a boss is drawn beyond this distance from the camera.
const SIGHT: f32 = 160.0;
/// Most lamps that light their surroundings at the same time. Must match the arrays in
/// shaders/common.wgsl.
pub const LAMPS: usize = 8;
/// Most creatures that throw a shadow in the light of a lamp. Must match common.wgsl too.
pub const SHADES: usize = 12;

/// Layers of the texture with the surfaces of everything but the creatures, in the order of
/// tools/blender/materials.py. Must match shaders/common.wgsl.
#[expect(dead_code, reason = "most are only chosen in the shaders")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Texture {
    Sand,
    Grass,
    Soil,
    Rock,
    Plank,
    Bark,
    Metal,
    Cloth,
    Masonry,
    Hide,
    Chipped,
    Rope,
}

/// How a surface looks. Must match `surface` in shaders/entity.wgsl.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Material {
    Plain,
    Wood,
    Stone,
    Metal,
    Cloth,
    Rope,
    Hide,
    /// The next two are light rather than surface. They belong on a [`Shape::Card`].
    Flame,
    Halo,
    Water,
}

/// Numbers per shape in [`Block::kind`]. Must match shaders/entity.wgsl.
const KINDS: f32 = 32.0;

/// One shape; also the instance format, which must match `Block` in shaders/entity.wgsl.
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
    /// Linear RGB.
    pub color: Vec3,
    /// `shape * KINDS + material + wear / 2`, where wear runs from 0 to 1.
    kind: f32,
}

/// Something that lights its surroundings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lamp {
    pub at: Vec3,
    pub brightness: f32,
    pub color: Vec3,
    /// No light gets further than this.
    pub reach: f32,
}

/// The blocks of one frame. Reuses its memory.
#[derive(Default)]
pub struct Shapes {
    /// Lit and casting shadows.
    pub casters: Vec<Block>,
    /// Drawn like the others, but without a shadow.
    pub marks: Vec<Block>,
    /// See-through, over everything else.
    pub clear: Vec<Block>,
    /// The nearest ones.
    pub lamps: Vec<Lamp>,
    /// Creatures near the camera as balls, for shadows in lamp light: middle and radius.
    pub shades: Vec<Vec4>,
    /// Everything that bends. Remembers how it moved.
    pub figures: Figures,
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
            color,
            kind: 0.0,
        }
    }

    /// A round bar between two points.
    fn bar(&self, from: Vec3, to: Vec3, thickness: f32, color: Vec3) -> Block {
        let along = to - from;
        let turn = Quat::from_rotation_arc(Vec3::Y, along.normalize_or(Vec3::Y));
        self.joint((from + to) / 2.0, turn)
            .block(Vec3::ZERO, v(thickness, along.length(), thickness), color)
            .shaped(Shape::Cylinder)
    }

    /// A board between two points, as wide as it says across +Y.
    fn board(&self, from: Vec3, to: Vec3, width: f32, thickness: f32, color: Vec3) -> Block {
        let along = to - from;
        let turn = Quat::from_rotation_arc(Vec3::X, along.normalize_or(Vec3::X));
        self.joint((from + to) / 2.0, turn)
            .block(Vec3::ZERO, v(along.length(), width, thickness), color)
            .of(Material::Wood)
    }
}

impl Block {
    fn glowing(self, glow: f32) -> Self {
        Self { glow, ..self }
    }

    pub fn set_shape(&mut self, shape: Shape) {
        self.kind = self.kind % KINDS + shape as u8 as f32 * KINDS;
    }

    fn shaped(mut self, shape: Shape) -> Self {
        self.set_shape(shape);
        self
    }

    fn of(self, material: Material) -> Self {
        let shape = self.shape() as f32 * KINDS;
        Self {
            kind: shape + material as u8 as f32,
            ..self
        }
    }

    /// Rusty, chipped or charred, from 0 to 1.
    fn worn(self, wear: f32) -> Self {
        Self {
            kind: self.kind.floor() + wear.clamp(0.0, 1.0) * 0.5,
            ..self
        }
    }

    fn wood(self) -> Self {
        self.of(Material::Wood)
    }

    fn stone(self) -> Self {
        self.of(Material::Stone)
    }

    fn metal(self) -> Self {
        self.of(Material::Metal)
    }

    fn cloth(self) -> Self {
        self.of(Material::Cloth)
    }

    fn rope(self) -> Self {
        self.of(Material::Rope)
    }

    fn hide(self) -> Self {
        self.of(Material::Hide)
    }

    /// Index into [`Shape::ALL`].
    pub fn shape(&self) -> usize {
        (self.kind / KINDS) as usize
    }
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

const WOOD: Vec3 = v(0.30, 0.175, 0.085);
const DARK_WOOD: Vec3 = v(0.17, 0.10, 0.052);
const PALE_WOOD: Vec3 = v(0.52, 0.36, 0.19);
const STONE: Vec3 = v(0.30, 0.29, 0.28);
const FIBER: Vec3 = v(0.20, 0.36, 0.07);
const METAL: Vec3 = v(0.36, 0.39, 0.43);
const RUST: Vec3 = v(0.36, 0.13, 0.05);
const CLOTH: Vec3 = v(0.72, 0.66, 0.52);
const ROPE: Vec3 = v(0.42, 0.29, 0.14);
const BONE: Vec3 = v(0.62, 0.56, 0.42);
const RESIN: Vec3 = v(0.62, 0.26, 0.03);
const PITCH: Vec3 = v(0.012, 0.010, 0.010);
const PHOSPHOR: Vec3 = v(0.10, 0.90, 0.62);
const VENOM: Vec3 = v(0.40, 0.75, 0.06);
const GOLD: Vec3 = v(0.95, 0.60, 0.14);
const DANGER: Vec3 = v(1.0, 0.13, 0.03);
const FIRE_LIGHT: Vec3 = v(1.0, 0.50, 0.19);
const COLD_LIGHT: Vec3 = v(0.20, 1.0, 0.70);

impl Shapes {
    /// Something that an axe or a pickaxe has knocked off.
    fn chip(&mut self, flying: &Flying) {
        let Flying {
            at,
            chip,
            size,
            turn,
            seed,
            age,
        } = *flying;
        let axis = v(seed, 0.6, (seed * 9.0).sin()).normalize_or(Vec3::Y);
        let pose = Pose {
            origin: at,
            turn: Quat::from_axis_angle(axis, turn),
        };
        let shade = 0.8 + 0.4 * seed.abs();
        // Everything shrinks away at the end.
        let size = size * ((1.0 - age) * 4.0).min(1.0);
        let stone = |color: Vec3| {
            let size = v(0.060, 0.042, 0.050) * size * (0.6 + 0.8 * seed.abs());
            pose.block(Vec3::ZERO, size, color * shade)
                .shaped(Shape::Rock)
                .stone()
        };
        let block = match chip {
            Chip::Wood => pose
                .block(
                    Vec3::ZERO,
                    v(0.075, 0.012, 0.030) * size,
                    PALE_WOOD * shade * 1.15,
                )
                .wood(),
            Chip::Leaf => pose
                .block(
                    Vec3::ZERO,
                    v(0.13, 0.004, 0.055) * size,
                    v(0.070, 0.165, 0.028) * shade,
                )
                .shaped(Shape::Ball),
            Chip::Stone => stone(STONE * 1.15),
            Chip::Rust => stone(RUST * 1.1),
            Chip::Coal => stone(v(0.03, 0.03, 0.034)),
            Chip::Dust => {
                let wide = (0.25 + 0.9 * age) * (0.8 + 0.4 * seed.abs());
                let mut puff = pose
                    .block(Vec3::ZERO, Vec3::splat(wide), v(0.40, 0.35, 0.27))
                    .shaped(Shape::Card)
                    .of(Material::Halo);
                puff.alpha = 0.16 * (1.0 - age).powi(2);
                self.clear.push(puff);
                return;
            }
        };
        self.marks.push(block);
    }

    pub fn clear(&mut self) {
        self.casters.clear();
        self.marks.clear();
        self.clear.clear();
        self.lamps.clear();
        self.shades.clear();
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
        self.figures.begin(seconds);
        let state = session.state();
        // Precise enough for animation, and periods of whole seconds never jump.
        let time = (seconds % 3600.0) as f32;
        let near = |at: Vec3| at.distance_squared(camera.position) < SIGHT * SIGHT;

        // Marks lie on the ground or on the sea, whichever is higher.
        let sea = state.sea_at(camera.position);
        let surface = |x: f32, z: f32| collision::height(map, state, x, z).max(sea);

        if show_hands && !session.is_flying() {
            self.hands(camera, session, time);
        }
        match sim::plan_at(camera.position) {
            Some(plan) => self.lair(plan, state, time),
            None => {
                self.ship(state, map, time);
                self.entrances(state, map, time);
                self.places(state, map, camera.position, time);
                if camera.position.y > sea {
                    self.weather(state, camera, time);
                }
                self.sea_life(session, camera, map, time);
            }
        }
        self.pages(state, map, camera.position, time);
        self.flares(state, time);
        for (index, boss) in state.bosses.iter().enumerate() {
            let at = session.boss_position(index);
            if near(at) {
                self.boss(index, boss, at, &surface, time);
            }
        }
        if let Some(phantom) = &state.phantom {
            self.phantom(phantom, state, time);
        }
        for enemy in &state.enemies {
            let at = session.enemy_position(enemy);
            if near(at) {
                self.enemy(enemy, at, state, time);
            }
        }
        for animal in &state.animals {
            let at = session.animal_position(animal);
            if near(at) {
                self.animal(animal, at, state);
            }
        }
        for building in &state.buildings {
            let at = on_ground(building.cell, map);
            if near(at) {
                self.building(building, at, state, time);
            }
        }
        for (index, node) in state.nodes.iter().enumerate() {
            if node.kind == NodeKind::Wreck && near(node.position) {
                self.wreck(node, index);
            }
        }
        for pickup in &state.pickups {
            if near(pickup.position) {
                self.pickup(pickup, time);
            }
        }
        for flying in session.felling().chips(map) {
            if near(flying.at) {
                self.chip(&flying);
            }
        }
        if let Some(ghost) = ghost {
            self.ghost(ghost, map);
        }
        self.figures.end(camera.position);

        let distance = |lamp: &Lamp| lamp.at.distance_squared(camera.position);
        self.lamps
            .sort_unstable_by(|a, b| distance(a).total_cmp(&distance(b)));
        self.lamps.truncate(LAMPS);
        let distance = |shade: &Vec4| shade.truncate().distance_squared(camera.position);
        self.shades
            .sort_unstable_by(|a, b| distance(a).total_cmp(&distance(b)));
        self.shades.truncate(SHADES);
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

    /// Flames with sparks, and the glow of the air around them. `size` is their height.
    fn fire(&mut self, at: Vec3, size: f32, color: Vec3, time: f32) {
        let upright = Pose::new(at, Vec2::NEG_Y);
        let flame = upright.block(
            Vec3::Y * size * 0.42,
            v(size * 0.72, size, size * 0.72),
            color,
        );
        self.clear
            .push(flame.shaped(Shape::Card).of(Material::Flame).glowing(4.0));
        let flicker = 1.0 + 0.10 * (time * 11.0 + at.x).sin() * (time * 7.0 + at.z).sin();
        let halo = upright.block(
            Vec3::Y * size * 0.35,
            Vec3::splat(size * 5.5 * flicker),
            color,
        );
        self.clear
            .push(halo.shaped(Shape::Card).of(Material::Halo).glowing(0.12));
        for i in 0..6 {
            let phase = i as f32 * 0.618 + at.x;
            let age = (time * 0.55 + phase).fract();
            let sway = (time * 2.0 + phase * 9.0).sin() * 0.25 * age;
            let place = v(
                (phase * 37.0).sin() * 0.12 * size + sway * size,
                size * (0.5 + 1.5 * age),
                (phase * 53.0).cos() * 0.12 * size,
            );
            let spark = Vec3::splat(0.020 * (1.0 - age) * size + 0.001);
            let spark = upright.block(place, spark, color * v(1.0, 0.7, 0.5));
            self.marks.push(spark.shaped(Shape::Ball).glowing(5.0));
        }
    }

    fn lamp(&mut self, at: Vec3, brightness: f32, reach: f32, color: Vec3, time: f32) {
        let flicker = (time * 11.0 + at.x).sin() * (time * 7.0 + at.z).sin();
        self.lamps.push(Lamp {
            at,
            brightness: brightness * (1.0 + 0.08 * flicker),
            color,
            reach,
        });
    }

    fn pickup(&mut self, pickup: &Pickup, time: f32) {
        // A direction of its own that never changes.
        let angle = pickup.id.0 as f32 * 2.4;
        let pose = Pose::new(pickup.position, Vec2::from_angle(angle));
        match pickup.loot {
            Loot::Resource { kind, .. } => {
                let casters = &mut self.casters;
                resource_blocks(kind, &pose, &mut |block| casters.push(block));
            }
            Loot::ShipPart(part) => {
                // Floats and shines, so that nobody walks past it.
                let turning = pose.joint(
                    Vec3::Y * (1.0 + 0.12 * (time * 1.571).sin()),
                    Quat::from_rotation_y(time * 1.047),
                );
                let casters = &mut self.casters;
                ship::part_blocks(part, &turning, &mut |block: Block| {
                    casters.push(block.glowing(0.35));
                });
                let beam = pose.block(Vec3::Y * 9.0, v(0.035, 16.0, 0.035), GOLD);
                self.marks.push(beam.glowing(1.5));
                self.lamp(pose.origin + Vec3::Y, 0.8, 9.0, GOLD, time);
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
        let mut add = |block: Block| {
            clear.push(Block {
                color: tint,
                alpha: 0.55,
                glow: 0.35,
                ..block.of(Material::Plain)
            });
        };
        let ready = Condition::Ready;
        buildings::building_blocks(ghost.kind, ready, ghost.rotation, at, &mut add);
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
}

fn on_ground(cell: GridCell, map: &Heightmap) -> Vec3 {
    let centre = cell.centre();
    Vec3::new(centre.x, map.height_at(centre.x, centre.y), centre.y)
}

fn resource_blocks(kind: ResourceKind, pose: &Pose, add: &mut dyn FnMut(Block)) {
    match kind {
        ResourceKind::Wood => {
            for (x, y, z, length, shade) in [
                (-0.12, 0.09, 0.0, 1.1, 1.0),
                (0.12, 0.09, 0.06, 1.0, 0.8),
                (0.0, 0.26, -0.03, 0.9, 1.15),
            ] {
                let half = length / 2.0;
                let (from, to) = (v(x, y, z - half), v(x * 1.2, y, z + half));
                add(pose.bar(from, to, 0.17, WOOD * shade).wood());
                add(pose.bar(to, to + Vec3::Z * 0.01, 0.15, PALE_WOOD).wood());
            }
        }
        ResourceKind::Stone => {
            let rock = |at: Vec3, size: Vec3, shade: f32| {
                let block = pose.block(at, size, STONE * shade);
                block.shaped(Shape::Rock).stone()
            };
            add(rock(v(0.0, 0.14, 0.0), v(0.52, 0.38, 0.44), 1.0));
            add(rock(v(0.32, 0.08, 0.16), v(0.28, 0.22, 0.26), 0.85));
            add(rock(v(-0.22, 0.07, 0.24), v(0.22, 0.18, 0.20), 1.1));
        }
        ResourceKind::Fiber => {
            for i in 0..11 {
                let turn = i as f32 * 2.4;
                let height = 0.55 + 0.35 * (i as f32 * 1.7).sin().abs();
                let out = v(turn.cos(), 0.0, turn.sin());
                let tip = out * (0.12 + 0.02 * i as f32) + Vec3::Y * height;
                add(pose.bar(out * 0.05, tip, 0.028, FIBER));
            }
        }
        ResourceKind::Scrap => {
            let tilted = pose.joint(v(0.0, 0.10, 0.0), Quat::from_rotation_z(0.2));
            add(tilted
                .block(Vec3::ZERO, v(0.55, 0.05, 0.40), METAL)
                .metal()
                .worn(0.6));
            let other = pose.joint(v(0.10, 0.18, 0.05), Quat::from_rotation_x(0.5));
            add(other
                .block(Vec3::ZERO, v(0.30, 0.04, 0.45), RUST * 1.3)
                .metal()
                .worn(1.0));
            let (from, to) = (v(-0.35, 0.05, -0.2), v(0.15, 0.32, 0.1));
            add(pose.bar(from, to, 0.07, METAL).metal().worn(0.5));
        }
        ResourceKind::Rope => {
            // A coil.
            for ring in 0..3 {
                let radius = 0.20 - 0.015 * ring as f32;
                let point = |i: i32| {
                    let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                    v(cos * radius, 0.05 + 0.055 * ring as f32, sin * radius)
                };
                for i in 0..8 {
                    add(pose.bar(point(i), point(i + 1), 0.06, ROPE).rope());
                }
            }
            add(pose
                .bar(v(0.2, 0.04, 0.0), v(0.42, 0.03, 0.22), 0.05, ROPE)
                .rope());
        }
        ResourceKind::Canvas => {
            for (y, wide) in [(0.05, 0.60), (0.12, 0.55), (0.19, 0.50)] {
                add(pose
                    .block(v(0.0, y, 0.0), v(wide, 0.065, wide * 0.75), CLOTH)
                    .cloth());
            }
            add(pose
                .block(v(0.0, 0.13, 0.0), v(0.05, 0.24, 0.47), ROPE)
                .rope());
        }
        ResourceKind::Resin => {
            let lump = |at: Vec3, size: f32| {
                let block = pose.block(at, v(size, size * 0.8, size), RESIN);
                block.shaped(Shape::Ball).glowing(0.12)
            };
            add(lump(v(0.0, 0.12, 0.0), 0.30));
            add(lump(v(0.18, 0.07, 0.08), 0.18));
            add(lump(v(-0.13, 0.06, 0.13), 0.15));
        }
        ResourceKind::Herb => {
            for i in 0..9 {
                let turn = i as f32 * 2.4;
                let out = v(turn.cos(), 0.0, turn.sin());
                let tip = out * (0.10 + 0.02 * i as f32) + Vec3::Y * (0.18 + 0.03 * i as f32);
                add(pose.bar(out * 0.02, tip, 0.014, FIBER * 0.6));
                let leaf = pose.block(tip, v(0.11, 0.03, 0.11), v(0.16, 0.34, 0.16));
                add(leaf.shaped(Shape::Ball));
            }
        }
        ResourceKind::IronOre | ResourceKind::Coal => {
            let (color, lumps) = match kind {
                ResourceKind::Coal => (v(0.022, 0.022, 0.026), v(0.10, 0.10, 0.11)),
                _ => (STONE * 0.8, RUST * 1.4),
            };
            for (at, size) in [
                (v(0.0, 0.10, 0.0), 0.30),
                (v(0.20, 0.07, 0.10), 0.20),
                (v(-0.14, 0.06, 0.15), 0.17),
            ] {
                let turn = Quat::from_rotation_y(size * 40.0);
                let part = pose.joint(at, turn);
                let block = part.block(Vec3::ZERO, v(size, size * 0.75, size * 0.85), color);
                add(block.shaped(Shape::Rock).stone());
                for side in [-1.0, 1.0] {
                    let spot = v(side * size * 0.28, size * 0.22, side * size * 0.16);
                    let block = part.block(spot, Vec3::splat(size * 0.42), lumps);
                    add(block.shaped(Shape::Rock).metal().worn(0.4));
                }
            }
        }
        ResourceKind::Coconut => {
            let husk = v(0.16, 0.095, 0.045);
            for (x, z) in [(0.0, 0.0), (0.24, 0.10)] {
                add(pose
                    .block(v(x, 0.12, z), v(0.24, 0.26, 0.24), husk)
                    .shaped(Shape::Ball)
                    .hide());
            }
        }
        ResourceKind::Meat => {
            // A haunch with its bone.
            let (from, to) = (v(-0.10, 0.10, 0.0), v(0.30, 0.09, 0.0));
            add(pose.bar(from, to, 0.05, BONE).stone());
            for (x, size, shade) in [(-0.12, 0.28, 1.0), (0.02, 0.21, 0.85)] {
                let meat = pose.block(
                    v(x, 0.12, 0.0),
                    v(size * 1.2, size * 0.8, size),
                    v(0.42, 0.075, 0.055) * shade,
                );
                add(meat.shaped(Shape::Ball).hide());
            }
            let fat = pose.block(
                v(-0.14, 0.19, 0.0),
                v(0.24, 0.09, 0.20),
                v(0.62, 0.42, 0.33),
            );
            add(fat.shaped(Shape::Ball));
        }
        ResourceKind::Bone => {
            for (from, to) in [
                (v(-0.3, 0.06, -0.1), v(0.3, 0.06, 0.15)),
                (v(-0.15, 0.13, 0.25), v(0.18, 0.13, -0.25)),
            ] {
                add(pose.bar(from, to, 0.07, BONE).stone());
                for end in [from, to] {
                    let knob = pose.block(end, Vec3::splat(0.13), BONE);
                    add(knob.shaped(Shape::Ball).stone());
                }
            }
        }
        ResourceKind::VenomGland | ResourceKind::PhosphorGland => {
            let (color, glow) = match kind {
                ResourceKind::VenomGland => (VENOM, 0.4),
                _ => (PHOSPHOR, 1.6),
            };
            for (at, size) in [(v(0.0, 0.12, 0.0), 0.26), (v(0.13, 0.08, 0.1), 0.15)] {
                let sac = pose.block(at, Vec3::splat(size), color);
                add(sac.shaped(Shape::Ball).glowing(glow));
            }
            let (from, to) = (v(0.0, 0.22, 0.0), v(-0.08, 0.36, 0.05));
            add(pose.bar(from, to, 0.05, v(0.25, 0.05, 0.07)).hide());
        }
        ResourceKind::Plank => {
            for (y, turn) in [(0.04, 0.0), (0.10, 0.12), (0.16, -0.08)] {
                let board = pose.joint(Vec3::Y * y, Quat::from_rotation_y(turn));
                add(board.block(Vec3::ZERO, v(0.2, 0.05, 1.2), PALE_WOOD).wood());
            }
        }
        ResourceKind::Iron => {
            for (x, y) in [(-0.13, 0.06), (0.13, 0.06), (0.0, 0.17)] {
                add(pose
                    .block(v(x, y, 0.0), v(0.2, 0.10, 0.44), METAL * 1.2)
                    .metal());
            }
        }
        ResourceKind::Nails => {
            for i in 0..7 {
                let turn = i as f32 * 2.4;
                let way = v(turn.cos(), 0.0, turn.sin());
                let from = way * 0.06 + Vec3::Y * (0.02 + 0.01 * i as f32);
                add(pose
                    .bar(from, from + way * 0.16, 0.022, METAL * 1.3)
                    .metal());
            }
        }
        ResourceKind::Pulley => {
            let wheel = pose.joint(
                Vec3::Y * 0.2,
                Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            );
            let disc = |size: Vec3, color: Vec3| {
                wheel.block(Vec3::ZERO, size, color).shaped(Shape::Cylinder)
            };
            add(disc(v(0.36, 0.10, 0.36), WOOD).wood());
            add(disc(v(0.10, 0.18, 0.10), METAL).metal());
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
    use glam::Vec3Swizzles;
    use sim::{BossAttack, BossState, Building, BuildingKind, ToolKind};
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
                        condition: Condition::Ready,
                    });
                }
            }
        });
        let shapes = shapes(&session);
        assert_eq!(shapes.len(), CAPACITY);
        assert_eq!(shapes.lamps.len(), LAMPS);
        let distance = |lamp: &Lamp| lamp.at.distance(session.state().player.position);
        assert!(shapes.lamps.iter().all(|lamp| distance(lamp) < 6.0));
    }

    #[test]
    fn a_kind_keeps_shape_material_and_wear_apart() {
        let block = Pose::new(Vec3::ZERO, Vec2::NEG_Y).block(Vec3::ZERO, Vec3::ONE, WOOD);
        for shape in Shape::ALL {
            for block in [
                block.shaped(shape).metal().worn(1.0),
                block.metal().worn(1.0).shaped(shape),
            ] {
                assert_eq!(Shape::ALL[block.shape()], shape);
                assert_eq!(block.kind % KINDS, Material::Metal as u8 as f32 + 0.5);
            }
        }
        const { assert!((Material::Halo as u8 as f32) < KINDS - 1.0) }
    }

    #[test]
    fn every_building_and_resource_has_a_model_of_reasonable_size() {
        let check = |name: String, blocks: &[Block], limit: usize| {
            assert!(
                (1..=limit).contains(&blocks.len()),
                "{name}: {}",
                blocks.len()
            );
            for block in blocks {
                assert!(block.center.abs().max_element() < 2.6, "{name}");
                assert!((block.rotation.length() - 1.0).abs() < 1e-3, "{name}");
            }
        };
        for kind in BuildingKind::ALL {
            for condition in [Condition::Ready, Condition::Spent] {
                let mut blocks = Vec::new();
                let add = &mut |block| blocks.push(block);
                buildings::building_blocks(kind, condition, 0, Vec3::ZERO, add);
                check(format!("{kind:?}"), &blocks, 60);
            }
        }
        for kind in ResourceKind::ALL {
            let mut blocks = Vec::new();
            let pose = Pose::new(Vec3::ZERO, Vec2::NEG_Y);
            resource_blocks(kind, &pose, &mut |block| blocks.push(block));
            check(format!("{kind:?}"), &blocks, 30);
        }
    }

    #[test]
    fn a_lit_camp_has_lamps_and_flames() {
        let mut session = arranged(Scene::Enemies);
        session.arrange(|state, _| state.player.light = Some(ToolKind::Torch));
        let shapes = shapes(&session);
        assert!(shapes.lamps.len() >= 3);
        assert!(!shapes.shades.is_empty());
        let flames = (shapes.clear.iter()).filter(|b| b.shape() == Shape::Card as usize);
        assert!(flames.count() >= 3);
    }
}
