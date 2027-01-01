//! Everything on the island except for ground and plants: as a few simple shapes, as
//! [`crate::props`] or as [`crate::figures`]. Plain data, no GPU.

pub mod buildings;
mod creatures;
mod dread;
mod hands;
mod lairs;
mod places;
mod sea;
mod ship;

use bytemuck::{Pod, Zeroable};
use glam::{Quat, Vec2, Vec3, Vec4};
use sim::{Loot, Marker, NodeKind, Pickup, SupplyKind};
use worldgen::Heightmap;

use crate::{
    camera::Camera,
    collision,
    cutscene::{Hands, Staging},
    felling::{Chip, Flying},
    figures::{Act, Figures, Look, Model, Who},
    models::Shape,
    props::{self, Placed, Prop},
    session::{Ghost, Session},
};

/// Most blocks in one frame. The buffer on the GPU has room for exactly this many.
pub const CAPACITY: usize = 16384;
/// How much larger what stands in the storm is than the lord of the ruins.
const GIANT: f32 = 10.0;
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
    Moss,
    Snow,
    Thatch,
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

/// Whose arms are seen, and who else is there.
#[derive(Clone, Copy)]
pub enum Actors<'a> {
    Nobody,
    Player,
    Cutscene(&'a Staging),
}

impl<'a> Actors<'a> {
    pub fn new(staging: Option<&'a Staging>, plays: bool) -> Self {
        match staging {
            Some(staging) => Self::Cutscene(staging),
            None if plays => Self::Player,
            None => Self::Nobody,
        }
    }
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
    /// Buildings, pickups and parts of the ship, which cast shadows.
    pub props: Vec<Placed>,
    /// What the hands hold, without a shadow.
    pub prop_marks: Vec<Placed>,
    /// Buildings that are not there yet.
    pub clear_props: Vec<Placed>,
    /// Whether a cutscene needs the worst weather there is.
    pub storm: bool,
    /// The nearest ones.
    pub lamps: Vec<Lamp>,
    /// Creatures near the camera as balls, for shadows in lamp light: middle and radius.
    pub shades: Vec<Vec4>,
    /// Everything that bends. Remembers how it moved.
    pub figures: Figures,
    holding: hands::Holding,
    /// Whether a frame had more than [`CAPACITY`] or [`props::CAPACITY`], so that it is reported once.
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
            kind: Material::Plain as u8 as f32,
        }
    }

    fn prop(&self, prop: Prop) -> Placed {
        Placed::new(prop, self.origin, self.turn)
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
const METAL: Vec3 = v(0.36, 0.39, 0.43);
const RUST: Vec3 = v(0.36, 0.13, 0.05);
const CLOTH: Vec3 = v(0.72, 0.66, 0.52);
const ROPE: Vec3 = v(0.42, 0.29, 0.14);
const BONE: Vec3 = v(0.62, 0.56, 0.42);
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
            Chip::Water => {
                let mut drop = pose
                    .block(Vec3::ZERO, Vec3::splat(0.034 * size), v(0.70, 0.82, 0.88))
                    .shaped(Shape::Ball);
                drop.alpha = 0.55;
                self.clear.push(drop);
                return;
            }
            Chip::Venom => pose
                .block(Vec3::ZERO, Vec3::splat(0.05 * size), VENOM)
                .shaped(Shape::Ball)
                .glowing(0.8),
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
        self.props.clear();
        self.prop_marks.clear();
        self.clear_props.clear();
        self.lamps.clear();
        self.shades.clear();
        self.storm = false;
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
        actors: Actors,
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

        let staging = match actors {
            Actors::Cutscene(staging) => Some(staging),
            Actors::Player | Actors::Nobody => None,
        };
        if let Some(staging) = staging {
            self.staging(staging, camera, time);
        } else if matches!(actors, Actors::Player) && !session.is_flying() {
            self.hands(camera, session, time);
        }
        match sim::plan_at(camera.position) {
            Some(plan) => self.lair(plan, state, time),
            None => {
                match staging.and_then(|staging| staging.afloat) {
                    Some(sailing) => {
                        let helm = match staging.and_then(|staging| staging.hands) {
                            Some(Hands::Helm { turn, .. }) => turn,
                            _ => crate::cutscene::helm(time),
                        };
                        self.ship_at_sea(&sailing, helm, time);
                    }
                    None => self.ship(state, map, time),
                }
                self.entrances(state, map, camera.position, time);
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
                self.animal(animal, at, state, time);
            }
        }
        for spit in &state.spits {
            self.spit(spit);
        }
        for building in &state.buildings {
            let at = buildings::foot(&building.spot, map);
            if near(at) {
                self.building(building, at, state, time);
            }
        }
        for blueprint in &state.blueprints {
            let at = buildings::foot(&blueprint.spot, map);
            if near(at) {
                self.blueprint(blueprint, at, time);
            }
        }
        for (index, node) in state.nodes.iter().enumerate() {
            if node.kind == NodeKind::Wreck && near(node.position) {
                self.wreck(node, index);
            }
        }
        for marker in &state.markers {
            if near(marker.position) {
                self.marker(marker, time);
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

    /// What only a cutscene shows.
    fn staging(&mut self, staging: &Staging, camera: &Camera, time: f32) {
        for (index, thief) in staging.cast.iter().enumerate() {
            let Some(thief) = thief else {
                continue;
            };
            let act = Act::Go { speed: thief.speed };
            let who = Who::Actor(index);
            let look = Look::default();
            (self.figures).show(who, thief.model, thief.at, thief.facing, act, look);
            let Some(loot) = thief.loot else {
                continue;
            };
            // Across the back.
            let back = Pose::new(thief.at, thief.facing).joint(
                v(0.0, thief.height + 0.04 * (time * 7.0).sin(), 0.15),
                Quat::from_euler(glam::EulerRot::YXZ, 1.2, 0.25, 0.1),
            );
            self.props.push(back.prop(Prop::of_part(loot)));
        }
        self.storm = staging.storm;
        if let Some((at, facing, out)) = staging.giant {
            let look = Look {
                scale: GIANT,
                ..Look::default()
            };
            let (who, act) = (Who::Actor(staging.cast.len()), Act::Go { speed: 0.0 });
            (self.figures).show(who, Model::Lord, at, facing, act, look);
            let pose = Pose::new(at, facing);
            for side in [-0.11, 0.11] {
                let eye = (Model::Lord.eyes() + v(side, 0.0, -0.05)) * GIANT;
                let eye = pose.block(eye, Vec3::splat(0.07 * GIANT), v(1.0, 0.62, 0.25));
                self.marks.push(eye.shaped(Shape::Ball).glowing(9.0 * out));
            }
        }
        if let Some((strength, foot)) = staging.lightning {
            let jag = |i: u32| {
                let off = |k| crate::models::chance(foot.x as i32 as u32 ^ k, i) - 0.5;
                foot + v(off(1) * 9.0, i as f32 * 8.0, off(2) * 9.0)
            };
            for i in 0..9 {
                let pose = Pose::new(Vec3::ZERO, Vec2::NEG_Y);
                let bolt = pose.bar(jag(i), jag(i + 1), 0.35, v(0.75, 0.85, 1.0));
                self.marks.push(bolt.glowing(14.0 * strength));
            }
            // Its light comes from above the ship, where a lamp can do something.
            let at = camera.position + (foot - camera.position) * 0.12 + Vec3::Y * 16.0;
            self.lamps.push(Lamp {
                at,
                brightness: 26.0 * strength,
                color: v(0.72, 0.82, 1.0),
                reach: 90.0,
            });
        }
        if let Some(hands) = staging.hands {
            self.perform(camera, hands, time);
        }
    }

    /// Drops what does not fit into the buffers. Pickups come last, so they go first.
    fn fit(&mut self) {
        // The other two never hold more than a few.
        let room = props::CAPACITY - self.prop_marks.len() - self.clear_props.len();
        if self.len() <= CAPACITY && self.props.len() <= room {
            return;
        }
        if !self.overflowed {
            let (blocks, props) = (self.len(), self.props.len());
            log::warn!("{blocks} blocks and {props} props, which is more than can be drawn");
            self.overflowed = true;
        }
        self.props.truncate(room);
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

    /// A stake with a pennant that moves in the wind.
    fn marker(&mut self, marker: &Marker, time: f32) {
        let turn = Vec2::from_angle(marker.number as f32 * 1.7);
        let pose = Pose::new(marker.position, turn);
        self.props.push(Placed {
            // Between 0 and a whole turn, so that it stays precise.
            wind: (time * 3.0 + turn.x * 5.0).rem_euclid(std::f32::consts::TAU),
            ..pose.prop(Prop::Marker)
        });
    }

    fn pickup(&mut self, pickup: &Pickup, time: f32) {
        // A direction of its own that never changes.
        let angle = pickup.id.0 as f32 * 2.4;
        let pose = Pose::new(pickup.position, Vec2::from_angle(angle));
        match pickup.loot {
            Loot::Resource { kind, .. } => self.props.push(Placed {
                seed: (pickup.id.0 as f32 * 0.37).fract(),
                ..pose.prop(Prop::of_resource(kind))
            }),
            Loot::Supply { kind, .. } => match Prop::of_supply(kind) {
                Some(prop) => self.props.push(pose.prop(prop)),
                None => {
                    let pack = if kind == SupplyKind::Water {
                        Model::Barrel
                    } else {
                        Model::Chest
                    };
                    self.figures.rigid(pack, pose.origin, pose.turn, 0.0);
                }
            },
            Loot::Tool(tool, tier) => {
                // Flat on the ground.
                let lying = pose.joint(Vec3::Y * 0.05, Quat::from_rotation_x(-1.5));
                match Model::of_tool(tool, tier) {
                    Some(model) => {
                        self.figures.rigid(model, lying.origin, lying.turn, 0.0);
                        if model == Model::Bow {
                            self.string(&lying, None);
                        }
                    }
                    None => {
                        (self.props).extend(hands::tool_prop(tool).map(|prop| lying.prop(prop)));
                    }
                }
            }
            Loot::ShipPart(part) => {
                // Floats and shines, so that nobody walks past it.
                let turning = pose.joint(
                    Vec3::Y * (1.0 + 0.12 * (time * 1.571).sin()),
                    Quat::from_rotation_y(time * 1.047),
                );
                self.props.push(Placed {
                    glow: 0.35,
                    ..turning.prop(Prop::of_part(part))
                });
                let beam = pose.block(Vec3::Y * 9.0, v(0.035, 16.0, 0.035), GOLD);
                self.marks.push(beam.glowing(1.5));
                self.lamp(pose.origin + Vec3::Y, 0.8, 9.0, GOLD, time);
            }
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
    use sim::config;
    use sim::{BossAttack, BossState, Building, BuildingKind, Condition, GridCell, Spot, ToolKind};
    use std::sync::LazyLock;

    static WORLD: LazyLock<World> = LazyLock::new(|| Generated::new(1).unwrap().world);

    fn shapes(session: &Session) -> Shapes {
        let map = &WORLD.map;
        let mut shapes = Shapes::default();
        let ghost = session.ghost(map);
        shapes.collect(
            session,
            &session.view(map),
            ghost.as_ref(),
            map,
            1.0,
            Actors::Player,
        );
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
            assert!(shapes.props.len() < props::CAPACITY / 2, "{scene:?}");
            let props = shapes.props.iter().chain(&shapes.prop_marks);
            for prop in props.chain(&shapes.clear_props) {
                assert!(prop.at.is_finite() && (prop.turn.length() - 1.0).abs() < 1e-3);
            }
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
                        spot: Spot::of_cell(
                            GridCell {
                                x: middle.x + x,
                                z: middle.z + z,
                            },
                            0,
                        ),
                        hp: 30.0,
                        condition: Condition::Ready,
                    });
                }
            }
        });
        let shapes = shapes(&session);
        assert_eq!(shapes.len(), CAPACITY);
        assert!((3600..props::CAPACITY).contains(&shapes.props.len()));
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
