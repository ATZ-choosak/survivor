//! Animals: they live around the player, wherever that is, and mind their own business.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, Vec3Swizzles};
use rand_chacha::{ChaCha8Rng, rand_core::SeedableRng};

use super::{
    Ground, combat,
    movement::{Surroundings, slope},
    random, tribe,
};
use crate::{
    config::{self, TICK_SECONDS, seconds},
    model::{
        Animal, AnimalKind, DayPhase, Enemy, GameEvent, GameState, Loot, Manner, Mood, Target,
    },
};

pub fn step(state: &mut GameState, ground: &impl Ground, events: &mut Vec<GameEvent>) {
    let player = state.player.position;
    // From below, the forest is out of sight and stands still.
    if state.below().is_some() {
        return;
    }
    state.animals.retain(|animal| {
        let gone = if animal.kind == AnimalKind::Fish {
            config::FISH_GONE
        } else {
            config::ANIMAL_GONE
        };
        animal.position.distance(player) < gone
    });
    tribe::step(state, ground);
    // Chance of their own, so that they change nothing about the nights of a run.
    let mut rng = ChaCha8Rng::seed_from_u64((u64::from(state.world_seed) << 40) ^ state.tick);
    let mut roll = || random(&mut rng);
    if state.tick.is_multiple_of(seconds(2).into())
        && count(state, |kind| {
            !kind.swims() && kind.manner() != Manner::Warder
        }) < config::ANIMALS
        && let Some(position) = find_place(state, &mut roll, ground)
        && let Some(kind) = who_lives_here(state, position, &mut roll, ground)
    {
        settle(state, kind, position, seconds(4));
        if kind == AnimalKind::Wolf && count(state, |k| k == kind) < kind.most() {
            let at = position.xz() + Vec2::from_angle(roll() * TAU) * 2.5;
            let beside = Vec3::new(at.x, ground.height_at(at.x, at.y), at.y);
            if beside.y > state.tide_level() {
                settle(state, kind, beside, seconds(5));
            }
        }
    }
    if state.tick.is_multiple_of(seconds(1).into())
        && count(state, |k| k.swims() && k != AnimalKind::Fish) < config::SEA_ANIMALS
        && let Some(position) = find_water(state, &mut roll, ground)
    {
        let sharks = count(state, |kind| kind == AnimalKind::Shark);
        let kind = if roll() < 0.45 && sharks < config::SHARKS {
            AnimalKind::Shark
        } else {
            AnimalKind::Turtle
        };
        settle(state, kind, position, 1);
    }
    if state.tick.is_multiple_of(u64::from(seconds(1) / 4))
        && count(state, |kind| kind == AnimalKind::Fish) < config::FISH
        && let Some(position) = find_shoal(state, &mut roll, ground)
    {
        settle(state, AnimalKind::Fish, position, 1);
    }
    for index in 0..state.animals.len() {
        let mut animal = state.animals[index].clone();
        if animal.hp > 0.0 {
            if animal.kind == AnimalKind::Fish {
                dart(state, &mut animal, &mut roll, ground);
            } else if animal.kind.manner() == Manner::Warder {
                tribe::dwell(state, &mut animal, &mut roll, ground, events);
            } else if animal.kind.swims() {
                swim(state, &mut animal, &mut roll, ground, events);
            } else {
                live(state, &mut animal, &mut roll, ground, events);
            }
            state.animals[index] = animal;
        }
    }
}

fn settle(state: &mut GameState, kind: AnimalKind, position: Vec3, ticks_left: u32) {
    let id = state.allocate_id();
    state.animals.push(Animal {
        id,
        kind,
        position,
        facing: Vec2::from_angle(id.0 as f32),
        hp: kind.spec().max_hp,
        mood: Mood::Graze { ticks_left },
        home: None,
    });
}

