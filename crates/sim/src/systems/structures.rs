//! Marking out buildings, bringing what they are made of, and what holds them up.
//!
//! A [`Blueprint`] costs nothing and can stand anywhere that the finished building could. Every
//! [`supply`] brings one piece of material, and the last one turns it into a building.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, Vec3Swizzles};

use super::{Ground, building_defense::first_condition, movement::Surroundings};
use crate::{
    config,
    model::{
        Blueprint, BossState, Building, BuildingKind, EntityId, Form, GameEvent, GameState, Loot,
        Piece, Rejection, Spot, between,
    },
};

/// How far a finished or planned piece is looked for around a place.
const NEIGHBOURS: f32 = 2.0 * config::MODULE;

impl GameState {
    /// Everything that was built or marked out, as the ground carries it.
    pub fn pieces<'a>(&'a self, ground: &'a impl Ground) -> impl Iterator<Item = Piece> + 'a {
        self.standing(true, ground)
    }

    /// Everything that was built, and with `planned` also what was only marked out.
    fn standing<'a>(
        &'a self,
        planned: bool,
        ground: &'a impl Ground,
    ) -> impl Iterator<Item = Piece> + 'a {
        let built = self.buildings.iter().map(|b| (b.kind, b.spot));
        let marked = if planned { &self.blueprints[..] } else { &[] };
        let planned = marked.iter().map(|b| (b.kind, b.spot));
        built.chain(planned).map(|(kind, spot)| Piece {
            kind,
            spot,
            foot: foot(&spot, ground),
        })
    }

    /// Where a piece of `kind` would go that the player holds up: onto or beside what is there if
    /// that is close to the line of sight, else freely at `free`, a place on the ground or on
    /// a floor. `look` is a unit vector.
    pub fn snapped(
        &self,
        kind: BuildingKind,
        eye: Vec3,
        look: Vec3,
        free: Vec3,
        yaw: f32,
        ground: &impl Ground,
    ) -> Spot {
        /// How far beside the line of sight the middle of a place may be, in metres.
        const NEAR: f32 = 1.35;
        let yaw = if yaw.is_finite() { yaw } else { 0.0 };
        let tall = kind.tall();
        let mut best = None;
        let mut least = f32::INFINITY;
        let taken = |spot: &Spot, base: f32| {
            let there = Piece {
                kind,
                spot: *spot,
                foot: base,
            };
            self.is_taken(&there, ground)
        };
        for piece in self.pieces(ground) {
            if piece.spot.middle.distance(eye.xz()) > config::BUILD_RANGE + NEIGHBOURS {
                continue;
            }
            piece.sockets(kind, |spot| {
                let base = spot.base.unwrap_or_else(|| foot(&spot, ground));
                let middle = Vec3::new(spot.middle.x, base + tall * 0.5, spot.middle.y);
                let offset = middle - eye;
                let along = offset.dot(look).max(0.0);
                let aside = (offset - look * along).length();
                // The turn that the player has chosen decides between two ways round.
                let turned = between(spot.yaw, yaw).abs();
                let score = aside + 0.05 * along + 0.12 * turned;
                let near = spot.middle.distance(self.player.position.xz()) <= reach(kind);
                if aside < NEAR && score < least && near && !taken(&spot, base) {
                    least = score;
                    best = Some(spot);
                }
            });
        }
        if let Some(spot) = best {
            return spot;
        }
        let middle = free.xz();
        // On a floor instead of below it.
        let floor = self
            .pieces(ground)
            .filter(|piece| matches!(piece.kind.form(), Form::Foundation | Form::Floor))
            .filter(|piece| piece.distance(middle) == 0.0)
            .map(|piece| piece.top())
            .find(|top| (top - free.y).abs() < 0.3);
        match (kind.form(), floor) {
            (Form::Foundation, _) => level(middle, yaw, ground),
            (_, Some(top)) => Spot {
                middle,
                base: Some(top),
                yaw,
            },
            (_, None) => Spot::on_ground(middle, yaw),
        }
    }

    fn is_taken(&self, there: &Piece, ground: &impl Ground) -> bool {
        self.pieces(ground)
            .filter(|p| p.spot.middle.distance_squared(there.spot.middle) < 4.0 * NEIGHBOURS)
            .any(|piece| piece.overlaps(there))
    }

    /// Whether a building of this kind could be marked out there, and if not, why.
    pub fn can_plan(
        &self,
        kind: BuildingKind,
        spot: &Spot,
        ground: &impl Ground,
    ) -> Result<(), Rejection> {
        let fine =
            spot.middle.is_finite() && spot.yaw.is_finite() && spot.base.is_none_or(f32::is_finite);
        if !fine || self.below().is_some() {
            return Err(Rejection::BadGround);
        }
        self.has_part(kind.spec().part)?;
        if spot.middle.distance(self.player.position.xz()) > reach(kind) {
            return Err(Rejection::OutOfReach);
        }
        if self.blueprints.len() >= config::BLUEPRINT_MAX {
            return Err(Rejection::TooManyBlueprints);
        }
        let there = Piece {
            kind,
            spot: *spot,
            foot: foot(spot, ground),
        };
        match (kind.form(), spot.base) {
            (Form::Foundation, Some(base)) => {
                let holds = corners(kind, spot).all(|at| {
                    let height = ground.height_at(at.x, at.y);
                    height > 0.0
                        && (base - config::FOUNDATION_DEPTH..=base + config::FOUNDATION + 0.05)
                            .contains(&height)
                });
                if !holds {
                    return Err(Rejection::BadGround);
                }
            }
            (_, Some(_)) => {
                if !self.pieces(ground).any(|piece| piece.carries(kind, spot)) {
                    return Err(Rejection::NeedsSupport);
                }
            }
            (_, None) => {
                if kind.needs_support() || kind.form() == Form::Foundation {
                    return Err(Rejection::NeedsSupport);
                }
                let level = |at: Vec2| {
                    let height = ground.height_at(at.x, at.y);
                    height > 0.0 && (height - there.foot).abs() <= config::MAX_BUILD_RISE
                };
                if !(level(spot.middle) && corners(kind, spot).all(level)) {
                    return Err(Rejection::BadGround);
                }
            }
        }
        let far = kind.half().length() + config::NODE_RADIUS;
        let blocked = self.is_taken(&there, ground)
            || there.distance(crate::keel(self.shipyard.position.xz(), spot.middle))
                < config::SHIP_HULL
            || (self.nodes_near(spot.middle, far))
                .any(|node| there.distance(node.position.xz()) < node.kind.radius());
        if blocked {
            return Err(Rejection::Occupied);
        }
        Ok(())
    }

    /// Whether the player could place this building now and pay for all of it, and if not, why.
    pub fn can_build(
        &self,
        kind: BuildingKind,
        spot: &Spot,
        ground: &impl Ground,
    ) -> Result<(), Rejection> {
        let spec = kind.spec();
        self.has_part(spec.part)?;
        self.has_workplace(kind)?;
        self.can_plan(kind, spot, ground)?;
        let foot = foot(spot, ground);
        let probe = Building {
            id: EntityId(0),
            kind,
            spot: *spot,
            hp: 1.0,
            condition: first_condition(kind),
        };
        let inside =
            |at: Vec3, radius: f32| Surroundings::<()>::is_inside(&probe, foot, at, radius);
        let in_the_way = inside(self.player.position, config::BODY_RADIUS)
            || (self.enemies.iter()).any(|e| inside(e.position, config::BODY_RADIUS))
            || (self.bosses.iter())
                .filter(|boss| boss.state != BossState::Defeated)
                .any(|boss| inside(boss.position, config::BOSS_RADIUS));
        if in_the_way {
            return Err(Rejection::Occupied);
        }
        if !self.player.inventory.can_afford(spec.cost) {
            return Err(Rejection::NotEnoughResources);
        }
        Ok(())
    }

    /// Whether the station that this building needs is close.
    pub fn has_workplace(&self, kind: BuildingKind) -> Result<(), Rejection> {
        match kind.spec().station {
            Some(station) if !self.has_station(station, config::BUILD_STATION_RANGE) => {
                Err(Rejection::NeedsStation(station))
            }
            Some(_) | None => Ok(()),
        }
    }

    /// Whether the player could bring something to this blueprint now, and if not, why.
    pub fn can_supply(&self, blueprint: &Blueprint, ground: &impl Ground) -> Result<(), Rejection> {
        if blueprint.distance(self.player.position.xz()) > config::SUPPLY_RANGE {
            return Err(Rejection::OutOfReach);
        }
        // Houses are built from the ground up.
        if !self.rests(blueprint.kind, &blueprint.spot, false, ground) {
            return Err(Rejection::NeedsSupport);
        }
        self.has_workplace(blueprint.kind)?;
        match self.next_material(blueprint) {
            Some(_) => Ok(()),
            None => Err(Rejection::NotEnoughResources),
        }
    }

    /// The first of the missing materials that the player carries.
    fn next_material(&self, blueprint: &Blueprint) -> Option<usize> {
        (blueprint.kind.spec().cost.iter())
            .zip(&blueprint.delivered)
            .position(|((kind, wanted), have)| {
                have < wanted && self.player.inventory.count(*kind) > 0
            })
    }

    /// Whether a roof or a floor is over somebody's head at `at`.
    pub fn is_roofed(&self, at: Vec3) -> bool {
        self.buildings.iter().any(|building| {
            matches!(building.kind.form(), Form::Roof | Form::Floor)
                && building.spot.base.is_some_and(|base| base > at.y + 1.2)
                && building.covers(at)
        })
    }
}

