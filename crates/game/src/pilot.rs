//! Plays the game by itself, for demonstrations and tests of a whole run.
//!
//! It reads the state and acts only through [`PlayerInput`], under the same rules as a player.

use std::{cmp::Reverse, collections::BinaryHeap};

use glam::{Vec2, Vec3, Vec3Swizzles};
use sim::{config::*, *};
use worldgen::Heightmap;

use crate::collision::Terrain;

/// Ticks of walking without getting anywhere before it tries a jump.
const STUCK_TICKS: u32 = TICK_HZ / 2;

#[derive(Default)]
pub struct Pilot {
    route: Route,
    stuck_ticks: u32,
    last_position: Vec3,
}

impl Pilot {
    /// The input for the next tick.
    pub fn steer(&mut self, state: &GameState, map: &Heightmap) -> PlayerInput {
        let mut input = self.decide(state, map);
        let at = state.player.position;
        // A step at walking speed is 8 cm.
        let moved = at.distance(self.last_position) > 0.02;
        self.last_position = at;
        self.stuck_ticks = if input.movement == Vec2::Y && !moved {
            self.stuck_ticks + 1
        } else {
            0
        };
        input.jump |= self.stuck_ticks > STUCK_TICKS;
        if self.stuck_ticks > 3 * STUCK_TICKS {
            self.stuck_ticks = 0;
            self.route.avoid_next();
        }
        input
    }

    fn walk(&mut self, state: &GameState, map: &Heightmap, goal: Vec3) -> PlayerInput {
        let next = self.route.next(state, map, goal);
        PlayerInput {
            movement: Vec2::Y,
            ..facing(state, next)
        }
    }

    fn decide(&mut self, state: &GameState, map: &Heightmap) -> PlayerInput {
        let at = state.player.position;
        let ship = state.shipyard.position;
        if let RunState::Departing { .. } = state.run {
            return self.defend(state, map);
        }
        if state.player.breath_ticks < BREATH_TICKS * 3 / 4 {
            // Fighting can wait, breathing cannot.
            return PlayerInput {
                sprint: true,
                ..self.walk(state, map, ship)
            };
        }
        if let Some(enemy) = nearest_enemy(state, at, 12.0) {
            return PlayerInput {
                command: heal(state).or(hold(state, ToolKind::Spear)),
                ..strike(state, enemy)
            };
        }
        let dry = |boss: &Boss| !boss.is_shielded(state.tide_level() + 0.3);
        let fighting = state.bosses.iter().find(|boss| {
            let engaged = match boss.state {
                BossState::Patrol { .. } | BossState::Defeated => false,
                BossState::Chase
                | BossState::Telegraph { .. }
                | BossState::Attack { .. }
                | BossState::Stagger { .. } => true,
            };
            engaged && boss.position.distance(at) < BOSS_LEASH
        });
        if let Some(boss) = fighting {
            return if dry(boss) {
                PlayerInput {
                    command: heal(state).or(hold(state, ToolKind::Spear)),
                    ..duel(state, boss)
                }
            } else {
                PlayerInput {
                    sprint: true,
                    ..self.walk(state, map, ship)
                }
            };
        }

        let goal = state.goal();
        let shortage = state.shortage(goal);
        let reachable = |place: Vec3| !self.route.is_hopeless(place);
        let distance = |place: Vec3| place.distance(at);
        let pickup = (state.pickups.iter())
            .filter(|pickup| match pickup.loot {
                Loot::ShipPart(_) => true,
                Loot::Resource { kind, .. } => {
                    shortage.contains_key(&kind) || distance(pickup.position) < PICKUP_RANGE
                }
            })
            .filter(|pickup| reachable(pickup.position))
            .min_by(|a, b| distance(a.position).total_cmp(&distance(b.position)));
        if let Some(pickup) = pickup {
            return if distance(pickup.position) < PICKUP_RANGE - 0.5 {
                PlayerInput {
                    interact: true,
                    ..facing(state, pickup.position)
                }
            } else {
                self.walk(state, map, pickup.position)
            };
        }
        let node = (state.nodes.iter())
            .filter(|node| node.stands() && reachable(node.position))
            .filter(|node| {
                let useful = |c: &(ResourceKind, u32)| shortage.contains_key(&c.0);
                node.kind.yields().iter().any(useful)
            })
            .min_by(|a, b| distance(a.position).total_cmp(&distance(b.position)));
        if let Some(node) = node {
            let reach = node.kind.radius() + HARVEST_REACH - 0.4;
            let step = if distance(node.position) < reach {
                PlayerInput {
                    attack: true,
                    ..facing(state, node.position)
                }
            } else {
                self.walk(state, map, node.position)
            };
            return PlayerInput {
                command: hold(state, ToolKind::Axe),
                ..step
            };
        }

        let ready = shortage.is_empty();
        match goal {
            Goal::Build(_) | Goal::Craft(_) | Goal::Rekindle if ready => {
                self.work(state, map, goal)
            }
            Goal::RepairShip | Goal::BuildSlipway | Goal::InstallParts | Goal::Depart if ready => {
                if at.distance(ship) < SHIP_RANGE - 1.0 {
                    PlayerInput {
                        interact: true,
                        ..facing(state, ship)
                    }
                } else {
                    self.walk(state, map, ship)
                }
            }
            Goal::Build(_)
            | Goal::Craft(_)
            | Goal::Rekindle
            | Goal::RepairShip
            | Goal::BuildSlipway
            | Goal::InstallParts
            | Goal::Depart
            | Goal::HoldOut
            | Goal::Defeat(_) => match next_boss(state) {
                // Gets there early and waits for the tide at a distance.
                Some(boss) if !dry(boss) && at.distance(boss.home) < BOSS_SIGHT + 16.0 => {
                    facing(state, boss.position)
                }
                Some(boss) => self.walk(state, map, boss.position),
                None if at.distance(ship) > 14.0 => self.walk(state, map, camp(state)),
                None => PlayerInput {
                    command: heal(state),
                    ..facing(state, ship)
                },
            },
        }
    }

