//! Creatures and hands: the models made in Blender (see tools/blender) and how they move. Plain
//! data, no GPU.

use std::sync::LazyLock;

use bytemuck::{Pod, Zeroable};
use glam::{Quat, Vec2, Vec3};
use sim::{EntityId, ToolKind, ToolTier};

/// Most figures in one frame, and most bones. The buffers on the GPU have room for exactly these.
pub const CAPACITY: usize = 72;
pub const BONES: usize = CAPACITY * 20;
/// How long one movement takes to turn into the next, in seconds.
const FADE: f32 = 0.18;
/// How long the fallen lie before they sink into the ground, and how long that takes.
const LIE: f32 = 2.4;
const SINK: f32 = 1.2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    Crawler,
    Brute,
    Warden,
    Golem,
    Lord,
    RightHand,
    LeftHand,
    WoodenAxe,
    StoneAxe,
    IronAxe,
    WoodenPickaxe,
    StonePickaxe,
    IronPickaxe,
    WoodenSpear,
    StoneSpear,
    IronSpear,
    WoodenHammer,
    StoneHammer,
    IronHammer,
    Deer,
    Boar,
    Shark,
    Turtle,
}

impl Model {
    pub const ALL: [Self; 23] = [
        Self::Crawler,
        Self::Brute,
        Self::Warden,
        Self::Golem,
        Self::Lord,
        Self::RightHand,
        Self::LeftHand,
        Self::WoodenAxe,
        Self::StoneAxe,
        Self::IronAxe,
        Self::WoodenPickaxe,
        Self::StonePickaxe,
        Self::IronPickaxe,
        Self::WoodenSpear,
        Self::StoneSpear,
        Self::IronSpear,
        Self::WoodenHammer,
        Self::StoneHammer,
        Self::IronHammer,
        Self::Deer,
        Self::Boar,
        Self::Shark,
        Self::Turtle,
    ];
    /// The first of the tools, which are ordered by kind and then by tier.
    const TOOLS: usize = Self::WoodenAxe as usize;

    fn is_tool(self) -> bool {
        (Self::TOOLS..=Self::IronHammer as usize).contains(&(self as usize))
    }

    /// Layer of the texture. The order of `ORDER` in tools/blender/build.py.
    pub fn skin(self) -> u32 {
        match self {
            Self::Crawler => 0,
            Self::Brute => 1,
            Self::Warden => 2,
            Self::Golem => 3,
            Self::Lord => 4,
            Self::RightHand | Self::LeftHand => 5,
            Self::WoodenAxe | Self::StoneAxe | Self::IronAxe | Self::WoodenPickaxe => 6,
            Self::StonePickaxe | Self::IronPickaxe | Self::WoodenSpear | Self::StoneSpear => 7,
            Self::IronSpear | Self::WoodenHammer | Self::StoneHammer | Self::IronHammer => 8,
            Self::Deer | Self::Boar | Self::Shark | Self::Turtle => 9,
        }
    }