/// How far from the player the middle of a new building may be.
fn reach(kind: BuildingKind) -> f32 {
    config::BUILD_RANGE + (kind.half().max_element() - 1.0).max(0.0)
}

/// Height of the underside of whatever stands at `spot`.
pub fn foot(spot: &Spot, ground: &impl Ground) -> f32 {
    (spot.base).unwrap_or_else(|| ground.height_at(spot.middle.x, spot.middle.y))
}

fn corners(kind: BuildingKind, spot: &Spot) -> impl Iterator<Item = Vec2> {
    let (half, spot) = (kind.half(), *spot);
    [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
        .into_iter()
        .map(move |(x, z)| spot.place(Vec2::new(x, z) * half))
}

/// A foundation whose top is just above the highest ground below it.
fn level(middle: Vec2, yaw: f32, ground: &impl Ground) -> Spot {
    let flat = Spot::on_ground(middle, yaw);
    let highest = corners(BuildingKind::Foundation, &flat)
        .chain([middle])
        .map(|at| ground.height_at(at.x, at.y))
        .fold(f32::NEG_INFINITY, f32::max);
    Spot {
        base: Some(highest + 0.08 - config::FOUNDATION),
        ..flat
    }
}

pub fn plan(
    state: &mut GameState,
    kind: BuildingKind,
    spot: Spot,
    ground: &impl Ground,
    events: &mut Vec<GameEvent>,
) -> Result<(), Rejection> {
    state.can_plan(kind, &spot, ground)?;
    let id = state.allocate_id();
    state.blueprints.push(Blueprint {
        id,
        kind,
        spot: tidy(spot),
        delivered: vec![0; kind.spec().cost.len()],
    });
    events.push(GameEvent::BlueprintPlaced { id, kind });
    Ok(())
}

/// Places a building and pays for all of it at once.
pub fn build(
    state: &mut GameState,
    kind: BuildingKind,
    spot: Spot,
    ground: &impl Ground,
    events: &mut Vec<GameEvent>,
) -> Result<(), Rejection> {
    state.can_build(kind, &spot, ground)?;
    if !state.player.inventory.pay(kind.spec().cost) {
        return Err(Rejection::NotEnoughResources);
    }
    let id = state.allocate_id();
    finish(state, id, kind, tidy(spot), events);
    Ok(())
}

/// The same place with its turn between 0 and a full one.
fn tidy(spot: Spot) -> Spot {
    Spot {
        yaw: spot.yaw.rem_euclid(TAU) % TAU,
        ..spot
    }
}

fn finish(
    state: &mut GameState,
    id: EntityId,
    kind: BuildingKind,
    spot: Spot,
    events: &mut Vec<GameEvent>,
) {
    state.buildings.push(Building {
        id,
        kind,
        spot,
        hp: kind.spec().max_hp,
        condition: first_condition(kind),
    });
    events.push(GameEvent::BuildingPlaced { id, kind });
}

/// Brings one piece of what is missing.
pub fn supply(
    state: &mut GameState,
    id: EntityId,
    ground: &impl Ground,
    events: &mut Vec<GameEvent>,
) -> Result<(), Rejection> {
    let index = (state.blueprints.iter())
        .position(|blueprint| blueprint.id == id)
        .ok_or(Rejection::NothingToDo)?;
    let blueprint = &state.blueprints[index];
    state.can_supply(blueprint, ground)?;
    let nth = (state.next_material(blueprint)).ok_or(Rejection::NotEnoughResources)?;
    let kind = blueprint.kind;
    let (material, _) = kind.spec().cost[nth];
    state.player.inventory.pay_one(material);
    let blueprint = &mut state.blueprints[index];
    blueprint.delivered[nth] += 1;
    events.push(GameEvent::Supplied { id, material });
    if blueprint.is_complete() {
        let Blueprint { id, kind, spot, .. } = state.blueprints.remove(index);
        finish(state, id, kind, spot, events);
    }
    Ok(())
}

/// Takes a blueprint or a building away. Everything that was brought to a blueprint comes back,
/// and half of what a building is made of.
pub fn dismantle(
    state: &mut GameState,
    id: EntityId,
    ground: &impl Ground,
    events: &mut Vec<GameEvent>,
) -> Result<(), Rejection> {
    let at = state.player.position.xz();
    if let Some(index) = state.blueprints.iter().position(|b| b.id == id) {
        if state.blueprints[index].distance(at) > config::SUPPLY_RANGE {
            return Err(Rejection::OutOfReach);
        }
        let blueprint = state.blueprints.remove(index);
        let cost = blueprint.kind.spec().cost;
        for ((kind, _), amount) in cost.iter().zip(&blueprint.delivered) {
            state.player.inventory.add(*kind, *amount);
        }
        let kind = blueprint.kind;
        events.push(GameEvent::Dismantled { id, kind });
    } else {
        let index = (state.buildings.iter())
            .position(|building| building.id == id)
            .ok_or(Rejection::NothingToDo)?;
        let building = &state.buildings[index];
        if building.distance(at) > config::SUPPLY_RANGE {
            return Err(Rejection::OutOfReach);
        }
        let kind = building.kind;
        // Broken things give less back.
        let share = 0.5 * building.hp / kind.spec().max_hp;
        for (material, amount) in kind.spec().cost {
            let back = (*amount as f32 * share + 1e-3) as u32;
            state.player.inventory.add(*material, back);
        }
        state.buildings.remove(index);
        events.push(GameEvent::Dismantled { id, kind });
    }
    settle(state, ground, events);
    Ok(())
}

/// Brings down whatever has lost what it stood on. Call it after something was taken away.
pub fn settle(state: &mut GameState, ground: &impl Ground, events: &mut Vec<GameEvent>) {
    // Every round takes one away, so this ends.
    loop {
        let hangs = |kind, spot, planned| !state.rests(kind, spot, planned, ground);
        let fallen = (state.buildings.iter()).position(|b| hangs(b.kind, &b.spot, false));
        if let Some(index) = fallen {
            let Building { id, kind, .. } = state.buildings.remove(index);
            events.push(GameEvent::BuildingDestroyed { id, kind });
            continue;
        }
        let fallen = (state.blueprints.iter()).position(|b| hangs(b.kind, &b.spot, true));
        let Some(index) = fallen else { return };
        let blueprint = state.blueprints.remove(index);
        let at = blueprint.spot.middle;
        let at = Vec3::new(at.x, ground.height_at(at.x, at.y), at.y);
        let cost = blueprint.kind.spec().cost;
        for (&(kind, _), &amount) in cost.iter().zip(&blueprint.delivered) {
            if amount > 0 {
                state.spawn_pickup(Loot::Resource { kind, amount }, at);
            }
        }
        let (id, kind) = (blueprint.id, blueprint.kind);
        events.push(GameEvent::Dismantled { id, kind });
    }
}

impl GameState {
    /// Whether something below it still holds a piece at `spot`. Neighbours at the same height do
    /// not count, or a ring of floors could hold itself up.
    fn rests(&self, kind: BuildingKind, spot: &Spot, planned: bool, ground: &impl Ground) -> bool {
        let Some(base) = spot.base else { return true };
        if kind.form() == Form::Foundation {
            return true;
        }
        // Snapped onto the bare ground beside another wall.
        let below = ground.height_at(spot.middle.x, spot.middle.y);
        if !kind.needs_support() && (below - base).abs() <= config::MAX_BUILD_RISE {
            return true;
        }
        let there = Piece {
            kind,
            spot: *spot,
            foot: base,
        };
        self.standing(planned, ground).any(|piece| {
            if !holds_up(&piece, &there) {
                return false;
            }
            match piece.kind.form() {
                Form::Foundation | Form::Floor | Form::Side | Form::Pillar | Form::Stairs => true,
                Form::Thing | Form::Barrier | Form::Gable | Form::Roof => {
                    // The upper rows of a wide roof lie on the lower ones.
                    kind.form() == Form::Roof && piece.kind.form() == Form::Roof
                }
            }
        }) || self.leans(kind, spot, planned, ground)
    }

    /// A floor or roof with an edge in the air is held by the one beside it that has a wall.
    fn leans(&self, kind: BuildingKind, spot: &Spot, planned: bool, ground: &impl Ground) -> bool {
        if !matches!(kind.form(), Form::Floor | Form::Roof) {
            return false;
        }
        let there = Piece {
            kind,
            spot: *spot,
            foot: foot(spot, ground),
        };
        self.standing(planned, ground).any(|piece| {
            piece.kind.form() == kind.form()
                && (piece.foot - there.foot).abs() < 0.06
                && piece.spot.middle.distance(spot.middle) > 0.5
                && piece.spot.middle.distance(spot.middle) < config::MODULE + 0.1
                && self.standing(planned, ground).any(|wall| {
                    matches!(wall.kind.form(), Form::Side | Form::Pillar) && holds_up(&wall, &piece)
                })
        })
    }
}

/// Whether the top of `below` touches the underside of `above`.
fn holds_up(below: &Piece, above: &Piece) -> bool {
    if (below.top() - above.foot).abs() > 0.06 {
        return false;
    }
    // The middle of the upper one, or of a side of the lower one, for walls along an edge.
    let half = below.kind.half();
    let marks = [
        Vec2::ZERO,
        Vec2::new(half.x * 0.9, 0.0),
        Vec2::new(-half.x * 0.9, 0.0),
        Vec2::new(0.0, half.y),
        Vec2::new(0.0, -half.y),
    ];
    below.distance(above.spot.middle) < 0.12
        || (marks.into_iter()).any(|mark| above.distance(below.spot.place(mark)) < 0.12)
}