    /// Builds or crafts in the camp beside the ship.
    fn work(&mut self, state: &GameState, map: &Heightmap, goal: Goal) -> PlayerInput {
        let at = state.player.position;
        let fire = (state.buildings.iter()).find(|b| b.kind == BuildingKind::Campfire);
        let workplace = match goal {
            Goal::Craft(recipe) => {
                let station = recipe.spec().map(|spec| spec.station);
                (state.buildings.iter()).find(|b| b.kind.station() == station)
            }
            Goal::Rekindle => fire,
            _ => None,
        };
        let place = workplace.map_or(camp(state), |building| {
            let centre = building.cell.centre();
            Vec3::new(centre.x, at.y, centre.y)
        });
        if at.xz().distance(place.xz()) > 3.0 {
            return self.walk(state, map, place);
        }
        let command = match goal {
            Goal::Craft(recipe) => Some(PlayerCommand::Craft(recipe)),
            Goal::Rekindle => fire.map(|fire| PlayerCommand::Tend(fire.id)),
            Goal::Build(kind) => {
                let here = GridCell::containing(at.x, at.z);
                (-2..=2)
                    .flat_map(|z| (-2..=2).map(move |x| (x, z)))
                    .filter(|&(x, z)| x != 0 || z != 0)
                    .map(|(x, z)| GridCell {
                        x: here.x + x,
                        z: here.z + z,
                    })
                    .find(|cell| state.can_build(kind, *cell, &Terrain(map)).is_ok())
                    .map(|cell| PlayerCommand::Build {
                        kind,
                        cell,
                        rotation: 0,
                    })
            }
            _ => None,
        };
        match command {
            Some(command) => PlayerInput {
                command: Some(command),
                ..facing(state, place)
            },
            // No room here; there is some on the way to the ship.
            None => self.walk(state, map, state.shipyard.position),
        }
    }

