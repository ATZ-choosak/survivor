//! Trees, rocks and wrecks: where they stand, and what comes of striking them.

use glam::{Vec2, Vec3, Vec3Swizzles};
use rand_chacha::{ChaCha8Rng, rand_core::SeedableRng};

use super::{
    Ground,
    cave_env::{cavern, lair_at},
    combat,
    movement::slope,
    random,
};
use crate::{
    config,
    model::{
        GameEvent, GameState, HerbKind, Loot, Node, NodeGrid, NodeKind, Patch, Picked, Rejection,
        ResourceKind,
    },
};

/// Places tried over the whole map; those in the sea, on cliffs or in clearings stay empty.
const ATTEMPTS: u32 = 120_000;
/// Half the side of the square that they are spread over.
const REACH: f32 = 1000.0;
const SPACING: f32 = 2.6;
const ORE_ATTEMPTS: u32 = 1200;
/// Kept free around the ship, the start and the home of every boss.
const CLEARING: f32 = 10.0;

impl GameState {
    /// Grows the forest of a game that has none yet. It depends on the seed of the world alone.
    pub fn grow_nodes(&mut self, ground: &impl Ground) {
        if self.nodes.is_empty() {
            self.grow_forest(ground);
        }
        // Games from before there was ore get it now. New ones come last, because the index of a
        // node never changes.
        if !(self.nodes.iter()).any(|node| node.kind == NodeKind::IronVein) {
            self.grow_ore(ground);
        }
        let below = |node: &Node| lair_at(node.position).is_some();
        if !self.nodes.iter().any(below) {
            self.grow_caverns();
        }
        self.grid = NodeGrid::new(&self.nodes);
    }

    /// The standing nodes whose middle is within `reach`, and a few that are further away.
    pub fn nodes_near(&self, at: Vec2, reach: f32) -> impl Iterator<Item = &Node> {
        (self.grid.near(at, reach, self.nodes.len()))
            .map(|index| &self.nodes[index])
            .filter(|node| node.stands())
    }

    /// Most of the ore is in the caves, along their walls.
    fn grow_caverns(&mut self) {
        for index in 0..self.caverns.len() {
            let Some(plan) = cavern(index) else { continue };
            for (nth, position) in plan.ore_places().into_iter().enumerate() {
                self.nodes.push(ore(nth as u32, position));
            }
        }
    }

    /// A little iron and coal comes to light where the ground rises, some of it near the ship:
    /// enough for the first tools.
    fn grow_ore(&mut self, ground: &impl Ground) {
        let mut rng = ChaCha8Rng::seed_from_u64(u64::from(self.world_seed) ^ 0x0052_4F43);
        let ship = self.shipyard.position.xz();
        let mut free = vec![ship, self.player.position.xz()];
        free.extend(self.bosses.iter().map(|boss| boss.home.xz()));
        // Once the lairs are open, bosses live in them and no longer at the entrance.
        free.extend(self.lairs.iter().map(|lair| lair.entrance.xz()));
        let mut found = 0;
        for attempt in 0..ORE_ATTEMPTS {
            let close = attempt < ORE_ATTEMPTS / 4;
            let (middle, spread) = if close {
                (ship, 170.0)
            } else {
                (Vec2::ZERO, REACH * 0.8)
            };
            let offset = Vec2::new(random(&mut rng), random(&mut rng)) * 2.0 - 1.0;
            let at = middle + offset * spread;
            let place = Vec3::new(at.x, ground.height_at(at.x, at.y), at.y);
            let steep = slope(ground, place).length();
            let (most, near) = config::SURFACE_ORE;
            let enough = found >= if close { near } else { most };
            if place.y < 4.5 || !(0.12..0.75).contains(&steep) || enough || self.is_settled(at) {
                continue;
            }
            let crowded = (self.nodes.iter()).any(|node| {
                let room = match node.kind {
                    NodeKind::IronVein | NodeKind::CoalSeam => 9.0,
                    NodeKind::Palm | NodeKind::Tree | NodeKind::Rock | NodeKind::Wreck => SPACING,
                };
                node.position.xz().distance(at) < room
            });
            let built = (self.buildings.iter()).any(|b| b.cell.distance(at) < 1.5);
            if crowded || built || free.iter().any(|middle| middle.distance(at) < CLEARING) {
                continue;
            }
            self.nodes.push(ore(found, place));
            found += 1;
        }
    }

    fn grow_forest(&mut self, ground: &impl Ground) {
        let mut rng = ChaCha8Rng::seed_from_u64(u64::from(self.world_seed) ^ 0x6E6F_6465);
        let ship = self.shipyard.position.xz();
        let mut free = vec![ship, self.player.position.xz()];
        free.extend(self.bosses.iter().map(|boss| boss.home.xz()));
        // Buckets as wide as the spacing, so that a tree is only compared with its neighbours.
        let side = (2.0 * REACH / SPACING) as usize + 1;
        let mut taken = vec![None::<Vec2>; side * side];
        for attempt in 0..ATTEMPTS {
            // The first ones lie close to the ship, where salvage is needed first.
            let salvage = attempt < 40;
            let spread = if salvage { 70.0 } else { REACH };
            let middle = if salvage { ship } else { Vec2::ZERO };
            let offset = Vec2::new(random(&mut rng), random(&mut rng)) * 2.0 - 1.0;
            let at = middle + offset * spread;
            let choice = random(&mut rng);
            if at.abs().max_element() >= REACH - SPACING {
                continue;
            }
            let place = Vec3::new(at.x, ground.height_at(at.x, at.y), at.y);
            let steep = slope(ground, place).length();
            let Some(kind) = kind_at(place, steep, choice, salvage) else {
                continue;
            };
            let wet = [(0.0, 0.0), (1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)]
                .into_iter()
                .any(|(dx, dz)| ground.river_at(at.x + dx, at.y + dz).is_some());
            if wet {
                continue;
            }
            let cell = ((at + REACH) / SPACING).as_usizevec2();
            let crowded = (cell.y.saturating_sub(1)..=(cell.y + 1).min(side - 1))
                .flat_map(|z| {
                    (cell.x.saturating_sub(1)..=(cell.x + 1).min(side - 1)).map(move |x| (x, z))
                })
                .filter_map(|(x, z)| taken[z * side + x])
                .any(|other| other.distance(at) < SPACING);
            let built = (self.buildings.iter()).any(|b| b.cell.distance(at) < kind.radius());
            let kept = free.iter().any(|middle| middle.distance(at) < CLEARING);
            if crowded || built || kept || self.is_settled(at) {
                continue;
            }
            taken[cell.y * side + cell.x] = Some(at);
            self.nodes.push(Node {
                kind,
                position: place,
                hp: kind.max_hp(),
                back_on_day: 0,
            });
        }
    }

