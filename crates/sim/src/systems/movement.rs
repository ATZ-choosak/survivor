//! What stops a body on foot: steep ground, deep water, solid buildings,
//! trees and the ship.

use glam::{Vec2, Vec3, Vec3Swizzles};

use super::Ground;
use crate::{
    config,
    model::{Building, Landmark, Node, NodeGrid},
};

/// Distance over which the steepness of the ground is measured, in metres.
pub const SLOPE_STEP: f32 = 0.25;
/// Absorbs rounding when comparing feet with the top of a building.
const TOP_TOLERANCE: f32 = 1e-3;

pub struct Surroundings<'a, G> {
    pub ground: &'a G,
    pub buildings: &'a [Building],
    /// Middle of the ship.
    pub ship: Vec2,
    pub nodes: &'a [Node],
    pub grid: &'a NodeGrid,
    pub landmarks: &'a [Landmark],
    /// How far below the mean sea level the ground may lie.
    pub deepest: f32,
}

impl<G: Ground> Surroundings<'_, G> {
    /// `motion`, or as much of it as the terrain and buildings allow.
    pub fn allowed_motion(&self, start: Vec3, motion: Vec2) -> Vec2 {
        let motion = self.along_terrain(start, self.around_ship(start, motion));
        if self.enters_ship(start, motion) {
            return Vec2::ZERO;
        }
        if self.obstacle(start, motion).is_none() {
            return motion;
        }
        // Cells are aligned with the axes, so sliding along a side is motion along one axis.
        [motion.with_y(0.0), motion.with_x(0.0)]
            .into_iter()
            .filter(|&motion| {
                self.blocked_by(start, motion).is_none()
                    && !self.enters_ship(start, motion)
                    && self.obstacle(start, motion).is_none()
            })
            .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
            .unwrap_or(Vec2::ZERO)
    }

    /// `motion` without the part that leads into the ship or a tree.
    fn around_ship(&self, start: Vec3, motion: Vec2) -> Vec2 {
        let Some(middle) = self.round_obstacle(start, motion) else {
            return motion;
        };
        let outwards = (start.xz() - middle).normalize_or_zero();
        let along = motion - outwards * motion.dot(outwards).min(0.0);
        if along.length_squared() > motion.length_squared() * 0.01 {
            return along;
        }
        // Straight at the middle: pick a side, so that nobody stops at a tree for ever.
        outwards.perp() * motion.length() * 0.5
    }

    fn enters_ship(&self, start: Vec3, motion: Vec2) -> bool {
        self.round_obstacle(start, motion).is_some()
    }

    /// Middle of the ship, tree or rock that this motion would lead into. Moving away is always
    /// possible, so nobody can get stuck inside.
    fn round_obstacle(&self, start: Vec3, motion: Vec2) -> Option<Vec2> {
        const TOLERANCE: f32 = 1e-4;
        let from = start.xz();
        let to = from + motion;
        let enters = |middle: Vec2, radius: f32| {
            let reach = radius + config::BODY_RADIUS;
            let distance = to.distance_squared(middle);
            distance < reach * reach && distance.sqrt() < from.distance(middle) - TOLERANCE
        };
        let nearest = keel(self.ship, from);
        let distance = to.distance(keel(self.ship, to));
        if distance < config::SHIP_HULL + config::BODY_RADIUS
            && distance < from.distance(nearest) - TOLERANCE
        {
            return Some(nearest);
        }
        let ruin = (self.landmarks.iter())
            .filter(|landmark| landmark.position.xz().distance(to) < Landmark::REACH)
            .filter(|landmark| start.y < landmark.position.y + Landmark::TOP)
            .flat_map(|landmark| landmark.solids())
            .find(|&(middle, radius)| enters(middle, radius));
        if let Some((middle, _)) = ruin {
            return Some(middle);
        }
        let reach = config::NODE_RADIUS + config::BODY_RADIUS;
        (self.grid.near(to, reach, self.nodes.len()))
            .map(|index| &self.nodes[index])
            .filter(|node| node.stands())
            .find(|node| enters(node.position.xz(), node.kind.radius()))
            .map(|node| node.position.xz())
    }

    /// `motion` if the terrain allows it, else its part along the steep or deep place, else zero.
    fn along_terrain(&self, start: Vec3, motion: Vec2) -> Vec2 {
        let blocked = |motion| self.blocked_by(start, motion);
        let Some(reason) = blocked(motion) else {
            return motion;
        };
        let uphill =
            slope(self.ground, start + Vec3::new(motion.x, 0.0, motion.y)).normalize_or_zero();
        let along = motion - uphill * motion.dot(uphill);
        // A straight step along a curved edge can end just past it, so also try leaning away.
        let away = match reason {
            Blocked::Steep => -uphill,
            Blocked::Deep => uphill,
        };
        let leaning = along + away * along.length() * 0.2;
        [along, leaning.clamp_length_max(along.length())]
            .into_iter()
            .find(|&motion| blocked(motion).is_none())
            .unwrap_or(Vec2::ZERO)
    }

    fn blocked_by(&self, start: Vec3, motion: Vec2) -> Option<Blocked> {
        let ground = self.ground;
        // Absorbs rounding when walking level along a slope.
        const LEVEL: f32 = 1e-4;
        let end = start + Vec3::new(motion.x, 0.0, motion.y);
        let here = ground.height_at(start.x, start.z);
        let there = ground.height_at(end.x, end.z);

        // Judge the ground itself, not the rise of this step: crossing a cliff at an angle rises gently.
        if there - start.y > LEVEL && slope(ground, end).length() > config::MAX_SLOPE + 1e-3 {
            return Some(Blocked::Steep);
        }
        // Fixed to the mean sea level: a limit that rose with the tide would trap anyone who waded
        // out earlier behind every small dip in the seabed.
        let too_deep = there < -self.deepest && there < here;
        too_deep.then_some(Blocked::Deep)
    }

    /// The solid building that this motion would push into.
    pub fn obstacle(&self, start: Vec3, motion: Vec2) -> Option<&Building> {
        let from = start.xz();
        let to = from + motion;
        self.buildings.iter().find(|building| {
            let centre = building.cell.centre();
            building.cell.distance(to) < config::BODY_RADIUS
                // Moving away is always possible, so nobody can get stuck inside.
                && to.distance_squared(centre) < from.distance_squared(centre)
                && self
                    .top(building)
                    .is_some_and(|top| start.y < top - TOP_TOLERANCE)
        })
    }

    /// Height of the terrain, or of the building top that carries feet at height `feet`.
    pub fn floor_at(&self, at: Vec2, feet: f32) -> f32 {
        self.buildings
            .iter()
            .filter(|building| building.cell.distance(at) < config::BODY_RADIUS)
            .filter_map(|building| self.top(building))
            .filter(|top| feet >= top - TOP_TOLERANCE)
            .fold(self.ground.height_at(at.x, at.y), f32::max)
    }

    fn top(&self, building: &Building) -> Option<f32> {
        let centre = building.cell.centre();
        let height = building.kind.spec().solid_height?;
        Some(self.ground.height_at(centre.x, centre.y) + height)
    }
}

/// The point on the keel of a ship at `ship` that is closest to `at`.
pub fn keel(ship: Vec2, at: Vec2) -> Vec2 {
    let along = (at - ship).dot(config::SHIP_FACING);
    ship + config::SHIP_FACING * along.clamp(-config::SHIP_KEEL, config::SHIP_KEEL)
}

#[derive(Clone, Copy)]
enum Blocked {
    Steep,
    Deep,
}

/// Uphill direction in `(x, z)`, with the rise over run as its length.
pub fn slope(ground: &impl Ground, at: Vec3) -> Vec2 {
    let rise = |dx: f32, dz: f32| {
        ground.height_at(at.x + dx, at.z + dz) - ground.height_at(at.x - dx, at.z - dz)
    };
    Vec2::new(rise(SLOPE_STEP, 0.0), rise(0.0, SLOPE_STEP)) / (2.0 * SLOPE_STEP)
}