    /// Goes after whatever is about to reach the ship, and else waits beside it.
    fn defend(&mut self, state: &GameState, map: &Heightmap) -> PlayerInput {
        let at = state.player.position;
        let ship = state.shipyard.position;
        let intruder = (state.enemies.iter())
            .filter(|enemy| enemy.position.distance(ship) < 20.0)
            .min_by(|a, b| {
                let distance = |enemy: &Enemy| enemy.position.distance(at);
                distance(a).total_cmp(&distance(b))
            });
        match intruder {
            Some(enemy) if enemy.position.distance(at) < 3.0 => PlayerInput {
                command: heal(state).or(hold(state, ToolKind::Spear)),
                ..strike(state, enemy)
            },
            Some(enemy) => self.walk(state, map, enemy.position),
            None if at.distance(ship) > 6.0 => self.walk(state, map, ship),
            None => facing(state, at + (at - ship)),
        }
    }
}

/// Where it works: beside the ship, a little inland.
fn camp(state: &GameState) -> Vec3 {
    let ship = state.shipyard.position;
    ship + (-ship).with_y(0.0).normalize_or(Vec3::X) * 9.0
}

/// Takes a tool into the hand, if it is not there yet.
fn hold(state: &GameState, tool: ToolKind) -> Option<PlayerCommand> {
    let player = &state.player;
    let can = player.inventory.tools.contains_key(&tool) && player.action == PlayerAction::Free;
    (can && player.weapon() != Some(tool)).then_some(PlayerCommand::Hold(tool))
}

/// Uses what heals, once it is needed.
fn heal(state: &GameState) -> Option<PlayerCommand> {
    if state.player.hp > 60.0 {
        return None;
    }
    [SupplyKind::Bandage, SupplyKind::Meal]
        .into_iter()
        .find(|kind| state.player.inventory.supply(*kind) > 0)
        .map(PlayerCommand::Use)
}

/// The boss to go for at this time of day, if any.
fn next_boss(state: &GameState) -> Option<&Boss> {
    let clock = &state.day_night;
    if clock.phase == DayPhase::Night || state.player.hp <= 95.0 {
        return None;
    }
    // The tide is out around the middle of the day.
    let latest = |boss: &&Boss| match boss.kind {
        BossKind::CoralGolem => 0.5,
        BossKind::WreckWarden | BossKind::IslandLord => 0.7,
    };
    let alive = |boss: &&Boss| boss.state != BossState::Defeated;
    let in_time = |boss: &&Boss| clock.progress() < latest(boss);
    (state.bosses.iter()).find(|boss| alive(boss) && in_time(boss))
}

fn facing(state: &GameState, goal: Vec3) -> PlayerInput {
    let offset = goal - state.player.position;
    PlayerInput {
        yaw: (-offset.x).atan2(-offset.z),
        ..Default::default()
    }
}

fn nearest_enemy(state: &GameState, at: Vec3, reach: f32) -> Option<&Enemy> {
    let distance = |enemy: &Enemy| enemy.position.distance(at);
    (state.enemies.iter())
        .filter(|enemy| distance(enemy) < reach)
        .min_by(|a, b| distance(a).total_cmp(&distance(b)))
}

/// Swings as it comes into range, then steps back until the next swing.
fn strike(state: &GameState, enemy: &Enemy) -> PlayerInput {
    let distance = enemy.position.distance(state.player.position);
    // How far it comes closer before the swing connects.
    let lead = (ATTACK_TICKS - ATTACK_HIT_TICKS_LEFT) as f32 * TICK_SECONDS;
    let range = ATTACK_RANGE + enemy.kind.spec().speed * lead;
    let swinging = matches!(state.player.action, PlayerAction::Attack { .. });
    PlayerInput {
        attack: distance < range,
        movement: if swinging && distance < ENEMY_REACH + 0.5 {
            Vec2::NEG_Y
        } else {
            Vec2::ZERO
        },
        ..facing(state, enemy.position)
    }
}

