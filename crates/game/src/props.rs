//! Buildings, things on the ground or in the hands, and parts of the ship: the models from
//! `art/models` as tools/blender/cook.py packs them. Plain data, no GPU.

use std::sync::LazyLock;

use bytemuck::{Pod, Zeroable};
use glam::{Vec3, Vec4};
use sim::{BuildingKind, Condition, ResourceKind, ShipPart, SupplyKind};

/// Most props in one frame. The buffer on the GPU has room for exactly this many.
pub const CAPACITY: usize = 4096;

macro_rules! props {
    ($($name:ident $path:literal,)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Prop {
            $($name),*
        }

        /// The file of every prop, in the order of `PROPS` in tools/blender/art.py.
        const PATHS: [&str; Prop::COUNT] = [$($path),*];

        impl Prop {
            pub const COUNT: usize = [$(stringify!($name)),*].len();
        }
    };
}

props! {
    Fence "buildings/fence",
    SpikeTrap "buildings/spike_trap",
    TorchPost "buildings/torch",
    Campfire "buildings/campfire",
    CampfireSpent "buildings/campfire_spent",
    Bench "buildings/bench",
    Forge "buildings/forge",
    CartographyTable "buildings/cartography_table",
    ThornFence "buildings/thorn_fence",
    Tripwire "buildings/tripwire",
    TripwireSpent "buildings/tripwire_spent",
    SteelTrap "buildings/steel_trap",
    SteelTrapSpent "buildings/steel_trap_spent",
    PitchMoat "buildings/pitch_moat",
    PitchMoatSpent "buildings/pitch_moat_spent",
    NoiseAlarm "buildings/noise_alarm",
    Bait "buildings/bait",
    Tent "buildings/tent",
    Hammock "buildings/hammock",
    Generator "buildings/generator",
    GeneratorSpent "buildings/generator_spent",
    Spotlight "buildings/spotlight",
    Foundation "buildings/foundation",
    Floor "buildings/floor",
    Wall "buildings/wall",
    WindowWall "buildings/window_wall",
    StoneWall "buildings/stone_wall",
    HalfWall "buildings/half_wall",
    Doorway "buildings/doorway",
    Door "buildings/door",
    DoorOpen "buildings/door_open",
    Stairs "buildings/stairs",
    Roof "buildings/roof",
    Gable "buildings/gable",
    Pillar "buildings/pillar",
    Bed "buildings/bed",
    Wood "items/wood",
    Stone "items/stone",
    Fiber "items/fiber",
    Scrap "items/scrap",
    Rope "items/rope",
    Canvas "items/canvas",
    Resin "items/resin",
    Coconut "items/coconut",
    Herb "items/herb",
    Bone "items/bone",
    VenomGland "items/venom_gland",
    PhosphorGland "items/phosphor_gland",
    Plank "items/plank",
    Iron "items/iron",
    Nails "items/nails",
    Pulley "items/pulley",
    IronOre "items/iron_ore",
    Coal "items/coal",
    Meat "items/meat",
    Fish "items/fish",
    Crossbow "items/crossbow",
    Torch "items/torch",
    PhosphorTorch "items/phosphor_torch",
    Marker "items/marker",
    Cup "items/cup",
    Bowl "items/bowl",
    Soup "items/soup",
    Stew "items/stew",
    Roast "items/roast",
    GrilledFish "items/grilled_fish",
    SmokedMeat "items/smoked_meat",
    Bandage "items/bandage",
    Antidote "items/antidote",
    Tonic "items/tonic",
    Rudder "ship_parts/rudder",
    Sail "ship_parts/sail",
    Engine "ship_parts/engine",
    WholeShip "ship_parts/whole_ship",
}