    /// Brings back what was felled long enough ago, unless something stands there now.
    pub(super) fn regrow_nodes(&mut self) {
        let day = self.day_night.day;
        self.picked.retain(|picked| picked.back_on_day > day);
        let player = self.player.position.xz();
        for node in &mut self.nodes {
            let at = node.position.xz();
            let free = player.distance(at) > node.kind.radius() + 1.0
                && !(self.buildings.iter()).any(|b| b.cell.distance(at) < node.kind.radius());
            if node.hp <= 0.0 && node.back_on_day <= day && free {
                node.hp = node.kind.max_hp();
            }
        }
    }

    pub fn is_picked(&self, patch: Patch) -> bool {
        self.picked.iter().any(|picked| picked.patch == patch)
    }

    /// The nearest standing node that a swing towards `facing` would hit.
    pub fn node_ahead(&self, facing: Vec2) -> Option<usize> {
        let at = self.player.position;
        let furthest = config::HARVEST_REACH + config::NODE_RADIUS;
        (self.grid.near(at.xz(), furthest, self.nodes.len()))
            .map(|index| (index, &self.nodes[index]))
            .filter(|(_, node)| node.stands())
            .filter(|(_, node)| {
                let reach = config::HARVEST_REACH + node.kind.radius();
                combat::in_arc(at, facing, node.position, reach)
            })
            .map(|(index, node)| (index, node.position.distance_squared(at)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(index, _)| index)
    }
}

fn ore(nth: u32, position: Vec3) -> Node {
    // One coal goes with two of iron ore.
    let kind = if nth % 5 < 3 {
        NodeKind::IronVein
    } else {
        NodeKind::CoalSeam
    };
    Node {
        kind,
        position,
        hp: kind.max_hp(),
        back_on_day: 0,
    }
}

/// What grows at a place, if anything. Forests and clearings follow slow waves over the island.
fn kind_at(place: Vec3, steep: f32, choice: f32, salvage: bool) -> Option<NodeKind> {
    let Vec3 { x, y, z } = place;
    if y < config::TIDE_AMPLITUDE + 0.1 || steep > 0.8 {
        return None;
    }
    if salvage {
        return (y < 7.0 && steep < 0.4).then_some(NodeKind::Wreck);
    }
    let thicket =
        (x * 0.023 + 1.3).sin() * (z * 0.019 - 0.7).cos() + 0.5 * (x * 0.05 + z * 0.04).sin();
    if choice < 0.04 {
        return Some(NodeKind::Rock);
    }
    let dense = thicket > -0.75;
    let sparse = choice > 0.60;
    // The forest thins out towards the tree line.
    let thin = ((config::TREE_LINE - y) / 35.0).clamp(0.0, 1.0);
    if !(dense || sparse) || (choice * 13.0).fract() >= thin {
        return None;
    }
    // Palms along the shore, broad trees behind them, and a mixed belt between.
    let palms = 1.0 - ((y - 3.0) / 6.0).clamp(0.0, 0.92);
    Some(if (choice * 7.0).fract() < palms {
        NodeKind::Palm
    } else {
        NodeKind::Tree
    })
}

/// Picks a small plant by hand.
pub fn gather(
    state: &mut GameState,
    patch: Patch,
    kind: HerbKind,
    events: &mut Vec<GameEvent>,
) -> Result<(), Rejection> {
    let feet = state.player.position;
    if patch.distance(feet.xz()) > config::GATHER_REACH {
        return Err(Rejection::OutOfReach);
    }
    if state.is_picked(patch) || lair_at(feet).is_some() {
        return Err(Rejection::NothingToDo);
    }
    state.picked.push(Picked {
        patch,
        back_on_day: state.day_night.day + config::HERB_DAYS,
    });
    let loot = Loot::Resource {
        kind: ResourceKind::Fiber,
        amount: kind.fiber(),
    };
    (state.player.inventory).add(ResourceKind::Fiber, kind.fiber());
    events.push(GameEvent::Gathered(kind));
    events.push(GameEvent::LootPickedUp(loot));
    Ok(())
}

pub fn strike(state: &mut GameState, index: usize, damage: f32, events: &mut Vec<GameEvent>) {
    let node = &mut state.nodes[index];
    node.hp = (node.hp - damage).max(0.0);
    events.push(GameEvent::NodeStruck { index });
    if node.hp > 0.0 {
        return;
    }
    node.back_on_day = state.day_night.day + config::REGROW_DAYS;
    let kind = node.kind;
    events.push(GameEvent::Harvested(kind));
    for &(kind, amount) in kind.yields() {
        state.player.inventory.add(kind, amount);
        events.push(GameEvent::LootPickedUp(Loot::Resource { kind, amount }));
    }
}