/// A patient fighter: walks out of a swipe or charge, jumps over a slam, dodges only as a last
/// resort, and strikes in between.
fn duel(state: &GameState, boss: &Boss) -> PlayerInput {
    let distance = (boss.position - state.player.position).xz().length();
    let input = facing(state, boss.position);
    let close = distance < ATTACK_RANGE + 0.5;
    let approach = PlayerInput {
        movement: if close { Vec2::ZERO } else { Vec2::Y },
        ..input
    };
    let can_dodge = state.player.stamina >= DODGE_STAMINA;
    match boss.state {
        BossState::Telegraph { attack, ticks_left } => {
            let last_moment = ticks_left <= 3;
            let (movement, jump, dodge) = match attack {
                BossAttack::Swipe => {
                    let caught = distance < attack.spec().reach + 0.2;
                    (Vec2::NEG_Y, false, last_moment && caught && can_dodge)
                }
                BossAttack::Charge => (Vec2::X, false, false),
                BossAttack::Slam => (Vec2::ZERO, last_moment, false),
            };
            PlayerInput {
                movement,
                jump,
                dodge,
                ..input
            }
        }
        BossState::Attack { .. } | BossState::Defeated => input,
        BossState::Stagger { .. } => PlayerInput {
            attack: close && state.player.stamina > DODGE_STAMINA + ATTACK_STAMINA,
            ..approach
        },
        BossState::Patrol { .. } | BossState::Chase => approach,
    }
}

/// The way to a goal around cliffs, deep water, trees, buildings and the ship.
#[derive(Default)]
struct Route {
    goal: Vec3,
    /// Ticks before a search may follow the last one, which can take many milliseconds.
    rest_ticks: u32,
    /// From the last point to the first, so that points passed are popped.
    points: Vec<Vec2>,
    /// Places that looked walkable but were not.
    avoided: Vec<Vec2>,
    /// Goals that no way leads to.
    hopeless: Vec<Vec2>,
    /// Which samples something stands on; reused as well.
    blocked: Vec<bool>,
    /// Reused between searches; one entry per sample of the map.
    cost: Vec<f32>,
    from: Vec<u32>,
}

impl Route {
    /// The point to walk to next.
    fn next(&mut self, state: &GameState, map: &Heightmap, goal: Vec3) -> Vec3 {
        let at = state.player.position.xz();
        if goal.xz().distance(at) < 2.5 {
            return goal;
        }
        let near = |point: &Vec2| point.distance(at);
        let lost = self.points.last().is_none_or(|point| near(point) > 5.0);
        self.rest_ticks = self.rest_ticks.saturating_sub(1);
        // Far away, it does not matter much when the goal moves a little.
        let moved = self.goal.distance(goal) > 3.0 + goal.xz().distance(at) * 0.1;
        if (lost || moved) && self.rest_ticks == 0 {
            self.goal = goal;
            self.rest_ticks = TICK_HZ / 2;
            self.mark_blocked(state, map, goal.xz());
            self.search(map, state.shipyard.position.xz(), at, goal.xz());
        }
        // The way was found to where the goal was then.
        if let Some(end) = self.points.first_mut() {
            *end = goal.xz();
        }
        while self.points.len() > 1 && self.points.last().is_some_and(|p| near(p) < 1.5) {
            self.points.pop();
        }
        self.points
            .last()
            .map_or(goal, |point| Vec3::new(point.x, goal.y, point.y))
    }

    fn is_hopeless(&self, place: Vec3) -> bool {
        (self.hopeless.iter()).any(|other| other.distance(place.xz()) < 0.5)
    }