    fn bytes(self) -> &'static [u8] {
        match self {
            Self::Crawler => include_bytes!("../assets/crawler.model"),
            Self::Brute => include_bytes!("../assets/brute.model"),
            Self::Warden => include_bytes!("../assets/warden.model"),
            Self::Golem => include_bytes!("../assets/golem.model"),
            Self::Lord => include_bytes!("../assets/lord.model"),
            Self::RightHand | Self::LeftHand => include_bytes!("../assets/hand.model"),
            Self::WoodenAxe => include_bytes!("../assets/wooden_axe.model"),
            Self::StoneAxe => include_bytes!("../assets/stone_axe.model"),
            Self::IronAxe => include_bytes!("../assets/iron_axe.model"),
            Self::WoodenPickaxe => include_bytes!("../assets/wooden_pickaxe.model"),
            Self::StonePickaxe => include_bytes!("../assets/stone_pickaxe.model"),
            Self::IronPickaxe => include_bytes!("../assets/iron_pickaxe.model"),
            Self::WoodenSpear => include_bytes!("../assets/wooden_spear.model"),
            Self::StoneSpear => include_bytes!("../assets/stone_spear.model"),
            Self::IronSpear => include_bytes!("../assets/iron_spear.model"),
            Self::WoodenHammer => include_bytes!("../assets/wooden_hammer.model"),
            Self::StoneHammer => include_bytes!("../assets/stone_hammer.model"),
            Self::IronHammer => include_bytes!("../assets/iron_hammer.model"),
            Self::Deer => include_bytes!("../assets/deer.model"),
            Self::Boar => include_bytes!("../assets/boar.model"),
            Self::Shark => include_bytes!("../assets/shark.model"),
            Self::Turtle => include_bytes!("../assets/turtle.model"),
        }
    }

    /// What this tool looks like, unless it is made of blocks.
    pub fn of_tool(tool: ToolKind, tier: ToolTier) -> Option<Self> {
        let kind = match tool {
            ToolKind::Axe => 0,
            ToolKind::Pickaxe => 1,
            ToolKind::Spear => 2,
            ToolKind::Hammer => 3,
            ToolKind::Crossbow | ToolKind::Torch | ToolKind::PhosphorTorch => return None,
        };
        let tier = match tier {
            ToolTier::Wood => 0,
            ToolTier::Stone => 1,
            ToolTier::Metal => 2,
        };
        Some(Self::ALL[Self::TOOLS + kind * 3 + tier])
    }

    /// Faster than this it runs, in metres per second.
    fn trot(self) -> f32 {
        match self {
            Self::Crawler => 2.2,
            Self::Brute => 1.9,
            Self::Warden | Self::Golem | Self::Lord => 3.0,
            Self::Deer | Self::Boar => 2.4,
            Self::Shark => 3.0,
            Self::Turtle => 1.6,
            Self::RightHand
            | Self::LeftHand
            | Self::WoodenAxe
            | Self::StoneAxe
            | Self::IronAxe
            | Self::WoodenPickaxe
            | Self::StonePickaxe
            | Self::IronPickaxe
            | Self::WoodenSpear
            | Self::StoneSpear
            | Self::IronSpear
            | Self::WoodenHammer
            | Self::StoneHammer
            | Self::IronHammer => f32::INFINITY,
        }
    }

    /// Between the eyes, at rest. Only of those whose eyes shine.
    pub fn eyes(self) -> Vec3 {
        match self {
            Self::Crawler => Vec3::new(0.0, 1.185, -0.56),
            Self::Brute => Vec3::new(0.0, 1.776, -0.60),
            Self::Warden => Vec3::new(0.0, 2.75, -0.55),
            Self::Golem => Vec3::new(0.0, 2.70, -0.58),
            Self::Lord => Vec3::new(0.0, 2.757, -0.57),
            Self::RightHand
            | Self::LeftHand
            | Self::WoodenAxe
            | Self::StoneAxe
            | Self::IronAxe
            | Self::WoodenPickaxe
            | Self::StonePickaxe
            | Self::IronPickaxe
            | Self::WoodenSpear
            | Self::StoneSpear
            | Self::IronSpear
            | Self::WoodenHammer
            | Self::StoneHammer
            | Self::IronHammer
            | Self::Deer
            | Self::Boar
            | Self::Shark
            | Self::Turtle => Vec3::ZERO,
        }
    }
}

/// In the order of the files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clip {
    Idle,
    Search,
    Walk,
    Run,
    /// Winds up in the first half and hits right after the middle, like the slam.
    Swipe,
    /// Crouches for a charge.
    Charge,
    Slam,
    Stagger,
    Struggle,
    Die,
}

impl Clip {
    pub const NAMES: [&'static str; 10] = [
        "idle", "search", "walk", "run", "swipe", "charge", "slam", "stagger", "struggle", "die",
    ];
}

/// Bone of the head, in the order of tools/blender/motion.py.
const HEAD: usize = 4;

/// Must match the inputs of shaders/figure.wgsl.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [i8; 4],
    /// The last one says on which side the other direction of the texture is.
    pub tangent: [i8; 4],
    pub uv: [u16; 2],
    pub joints: [u8; 4],
    pub weights: [u8; 4],
}

