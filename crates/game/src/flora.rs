//! Trees, rocks and bushes: the meshes made in Blender (see tools/blender/flora.py), and a few
//! small ones made from formulas. Plain data, no GPU.

use bytemuck::{Pod, Zeroable};
use glam::Vec3Swizzles;
use sim::{Node, NodeKind};

use crate::{
    meadow::Sprout,
    models::{self, Small},
};

/// Near, middle and far.
pub const DETAILS: usize = 3;
/// Height at which trees are cut, in the units of their mesh. Must match shaders/plant_form.wgsl
/// and tools/blender/flora.py.
pub const CUT: f32 = 0.8;
/// Radius that a rock has to lose before it looks broken, as a share of its health.
const BROKEN: f32 = 0.55;
/// Palms, and the boulders that go with them, stand below this height. Above begins the forest.
pub const SHORE: f32 = 6.5;

/// Everything that grows, and the rocks. Each has a mesh per level of detail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plant {
    Palm,
    LeaningPalm,
    /// The forest was made of the next two before the spruces. Nothing draws them now, but they
    /// are still in the file and in art/.
    #[allow(dead_code)]
    Tree,
    #[allow(dead_code)]
    TallTree,
    /// What is left of the four above, in the same order.
    PalmStump,
    LeaningStump,
    TreeStump,
    TallStump,
    Boulder,
    Crag,
    IronVein,
    CoalSeam,
    /// The four above after half of the work.
    BrokenBoulder,
    BrokenCrag,
    BrokenIronVein,
    BrokenCoalSeam,
    Rubble,
    /// From here on by tools/blender/forest.py, in metres.
    Spruce,
    OldSpruce,
    /// A dead trunk that has lost its top.
    Snag,
    SpruceStump,
    OldSpruceStump,
    SnagStump,
    MossyBoulder,
    TallRock,
    BrokenMossyBoulder,
    BrokenTallRock,
    /// Wider than what blocks the way, so it only lies where nobody can walk.
    Outcrop,
    Fern,
    BroadLeaf,
    Bush,
    Grass,
    Reed,
    Flowers,
    Hibiscus,
    /// Single blades, which the ground gives their color.
    Turf,
    Sapling,
    DryGrass,
    Lupine,
    Log,
    MossyStones,
    // Up to here in the order of the file.
    Creeper,
    Pebbles,
    /// These grow on the sea floor.
    Staghorn,
    BrainCoral,
    FanCoral,
    Sponge,
    Kelp,
    Seagrass,
}

impl Plant {
    #[cfg(test)]
    pub const ALL: [Self; 49] = [
        Self::Palm,
        Self::LeaningPalm,
        Self::Tree,
        Self::TallTree,
        Self::PalmStump,
        Self::LeaningStump,
        Self::TreeStump,
        Self::TallStump,
        Self::Boulder,
        Self::Crag,
        Self::IronVein,
        Self::CoalSeam,
        Self::BrokenBoulder,
        Self::BrokenCrag,
        Self::BrokenIronVein,
        Self::BrokenCoalSeam,
        Self::Rubble,
        Self::Spruce,
        Self::OldSpruce,
        Self::Snag,
        Self::SpruceStump,
        Self::OldSpruceStump,
        Self::SnagStump,
        Self::MossyBoulder,
        Self::TallRock,
        Self::BrokenMossyBoulder,
        Self::BrokenTallRock,
        Self::Outcrop,
        Self::Fern,
        Self::BroadLeaf,
        Self::Bush,
        Self::Grass,
        Self::Reed,
        Self::Flowers,
        Self::Hibiscus,
        Self::Turf,
        Self::Sapling,
        Self::DryGrass,
        Self::Lupine,
        Self::Log,
        Self::MossyStones,
        Self::Creeper,
        Self::Pebbles,
        Self::Staghorn,
        Self::BrainCoral,
        Self::FanCoral,
        Self::Sponge,
        Self::Kelp,
        Self::Seagrass,
    ];
    /// Those that a node is drawn with come first.
    pub const OF_NODES: usize = Self::Fern as usize;