    /// Marks the samples of the map where a tree, a rock or a building is in the way.
    fn mark_blocked(&mut self, state: &GameState, map: &Heightmap, goal: Vec2) {
        let side = map.samples_per_side();
        let half = map.config().half_size();
        let spacing = 2.0 * half / (side - 1) as f32;
        self.blocked.clear();
        self.blocked.resize(side * side, false);
        let blocked = &mut self.blocked;
        let mut mark = |middle: Vec2, reach: f32, inside: &dyn Fn(Vec2) -> bool| {
            // The goal itself may be a tree.
            if middle.distance(goal) < 0.5 {
                return;
            }
            let cell = |v: f32| ((v + half) / spacing).clamp(0.0, (side - 1) as f32);
            let low = middle - reach;
            let high = middle + reach;
            for z in cell(low.y).ceil() as usize..=cell(high.y).floor() as usize {
                for x in cell(low.x).ceil() as usize..=cell(high.x).floor() as usize {
                    if inside(Vec2::new(x as f32, z as f32) * spacing - half) {
                        blocked[z * side + x] = true;
                    }
                }
            }
        };
        for node in state.nodes.iter().filter(|node| node.stands()) {
            let middle = node.position.xz();
            let reach = node.kind.radius() + BODY_RADIUS;
            mark(middle, reach, &|at| at.distance(middle) < reach);
        }
        for building in &state.buildings {
            if building.kind.spec().solid_height.is_some() {
                let reach = BUILDING_CELL / 2.0 + BODY_RADIUS;
                let inside = |at: Vec2| building.cell.distance(at) < BODY_RADIUS;
                mark(building.cell.centre(), reach, &inside);
            }
        }
    }

    /// Finds another way, because the next point cannot be reached.
    fn avoid_next(&mut self) {
        if let Some(point) = self.points.last() {
            self.avoided.push(*point);
            self.points.clear();
            self.rest_ticks = 0;
        }
    }