#[derive(Debug, Clone, Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u16>,
}

/// Where a bone is: `turn * (point - head at rest) + at`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Key {
    turn: Quat,
    at: Vec3,
}

#[derive(Debug)]
struct Movement {
    /// The last frame of a loop is the first one again.
    frames: usize,
    seconds: f32,
    loops: bool,
    /// Metres that one round covers, or 0.
    stride: f32,
    /// All bones of the first frame, then of the second one.
    keys: Vec<Key>,
}

#[derive(Debug)]
pub struct Figurine {
    pub near: Mesh,
    /// With fewer triangles.
    pub far: Mesh,
    /// Joints at rest. Empty if it does not bend.
    heads: Vec<Vec3>,
    movements: Vec<Movement>,
}

/// All models, in the order of [`Model::ALL`]. Read once, at load time.
pub static FIGURINES: LazyLock<Vec<Figurine>> = LazyLock::new(|| {
    Model::ALL
        .iter()
        .map(|model| {
            // The files are part of the program, and a test reads them all.
            let mut figurine = read(model.bytes()).expect("a broken model file");
            if *model == Model::LeftHand {
                mirror(&mut figurine.near);
                mirror(&mut figurine.far);
            }
            figurine
        })
        .collect()
});

fn figurine(model: Model) -> &'static Figurine {
    &FIGURINES[model as usize]
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn bytes(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }

    fn one<T: Pod>(&mut self) -> Option<T> {
        Some(bytemuck::pod_read_unaligned(self.bytes(size_of::<T>())?))
    }

    fn many<T: Pod>(&mut self, count: usize) -> Option<Vec<T>> {
        let bytes = self.bytes(count * size_of::<T>())?;
        let items = bytes.chunks_exact(size_of::<T>());
        Some(items.map(bytemuck::pod_read_unaligned).collect())
    }
}

/// Written by `write_model` in tools/blender/build.py.
fn read(bytes: &[u8]) -> Option<Figurine> {
    let mut reader = Reader(bytes);
    if reader.bytes(4)? != b"MODL" {
        return None;
    }
    let [meshes, bones, clips] = reader.one::<[u32; 3]>()?.map(|n| n as usize);
    let mut read_mesh = || {
        let [vertices, indices] = reader.one::<[u32; 2]>()?.map(|n| n as usize);
        let mesh = Mesh {
            vertices: reader.many(vertices)?,
            indices: reader.many(indices)?,
        };
        // Aligned to four bytes.
        reader.bytes(indices % 2 * 2)?;
        Some(mesh)
    };
    let near = read_mesh()?;
    let far = if meshes > 1 {
        read_mesh()?
    } else {
        near.clone()
    };
    let heads: Vec<Vec3> = reader.many(bones)?;
    let movements = (0..clips)
        .map(|clip| {
            let name = reader.bytes(12)?;
            let expected = Clip::NAMES.get(clip)?.as_bytes();
            if name.strip_prefix(expected)?.iter().any(|b| *b != 0) {
                return None;
            }
            let frames = reader.one::<u32>()? as usize;
            let seconds = reader.one::<f32>()?;
            let loops = reader.one::<u32>()? != 0;
            let stride = reader.one::<f32>()?;
            let keys = (reader.many::<[f32; 7]>(frames * bones)?.into_iter())
                .map(|[x, y, z, w, a, b, c]| Key {
                    turn: Quat::from_xyzw(x, y, z, w).normalize(),
                    at: Vec3::new(a, b, c),
                })
                .collect();
            (frames >= 2).then_some(Movement {
                frames,
                seconds,
                loops,
                stride,
                keys,
            })
        })
        .collect::<Option<_>>()?;
    Some(Figurine {
        near,
        far,
        heads,
        movements,
    })
}

/// A right hand becomes a left one.
fn mirror(mesh: &mut Mesh) {
    for vertex in &mut mesh.vertices {
        vertex.position[0] = -vertex.position[0];
        vertex.normal[0] = -vertex.normal[0];
        vertex.tangent[0] = -vertex.tangent[0];
        vertex.tangent[3] = -vertex.tangent[3];
    }
    for corners in mesh.indices.as_chunks_mut::<3>().0 {
        corners.swap(0, 1);
    }
}

