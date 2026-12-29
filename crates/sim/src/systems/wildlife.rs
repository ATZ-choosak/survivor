//! Animals: they live around the player, wherever that is, and mind their own business.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, Vec3Swizzles};
use rand_chacha::{ChaCha8Rng, rand_core::SeedableRng};

use super::{
    Ground, combat,
    movement::{Surroundings, slope},
    random,
};
use crate::{
    config::{self, TICK_SECONDS, seconds},
    model::{Animal, AnimalKind, GameEvent, GameState, Loot, Mood, Target},
};

pub fn step(state: &mut GameState, ground: &impl Ground, events: &mut Vec<GameEvent>) {
    let player = state.player.position;
    // From below, the forest is out of sight and stands still.
    if state.below().is_some() {
        return;
    }
    state
        .animals
        .retain(|animal| animal.position.distance(player) < config::ANIMAL_GONE);
    // Chance of their own, so that they change nothing about the nights of a run.
    let mut rng = ChaCha8Rng::seed_from_u64((u64::from(state.world_seed) << 40) ^ state.tick);
    let mut roll = || random(&mut rng);
    if state.tick.is_multiple_of(seconds(2).into())
        && count(state, |kind| !kind.swims()) < config::ANIMALS
        && let Some(position) = find_place(state, &mut roll, ground)
    {
        let kind = if roll() < 0.65 {
            AnimalKind::Deer
        } else {
            AnimalKind::Boar
        };
        let id = state.allocate_id();
        state.animals.push(Animal {
            id,
            kind,
            position,
            facing: Vec2::from_angle(id.0 as f32),
            hp: kind.spec().max_hp,
            mood: Mood::Graze {
                ticks_left: seconds(4),
            },
        });
    }
    if state.tick.is_multiple_of(seconds(1).into())
        && count(state, AnimalKind::swims) < config::SEA_ANIMALS
        && let Some(position) = find_water(state, &mut roll, ground)
    {
        let sharks = count(state, |kind| kind == AnimalKind::Shark);
        let kind = if roll() < 0.45 && sharks < config::SHARKS {
            AnimalKind::Shark
        } else {
            AnimalKind::Turtle
        };
        let id = state.allocate_id();
        state.animals.push(Animal {
            id,
            kind,
            position,
            facing: Vec2::from_angle(id.0 as f32),
            hp: kind.spec().max_hp,
            mood: Mood::Graze { ticks_left: 1 },
        });
    }
    for index in 0..state.animals.len() {
        let mut animal = state.animals[index].clone();
        if animal.hp > 0.0 {
            if animal.kind.swims() {
                swim(state, &mut animal, &mut roll, ground, events);
            } else {
                live(state, &mut animal, &mut roll, ground, events);
            }
            state.animals[index] = animal;
        }
    }
}

fn count(state: &GameState, is: impl Fn(AnimalKind) -> bool) -> usize {
    state.animals.iter().filter(|a| is(a.kind)).count()
}

/// Somewhere in deep water that is not too far away.
fn find_water(
    state: &GameState,
    roll: &mut impl FnMut() -> f32,
    ground: &impl Ground,
) -> Option<Vec3> {
    let range = config::ANIMAL_FAR - config::ANIMAL_NEAR;
    let way = Vec2::from_angle(roll() * TAU);
    let distance = config::ANIMAL_NEAR + roll() * range;
    let at = state.player.position.xz() + way * distance;
    let floor = ground.height_at(at.x, at.y);
    let deep = state.tide_level() - floor;
    (deep > config::SEA_ANIMAL_DEPTH)
        .then(|| Vec3::new(at.x, floor + deep * (0.3 + 0.4 * roll()), at.y))
}