    /// How far up the crown of a tree begins, in the units of its mesh.
    pub fn height(self) -> f32 {
        match self {
            Self::Palm => 7.0,
            Self::LeaningPalm => 6.4,
            Self::TallTree => 7.6,
            Self::Tree => 5.2,
            Self::Spruce => 17.0,
            Self::OldSpruce => 14.0,
            Self::Snag => 6.0,
            Self::PalmStump
            | Self::LeaningStump
            | Self::TreeStump
            | Self::TallStump
            | Self::SpruceStump
            | Self::OldSpruceStump
            | Self::SnagStump => CUT,
            Self::Boulder
            | Self::Crag
            | Self::IronVein
            | Self::CoalSeam
            | Self::BrokenBoulder
            | Self::BrokenCrag
            | Self::BrokenIronVein
            | Self::BrokenCoalSeam
            | Self::Rubble
            | Self::MossyBoulder
            | Self::TallRock
            | Self::BrokenMossyBoulder
            | Self::BrokenTallRock
            | Self::Outcrop
            | Self::Fern
            | Self::BroadLeaf
            | Self::Bush
            | Self::Grass
            | Self::Reed
            | Self::Flowers
            | Self::Hibiscus
            | Self::Turf
            | Self::Sapling
            | Self::DryGrass
            | Self::Lupine
            | Self::Log
            | Self::MossyStones
            | Self::Creeper
            | Self::Pebbles
            | Self::Staghorn
            | Self::BrainCoral
            | Self::FanCoral
            | Self::Sponge
            | Self::Kelp
            | Self::Seagrass => 1.0,
        }
    }

    /// How far the top of a bent trunk is beside its foot, along the +X of the mesh.
    pub fn bend(self) -> f32 {
        match self {
            Self::Palm => 0.8,
            Self::LeaningPalm => 2.4,
            Self::TallTree
            | Self::Tree
            | Self::Spruce
            | Self::OldSpruce
            | Self::Snag
            | Self::SpruceStump
            | Self::OldSpruceStump
            | Self::SnagStump
            | Self::PalmStump
            | Self::LeaningStump
            | Self::TreeStump
            | Self::TallStump
            | Self::Boulder
            | Self::Crag
            | Self::IronVein
            | Self::CoalSeam
            | Self::BrokenBoulder
            | Self::BrokenCrag
            | Self::BrokenIronVein
            | Self::BrokenCoalSeam
            | Self::Rubble
            | Self::MossyBoulder
            | Self::TallRock
            | Self::BrokenMossyBoulder
            | Self::BrokenTallRock
            | Self::Outcrop
            | Self::Fern
            | Self::BroadLeaf
            | Self::Bush
            | Self::Grass
            | Self::Reed
            | Self::Flowers
            | Self::Hibiscus
            | Self::Turf
            | Self::Sapling
            | Self::DryGrass
            | Self::Lupine
            | Self::Log
            | Self::MossyStones
            | Self::Creeper
            | Self::Pebbles
            | Self::Staghorn
            | Self::BrainCoral
            | Self::FanCoral
            | Self::Sponge
            | Self::Kelp
            | Self::Seagrass => 0.0,
        }
    }

    const IN_FILE: usize = Self::Creeper as usize;
}

/// Must match the inputs of shaders/plant.wgsl and shaders/plant_shadow.wgsl.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    /// How far the wind moves it, in metres.
    pub sway: f32,
    /// How much light shines through it in the last one.
    pub normal: [i8; 4],
    /// Linear RGB, and how much it shines. One half is neutral on a picture of leaves.
    pub color: [u8; 4],
    /// Place in the picture and its layer, or a surface below 0. Then the first number is the
    /// radius of a trunk that can be cut.
    pub look: [f32; 3],
}

#[derive(Debug, Clone, Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