/// Chooses among the animals that like this place.
fn who_lives_here(
    state: &GameState,
    place: Vec3,
    roll: &mut impl FnMut() -> f32,
    ground: &impl Ground,
) -> Option<AnimalKind> {
    let high = place.y > config::GOAT_HEIGHT;
    let shore = place.y < config::TIDE_AMPLITUDE + 4.0
        || (0..8).any(|i| {
            let at = place.xz() + Vec2::from_angle(i as f32 * TAU / 8.0) * config::ALLIGATOR_SHORE;
            ground.river_at(at.x, at.y).is_some()
        });
    let night = hunting_time(state);
    // Nobody dangerous on the first day, apart from boars.
    let settled_in = state.day_night.day > 1;
    let swims = ground.river_at(place.x, place.z).is_some();
    let share = |kind: AnimalKind| {
        let enough = count(state, |k| k == kind) >= kind.most();
        if enough || (swims && kind != AnimalKind::Alligator) {
            return 0.0;
        }
        match kind {
            AnimalKind::Deer if high => 1.0,
            AnimalKind::Deer => 5.0,
            AnimalKind::Boar if high => 0.0,
            AnimalKind::Boar => 2.5,
            AnimalKind::Goat if high => 6.0,
            AnimalKind::Goat => 0.0,
            AnimalKind::Bear if settled_in => 1.0,
            AnimalKind::Wolf if settled_in && night => 4.0,
            AnimalKind::Wolf if settled_in => 1.0,
            AnimalKind::Alligator if settled_in && shore => 4.0,
            AnimalKind::Bear | AnimalKind::Wolf | AnimalKind::Alligator => 0.0,
            AnimalKind::Fox => 2.0,
            AnimalKind::Rabbit => 3.5,
            AnimalKind::Shark | AnimalKind::Turtle | AnimalKind::Fish => 0.0,
            // These have homes.
            AnimalKind::Masked | AnimalKind::Shaman | AnimalKind::Chief | AnimalKind::Frozen => 0.0,
        }
    };
    let mut left = roll() * AnimalKind::ALL.map(share).iter().sum::<f32>();
    for kind in AnimalKind::ALL {
        left -= share(kind);
        if left < 0.0 {
            return Some(kind);
        }
    }
    None
}

/// Whether it is dark enough for wolves.
fn hunting_time(state: &GameState) -> bool {
    match state.day_night.phase {
        DayPhase::Day => false,
        DayPhase::Night => true,
    }
}

/// Whether the creatures of the night are after the player. Animals stay out of that.
fn is_beset(state: &GameState) -> bool {
    let player = state.player.position;
    let near = |enemy: &Enemy| enemy.position.distance(player) < config::WOLF_NIGHT;
    state.enemies.iter().any(near)
}

