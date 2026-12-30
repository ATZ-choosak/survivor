//! Where buildings stand, their shapes, and what fits onto what. Pure geometry; the rules are in
//! `systems/structures.rs`.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Vec2, Vec3, Vec3Swizzles};
use serde::{Deserialize, Serialize};

use super::{Building, BuildingKind, Condition, EntityId, GridCell};
use crate::config::{MODULE, SLAB, STOREY};

/// Where a building stands and how it is turned.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    /// World `(x, z)` of its middle.
    pub middle: Vec2,
    /// Height of its underside. `None` rests on the terrain, wherever that is.
    #[serde(default)]
    pub base: Option<f32>,
    /// Turn around the vertical in radians, like a rotation around `y`.
    pub yaw: f32,
}

impl Spot {
    pub fn on_ground(middle: Vec2, yaw: f32) -> Self {
        Self {
            middle,
            base: None,
            yaw,
        }
    }

    /// The middle of a grid cell with this many quarter turns.
    pub fn of_cell(cell: GridCell, rotation: u8) -> Self {
        Self::on_ground(cell.centre(), f32::from(rotation % 4) * FRAC_PI_2)
    }

    /// World `(x, z)` direction of one that is given as `(right, back)`.
    pub fn turned(&self, local: Vec2) -> Vec2 {
        let (sin, cos) = self.yaw.sin_cos();
        Vec2::new(local.x * cos + local.y * sin, local.y * cos - local.x * sin)
    }

    /// World `(x, z)` of a place given as `(right, back)` from the middle.
    pub fn place(&self, local: Vec2) -> Vec2 {
        self.middle + self.turned(local)
    }

    /// The other way round.
    pub fn local(&self, xz: Vec2) -> Vec2 {
        let (sin, cos) = self.yaw.sin_cos();
        let offset = xz - self.middle;
        Vec2::new(
            offset.x * cos - offset.y * sin,
            offset.x * sin + offset.y * cos,
        )
    }

    /// Whether another spot is the same place, give or take what rounding does. `turns` is how
    /// often the piece looks the same in one full turn.
    fn is_like(&self, other: &Self, turns: f32) -> bool {
        const NEAR: f32 = 0.06;
        let level = match (self.base, other.base) {
            (Some(a), Some(b)) => (a - b).abs() < NEAR,
            (None, None) => true,
            (Some(_), None) | (None, Some(_)) => false,
        };
        let step = TAU / turns;
        let turn = (self.yaw - other.yaw).rem_euclid(step);
        level && self.middle.distance(other.middle) < NEAR && turn.min(step - turn) < 0.03
    }
}

/// What a building is to the pieces around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// Stands on its own.
    Thing,
    /// Lines up end to end with others of its form.
    Barrier,
    /// Carries a house on uneven ground.
    Foundation,
    Floor,
    /// Stands on an edge.
    Side,
    /// The triangle between a roof and the wall below it.
    Gable,
    Roof,
    Stairs,
    Pillar,
}

/// A solid box, given by its corners as `(right, up, back)` from the middle of the underside.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    pub min: Vec3,
    pub max: Vec3,
}

const fn part(min: [f32; 3], max: [f32; 3]) -> Part {
    Part {
        min: Vec3::from_array(min),
        max: Vec3::from_array(max),
    }
}

const HALF: f32 = MODULE / 2.0;
const THICK: f32 = 0.1;
/// Half the width of a door.
const DOOR: f32 = 0.6;

impl BuildingKind {
    pub const fn form(self) -> Form {
        match self {
            Self::Fence | Self::ThornFence => Form::Barrier,
            Self::Foundation => Form::Foundation,
            Self::Floor => Form::Floor,
            Self::Wall
            | Self::WindowWall
            | Self::StoneWall
            | Self::HalfWall
            | Self::Doorway
            | Self::Door => Form::Side,
            Self::Gable => Form::Gable,
            Self::Roof => Form::Roof,
            Self::Stairs => Form::Stairs,
            Self::Pillar => Form::Pillar,
            Self::SpikeTrap
            | Self::Torch
            | Self::Campfire
            | Self::Bench
            | Self::Forge
            | Self::CartographyTable
            | Self::Tripwire
            | Self::SteelTrap
            | Self::PitchMoat
            | Self::NoiseAlarm
            | Self::Bait
            | Self::Tent
            | Self::Hammock
            | Self::Generator
            | Self::Spotlight
            | Self::Bed => Form::Thing,
        }
    }