impl Movement {
    fn sample(&self, phase: f32, bone: usize, bones: usize) -> Key {
        let phase = if self.loops {
            phase.rem_euclid(1.0)
        } else {
            phase.clamp(0.0, 1.0)
        };
        let frame = phase * (self.frames - 1) as f32;
        let before = (frame as usize).min(self.frames - 2);
        let [a, b] = [before, before + 1].map(|frame| self.keys[frame * bones + bone]);
        a.mix(b, frame - before as f32)
    }
}

impl Key {
    fn mix(self, other: Self, share: f32) -> Self {
        Self {
            turn: self.turn.lerp(other.turn, share),
            at: self.at.lerp(other.at, share),
        }
    }
}

/// Moves points at rest into the world: `turn * (scale * point) + shift`. Must match `Bone` in the
/// shaders.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Bone {
    turn: Quat4,
    shift: Vec3,
    scale: f32,
}

type Quat4 = [f32; 4];

impl Bone {
    pub fn place(&self, point: Vec3) -> Vec3 {
        Quat::from_array(self.turn) * (point * self.scale) + self.shift
    }
}

/// One instance; must match the inputs of shaders/figure.wgsl.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Instance {
    first_bone: u32,
    skin: u32,
    /// Share of the pixels that is left out.
    pub fade: f32,
    /// How worn it is, from 0 to 1.
    wear: f32,
    /// Light that it gives off all over, as a factor on its own color.
    pub glow: Vec3,
    /// 1 where the smooth parts of the texture are bare metal.
    metal: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct Figure {
    pub model: Model,
    pub instance: Instance,
    pub at: Vec3,
    /// Everything is within this distance.
    pub reach: f32,
    pub casts: bool,
}

/// Who a figure is, so that it moves on from one frame to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    Enemy(EntityId),
    /// Its place in `GameState::bosses`.
    Boss(usize),
    Phantom,
    Animal(EntityId),
}

/// What a creature does right now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Act {
    /// Stands, walks or runs, as fast as its place changes. The first frame has to be told.
    Go { speed: f32 },
    /// The same, but looks around when it stands.
    Look { speed: f32 },
    /// At this point of a movement, from 0 to 1.
    At(Clip, f32),
    /// Over and over, or once to the end.
    Play(Clip),
}

/// How it looks apart from its movement.
#[derive(Debug, Clone, Copy)]
pub struct Look {
    pub scale: f32,
    pub glow: Vec3,
    pub fade: f32,
    pub wear: f32,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            scale: 1.0,
            glow: Vec3::ZERO,
            fade: 0.0,
            wear: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Track {
    who: Who,
    model: Model,
    clip: Clip,
    phase: f32,
    /// What it did before, and how far it has turned into the present movement.
    before: (Clip, f32),
    blend: f32,
    at: Vec3,
    yaw: f32,
    speed: f32,
    scale: f32,
    seen: bool,
}

/// Somebody who is gone from the game and still falls.
#[derive(Debug, Clone, Copy)]
struct Fallen {
    track: Track,
    age: f32,
}

/// The figures of one frame, and what has to be known about the last one. Reuses its memory.
#[derive(Default)]
pub struct Figures {
    pub list: Vec<Figure>,
    pub bones: Vec<Bone>,
    tracks: Vec<Track>,
    fallen: Vec<Fallen>,
    seconds: f64,
    /// Since the last frame.
    step: f32,
}

impl Figures {
    pub fn begin(&mut self, seconds: f64) {
        self.list.clear();
        self.bones.clear();
        let step = seconds - self.seconds;
        self.seconds = seconds;
        if !(0.0..2.0).contains(&step) {
            // Another game.
            self.tracks.clear();
            self.fallen.clear();
        }
        self.step = step.clamp(0.0, 0.1) as f32;
        for track in &mut self.tracks {
            track.seen = false;
        }
    }