impl Prop {
    /// Only some buildings look different once they are used up.
    pub fn of_building(kind: BuildingKind, condition: Condition) -> Self {
        let either = |ready, spent| match condition {
            Condition::Ready | Condition::Active { .. } | Condition::Open => ready,
            Condition::Spent => spent,
        };
        match kind {
            BuildingKind::Fence => Self::Fence,
            BuildingKind::SpikeTrap => Self::SpikeTrap,
            BuildingKind::Torch => Self::TorchPost,
            BuildingKind::Campfire => either(Self::Campfire, Self::CampfireSpent),
            BuildingKind::Bench => Self::Bench,
            BuildingKind::Forge => Self::Forge,
            BuildingKind::CartographyTable => Self::CartographyTable,
            BuildingKind::ThornFence => Self::ThornFence,
            BuildingKind::Tripwire => either(Self::Tripwire, Self::TripwireSpent),
            BuildingKind::SteelTrap => either(Self::SteelTrap, Self::SteelTrapSpent),
            BuildingKind::PitchMoat => either(Self::PitchMoat, Self::PitchMoatSpent),
            BuildingKind::NoiseAlarm => Self::NoiseAlarm,
            BuildingKind::Bait => Self::Bait,
            BuildingKind::Tent => Self::Tent,
            BuildingKind::Hammock => Self::Hammock,
            BuildingKind::Generator => either(Self::Generator, Self::GeneratorSpent),
            BuildingKind::Spotlight => Self::Spotlight,
            BuildingKind::Foundation => Self::Foundation,
            BuildingKind::Floor => Self::Floor,
            BuildingKind::Wall => Self::Wall,
            BuildingKind::WindowWall => Self::WindowWall,
            BuildingKind::StoneWall => Self::StoneWall,
            BuildingKind::HalfWall => Self::HalfWall,
            BuildingKind::Doorway => Self::Doorway,
            BuildingKind::Door => match condition {
                Condition::Open => Self::DoorOpen,
                Condition::Ready | Condition::Active { .. } | Condition::Spent => Self::Door,
            },
            BuildingKind::Stairs => Self::Stairs,
            BuildingKind::Roof => Self::Roof,
            BuildingKind::Gable => Self::Gable,
            BuildingKind::Pillar => Self::Pillar,
            BuildingKind::Bed => Self::Bed,
        }
    }

    pub fn of_resource(kind: ResourceKind) -> Self {
        match kind {
            ResourceKind::Wood => Self::Wood,
            ResourceKind::Stone => Self::Stone,
            ResourceKind::Fiber => Self::Fiber,
            ResourceKind::Scrap => Self::Scrap,
            ResourceKind::Rope => Self::Rope,
            ResourceKind::Canvas => Self::Canvas,
            ResourceKind::Resin => Self::Resin,
            ResourceKind::Coconut => Self::Coconut,
            ResourceKind::Herb => Self::Herb,
            ResourceKind::Bone => Self::Bone,
            ResourceKind::VenomGland => Self::VenomGland,
            ResourceKind::PhosphorGland => Self::PhosphorGland,
            ResourceKind::Plank => Self::Plank,
            ResourceKind::Iron => Self::Iron,
            ResourceKind::Nails => Self::Nails,
            ResourceKind::Pulley => Self::Pulley,
            ResourceKind::IronOre => Self::IronOre,
            ResourceKind::Coal => Self::Coal,
            ResourceKind::Meat => Self::Meat,
            ResourceKind::Fish => Self::Fish,
        }
    }

    /// What lies on the ground for a supply, unless it is packed in something.
    pub fn of_supply(kind: SupplyKind) -> Option<Self> {
        match kind {
            SupplyKind::Meal => Some(Self::Coconut),
            SupplyKind::Bandage => Some(Self::Bandage),
            SupplyKind::Antidote => Some(Self::Antidote),
            SupplyKind::Tonic => Some(Self::Tonic),
            SupplyKind::Roast => Some(Self::Roast),
            SupplyKind::GrilledFish => Some(Self::GrilledFish),
            SupplyKind::SmokedMeat => Some(Self::SmokedMeat),
            SupplyKind::FishSoup => Some(Self::Soup),
            SupplyKind::Stew => Some(Self::Stew),
            SupplyKind::Marker => Some(Self::Marker),
            SupplyKind::Water
            | SupplyKind::Bolt
            | SupplyKind::VenomBolt
            | SupplyKind::Arrow
            | SupplyKind::Flare => None,
        }
    }

    /// The corners of its model.
    pub fn bounds(self) -> (Vec3, Vec3) {
        BOUNDS[self as usize]
    }

    pub fn of_part(part: ShipPart) -> Self {
        match part {
            ShipPart::Rudder => Self::Rudder,
            ShipPart::Sail => Self::Sail,
            ShipPart::Engine => Self::Engine,
        }
    }
}

/// One prop in the world; also the instance format of shaders/prop.wgsl.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Placed {
    pub at: Vec3,
    /// Light given off by all of it, as a factor on the color.
    pub glow: f32,
    /// A unit quaternion.
    pub turn: Vec4,
    /// A factor on the colors of the model, or the only color of something see-through.
    pub color: Vec3,
    /// Below 1 only for a building that is not there yet.
    pub alpha: f32,
    /// A direction in the model, and how far along it the solid part reaches. What is
    /// see-through is drawn only beyond.
    pub cut: Vec4,
    /// Rust on its metal in addition to that of the model, from 0 to 1.
    pub wear: f32,
    /// Makes the wood and stone of two of the same kind differ. Must not change over time.
    pub seed: f32,
    /// How far a pennant is in its movement, in radians.
    pub wind: f32,
    /// Index of the [`Prop`]; not read by the shader.
    pub prop: u32,
}