    /// Half its width and depth.
    pub const fn half(self) -> Vec2 {
        match self.form() {
            Form::Foundation | Form::Floor | Form::Roof | Form::Stairs => Vec2::splat(HALF),
            Form::Side | Form::Gable => Vec2::new(HALF, THICK),
            Form::Pillar => Vec2::splat(0.15),
            Form::Barrier => Vec2::ONE,
            Form::Thing => {
                if matches!(self, Self::Bed) {
                    Vec2::new(0.6, 1.05)
                } else if matches!(self, Self::Torch) {
                    Vec2::splat(0.3)
                } else {
                    Vec2::ONE
                }
            }
        }
    }

    /// From its underside to its top.
    pub const fn tall(self) -> f32 {
        match self {
            Self::Foundation => crate::config::FOUNDATION,
            Self::Floor => SLAB,
            Self::Wall
            | Self::WindowWall
            | Self::StoneWall
            | Self::Doorway
            | Self::Door
            | Self::Pillar => STOREY,
            Self::HalfWall => 1.0,
            Self::Gable | Self::Roof => crate::config::ROOF_RISE,
            Self::Stairs => STOREY + SLAB,
            Self::Fence | Self::ThornFence => 1.6,
            Self::SpikeTrap | Self::SteelTrap | Self::PitchMoat => 0.4,
            Self::Torch | Self::Spotlight | Self::Bait => 1.8,
            Self::Campfire | Self::Tripwire | Self::NoiseAlarm => 0.8,
            Self::Bench | Self::CartographyTable | Self::Hammock => 1.1,
            Self::Forge | Self::Tent | Self::Generator => 1.8,
            Self::Bed => 0.7,
        }
    }

    /// Whether it can be taken for a part of a house, which is climbed with a step and not a jump.
    pub const fn is_step(self) -> bool {
        match self.form() {
            Form::Foundation | Form::Floor | Form::Roof | Form::Stairs => true,
            Form::Thing | Form::Barrier | Form::Side | Form::Gable | Form::Pillar => false,
        }
    }

