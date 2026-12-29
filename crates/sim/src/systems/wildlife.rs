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
        && state.animals.len() < config::ANIMALS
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
    for index in 0..state.animals.len() {
        let mut animal = state.animals[index].clone();
        if animal.hp > 0.0 {
            live(state, &mut animal, &mut roll, ground, events);
            state.animals[index] = animal;
        }
    }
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
        AnimalKind::Deer => Mood::Flee {
            ticks_left: seconds(9),
        },
        AnimalKind::Boar => Mood::Charge {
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