/// The life of sharks and turtles.
fn swim(
    state: &mut GameState,
    animal: &mut Animal,
    roll: &mut impl FnMut() -> f32,
    ground: &impl Ground,
    events: &mut Vec<GameEvent>,
) {
    let player = &state.player;
    // At the middle of a swimmer.
    let offset = player.position + Vec3::Y * 0.8 - animal.position;
    let distance = offset.length();
    let calm = matches!(animal.mood, Mood::Graze { .. } | Mood::Roam { .. });
    if calm && player.swimming && distance < animal.kind.shyness() {
        match animal.kind {
            AnimalKind::Shark => {
                animal.mood = Mood::Threaten {
                    ticks_left: config::SHARK_CIRCLES_TICKS,
                };
            }
            AnimalKind::Turtle => {
                animal.mood = Mood::Flee {
                    ticks_left: seconds(5),
                };
            }
            AnimalKind::Deer | AnimalKind::Boar => {}
        }
    }
    let spec = animal.kind.spec();
    let bored = Mood::Graze { ticks_left: 1 };
    // Where it goes and how fast, and how far up or down that is.
    let (goal, pace, rise) = match &mut animal.mood {
        Mood::Graze { .. } => {
            let way = Vec2::from_angle(roll() * TAU);
            let to = animal.position.xz() + way * (15.0 + 25.0 * roll());
            animal.mood = Mood::Roam {
                to,
                ticks_left: seconds(20),
            };
            return;
        }
        Mood::Roam { to, ticks_left } => {
            *ticks_left -= 1;
            let left = *to - animal.position.xz();
            if *ticks_left == 0 || left.length() < 2.0 {
                animal.mood = bored;
                return;
            }
            // Up and down on the way, each in its own time.
            let wave = state.tick as f32 * TICK_SECONDS * 0.23 + animal.id.0 as f32;
            (left, 0.32, 0.5 * wave.sin())
        }
        Mood::Flee { ticks_left } => {
            *ticks_left -= 1;
            if *ticks_left == 0 {
                animal.mood = bored;
                return;
            }
            (-offset.xz(), 1.0, -0.4)
        }
        Mood::Threaten { ticks_left } => {
            *ticks_left -= 1;
            if !player.swimming || distance > animal.kind.shyness() * 1.5 {
                animal.mood = bored;
                return;
            }
            if *ticks_left == 0 {
                animal.mood = Mood::Charge {
                    ticks_left: config::SHARK_CHASE_TICKS,
                };
                return;
            }
            // Around the swimmer, a little closer all the time.
            let flat = offset.xz();
            let around = flat.perp().normalize_or(Vec2::X);
            let inwards = flat.normalize_or_zero() * ((flat.length() - 6.0) / 6.0).clamp(-1.0, 1.0);
            (around + inwards, 0.7, offset.y)
        }
        Mood::Charge { ticks_left } => {
            *ticks_left -= 1;
            let reached = combat::within_melee(animal.position, player.position, 1.7);
            if player.swimming && reached {
                combat::hurt_player(&mut state.player, spec.damage, events);
                animal.mood = Mood::Flee {
                    ticks_left: seconds(8),
                };
                return;
            }
            if *ticks_left == 0 || !player.swimming {
                animal.mood = Mood::Flee {
                    ticks_left: seconds(4),
                };
                return;
            }
            (offset.xz(), 1.0, offset.y)
        }
    };
    turn(animal, goal);
    let speed = spec.speed * pace;
    let step = animal.facing * (speed * TICK_SECONDS);
    let to = animal.position.xz() + step;
    let floor = ground.height_at(to.x, to.y);
    let surface = state.tide_level();
    let (low, high) = (floor + 0.9, surface - 0.7);
    if high - low < 0.6 || floor < -config::SWIM_LIMIT - 3.0 {
        // Too shallow, or out into the open sea.
        animal.facing = animal.facing.rotate(Vec2::from_angle(0.12));
        return;
    }
    let climb = rise.clamp(-1.0, 1.0) * speed * 0.5 * TICK_SECONDS;
    let wanted = (animal.position.y + climb).clamp(low, high);
    // Rocks on the ground are passed in an arc.
    let y = animal.position.y + (wanted - animal.position.y).clamp(-0.08, 0.08);
    animal.position = Vec3::new(to.x, y, to.y);
}

/// Somewhere out of sight in the forest or on a meadow, away from the ship.
fn find_place(
    state: &GameState,
    roll: &mut impl FnMut() -> f32,
    ground: &impl Ground,
) -> Option<Vec3> {
    let range = config::ANIMAL_FAR - config::ANIMAL_NEAR;
    let way = Vec2::from_angle(roll() * TAU);
    let distance = config::ANIMAL_NEAR + roll() * range;
    let at = state.player.position.xz() + way * distance;
    let place = Vec3::new(at.x, ground.height_at(at.x, at.y), at.y);
    let lives = (config::TIDE_AMPLITUDE + 1.5..config::TREE_LINE).contains(&place.y)
        && slope(ground, place).length() < 0.6
        && ground.river_at(at.x, at.y).is_none()
        && at.distance(state.shipyard.position.xz()) > config::ANIMAL_SHY
        && (state.buildings.iter()).all(|b| b.cell.distance(at) > 15.0);
    lives.then_some(place)
}