    /// What blocks a body. Roofs and stairs have a slope instead: see [`Self::slope`].
    pub const fn parts(self, condition: Condition) -> &'static [Part] {
        /// Low enough for the player to jump onto.
        const LOW: &[Part] = &[part([-1.0, 0.0, -1.0], [1.0, 1.0, 1.0])];
        const WHOLE: &[Part] = &[part([-HALF, 0.0, -THICK], [HALF, STOREY, THICK])];
        const FRAME: &[Part] = &[
            part([-HALF, 0.0, -THICK], [-DOOR, STOREY, THICK]),
            part([DOOR, 0.0, -THICK], [HALF, STOREY, THICK]),
            part([-DOOR, 2.1, -THICK], [DOOR, STOREY, THICK]),
        ];
        const LEDGE: &[Part] = &[part([-HALF, 0.0, -THICK], [HALF, 1.0, THICK])];
        const POST: &[Part] = &[part([-0.15, 0.0, -0.15], [0.15, STOREY, 0.15])];
        const GROUND: &[Part] = &[part(
            [-HALF, -crate::config::FOUNDATION_DEPTH, -HALF],
            [HALF, crate::config::FOUNDATION, HALF],
        )];
        const DECK: &[Part] = &[part([-HALF, 0.0, -HALF], [HALF, SLAB, HALF])];
        match self {
            Self::Fence
            | Self::ThornFence
            | Self::Bench
            | Self::Forge
            | Self::CartographyTable
            | Self::Generator => LOW,
            Self::Wall | Self::WindowWall | Self::StoneWall => WHOLE,
            Self::Doorway => FRAME,
            Self::Door => match condition {
                Condition::Open => FRAME,
                Condition::Ready | Condition::Active { .. } | Condition::Spent => WHOLE,
            },
            Self::HalfWall => LEDGE,
            Self::Pillar => POST,
            Self::Foundation => GROUND,
            Self::Floor => DECK,
            Self::Roof
            | Self::Gable
            | Self::Stairs
            | Self::SpikeTrap
            | Self::Torch
            | Self::Campfire
            | Self::Tripwire
            | Self::SteelTrap
            | Self::PitchMoat
            | Self::NoiseAlarm
            | Self::Bait
            | Self::Tent
            | Self::Hammock
            | Self::Spotlight
            | Self::Bed => &[],
        }
    }

    /// Height of a sloping surface above the underside, at `back` from the middle: it rises
    /// towards the front. With it, how thick the thing is below.
    pub fn slope(self, back: f32) -> Option<(f32, f32)> {
        let up = (0.5 - back / MODULE).clamp(0.0, 1.0);
        match self.form() {
            Form::Stairs => Some((up * self.tall(), f32::INFINITY)),
            Form::Roof => Some((0.12 + up * crate::config::ROOF_RISE, 0.15)),
            Form::Thing
            | Form::Barrier
            | Form::Foundation
            | Form::Floor
            | Form::Side
            | Form::Gable
            | Form::Pillar => None,
        }
    }

    /// Whether it only stands on something that was built, never on the bare ground.
    pub const fn needs_support(self) -> bool {
        match self.form() {
            Form::Floor | Form::Roof | Form::Gable => true,
            Form::Thing
            | Form::Barrier
            | Form::Foundation
            | Form::Side
            | Form::Stairs
            | Form::Pillar => false,
        }
    }

    /// How often it looks the same during one full turn.
    const fn turns(self) -> f32 {
        match self.form() {
            Form::Foundation | Form::Floor | Form::Pillar => 4.0,
            Form::Side | Form::Barrier => 2.0,
            Form::Thing | Form::Gable | Form::Roof | Form::Stairs => 1.0,
        }
    }
}

/// Something that others can be put onto or beside, finished or not.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    pub kind: BuildingKind,
    pub spot: Spot,
    /// Height of its underside.
    pub foot: f32,
}

impl Piece {
    pub fn top(&self) -> f32 {
        self.foot + self.kind.tall()
    }

    /// Horizontal distance from world `(x, z)` to its footprint; 0 inside it.
    pub fn distance(&self, xz: Vec2) -> f32 {
        distance(self.kind, &self.spot, xz)
    }