impl Placed {
    pub fn new(prop: Prop, at: Vec3, turn: glam::Quat) -> Self {
        Self {
            at,
            glow: 0.0,
            turn: turn.into(),
            color: Vec3::ONE,
            alpha: 1.0,
            cut: Vec4::W,
            wear: 0.0,
            seed: 0.0,
            wind: 0.0,
            prop: prop as u32,
        }
    }

    pub fn kind(&self) -> usize {
        self.prop as usize
    }
}

/// Must match the inputs of shaders/prop.wgsl and `PROP` in tools/blender/cook.py.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    /// Distance along a pennant in metres.
    pub sway: f32,
    pub normal: [i8; 4],
    /// Linear RGB and light given off, as half floats.
    pub color: [u16; 4],
    pub uv: [f32; 2],
    /// Layer of the surface or 255 for none, wear, and a number that differs between pieces.
    pub look: [u8; 4],
}

#[derive(Debug, Clone)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

/// Worked out when the renderer is made, which reads the meshes anyway.
static BOUNDS: LazyLock<[(Vec3, Vec3); Prop::COUNT]> = LazyLock::new(|| {
    let mut bounds = [(Vec3::ZERO, Vec3::ZERO); Prop::COUNT];
    for (bounds, mesh) in bounds.iter_mut().zip(meshes()) {
        let points = mesh.vertices.iter().map(|v| Vec3::from_array(v.position));
        *bounds = points.fold((Vec3::MAX, Vec3::MIN), |(low, high), at| {
            (low.min(at), high.max(at))
        });
    }
    bounds
});

/// The meshes in the order of [`Prop`].
pub fn meshes() -> Vec<Mesh> {
    // The file is part of the program, and a test reads it.
    read(include_bytes!("../assets/props.mesh")).expect("a broken prop file")
}

fn read(bytes: &[u8]) -> Option<Vec<Mesh>> {
    let mut rest = bytes.strip_prefix(b"PROP")?;
    let mut take = |count: usize| {
        let (part, after) = rest.split_at_checked(count)?;
        rest = after;
        Some(part)
    };
    let number = |bytes: &[u8]| bytemuck::pod_read_unaligned::<u32>(bytes) as usize;
    if number(take(4)?) != Prop::COUNT {
        return None;
    }
    let mut meshes = Vec::with_capacity(Prop::COUNT);
    for path in PATHS {
        let name = take(32)?;
        if name.strip_prefix(path.as_bytes())?.iter().any(|b| *b != 0) {
            return None;
        }
        let (vertices, indices) = (number(take(4)?), number(take(4)?));
        meshes.push(Mesh {
            vertices: bytemuck::pod_collect_to_vec(take(vertices * size_of::<Vertex>())?),
            indices: bytemuck::pod_collect_to_vec(take(indices * 4)?),
        });
    }
    rest.is_empty().then_some(meshes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::Texture;

    #[test]
    fn the_file_has_a_sound_mesh_for_every_prop() {
        let meshes = meshes();
        assert_eq!(meshes.len(), Prop::COUNT);
        for (path, mesh) in PATHS.iter().zip(&meshes) {
            let count = mesh.vertices.len();
            assert!(mesh.indices.len() >= 3 && mesh.indices.len().is_multiple_of(3));
            assert!(mesh.indices.iter().all(|i| (*i as usize) < count), "{path}");
            for vertex in &mesh.vertices {
                // Larger ones would reach into the next cells, or be in other units.
                let limit = if *path == "ship_parts/whole_ship" {
                    9.0
                } else {
                    4.0
                };
                let at = Vec3::from_array(vertex.position);
                assert!(
                    at.is_finite() && at.abs().max_element() < limit,
                    "{path}: {at}"
                );
                let [x, y, z, _] = vertex.normal.map(f32::from);
                assert!(
                    (Vec3::new(x, y, z).length() / 127.0 - 1.0).abs() < 0.03,
                    "{path}"
                );
                let layer = vertex.look[0];
                assert!(
                    layer == 255 || layer <= Texture::Thatch as u8,
                    "{path}: {layer}"
                );
                assert!(vertex.uv.iter().all(|x| x.is_finite()), "{path}");
                assert!(vertex.sway == 0.0 || *path == "items/marker", "{path}");
            }
        }
        let pennant = &meshes[Prop::Marker as usize].vertices;
        assert!(pennant.iter().any(|vertex| vertex.sway > 0.5));
    }

    #[test]
    fn a_cut_or_reordered_file_is_not_read() {
        let bytes = include_bytes!("../assets/props.mesh");
        assert!(read(&bytes[..bytes.len() - 1]).is_none());
        let mut other = bytes.to_vec();
        other[8] = b'x';
        assert!(read(&other).is_none());
    }
}