    /// A* over the samples of the map. Leaves no points if there is no way.
    fn search(&mut self, map: &Heightmap, ship: Vec2, start: Vec2, goal: Vec2) {
        /// A little gentler than the steepest ground that can be climbed.
        const MAX_RISE: f32 = 0.9;
        /// Steeper than this is better avoided, also downhill.
        const STEEP: f32 = 0.7;
        const STEEP_FACTOR: f32 = 2.0;
        /// Wading is slow to get out of when the tide comes in.
        const WET_FACTOR: f32 = 4.0;
        let side = map.samples_per_side();
        let half = map.config().half_size();
        let spacing = 2.0 * half / (side - 1) as f32;
        let normal = |rise: f32| 1.0 / (1.0 + rise * rise).sqrt();
        let (too_steep, steep) = (normal(MAX_RISE), normal(STEEP));
        let index = |at: Vec2| {
            let cell = |v: f32| (((v + half) / spacing).round().max(1.0) as usize).min(side - 2);
            cell(at.y) * side + cell(at.x)
        };
        let place = |i: usize| Vec2::new((i % side) as f32, (i / side) as f32) * spacing - half;
        let (first, last) = (index(start), index(goal));

        let in_hull = |at: Vec2| at.distance(keel(ship, at)) < SHIP_HULL + BODY_RADIUS;
        let to_ship = in_hull(goal);

        self.points.clear();
        self.cost.clear();
        self.cost.resize(side * side, f32::INFINITY);
        self.from.resize(side * side, 0);
        self.cost[first] = 0.0;
        let mut open = BinaryHeap::new();
        // Whole centimetres, because floats have no total order.
        let estimate =
            |cost: f32, i: usize| Reverse(((cost + place(i).distance(place(last))) * 100.0) as u32);
        open.push((estimate(0.0, first), first));
        let mut done = false;
        while let Some((Reverse(promised), i)) = open.pop() {
            if i == last {
                done = true;
                break;
            }
            if promised > estimate(self.cost[i], i).0 {
                continue;
            }
            let (x, z) = (i % side, i / side);
            for (nx, nz) in (z - 1..=z + 1).flat_map(|nz| (x - 1..=x + 1).map(move |nx| (nx, nz))) {
                let n = nz * side + nx;
                let edge = nx == 0 || nz == 0 || nx == side - 1 || nz == side - 1;
                if n == i || edge {
                    continue;
                }
                let height = map.sample(nx, nz);
                let up = map.sample_normal(nx, nz)[1];
                // Anyone can drop down a cliff, or wade out of deep water.
                let climbs = height > map.sample(x, z);
                let walkable = if climbs {
                    up >= too_steep
                } else {
                    height > -0.95
                };
                // A way to the ship itself ends at its side.
                let in_ship = !to_ship && in_hull(place(n));
                let avoided = self.avoided.iter().any(|a| a.distance(place(n)) < 1.5);
                if (!walkable || in_ship || avoided || self.blocked[n]) && n != last {
                    continue;
                }
                let factor = if height < 0.0 {
                    WET_FACTOR
                } else if up < steep {
                    STEEP_FACTOR
                } else {
                    1.0
                };
                let cost = self.cost[i] + place(i).distance(place(n)) * factor;
                if cost < self.cost[n] - 0.01 {
                    self.cost[n] = cost;
                    self.from[n] = i as u32;
                    open.push((estimate(cost, n), n));
                }
            }
        }
        if !done {
            // The whole island was searched, so do not hurry to do that again.
            self.rest_ticks = 2 * TICK_HZ;
            self.hopeless.push(goal);
            return;
        }
        self.points.push(goal);
        let mut i = last;
        while i != first {
            self.points.push(place(i));
            i = self.from[i] as usize;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Generated;

    /// Plays a run to its end, for six days at most.
    fn play(seed: u32) -> (GameState, Vec<GameEvent>) {
        let world = Generated::new(seed).unwrap().world;
        let ground = Terrain(&world.map);
        let sites = &world.sites;
        let mut state = GameState::new(seed, sites.spawn, sites.ship, |kind| sites.boss(kind));
        state.scatter_resources(&ground);
        let mut pilot = Pilot::default();
        let mut events = Vec::new();
        for _ in 0..6 * (DAY_TICKS + NIGHT_TICKS) {
            let input = pilot.steer(&state, &world.map);
            state.step(&input, &ground, &mut events);
            if matches!(state.run, RunState::Escaped | RunState::Dead) {
                break;
            }
        }
        (state, events)
    }

    #[test]
    fn a_whole_run_is_won_on_real_islands() {
        for seed in 1..=4 {
            let (state, events) = play(seed);
            assert_eq!(state.run, RunState::Escaped, "seed {seed}");
            let count =
                |wanted: fn(&GameEvent) -> bool| events.iter().filter(|e| wanted(e)).count();
            assert_eq!(count(|e| matches!(e, GameEvent::BossDefeated(_))), 3);
            assert!(count(|e| matches!(e, GameEvent::BuildingPlaced { .. })) >= 3);
            assert!(count(|e| matches!(e, GameEvent::Crafted(_))) >= 5);
            assert!(count(|e| matches!(e, GameEvent::EnemyDefeated { .. })) > 10);
        }
    }

    /// Slow; run with `cargo test --release -p game many_islands -- --ignored --nocapture`.
    #[test]
    #[ignore = "a survey for balancing, not a check"]
    fn many_islands() {
        std::thread::scope(|scope| {
            for first in 1..=6 {
                scope.spawn(move || {
                    for seed in (first..=18).step_by(6) {
                        let (state, _) = play(seed);
                        println!(
                            "seed {seed}: {:?} on day {} with {:.0} HP, ship {:.0}, at {:.0}, next {:?}",
                            state.run,
                            state.day_night.day,
                            state.player.hp,
                            state.shipyard.hp,
                            state.player.position,
                            state.goal(),
                        );
                    }
                });
            }
        });
    }
}