/// All meshes by plant and level of detail.
pub fn meshes() -> impl Iterator<Item = Mesh> {
    // The file is part of the program, and a test reads it.
    let file = read(include_bytes!("../assets/flora.mesh")).expect("a broken plant file");
    let small = Small::ALL.into_iter().flat_map(|kind| {
        (0..DETAILS).map(move |detail| {
            let mesh = kind.mesh(detail);
            let vertices = mesh.vertices.iter().map(|vertex| {
                let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
                let part = |x: f32| (x * 127.0).round() as i8;
                let [x, y, z] = vertex.normal.to_array().map(part);
                let [r, g, b] = vertex.color.to_array().map(byte);
                Vertex {
                    position: vertex.position.to_array(),
                    sway: vertex.sway,
                    normal: [x, y, z, part(vertex.leaf)],
                    color: [r, g, b, 0],
                    look: [0.0, 0.0, kind.surface()],
                }
            });
            Mesh {
                vertices: vertices.collect(),
                indices: mesh.indices,
            }
        })
    });
    file.into_iter().chain(small)
}

fn read(bytes: &[u8]) -> Option<Vec<Mesh>> {
    let mut rest = bytes.strip_prefix(b"FLOR")?;
    let mut take = |count: usize| {
        let (part, others) = rest.split_at_checked(count)?;
        rest = others;
        Some(part)
    };
    let number = |bytes: &[u8]| bytemuck::pod_read_unaligned::<u32>(bytes) as usize;
    let count = number(take(4)?);
    let mut meshes = Vec::with_capacity(count);
    for _ in 0..count {
        let (vertices, indices) = (number(take(4)?), number(take(4)?));
        meshes.push(Mesh {
            vertices: bytemuck::pod_collect_to_vec(take(vertices * size_of::<Vertex>())?),
            indices: bytemuck::pod_collect_to_vec(take(indices * 4)?),
        });
    }
    (rest.is_empty() && count == Plant::IN_FILE * DETAILS).then_some(meshes)
}

/// How a node is drawn while it stands, unless [`crate::shapes`] does that.
pub fn standing(node: &Node) -> Option<(Plant, Sprout)> {
    let turn = models::turn_at(node.position.xz());
    let wild = turn / std::f32::consts::TAU;
    let broken = node.hp < BROKEN * node.kind.max_hp();
    let on_shore = node.position.y < SHORE;
    let either = |whole, half| if broken { half } else { whole };
    let (plant, scale) = match node.kind {
        // The rules let palms grow inland too, where they would look out of place.
        NodeKind::Palm if !on_shore => (Plant::Snag, 0.75 + 0.45 * wild),
        NodeKind::Palm if wild < 0.45 => (Plant::LeaningPalm, 0.9 + 0.5 * wild),
        NodeKind::Palm => (Plant::Palm, 0.65 + 0.55 * wild),
        NodeKind::Tree if wild < 0.58 => (Plant::Spruce, 0.74 + 0.72 * wild),
        NodeKind::Tree => (Plant::OldSpruce, 0.36 + 0.78 * wild),
        NodeKind::Rock if on_shore && wild < 0.5 => {
            (either(Plant::Boulder, Plant::BrokenBoulder), 0.75 + wild)
        }
        NodeKind::Rock if on_shore => (either(Plant::Crag, Plant::BrokenCrag), 0.55 + 0.6 * wild),
        NodeKind::Rock if wild < 0.45 => (
            either(Plant::MossyBoulder, Plant::BrokenMossyBoulder),
            0.80 + 0.5 * wild,
        ),
        NodeKind::Rock => (
            either(Plant::TallRock, Plant::BrokenTallRock),
            // Any larger, and its head would reach over whoever stands beside it.
            0.52 + 0.32 * wild,
        ),
        NodeKind::IronVein => (
            either(Plant::IronVein, Plant::BrokenIronVein),
            0.95 + 0.3 * wild,
        ),
        NodeKind::CoalSeam => (
            either(Plant::CoalSeam, Plant::BrokenCoalSeam),
            0.95 + 0.3 * wild,
        ),
        NodeKind::Wreck => return None,
    };
    Some((
        plant,
        Sprout {
            place: node.position,
            scale,
            turn: [turn.cos(), turn.sin()],
            tint: 0.85 + 0.3 * (wild * 7.0).fract(),
            lean: 0.0,
            state: [0; 4],
        },
    ))
}