    /// Calls `offer` with every place where a piece of `kind` fits onto or beside this one.
    pub fn sockets(&self, kind: BuildingKind, mut offer: impl FnMut(Spot)) {
        let at = |local: Vec2, base: f32, quarter: f32| Spot {
            middle: self.spot.place(local),
            base: Some(base),
            yaw: (self.spot.yaw + quarter * FRAC_PI_2).rem_euclid(TAU),
        };
        let edge = |quarter: f32, far: f32| Vec2::from_angle(quarter * FRAC_PI_2) * far;
        let own = self.kind.form();
        let is_slab = matches!(own, Form::Foundation | Form::Floor);
        // A front of 0 quarters looks along -z, and its edge lies there.
        const QUARTERS: [f32; 4] = [0.0, 1.0, 2.0, 3.0];
        match kind.form() {
            Form::Thing => {}
            Form::Barrier => {
                if own == Form::Barrier {
                    for quarter in QUARTERS {
                        for turn in [0.0, 1.0] {
                            offer(Spot {
                                base: self.spot.base,
                                ..at(edge(quarter, 2.0), 0.0, turn)
                            });
                        }
                    }
                }
            }
            Form::Foundation => {
                if own == Form::Foundation {
                    for quarter in QUARTERS {
                        offer(at(edge(quarter, MODULE), self.foot, 0.0));
                    }
                }
            }
            Form::Floor => match own {
                Form::Floor => {
                    for quarter in QUARTERS {
                        offer(at(edge(quarter, MODULE), self.foot, 0.0));
                    }
                }
                Form::Side if self.kind.tall() == STOREY => {
                    for way in [-HALF, HALF] {
                        offer(at(Vec2::new(0.0, way), self.top(), 0.0));
                    }
                }
                Form::Pillar => {
                    for (x, z) in [(-HALF, -HALF), (HALF, -HALF), (-HALF, HALF), (HALF, HALF)] {
                        offer(at(Vec2::new(x, z), self.top(), 0.0));
                    }
                }
                Form::Thing
                | Form::Barrier
                | Form::Foundation
                | Form::Side
                | Form::Gable
                | Form::Roof
                | Form::Stairs => {}
            },
            Form::Side => {
                if is_slab {
                    for quarter in QUARTERS {
                        // Turned so that its width runs along the edge.
                        offer(at(edge(quarter, HALF), self.top(), quarter + 1.0));
                    }
                } else if own == Form::Side {
                    for end in [-HALF, HALF] {
                        // On straight, or around either corner.
                        offer(at(Vec2::new(end * 2.0, 0.0), self.foot, 0.0));
                        for way in [-HALF, HALF] {
                            offer(at(Vec2::new(end, way), self.foot, 1.0));
                        }
                    }
                    if self.kind.tall() == STOREY {
                        offer(at(Vec2::ZERO, self.top(), 0.0));
                    }
                }
            }
            Form::Gable => {
                if own == Form::Side && self.kind.tall() == STOREY {
                    offer(at(Vec2::ZERO, self.top(), 0.0));
                    offer(at(Vec2::ZERO, self.top(), 2.0));
                }
                if own == Form::Gable {
                    // The other half of the triangle, higher side to higher side.
                    offer(at(Vec2::new(MODULE, 0.0), self.foot, 2.0));
                }
            }
            Form::Roof => match own {
                Form::Side if self.kind.tall() == STOREY => {
                    // The low end lies on the wall and it rises to either side.
                    offer(at(Vec2::new(0.0, -HALF), self.top(), 0.0));
                    offer(at(Vec2::new(0.0, HALF), self.top(), 2.0));
                }
                Form::Roof => {
                    let rise = crate::config::ROOF_RISE;
                    offer(at(Vec2::new(MODULE, 0.0), self.foot, 0.0));
                    offer(at(Vec2::new(-MODULE, 0.0), self.foot, 0.0));
                    offer(at(Vec2::new(0.0, -MODULE), self.foot, 2.0));
                    offer(at(Vec2::new(0.0, -MODULE), self.foot + rise, 0.0));
                }
                Form::Thing
                | Form::Barrier
                | Form::Foundation
                | Form::Floor
                | Form::Side
                | Form::Gable
                | Form::Stairs
                | Form::Pillar => {}
            },
            Form::Stairs => {
                if is_slab {
                    for quarter in QUARTERS {
                        offer(at(Vec2::ZERO, self.top(), quarter));
                    }
                }
            }
            Form::Pillar => {
                if is_slab {
                    for (x, z) in [(-HALF, -HALF), (HALF, -HALF), (-HALF, HALF), (HALF, HALF)] {
                        offer(at(Vec2::new(x, z), self.top(), 0.0));
                    }
                } else if own == Form::Pillar {
                    offer(at(Vec2::ZERO, self.top(), 0.0));
                }
            }
        }
    }

    /// Whether this piece holds one of `kind` at `spot`.
    pub fn carries(&self, kind: BuildingKind, spot: &Spot) -> bool {
        let mut found = false;
        self.sockets(kind, |socket| found |= socket.is_like(spot, kind.turns()));
        let stands_on = matches!(self.kind.form(), Form::Foundation | Form::Floor)
            && !kind.needs_support()
            && kind.form() != Form::Foundation
            && self.distance(spot.middle) == 0.0
            && spot
                .base
                .is_some_and(|base| (base - self.top()).abs() < 0.06);
        found || stands_on
    }