    /// Adds a creature. Returns the bone of its head, unless there is no room for more.
    pub fn show(
        &mut self,
        who: Who,
        model: Model,
        at: Vec3,
        facing: Vec2,
        act: Act,
        look: Look,
    ) -> Option<Bone> {
        let step = self.step;
        let yaw = (-facing.x).atan2(-facing.y);
        let index = self.tracks.iter().position(|track| track.who == who);
        let index = index.unwrap_or_else(|| {
            let speed = match act {
                Act::Go { speed } | Act::Look { speed } => speed,
                Act::At(..) | Act::Play(_) => 0.0,
            };
            let (clip, phase) = match act {
                Act::At(clip, phase) => (clip, phase),
                Act::Play(clip) => (clip, if clip == Clip::Die { 1.0 } else { 0.0 }),
                Act::Go { .. } | Act::Look { .. } => (gait(model, speed, Clip::Idle), 0.12),
            };
            self.tracks.push(Track {
                who,
                model,
                clip,
                phase,
                before: (clip, phase),
                blend: 1.0,
                at,
                yaw,
                speed,
                scale: look.scale,
                seen: true,
            });
            self.tracks.len() - 1
        });
        let track = &mut self.tracks[index];
        let moved = (at - track.at).with_y(0.0).length();
        // Nobody walks this far in a frame.
        let moved = if moved > 4.0 { 0.0 } else { moved };
        if step > 0.0 {
            track.speed += (moved / step - track.speed) * (1.0 - (-10.0 * step).exp());
        }
        track.at = at;
        track.scale = look.scale;
        track.seen = true;
        let turn = yaw - track.yaw;
        track.yaw += turn.sin().atan2(turn.cos()) * (1.0 - (-9.0 * step).exp());

        let wanted = match act {
            Act::Go { .. } => gait(model, track.speed, Clip::Idle),
            Act::Look { .. } => gait(model, track.speed, Clip::Search),
            Act::At(clip, _) | Act::Play(clip) => clip,
        };
        track.become_clip(wanted);
        let movement = &figurine(model).movements[wanted as usize];
        track.phase = match act {
            Act::At(_, phase) => phase,
            // The feet stay where they are on the ground.
            Act::Go { .. } | Act::Look { .. } if movement.stride > 0.0 => {
                track.phase + moved / (movement.stride * look.scale)
            }
            Act::Go { .. } | Act::Look { .. } | Act::Play(_) => {
                track.phase + step / movement.seconds
            }
        };
        if movement.loops {
            track.phase = track.phase.rem_euclid(1.0);
        }
        track.blend = (track.blend + step / FADE).min(1.0);
        let track = *track;
        self.pose(&track, look, 0.0)
    }

    /// Something stiff, like a hand.
    pub fn rigid(&mut self, model: Model, at: Vec3, turn: Quat, wear: f32) {
        if self.list.len() >= CAPACITY || self.bones.len() >= BONES {
            return;
        }
        let bone = Bone {
            turn: turn.to_array(),
            shift: at,
            scale: 1.0,
        };
        let look = Look {
            wear,
            ..Look::default()
        };
        self.add(model, at, 1.1, false, look);
        self.bones.push(bone);
    }

    /// Lets everybody fall who was there in the last frame, near `camera`, and is gone now.
    pub fn end(&mut self, camera: Vec3) {
        for i in (0..self.tracks.len()).rev() {
            if self.tracks[i].seen {
                continue;
            }
            let mut track = self.tracks.swap_remove(i);
            let falls = matches!(track.who, Who::Enemy(_) | Who::Animal(_))
                && track.at.distance(camera) < 90.0;
            if falls && self.fallen.len() < CAPACITY / 3 {
                track.become_clip(Clip::Die);
                self.fallen.push(Fallen { track, age: 0.0 });
            }
        }
        let step = self.step;
        for fallen in &mut self.fallen {
            fallen.age += step;
            let track = &mut fallen.track;
            let seconds = figurine(track.model).movements[Clip::Die as usize].seconds;
            track.phase = (track.phase + step / seconds).min(1.0);
            track.blend = (track.blend + step / FADE).min(1.0);
        }
        self.fallen.retain(|fallen| fallen.age < LIE + SINK);
        for i in 0..self.fallen.len() {
            let Fallen { track, age } = self.fallen[i];
            let sunk = ((age - LIE) / SINK).max(0.0);
            let look = Look {
                scale: track.scale,
                fade: sunk * 0.8,
                ..Look::default()
            };
            self.pose(&track, look, sunk * 0.4);
        }
    }