fn live(
    state: &mut GameState,
    animal: &mut Animal,
    roll: &mut impl FnMut() -> f32,
    ground: &impl Ground,
    events: &mut Vec<GameEvent>,
) {
    let player = state.player.position;
    let offset = player.xz() - animal.position.xz();
    let distance = offset.length();
    let calm = matches!(animal.mood, Mood::Graze { .. } | Mood::Roam { .. });
    // Whoever sneaks gets closer.
    let running = state.player.velocity.xz().length() > config::WALK_SPEED + 0.5;
    let wary = if running { 1.6 } else { 1.0 };
    let alarmed = calm && distance < animal.kind.shyness() * wary;
    if alarmed {
        animal.mood = match animal.kind {
            AnimalKind::Deer => Mood::Flee {
                ticks_left: seconds(6),
            },
            AnimalKind::Boar => Mood::Threaten {
                ticks_left: config::BOAR_WARNING_TICKS,
            },
            AnimalKind::Shark | AnimalKind::Turtle => return,
        };
    }
    let spec = animal.kind.spec();
    let (goal, pace) = match &mut animal.mood {
        Mood::Graze { ticks_left } if *ticks_left > 1 => {
            *ticks_left -= 1;
            return;
        }
        Mood::Graze { .. } => {
            let way = Vec2::from_angle(roll() * TAU);
            let to = animal.position.xz() + way * (6.0 + 14.0 * roll());
            animal.mood = Mood::Roam {
                to,
                ticks_left: seconds(12),
            };
            return;
        }
        Mood::Roam { to, ticks_left } => {
            *ticks_left -= 1;
            let left = *to - animal.position.xz();
            if *ticks_left == 0 || left.length() < 0.6 {
                animal.mood = Mood::Graze {
                    ticks_left: seconds(5) + (roll() * 640.0) as u32,
                };
                return;
            }
            (left, config::ANIMAL_WALK)
        }
        Mood::Flee { ticks_left } => {
            *ticks_left -= 1;
            if *ticks_left == 0 {
                animal.mood = Mood::Graze {
                    ticks_left: seconds(3),
                };
                return;
            }
            (-offset, 1.0)
        }
        Mood::Threaten { ticks_left } => {
            *ticks_left -= 1;
            let warned = *ticks_left == 0;
            turn(animal, offset);
            if warned {
                // Who backs off is left alone.
                animal.mood = if distance < animal.kind.shyness() * 1.2 {
                    Mood::Charge {
                        ticks_left: seconds(5),
                    }
                } else {
                    Mood::Graze {
                        ticks_left: seconds(4),
                    }
                };
            }
            return;
        }
        Mood::Charge { ticks_left } => {
            *ticks_left -= 1;
            if combat::within_melee(animal.position, player, config::ENEMY_REACH) {
                combat::hurt_player(&mut state.player, spec.damage, events);
                animal.mood = Mood::Flee {
                    ticks_left: seconds(4),
                };
                return;
            }
            if *ticks_left == 0 || distance > config::BOAR_CHASE {
                animal.mood = Mood::Graze {
                    ticks_left: seconds(4),
                };
                return;
            }
            (offset, 1.0)
        }
    };
    turn(animal, goal);
    let around = Surroundings {
        ground,
        buildings: &state.buildings,
        ship: state.shipyard.position.xz(),
        nodes: &state.nodes,
        grid: &state.grid,
        landmarks: &state.landmarks,
        deepest: config::MAX_WADE_DEPTH,
    };
    let wanted = animal.facing * spec.speed * pace * TICK_SECONDS;
    let motion = around.allowed_motion(animal.position, wanted);
    let to = animal.position.xz() + motion;
    let height = ground.height_at(to.x, to.y);
    let wet = height < state.tide_level()
        || ground
            .river_at(to.x, to.y)
            .is_some_and(|r| r > height + 0.7);
    if wet || motion.length_squared() < wanted.length_squared() * 0.05 {
        // Not that way.
        animal.facing = animal.facing.rotate(Vec2::from_angle(0.9));
        if let Mood::Roam { ticks_left, .. } = &mut animal.mood {
            *ticks_left = 1;
        }
        return;
    }
    animal.position = Vec3::new(to.x, height, to.y);
}

/// Nobody turns on the spot.
fn turn(animal: &mut Animal, towards: Vec2) {
    let wanted = towards.normalize_or(animal.facing);
    animal.facing = (animal.facing + wanted * 0.12).normalize_or(wanted);
}

/// Whoever is hit and lives either runs or fights back.
pub fn hurt(animal: &mut Animal, amount: f32, events: &mut Vec<GameEvent>) {
    animal.hp -= amount;
    animal.mood = match animal.kind {
        AnimalKind::Deer | AnimalKind::Turtle => Mood::Flee {
            ticks_left: seconds(9),
        },
        AnimalKind::Boar | AnimalKind::Shark => Mood::Charge {
            ticks_left: seconds(7),
        },
    };
    events.push(GameEvent::Damaged {
        target: Target::Animal(animal.id),
        amount,
    });
}

/// Leaves meat and bones where animals died.
pub fn remove_dead(state: &mut GameState, events: &mut Vec<GameEvent>) {
    while let Some(index) = state.animals.iter().position(|animal| animal.hp <= 0.0) {
        let Animal {
            id, kind, position, ..
        } = state.animals.remove(index);
        events.push(GameEvent::AnimalKilled { id, kind });
        for (nth, &(kind, amount)) in kind.remains().iter().enumerate() {
            let beside = position + Vec3::new(0.6 * nth as f32, 0.0, 0.25 * nth as f32);
            state.spawn_pickup(Loot::Resource { kind, amount }, beside);
        }
    }
}