/// It minds whoever comes closer than this now.
fn notices(kind: AnimalKind, night: bool) -> f32 {
    if kind == AnimalKind::Wolf && night {
        config::WOLF_NIGHT
    } else {
        kind.shyness()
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
        animal.mood = match animal.kind.manner() {
            Manner::Hunter | Manner::Proud | Manner::Warder => Mood::Threaten {
                ticks_left: config::SHARK_CIRCLES_TICKS,
            },
            Manner::Shy => Mood::Flee {
                ticks_left: seconds(5),
            },
        };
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
        // Only those with a home do that.
        Mood::Strike { .. } => return,
        Mood::Charge { ticks_left } => {
            *ticks_left -= 1;
            let reached =
                combat::within_melee(animal.position, player.position, animal.kind.reach());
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

/// The height of the surface and of the ground, where there is enough water for a fish.
fn shoal_at(state: &GameState, at: Vec2, ground: &impl Ground) -> Option<(f32, f32)> {
    let floor = ground.height_at(at.x, at.y);
    let surface = state.water_at(Vec3::new(at.x, floor, at.y), ground);
    let depth = surface - floor;
    // Beyond that nobody would see them.
    (config::FISH_DEPTH..9.0)
        .contains(&depth)
        .then_some((surface, floor))
}

/// Somewhere in a river or in shallow water around the player.
fn find_shoal(
    state: &GameState,
    roll: &mut impl FnMut() -> f32,
    ground: &impl Ground,
) -> Option<Vec3> {
    (0..4).find_map(|_| {
        let way = Vec2::from_angle(roll() * TAU);
        let range = config::FISH_FAR - config::FISH_NEAR;
        let at = state.player.position.xz() + way * (config::FISH_NEAR + roll() * range);
        let (surface, floor) = shoal_at(state, at, ground)?;
        let y = floor + (surface - floor) * (0.3 + 0.35 * roll());
        Some(Vec3::new(at.x, y.max(surface - 1.6), at.y))
    })
}

/// The life of a fish: it stands in the water, goes somewhere else, and is gone in a moment if
/// somebody comes too close too fast.
fn dart(
    state: &GameState,
    animal: &mut Animal,
    roll: &mut impl FnMut() -> f32,
    ground: &impl Ground,
) {
    let player = &state.player;
    let offset = (player.position - animal.position).xz();
    let distance = offset.length();
    let moves = player.velocity.xz().length() > config::WALK_SPEED * 0.6;
    let notices = if moves || player.swimming {
        animal.kind.shyness()
    } else {
        config::FISH_CALM
    };
    if player.depth > 0.0 && distance < notices && !matches!(animal.mood, Mood::Flee { .. }) {
        animal.mood = Mood::Flee {
            ticks_left: seconds(2),
        };
    }
    let (goal, pace) = match &mut animal.mood {
        Mood::Roam { to, ticks_left } if *ticks_left > 1 => {
            *ticks_left -= 1;
            let left = *to - animal.position.xz();
            if left.length() < 0.4 {
                *ticks_left = 1;
            }
            (left, 0.16)
        }
        Mood::Flee { ticks_left } if *ticks_left > 1 => {
            *ticks_left -= 1;
            (-offset, 0.3 + 0.7 * *ticks_left as f32 / seconds(2) as f32)
        }
        Mood::Graze { ticks_left } if *ticks_left > 1 => {
            *ticks_left -= 1;
            return;
        }
        Mood::Roam { .. } => {
            animal.mood = Mood::Graze {
                ticks_left: seconds(1) + (roll() * 200.0) as u32,
            };
            return;
        }
        Mood::Graze { .. }
        | Mood::Flee { .. }
        | Mood::Threaten { .. }
        | Mood::Charge { .. }
        | Mood::Strike { .. } => {
            let way = Vec2::from_angle(roll() * TAU) * (2.0 + 4.0 * roll());
            animal.mood = Mood::Roam {
                to: animal.position.xz() + way,
                ticks_left: seconds(8),
            };
            return;
        }
    };
    turn(animal, goal);
    let to =
        animal.position.xz() + animal.facing * (animal.kind.spec().speed * pace * TICK_SECONDS);
    let Some((surface, floor)) = shoal_at(state, to, ground) else {
        // Along the bank.
        animal.facing = animal.facing.rotate(Vec2::from_angle(0.35));
        return;
    };
    let y = animal.position.y.min(surface - 0.18).max(floor + 0.14);
    animal.position = Vec3::new(to.x, y, to.y);
}

/// Somewhere out of sight in the forest, on a meadow or in a river, away from the ship.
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
        && at.distance(state.shipyard.position.xz()) > config::ANIMAL_SHY
        && (state.buildings.iter()).all(|b| b.distance(at) > 15.0);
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
    let notices = notices(animal.kind, hunting_time(state));
    let manner = animal.kind.manner();
    let minds = manner == Manner::Shy || !is_beset(state);
    if calm && minds && distance < notices * wary {
        animal.mood = match manner {
            Manner::Shy => Mood::Flee {
                ticks_left: seconds(6),
            },
            Manner::Proud => Mood::Threaten {
                ticks_left: config::BOAR_WARNING_TICKS,
            },
            Manner::Hunter | Manner::Warder => Mood::Threaten {
                ticks_left: config::HUNTER_WARNING_TICKS,
            },
        };
    }
    let crawls = animal.kind == AnimalKind::Alligator;
    let chase = match animal.kind {
        AnimalKind::Alligator => config::ALLIGATOR_CHASE,
        AnimalKind::Wolf => config::WOLF_CHASE,
        AnimalKind::Deer
        | AnimalKind::Boar
        | AnimalKind::Shark
        | AnimalKind::Turtle
        | AnimalKind::Goat
        | AnimalKind::Bear
        | AnimalKind::Fox
        | AnimalKind::Rabbit
        | AnimalKind::Fish
        | AnimalKind::Masked
        | AnimalKind::Shaman
        | AnimalKind::Chief
        | AnimalKind::Frozen => config::BOAR_CHASE,
    };
    let spec = animal.kind.spec();
    let (goal, pace) = match &mut animal.mood {
        Mood::Graze { ticks_left } if *ticks_left > 1 => {
            *ticks_left -= 1;
            return;
        }
        Mood::Graze { .. } => {
            let way = Vec2::from_angle(roll() * TAU);
            let to =
                animal.position.xz() + way * (6.0 + 14.0 * roll()) * if crawls { 0.4 } else { 1.0 };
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
                animal.mood = if distance < notices * 1.2 {
                    Mood::Charge {
                        ticks_left: if manner == Manner::Hunter {
                            seconds(8)
                        } else {
                            seconds(5)
                        },
                    }
                } else {
                    Mood::Graze {
                        ticks_left: seconds(4),
                    }
                };
            }
            return;
        }
        // Only those with a home do that.
        Mood::Strike { .. } => return,
        Mood::Charge { ticks_left } => {
            *ticks_left -= 1;
            if combat::within_melee(animal.position, player, animal.kind.reach()) {
                combat::hurt_player(&mut state.player, spec.damage, events);
                // Hunters soon come back.
                animal.mood = Mood::Flee {
                    ticks_left: seconds(if manner == Manner::Hunter { 2 } else { 4 }),
                };
                return;
            }
            if *ticks_left == 0 || distance > chase {
                animal.mood = Mood::Graze {
                    ticks_left: seconds(4),
                };
                return;
            }
            (offset, 1.0)
        }
    };
    turn(animal, goal);
    stride(state, animal, spec.speed * pace, ground);
}

/// A step ahead, if there is a way.
pub fn stride(state: &GameState, animal: &mut Animal, speed: f32, ground: &impl Ground) {
    let crawls = animal.kind == AnimalKind::Alligator;
    let around = Surroundings {
        ground,
        buildings: &state.buildings,
        ship: state.shipyard.position.xz(),
        nodes: &state.nodes,
        grid: &state.grid,
        landmarks: &state.landmarks,
        deepest: config::MAX_WADE_DEPTH,
    };
    let wanted = animal.facing * speed * TICK_SECONDS;
    let motion = around.allowed_motion(animal.position, wanted);
    let to = animal.position.xz() + motion;
    let height = ground.height_at(to.x, to.y);
    let river = ground.river_at(to.x, to.y);
    let wet = height < state.tide_level() || river.is_some_and(|r| r > height + 0.7);
    if wet && !crawls || motion.length_squared() < wanted.length_squared() * 0.05 {
        // Not that way.
        animal.facing = animal.facing.rotate(Vec2::from_angle(0.9));
        if let Mood::Roam { ticks_left, .. } = &mut animal.mood {
            *ticks_left = 1;
        }
        return;
    }
    let mut y = height;
    if crawls {
        let surface = river.unwrap_or(f32::MIN).max(state.tide_level());
        y = y.max(surface - config::ALLIGATOR_FLOATS);
    }
    animal.position = Vec3::new(to.x, y, to.y);
}

/// Nobody turns on the spot.
pub fn turn(animal: &mut Animal, towards: Vec2) {
    let wanted = towards.normalize_or(animal.facing);
    animal.facing = (animal.facing + wanted * 0.12).normalize_or(wanted);
}

/// Whoever is hit and lives either runs or fights back.
pub fn hurt(animal: &mut Animal, amount: f32, events: &mut Vec<GameEvent>) {
    animal.hp -= amount;
    animal.mood = match animal.kind.manner() {
        Manner::Shy => Mood::Flee {
            ticks_left: seconds(9),
        },
        Manner::Proud | Manner::Hunter => Mood::Charge {
            ticks_left: seconds(7),
        },
        // The heavy ones do not let go of a blow that has begun.
        Manner::Warder => match (animal.kind, animal.mood) {
            (AnimalKind::Chief | AnimalKind::Frozen, Mood::Strike { .. }) => animal.mood,
            _ => Mood::Charge {
                ticks_left: seconds(1) / 2,
            },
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
            id,
            kind,
            position,
            home,
            ..
        } = state.animals.remove(index);
        events.push(GameEvent::AnimalKilled { id, kind });
        if let Some(home) = home
            && let Some(landmark) = state.landmarks.get_mut(home.landmark as usize)
        {
            landmark.fallen |= 1 << home.slot;
        }
        if kind == AnimalKind::Fish {
            // It is on the spear, or in the hands. Nobody dives for it.
            for &(kind, amount) in kind.remains() {
                state.player.inventory.add(kind, amount);
                let loot = Loot::Resource { kind, amount };
                events.push(GameEvent::LootPickedUp(loot));
            }
            continue;
        }
        for (nth, &(kind, amount)) in kind.remains().iter().enumerate() {
            let beside = position + Vec3::new(0.6 * nth as f32, 0.0, 0.25 * nth as f32);
            state.spawn_pickup(Loot::Resource { kind, amount }, beside);
        }
    }
}