    fn add(&mut self, model: Model, at: Vec3, reach: f32, casts: bool, look: Look) {
        self.list.push(Figure {
            model,
            instance: Instance {
                first_bone: self.bones.len() as u32,
                skin: model.skin(),
                fade: look.fade,
                wear: look.wear,
                glow: look.glow,
                metal: f32::from(model.is_tool()),
            },
            at,
            reach,
            casts,
        });
    }

    fn pose(&mut self, track: &Track, look: Look, sunk: f32) -> Option<Bone> {
        let figurine = figurine(track.model);
        let count = figurine.heads.len();
        if self.list.len() >= CAPACITY || self.bones.len() + count > BONES {
            return None;
        }
        let first = self.bones.len();
        let around = Quat::from_rotation_y(track.yaw);
        let origin = track.at - Vec3::Y * sunk;
        let middle = track.at + Vec3::Y * 1.3 * look.scale;
        self.add(track.model, middle, 3.0 * look.scale, true, look);
        let now = &figurine.movements[track.clip as usize];
        let before = &figurine.movements[track.before.0 as usize];
        let share = track.blend * track.blend * (3.0 - 2.0 * track.blend);
        for (bone, head) in figurine.heads.iter().enumerate() {
            let mut key = now.sample(track.phase, bone, count);
            if share < 1.0 {
                key = before.sample(track.before.1, bone, count).mix(key, share);
            }
            let turn = key.turn.normalize();
            self.bones.push(Bone {
                turn: (around * turn).to_array(),
                shift: origin + around * ((key.at - turn * *head) * look.scale),
                scale: look.scale,
            });
        }
        Some(self.bones[first + HEAD])
    }
}

impl Track {
    /// Starts another movement, unless it is the present one.
    fn become_clip(&mut self, clip: Clip) {
        if clip == self.clip {
            return;
        }
        // In the middle of a change it goes on from whichever is seen more.
        if self.blend > 0.5 {
            self.before = (self.clip, self.phase);
        }
        self.blend = 0.0;
        // From walking to running with the same foot in front.
        let steps = |clip| matches!(clip, Clip::Walk | Clip::Run);
        if !(steps(clip) && steps(self.clip)) {
            self.phase = 0.0;
        }
        self.clip = clip;
    }
}

fn gait(model: Model, speed: f32, standing: Clip) -> Clip {
    if speed < 0.25 {
        standing
    } else if speed < model.trot() {
        Clip::Walk
    } else {
        Clip::Run
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CREATURES: [Model; 9] = [
        Model::Crawler,
        Model::Brute,
        Model::Warden,
        Model::Golem,
        Model::Lord,
        Model::Deer,
        Model::Boar,
        Model::Shark,
        Model::Turtle,
    ];

    #[test]
    fn every_model_is_sound() {
        assert_eq!(size_of::<Vertex>(), 32);
        assert_eq!(size_of::<Bone>(), 32);
        assert_eq!(size_of::<Instance>(), 32);
        for model in Model::ALL {
            let figurine = figurine(model);
            // Thin boards fold over here and there in the coarse mesh, which is only seen from afar.
            for (mesh, share) in [(&figurine.near, 0.99), (&figurine.far, 0.95)] {
                assert!(mesh.indices.len().is_multiple_of(3) && !mesh.indices.is_empty());
                let last = usize::from(*mesh.indices.iter().max().unwrap());
                assert!(last < mesh.vertices.len(), "{model:?}");
                for vertex in &mesh.vertices {
                    let sum: u32 = vertex.weights.iter().map(|w| u32::from(*w)).sum();
                    assert_eq!(sum, 255, "{model:?}");
                    let bones = figurine.heads.len().max(1);
                    assert!(vertex.joints.iter().all(|j| usize::from(*j) < bones));
                }
                // Triangles are seen from where their normals point.
                let (mut agree, mut all) = (0.0, 0.0);
                for corners in mesh.indices.as_chunks::<3>().0 {
                    let [a, b, c] = corners.map(|i| mesh.vertices[usize::from(i)]);
                    let [p, q, r] = [a, b, c].map(|v| Vec3::from(v.position));
                    let normal: Vec3 = [a, b, c]
                        .map(|v| Vec3::from([0, 1, 2].map(|i| f32::from(v.normal[i]))))
                        .into_iter()
                        .sum();
                    let out = (q - p).cross(r - p);
                    all += out.length();
                    if out.dot(normal) >= 0.0 {
                        agree += out.length();
                    }
                }
                assert!(agree > share * all, "{model:?}: {}", agree / all);
            }
        }
        for model in CREATURES {
            let figurine = figurine(model);
            assert_eq!(figurine.movements.len(), Clip::NAMES.len());
            assert!(figurine.far.indices.len() * 3 < figurine.near.indices.len());
            assert!(figurine.heads.len() * CAPACITY <= BONES);
        }
    }

    #[test]
    fn loops_close_and_the_feet_keep_up_with_the_ground() {
        for model in CREATURES {
            let figurine = figurine(model);
            let bones = figurine.heads.len();
            for (movement, name) in figurine.movements.iter().zip(Clip::NAMES) {
                for bone in 0..bones {
                    let last = (movement.frames - 1) * bones + bone;
                    let (first, last) = (movement.keys[bone], movement.keys[last]);
                    if movement.loops {
                        assert!(first.at.distance(last.at) < 1e-3, "{model:?} {name}");
                        assert!(first.turn.dot(last.turn).abs() > 0.9999, "{model:?} {name}");
                    }
                }
                let gaits = ["walk", "run"].contains(&name);
                assert_eq!(movement.stride > 0.0, gaits);
            }
        }
    }

    #[test]
    fn who_walks_goes_through_the_steps_and_who_is_gone_falls() {
        let mut figures = Figures::default();
        let who = Who::Enemy(EntityId(1));
        let mut at = Vec3::ZERO;
        let mut frame = |figures: &mut Figures, i: u32, there: bool| {
            figures.begin(1.0 + f64::from(i) / 60.0);
            if there {
                at.x += 4.0 / 60.0;
                let act = Act::Go { speed: 0.0 };
                let head = figures.show(who, Model::Crawler, at, Vec2::X, act, Look::default());
                assert!(head.is_some());
            }
            figures.end(Vec3::ZERO);
        };
        for i in 0..120 {
            frame(&mut figures, i, true);
        }
        assert_eq!(figures.tracks[0].clip, Clip::Run);
        let facing = Quat::from_rotation_y(figures.tracks[0].yaw) * Vec3::NEG_Z;
        assert!(facing.distance(Vec3::X) < 0.01, "{facing}");
        for i in 120..180 {
            frame(&mut figures, i, false);
        }
        assert_eq!((figures.tracks.len(), figures.fallen.len()), (0, 1));
        assert_eq!((figures.list.len(), figures.bones.len()), (1, 20));
        for i in 180..500 {
            frame(&mut figures, i, false);
        }
        assert!(figures.list.is_empty());
    }

    #[test]
    fn a_crowd_does_not_overflow_the_buffers() {
        let mut figures = Figures::default();
        figures.begin(1.0);
        for i in 0..200 {
            let act = Act::Play(Clip::Struggle);
            let who = Who::Enemy(EntityId(i));
            figures.show(who, Model::Brute, Vec3::ZERO, Vec2::X, act, Look::default());
        }
        figures.rigid(Model::LeftHand, Vec3::ZERO, Quat::IDENTITY, 0.0);
        assert_eq!(figures.list.len(), CAPACITY);
        assert!(figures.bones.len() <= BONES);
    }
}
