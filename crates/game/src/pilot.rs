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
/// Ticks of giving way to animals before it stops doing so: one that grazes on the way would hold
/// it up forever.
const PATIENCE_TICKS: u32 = 6 * TICK_HZ;
/// Ticks of walking on past animals that only warn, once the patience is gone.
const BOLD_TICKS: u32 = 15 * TICK_HZ;

#[derive(Default)]
pub struct Pilot {
    route: Route,
    stuck_ticks: u32,
    last_position: Vec3,
    /// Where it was when it last got on, and for how many ticks it has walked since.
    anchor: Vec2,
    anchored_ticks: u32,
    /// Ticks of giving way to animals, and after [`PATIENCE_TICKS`] of walking on past them.
    yielded_ticks: u32,
}

impl Pilot {
    /// The input for the next tick.
    pub fn steer(&mut self, state: &GameState, map: &Heightmap) -> PlayerInput {
        let mut input = match state.below() {
            Some(Zone::Caverns) => leave_cavern(state),
            Some(zone) => self.explore(state, zone),
            None => self.decide(state, map),
        };
        if state.player.action == PlayerAction::Free || input.command.is_none() {
            input.command = state.care().map(PlayerCommand::Use).or(input.command);
        }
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
        // Hopping on the spot is no progress either.
        if at.xz().distance(self.anchor) > 1.5 {
            self.anchor = at.xz();
            self.anchored_ticks = 0;
        } else if input.movement == Vec2::Y {
            self.anchored_ticks += 1;
            if self.anchored_ticks > 8 * STUCK_TICKS {
                self.anchored_ticks = 0;
                self.route.avoid_next();
            }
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
        if let Some(evasion) = evade(state) {
            return evasion;
        }
        if let Some(punish) = punish(state) {
            return PlayerInput {
                command: hold(state, ToolKind::Spear),
                ..punish
            };
        }
        let beast = (state.animals.iter())
            .filter(|animal| {
                matches!(animal.mood, Mood::Charge { .. } | Mood::Strike { .. })
                    && !animal.kind.swims()
            })
            .map(|animal| animal.position.distance(at))
            .fold(4.5, f32::min);
        if let Some(enemy) = nearest_enemy(state, at, 6.0).filter(|e| {
            // Whatever charges is there first.
            beast == 4.5 || e.position.distance(at) < beast
        }) {
            return PlayerInput {
                command: hold(state, ToolKind::Spear),
                ..strike_at(state, enemy)
            };
        }
        let patient = self.yielded_ticks < PATIENCE_TICKS;
        if !patient {
            self.yielded_ticks = (self.yielded_ticks + 1) % (PATIENCE_TICKS + BOLD_TICKS);
        }
        if let Some((input, yields)) = face_beast(state, patient) {
            self.yielded_ticks += u32::from(yields);
            return PlayerInput {
                command: hold(state, ToolKind::Spear),
                ..input
            };
        }
        let dry = |boss: &Boss| !boss.is_shielded(state.tide_level() + 0.3);
        let fighting = state.bosses.iter().find(|boss| {
            let engaged = match boss.state {
                BossState::Patrol { .. }
                | BossState::Stalk { .. }
                | BossState::Search { .. }
                | BossState::Flee { .. }
                | BossState::Defeated => false,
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
                    command: hold(state, ToolKind::Spear),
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
        // Nothing is worth a quarrel with the masked people.
        let taboo = |place: Vec3| {
            (state.landmarks.iter()).any(|mark| {
                mark.kind == LandmarkKind::Village
                    && mark.position.xz().distance(place.xz()) < mark.kind.territory() + 2.0
            })
        };
        let reachable = |place: Vec3| !self.route.is_hopeless(place) && !taboo(place);
        let distance = |place: Vec3| place.distance(at);
        let pickup = (state.pickups.iter())
            .filter(|pickup| match pickup.loot {
                Loot::ShipPart(_) => true,
                Loot::Supply { .. } | Loot::Tool(..) => distance(pickup.position) < 12.0,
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
            // It holds an axe, which hardly scratches ore.
            .filter(|node| !matches!(node.kind, NodeKind::IronVein | NodeKind::CoalSeam))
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
            Goal::Read(note) => {
                let place = state.note_place(note).unwrap_or(ship);
                let place = place.with_y(map.height_at(place.x, place.z));
                if place.distance(at) < 1.5 {
                    use_here(state, place)
                } else {
                    self.walk(state, map, place)
                }
            }
            Goal::Enter(zone) | Goal::Solve(zone) | Goal::Leave(zone) => {
                self.enter(state, map, zone)
            }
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
            Goal::LightBeacon if ready => self.climb(state, map),
            Goal::Build(_)
            | Goal::Craft(_)
            | Goal::LightBeacon
            | Goal::Rekindle
            | Goal::RepairShip
            | Goal::BuildSlipway
            | Goal::InstallParts
            | Goal::Depart
            | Goal::HoldOut
            | Goal::Take(_)
            | Goal::Defeat(_) => match next_boss(state) {
                // Gets there early and waits for the tide at a distance.
                Some(boss) if !dry(boss) && at.distance(boss.home) < BOSS_SIGHT + 16.0 => {
                    facing(state, boss.position)
                }
                Some(boss) => self.walk(state, map, boss.position),
                None if at.distance(ship) > 14.0 => self.walk(state, map, camp(state)),
                None => facing(state, ship),
            },
        }
    }

    /// Up to the beacon in the morning, and lights it.
    fn climb(&mut self, state: &GameState, map: &Heightmap) -> PlayerInput {
        let ship = state.shipyard.position;
        let at = state.player.position;
        let day = &state.day_night;
        let near = |place: Vec3| place.distance(at) < 60.0;
        let Some((_, beacon)) = state.beacon().filter(|(_, beacon)| {
            // It takes half a day to get up there, so nobody turns back on the way.
            let early = day.progress() < 0.3 && state.player.hp > 70.0;
            let started = at.distance(ship) > 60.0;
            day.phase == DayPhase::Day && (early || started) || near(beacon.position)
        }) else {
            return if at.distance(ship) > 14.0 {
                self.walk(state, map, camp(state))
            } else {
                facing(state, ship)
            };
        };
        let chest = beacon.chest();
        let place = Vec3::new(chest.x, map.height_at(chest.x, chest.y), chest.y);
        if place.distance(at) < 1.6 {
            use_here(state, place)
        } else {
            PlayerInput {
                sprint: state.player.stamina > 0.5 * PLAYER_MAX_STAMINA,
                ..self.walk(state, map, place)
            }
        }
    }

    /// Goes to the way into a lair, and in if it can be done in time.
    fn enter(&mut self, state: &GameState, map: &Heightmap, zone: Zone) -> PlayerInput {
        let ship = state.shipyard.position;
        let at = state.player.position;
        let day = &state.day_night;
        let early = day.phase == DayPhase::Day && day.progress() < 0.6;
        let Some(lair) = state.lair(zone).filter(|_| early && state.player.hp > 80.0) else {
            // The night belongs to the camp.
            return if at.distance(ship) > 14.0 {
                self.walk(state, map, camp(state))
            } else {
                facing(state, ship)
            };
        };
        if lair.entrance.distance(at) > ENTRANCE_RANGE - 1.0 {
            return self.walk(state, map, lair.entrance);
        }
        if state.can_use(Handle::Entrance(zone)).is_ok() {
            use_here(state, lair.entrance)
        } else {
            // The tide is still in.
            facing(state, lair.entrance)
        }
    }

    /// Finds its way through a lair, and does there what the pages say.
    fn explore(&mut self, state: &GameState, zone: Zone) -> PlayerInput {
        let (Some(plan), Some(lair)) = (plan(zone), state.lair(zone)) else {
            return PlayerInput::default();
        };
        let at = state.player.position;
        let doors = lair.doors();
        let light = (state.player.light.is_none())
            .then(|| {
                [ToolKind::PhosphorTorch, ToolKind::Torch]
                    .into_iter()
                    .find(|tool| state.player.inventory.tools.contains_key(tool))
                    .map(PlayerCommand::Light)
            })
            .flatten();
        let threat = (state.bosses.iter()).find(|boss| {
            let hunting = match boss.state {
                BossState::Chase
                | BossState::Telegraph { .. }
                | BossState::Attack { .. }
                | BossState::Stagger { .. } => true,
                BossState::Stalk { .. } => boss.position.distance(at) < 7.0,
                BossState::Patrol { .. }
                | BossState::Search { .. }
                | BossState::Flee { .. }
                | BossState::Defeated => false,
            };
            hunting
                && lair_at(boss.position) == Some(zone)
                && boss.position.distance(at) < 11.0
                && plan.is_clear(at.xz(), boss.position.xz(), doors)
        });
        let falling = matches!(lair.puzzle, Puzzle::Collapsing { .. });
        if let Some(boss) = threat {
            let flares = state.player.inventory.supply(SupplyKind::Flare);
            let burning = |flare: &Flare| flare.position.distance(at) < 14.0;
            if flares > 0 && !state.flares.iter().any(burning) {
                return PlayerInput {
                    command: Some(PlayerCommand::Throw),
                    ..facing(state, boss.position)
                };
            }
            if !falling && !boss.is_shielded(state.sea_at(boss.position)) {
                return PlayerInput {
                    command: hold(state, ToolKind::Spear),
                    ..duel(state, boss)
                };
            }
        }
        let crack = || {
            let edge = plan.centre((8, 3));
            let far = plan.centre((6, 3));
            let near = if edge.distance(at.xz()) < far.distance(at.xz()) {
                edge
            } else {
                far
            };
            near.extend(plan.base).xzy()
        };
        let device = |index: usize| {
            let handle = Handle::Device(zone, index);
            (plan.mark(Mark::Device(index)), Some(handle))
        };
        let (place, wanted) = if zone == Zone::TidalCave && lair.cracked {
            // The dry way around the deep water.
            (crack(), None)
        } else {
            match (state.goal(), lair.puzzle) {
                (Goal::Read(note), _) => (
                    state.note_place(note).unwrap_or(at),
                    Some(Handle::Note(note)),
                ),
                (Goal::Take(_), _) => {
                    let part = state.pickups.iter().find(|pickup| {
                        matches!(pickup.loot, Loot::ShipPart(_))
                            && lair_at(pickup.position) == Some(zone)
                    });
                    (part.map_or(at, |part| part.position), None)
                }
                (Goal::Leave(_), _) => (plan.mark(Mark::Entry), Some(Handle::Exit(zone))),
                (_, Puzzle::Dials { set }) => {
                    let code = state.code();
                    device((0..3).find(|i| set[*i] != code[*i]).unwrap_or(0))
                }
                (_, Puzzle::Valves { turned }) => {
                    device(state.valve_order()[usize::from(turned).min(2)])
                }
                (_, Puzzle::Switches { on }) => device(on.iter().position(|on| !on).unwrap_or(0)),
                (_, Puzzle::Hoist) => (plan.mark(Mark::Hoist), Some(Handle::Hoist)),
                // Nothing to do but wait, near the way out.
                (_, _) => (plan.mark(Mark::Entry), None),
            }
        };
        // Only what is wanted: the next valve may be the wrong one.
        let ready = match state.handle() {
            Some(Handle::Crack(_)) => true,
            Some(handle) => wanted == Some(handle),
            None => false,
        };
        if ready || place.xz().distance(at.xz()) < 0.6 {
            return PlayerInput {
                command: light,
                // Whoever waits beside the way out does not mean to leave.
                interact: (ready || !matches!(state.handle(), Some(Handle::Exit(_))))
                    && state.tick.is_multiple_of(8),
                ..Default::default()
            };
        }
        let next = plan.next_step(at.xz(), place.xz(), doors);
        let next = next.map_or(place, |next| next.extend(at.y).xzy());
        PlayerInput {
            movement: Vec2::Y,
            sprint: falling,
            command: light,
            ..facing(state, next)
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
            let centre = building.centre();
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
                    .map(|cell| Spot::of_cell(cell, 0))
                    .find(|spot| state.can_build(kind, spot, &Terrain(map)).is_ok())
                    .map(|spot| PlayerCommand::Build { kind, spot })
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
        if let Some(evasion) = evade(state) {
            return evasion;
        }
        if let Some(punish) = punish(state) {
            return PlayerInput {
                command: hold(state, ToolKind::Spear),
                ..punish
            };
        }
        let intruder = (state.enemies.iter())
            .filter(|enemy| enemy.position.distance(ship) < 20.0)
            .min_by(|a, b| {
                let distance = |enemy: &Enemy| enemy.position.distance(at);
                distance(a).total_cmp(&distance(b))
            });
        match intruder {
            Some(enemy) if enemy.position.distance(at) < 3.0 => PlayerInput {
                command: hold(state, ToolKind::Spear),
                ..strike_at(state, enemy)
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

fn use_here(state: &GameState, place: Vec3) -> PlayerInput {
    PlayerInput {
        // One press at a time.
        interact: state.tick.is_multiple_of(8),
        ..facing(state, place)
    }
}

fn nearest_enemy(state: &GameState, at: Vec3, reach: f32) -> Option<&Enemy> {
    let distance = |enemy: &Enemy| enemy.position.distance(at);
    (state.enemies.iter())
        .filter(|enemy| distance(enemy) < reach && !enemy.is_up_a_tree())
        .min_by(|a, b| distance(a).total_cmp(&distance(b)))
}

/// Reads the wind-up of whoever is about to strike, and gets out of the way just in time.
fn evade(state: &GameState) -> Option<PlayerInput> {
    let player = &state.player;
    let away = |enemy: &Enemy| (enemy.position - player.position).xz().length();
    let left = |enemy: &Enemy| match enemy.stance {
        Stance::Windup { strike, ticks_left } => Some((strike, ticks_left)),
        Stance::Strike { strike, landed, .. } => (!landed).then_some((strike, 0)),
        Stance::Rush
        | Stance::Lurk { .. }
        | Stance::Flank { .. }
        | Stance::Climb { .. }
        | Stance::Perch { .. }
        | Stance::Circle { .. }
        | Stance::Recover { .. }
        | Stance::Sidestep { .. }
        | Stance::Guard { .. }
        | Stance::Retreat { .. } => None,
    };
    let (enemy, strike, ticks) = (state.enemies.iter())
        .filter_map(|enemy| left(enemy).map(|(strike, ticks)| (enemy, strike, ticks)))
        .filter(|(enemy, strike, _)| {
            let spec = strike.spec();
            let run = spec.speed * spec.ticks as f32 * TICK_SECONDS;
            away(enemy) < (spec.reach + run + 0.5).max(spec.to)
        })
        .min_by_key(|(_, _, ticks)| *ticks)?;
    let input = facing(state, enemy.position);
    let soon = ticks <= 4;
    let can_dodge = player.stamina >= DODGE_STAMINA && player.action == PlayerAction::Free;
    let stab = strike_at(state, enemy);
    match strike {
        // Time for a blow before it comes.
        Strike::Bite | Strike::Sweep if ticks > ATTACK_TICKS => Some(stab),
        Strike::Bite | Strike::Sweep => Some(PlayerInput {
            movement: Vec2::NEG_Y,
            dodge: soon && can_dodge && away(enemy) < strike.spec().reach + 0.4,
            ..input
        }),
        Strike::Lunge | Strike::Charge if ticks > ATTACK_TICKS => Some(stab),
        Strike::Lunge | Strike::Charge | Strike::Pounce => Some(PlayerInput {
            movement: Vec2::X,
            dodge: soon && can_dodge && away(enemy) < 2.4,
            ..input
        }),
        Strike::Spit => Some(PlayerInput {
            movement: Vec2::X,
            sprint: true,
            ..input
        }),
        Strike::Slam => Some(PlayerInput {
            movement: Vec2::NEG_Y,
            jump: soon,
            ..input
        }),
    }
}

/// Stands up to an animal that attacks. As long as it only warns, a patient player leaves a big one
/// alone and any other walks on. Also tells whether this gives way.
fn face_beast(state: &GameState, patient: bool) -> Option<(PlayerInput, bool)> {
    let player = &state.player;
    let away = |animal: &Animal| animal.position.distance(player.position);
    let (animal, charges) = (state.animals.iter())
        .filter_map(|animal| match animal.mood {
            Mood::Threaten { .. } => Some((animal, false)),
            Mood::Charge { .. } | Mood::Strike { .. } => Some((animal, true)),
            Mood::Graze { .. } | Mood::Roam { .. } | Mood::Flee { .. } => None,
        })
        .filter(|(animal, _)| !animal.kind.swims() && away(animal) < 9.0)
        .min_by(|a, b| away(a.0).total_cmp(&away(b.0)))?;
    let spec = animal.kind.spec();
    let input = facing(state, animal.position);
    if !charges && spec.max_hp > 50.0 {
        let back = PlayerInput {
            movement: Vec2::NEG_Y,
            ..input
        };
        return patient.then_some((back, true));
    }
    let can_dodge = player.stamina >= DODGE_STAMINA && player.action == PlayerAction::Free;
    // Those with weapons show when the blow comes.
    let danger = match animal.mood {
        Mood::Strike { ticks_left } => (FOLK_HIT_TICKS..FOLK_HIT_TICKS + 8).contains(&ticks_left),
        _ => charges && animal.home.is_none(),
    };
    if danger && can_dodge && away(animal) < animal.kind.reach() + 0.9 {
        let aside = PlayerInput {
            movement: Vec2::X,
            dodge: true,
            ..input
        };
        return Some((aside, false));
    }
    let swing = swing_at(state, animal.position, spec.speed);
    // Something may keep it from coming any closer.
    let waits = !swing.attack && swing.movement == Vec2::ZERO;
    if waits && !patient {
        return None;
    }
    Some((swing, waits))
}

/// Goes for whoever has just missed and is open now.
fn punish(state: &GameState) -> Option<PlayerInput> {
    let away = |enemy: &Enemy| enemy.position.distance(state.player.position);
    let time_for_a_blow = ATTACK_TICKS - ATTACK_HIT_TICKS_LEFT;
    let open = (state.enemies.iter())
        .filter(|enemy| match enemy.stance {
            Stance::Recover { ticks_left } => {
                let steps = (ticks_left.saturating_sub(time_for_a_blow)) as f32 * TICK_SECONDS;
                away(enemy) < ATTACK_RANGE - 0.3 + steps * WALK_SPEED
            }
            Stance::Rush
            | Stance::Lurk { .. }
            | Stance::Flank { .. }
            | Stance::Climb { .. }
            | Stance::Perch { .. }
            | Stance::Circle { .. }
            | Stance::Windup { .. }
            | Stance::Strike { .. }
            | Stance::Sidestep { .. }
            | Stance::Guard { .. }
            | Stance::Retreat { .. } => false,
        })
        .min_by(|a, b| away(a).total_cmp(&away(b)))?;
    let close = away(open) < ATTACK_RANGE - 0.2;
    Some(PlayerInput {
        movement: if close { Vec2::ZERO } else { Vec2::Y },
        attack: close,
        ..facing(state, open.position)
    })
}

/// Swings at an enemy unless its arms are raised, and with enough breath left to get out of the
/// way.
fn strike_at(state: &GameState, enemy: &Enemy) -> PlayerInput {
    let swing = swing_at(state, enemy.position, enemy.kind.spec().speed);
    let fresh = state.player.stamina >= 1.5 * DODGE_STAMINA + ATTACK_STAMINA;
    PlayerInput {
        // Raised arms are waited out.
        attack: swing.attack && fresh && !matches!(enemy.stance, Stance::Guard { .. }),
        ..swing
    }
}

/// Swings as something comes into range at this speed, then steps back until the next swing.
fn swing_at(state: &GameState, target: Vec3, speed: f32) -> PlayerInput {
    let distance = target.distance(state.player.position);
    // How far it comes closer before the swing connects.
    let lead = (ATTACK_TICKS - ATTACK_HIT_TICKS_LEFT) as f32 * TICK_SECONDS;
    let range = ATTACK_RANGE + speed * lead;
    let swinging = matches!(state.player.action, PlayerAction::Attack { .. });
    PlayerInput {
        attack: distance < range,
        movement: if swinging && distance < ENEMY_REACH + 0.5 {
            Vec2::NEG_Y
        } else {
            Vec2::ZERO
        },
        ..facing(state, target)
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
                // Nobody can jump on steep ground, so whoever is hurt walks out of reach as well.
                BossAttack::Slam if state.player.hp < 0.7 * PLAYER_MAX_HP => {
                    (Vec2::NEG_Y, last_moment, false)
                }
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
        BossState::Patrol { .. }
        | BossState::Stalk { .. }
        | BossState::Search { .. }
        | BossState::Flee { .. }
        | BossState::Chase => approach,
    }
}

/// The way to a goal around cliffs, deep water, trees, buildings and the ship.
#[derive(Default)]
struct Route {
    goal: Vec3,
    /// What was walked to last, however near.
    last_goal: Vec2,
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
        self.last_goal = goal.xz();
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
        for (middle, radius) in state.landmarks.iter().flat_map(|l| l.solids()) {
            let reach = radius + BODY_RADIUS;
            mark(middle, reach, &|at| at.distance(middle) < reach);
        }
        for mark_ in &state.landmarks {
            let middle = mark_.position.xz();
            let reach = mark_.kind.territory() + 2.0;
            let inside = state.player.position.xz().distance(middle) < reach;
            if mark_.kind == LandmarkKind::Village && !inside {
                mark(middle, reach, &|at| at.distance(middle) < reach);
            }
        }
        for building in &state.buildings {
            if !building.kind.parts(building.condition).is_empty() {
                let reach = building.kind.half().length() + BODY_RADIUS;
                let inside = |at: Vec2| building.distance(at) < BODY_RADIUS;
                mark(building.centre(), reach, &inside);
            }
        }
    }

    /// Finds another way, because the next point cannot be reached.
    fn avoid_next(&mut self) {
        if let Some(point) = self.points.last() {
            self.avoided.push(*point);
            self.points.clear();
            self.rest_ticks = 0;
        } else {
            // Right in front, and still out of reach: up on a ledge, most likely.
            self.hopeless.push(self.last_goal);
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
            if self.avoided.is_empty() {
                self.hopeless.push(goal);
            }
            // It may have been too careful.
            self.avoided.clear();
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

/// Back to the daylight. There is nothing in an ore cave that the pilot needs.
fn leave_cavern(state: &GameState) -> PlayerInput {
    let at = state.player.position;
    let Some(plan) = sim::plan_at(at) else {
        return PlayerInput::default();
    };
    let exit = plan.mark(Mark::Entry);
    let doors = sim::Doors {
        gate: true,
        crack: true,
    };
    let next = plan.next_step(at.xz(), exit.xz(), doors);
    PlayerInput {
        movement: Vec2::Y,
        interact: matches!(state.handle(), Some(Handle::WayOut(_))),
        ..facing(
            state,
            next.map_or(exit, |next| Vec3::new(next.x, at.y, next.y)),
        )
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
        state.settle(&sites.places);
        state.inhabit(sites.summit, &sites.villages);
        state.scatter_resources(&ground);
        state.scatter_wreckage(&ground);
        state.open_lairs();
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

    /// How often each attack was tried and has hurt the player, and how many enemies fell.
    fn wounds(events: &[GameEvent]) -> String {
        let mut tried = std::collections::BTreeMap::<String, u32>::new();
        let mut hurt = std::collections::BTreeMap::<i32, u32>::new();
        let mut fallen = 0;
        for event in events {
            match event {
                GameEvent::EnemyStrikes { strike, .. } => {
                    *tried.entry(format!("{strike:?}")).or_default() += 1;
                }
                GameEvent::Damaged {
                    target: Target::Player,
                    amount,
                } if *amount > 1.0 => *hurt.entry((amount * 10.0) as i32).or_default() += 1,
                GameEvent::EnemyDefeated { .. } => fallen += 1,
                _ => {}
            }
        }
        format!("fallen {fallen}, tried {tried:?}, tenths of damage {hurt:?}")
    }

    #[test]
    fn a_whole_run_is_won_on_real_islands() {
        for seed in 1..=4 {
            let (state, events) = play(seed);
            assert_eq!(state.run, RunState::Escaped, "seed {seed}");
            let count =
                |wanted: fn(&GameEvent) -> bool| events.iter().filter(|e| wanted(e)).count();
            assert_eq!(count(|e| matches!(e, GameEvent::ShipPartInstalled(_))), 3);
            assert!(count(|e| matches!(e, GameEvent::NoteFound(_))) >= 5);
            assert!(count(|e| matches!(e, GameEvent::BuildingPlaced { .. })) >= 3);
            assert!(count(|e| matches!(e, GameEvent::Crafted(_))) >= 5);
            assert!(count(|e| matches!(e, GameEvent::EnemyDefeated { .. })) > 10);
        }
    }

    /// Tells what happens below, second by second. Run like the survey below.
    #[test]
    #[ignore = "a trace for finding out why a run fails"]
    fn trace() {
        let seed = (std::env::var("SEED").ok()).map_or(1, |seed| seed.parse().unwrap());
        let world = Generated::new(seed).unwrap().world;
        let ground = Terrain(&world.map);
        let sites = &world.sites;
        let mut state = GameState::new(seed, sites.spawn, sites.ship, |kind| sites.boss(kind));
        state.settle(&sites.places);
        state.inhabit(sites.summit, &sites.villages);
        state.scatter_resources(&ground);
        state.scatter_wreckage(&ground);
        state.open_lairs();
        let mut pilot = Pilot::default();
        let mut events = Vec::new();
        let mut goal = state.goal();
        for _ in 0..6 * (DAY_TICKS + NIGHT_TICKS) {
            let input = pilot.steer(&state, &world.map);
            state.step(&input, &ground, &mut events);
            let time = state.tick / u64::from(TICK_HZ);
            if state.below().is_some() || state.goal() != goal || state.tick.is_multiple_of(1920) {
                goal = state.goal();
                if state.below().is_none() || state.tick.is_multiple_of(64) {
                    let boss = |boss: &Boss| {
                        let away = boss.position.distance(state.player.position);
                        format!("{away:.0}m {:?} {:.0}", boss.state, boss.hp)
                    };
                    let at = state.player.position;
                    let near = (state.bosses.iter())
                        .min_by_key(|b| b.position.distance(at) as u32)
                        .map(boss);
                    println!(
                        "{time} {:.0} hp {:.0} {:?} {goal:?} {near:?} {:?} next {:?} of {} hopeless {}",
                        at,
                        state.player.hp,
                        state.player.vitals.ailments,
                        (input.movement, input.attack, input.interact, input.command),
                        pilot.route.points.last(),
                        pilot.route.points.len(),
                        pilot.route.hopeless.len()
                    );
                }
            }
            for event in events.drain(..) {
                let loud = matches!(
                    event,
                    GameEvent::LootPickedUp(_)
                        | GameEvent::NodeStruck { .. }
                        | GameEvent::Harvested(_)
                        | GameEvent::Gathered(_)
                );
                if !loud {
                    println!("  {time} {event:?}");
                }
            }
            if matches!(state.run, RunState::Escaped | RunState::Dead) {
                break;
            }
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
                        let (state, events) = play(seed);
                        println!("seed {seed} {}", wounds(&events));
                        println!(
                            "seed {seed}: {:?} on day {} {:?} {:.2} with {:.0} HP, ship {:.0}, at {:.0}, next {:?}, {:?}, parts {:?}",
                            state.run,
                            state.day_night.day,
                            state.day_night.phase,
                            state.day_night.progress(),
                            state.player.hp,
                            state.shipyard.hp,
                            state.player.position,
                            state.goal(),
                            state.lairs.iter().map(|lair| lair.puzzle).collect::<Vec<_>>(),
                            state.shipyard.installed,
                        );
                    }
                });
            }
        });
    }
}