/// What is left of this after it was harvested.
pub fn remains(plant: Plant) -> Plant {
    match plant {
        Plant::Palm | Plant::PalmStump => Plant::PalmStump,
        Plant::LeaningPalm | Plant::LeaningStump => Plant::LeaningStump,
        Plant::Tree | Plant::TreeStump => Plant::TreeStump,
        Plant::TallTree | Plant::TallStump => Plant::TallStump,
        Plant::Spruce | Plant::SpruceStump => Plant::SpruceStump,
        Plant::OldSpruce | Plant::OldSpruceStump => Plant::OldSpruceStump,
        Plant::Snag | Plant::SnagStump => Plant::SnagStump,
        Plant::Boulder
        | Plant::Crag
        | Plant::IronVein
        | Plant::CoalSeam
        | Plant::BrokenBoulder
        | Plant::BrokenCrag
        | Plant::BrokenIronVein
        | Plant::BrokenCoalSeam
        | Plant::MossyBoulder
        | Plant::TallRock
        | Plant::BrokenMossyBoulder
        | Plant::BrokenTallRock
        | Plant::Rubble => Plant::Rubble,
        Plant::Outcrop
        | Plant::Fern
        | Plant::BroadLeaf
        | Plant::Bush
        | Plant::Grass
        | Plant::Reed
        | Plant::Flowers
        | Plant::Hibiscus
        | Plant::Turf
        | Plant::Sapling
        | Plant::DryGrass
        | Plant::Lupine
        | Plant::Log
        | Plant::MossyStones
        | Plant::Creeper
        | Plant::Pebbles
        | Plant::Staghorn
        | Plant::BrainCoral
        | Plant::FanCoral
        | Plant::Sponge
        | Plant::Kelp
        | Plant::Seagrass => plant,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn plants_are_found_by_their_number() {
        for (i, plant) in Plant::ALL.into_iter().enumerate() {
            assert_eq!(plant as usize, i);
        }
    }

    #[test]
    fn every_mesh_is_sound_and_gets_cheaper_with_distance() {
        let meshes: Vec<_> = meshes().collect();
        assert_eq!(meshes.len(), Plant::ALL.len() * DETAILS);
        for (plant, details) in Plant::ALL.into_iter().zip(meshes.chunks(DETAILS)) {
            let count = |detail: usize| details[detail].indices.len() / 3;
            assert!(count(0) >= count(1) && count(1) >= count(2), "{plant:?}");
            // Few outcrops stand on an island, and each is as wide as a house.
            let most = if plant == Plant::Outcrop {
                11_000
            } else {
                6500
            };
            assert!(count(0) <= most && count(2) <= 650, "{plant:?}");
            for mesh in details {
                assert!(!mesh.indices.is_empty() && mesh.indices.len().is_multiple_of(3));
                let end = mesh.vertices.len() as u32;
                assert!(mesh.indices.iter().all(|i| *i < end), "{plant:?}");
                for vertex in &mesh.vertices {
                    let [x, y, z, _] = vertex.normal.map(|n| f32::from(n) / 127.0);
                    assert!(
                        (Vec3::new(x, y, z).length() - 1.0).abs() < 0.05,
                        "{plant:?}"
                    );
                    assert!(Vec3::from(vertex.position).abs().max_element() < 36.0);
                    assert!((-4.0..=13.0).contains(&vertex.look[2]), "{plant:?}");
                }
            }
        }
    }

    #[test]
    fn stumps_end_where_trees_are_cut() {
        let meshes: Vec<_> = meshes().collect();
        for plant in [
            Plant::Palm,
            Plant::LeaningPalm,
            Plant::Tree,
            Plant::TallTree,
            Plant::Spruce,
            Plant::OldSpruce,
            Plant::Snag,
        ] {
            let stump = &meshes[remains(plant) as usize * DETAILS];
            let top = |mesh: &Mesh| {
                let tops = mesh.vertices.iter().map(|v| v.position[1]);
                tops.fold(f32::MIN, f32::max)
            };
            assert!((CUT..CUT + 0.35).contains(&top(stump)), "{plant:?}");
            assert!(top(&meshes[plant as usize * DETAILS]) > 5.0, "{plant:?}");
        }
    }
}