    /// Whether the two would be inside each other. Touching is fine.
    pub fn overlaps(&self, other: &Self) -> bool {
        const PLAY: f32 = 0.15;
        let above = self.foot.max(other.foot) + 0.12;
        if above > self.top().min(other.top()) {
            return false;
        }
        // Every way in which a gap between two turned boxes can run is one of their sides.
        let sizes = [self, other].map(|piece| (piece.kind.half() - PLAY).max(Vec2::splat(0.02)));
        let offset = other.spot.middle - self.spot.middle;
        [self, other].into_iter().all(|piece| {
            [Vec2::X, Vec2::Y].into_iter().all(|side| {
                let way = piece.spot.turned(side);
                let reach: f32 = ([self, other].into_iter().zip(sizes))
                    .map(|(piece, half)| {
                        half.x * piece.spot.turned(Vec2::X).dot(way).abs()
                            + half.y * piece.spot.turned(Vec2::Y).dot(way).abs()
                    })
                    .sum();
                offset.dot(way).abs() < reach
            })
        })
    }
}

fn distance(kind: BuildingKind, spot: &Spot, xz: Vec2) -> f32 {
    (spot.local(xz).abs() - kind.half())
        .max(Vec2::ZERO)
        .length()
}

/// A building that has been marked out and still takes what it is made of.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Blueprint {
    pub id: EntityId,
    pub kind: BuildingKind,
    pub spot: Spot,
    /// What has been brought, in the order of its cost.
    pub delivered: Vec<u32>,
}

impl Blueprint {
    /// From 0 to 1.
    pub fn progress(&self) -> f32 {
        let wanted: u32 = self.kind.spec().cost.iter().map(|(_, amount)| amount).sum();
        self.delivered.iter().sum::<u32>() as f32 / wanted.max(1) as f32
    }

    pub fn is_complete(&self) -> bool {
        let cost = self.kind.spec().cost;
        cost.iter()
            .zip(&self.delivered)
            .all(|((_, n), have)| have >= n)
    }

    /// Horizontal distance from world `(x, z)` to its footprint; 0 inside it.
    pub fn distance(&self, xz: Vec2) -> f32 {
        distance(self.kind, &self.spot, xz)
    }
}

impl Building {
    pub fn centre(&self) -> Vec2 {
        self.spot.middle
    }

    /// Horizontal distance from world `(x, z)` to its footprint; 0 inside it.
    pub fn distance(&self, xz: Vec2) -> f32 {
        distance(self.kind, &self.spot, xz)
    }

    pub fn covers(&self, at: Vec3) -> bool {
        self.distance(at.xz()) == 0.0
    }
}

/// How buildings are saved: older saves have a grid cell and quarter turns.
#[derive(Deserialize)]
pub(super) struct Stored {
    id: EntityId,
    kind: BuildingKind,
    #[serde(default)]
    spot: Option<Spot>,
    #[serde(default)]
    cell: Option<GridCell>,
    #[serde(default)]
    rotation: u8,
    hp: f32,
    #[serde(default)]
    condition: Condition,
}

impl TryFrom<Stored> for Building {
    type Error = &'static str;

    fn try_from(stored: Stored) -> Result<Self, Self::Error> {
        let spot = match (stored.spot, stored.cell) {
            (Some(spot), _) => spot,
            (None, Some(cell)) => Spot::of_cell(cell, stored.rotation),
            (None, None) => return Err("a building without a place"),
        };
        Ok(Self {
            id: stored.id,
            kind: stored.kind,
            spot,
            hp: stored.hp,
            condition: stored.condition,
        })
    }
}

/// The turn between -half and half a full one that leads from one yaw to another.
pub fn between(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}
