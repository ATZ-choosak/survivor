//! The mechanisms that hold the stolen parts, and what working on them sets off.

use glam::Vec3;

use super::{
    Ground,
    cave_env::{self, Handle, Mark},
    combat, explore, random,
};
use crate::{
    config,
    model::{
        BossState, GameEvent, GameState, Loot, Puzzle, Rejection, Rockfall, RunState, ShipPart,
        Zone,
    },
};

impl GameState {
    /// The numbers that open the hold of the wreck. The purser wrote them down.
    pub fn code(&self) -> [u8; 3] {
        let mut left = self.world_seed.wrapping_mul(0x9E37_79B9) >> 8;
        [0; 3].map(|_| {
            let number = left % u32::from(config::DIAL_MAX);
            left /= u32::from(config::DIAL_MAX);
            // Never 1, which is where the dials are found.
            (number as u8).max(1) + 1
        })
    }

    /// The order in which the valves of the cave have to be turned, as indices of its devices.
    pub fn valve_order(&self) -> [usize; 3] {
        const ORDERS: [[usize; 3]; 5] = [[0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
        ORDERS[(self.world_seed.wrapping_mul(0x85EB_CA6B) >> 16) as usize % ORDERS.len()]
    }
}

/// Uses what is in reach; see [`GameState::handle`].
pub fn work(
    state: &mut GameState,
    handle: Handle,
    events: &mut Vec<GameEvent>,
) -> Result<(), Rejection> {
    state.can_use(handle)?;
    let at = state.player.position;
    match handle {
        Handle::Note(note) => {
            state.notes.insert(note);
            events.push(GameEvent::NoteFound(note));
        }
        Handle::Entrance(zone) => cave_env::enter(state, zone, events),
        Handle::Exit(zone) => cave_env::leave(state, zone, events),
        Handle::Cavern(index) => explore::enter(state, index, events),
        Handle::WayOut(index) => explore::leave(state, index, events),
        Handle::Chest(index) => explore::search(state, index, events),
        Handle::Drink => explore::drink(state, events),
        Handle::Crack(zone) => {
            if let Some(lair) = state.lair_mut(zone) {
                lair.cracked = false;
            }
            events.push(GameEvent::WallBroken(zone));
            state.make_noise(at, config::LOUD_NOISE);
        }
        Handle::Device(zone, index) => {
            state.make_noise(at, config::DEVICE_NOISE);
            turn(state, zone, index, events);
        }
        Handle::Hoist => {
            state.player.inventory.pay(config::HOIST_COST);
            advance(
                state,
                Zone::Forest,
                Puzzle::Hoisting {
                    ticks_left: config::HOIST_TICKS,
                },
                events,
            );
        }
    }
    Ok(())
}

fn advance(state: &mut GameState, zone: Zone, puzzle: Puzzle, events: &mut Vec<GameEvent>) {
    if let Some(lair) = state.lair_mut(zone) {
        lair.puzzle = puzzle;
        events.push(GameEvent::PuzzleAdvanced(zone, puzzle));
    }
}

fn turn(state: &mut GameState, zone: Zone, index: usize, events: &mut Vec<GameEvent>) {
    let (code, order) = (state.code(), state.valve_order());
    let at = state.player.position;
    let Some(lair) = state.lair_mut(zone) else {
        return;
    };
    events.push(GameEvent::DeviceUsed(zone));
    match &mut lair.puzzle {
        Puzzle::Dials { set } => {
            set[index] = set[index] % config::DIAL_MAX + 1;
            if *set == code {
                advance(state, zone, Puzzle::Hoist, events);
            }
        }
        Puzzle::Valves { turned } => {
            if order[usize::from(*turned)] != index {
                // Turning the last one again changes nothing.
                let again = *turned > 0 && order[usize::from(*turned) - 1] == index;
                if !again {
                    *turned = 0;
                    events.push(GameEvent::PuzzleFailed(zone));
                    state.make_noise(at, config::LOUD_NOISE);
                }
                return;
            }
            *turned += 1;
            if usize::from(*turned) == order.len() {
                state.make_noise(at, config::LOUD_NOISE);
                let puzzle = Puzzle::Draining {
                    ticks_left: config::DRAIN_TICKS,
                };
                advance(state, zone, puzzle, events);
            }
        }
        Puzzle::Switches { on } => {
            on[index] = true;
            let all = on.iter().all(|on| *on);
            state.make_noise(at, config::LOUD_NOISE);
            if all {
                release(state, zone, events);
                advance(state, zone, Puzzle::Unsealed, events);
            }
        }
        Puzzle::Hoist
        | Puzzle::Hoisting { .. }
        | Puzzle::Draining { .. }
        | Puzzle::Unsealed
        | Puzzle::Collapsing { .. }
        | Puzzle::Solved => {}
    }
}

/// Puts the part of a lair where it can be taken.
fn release(state: &mut GameState, zone: Zone, events: &mut Vec<GameEvent>) {
    if let (Some(plan), Some(part)) = (cave_env::plan(zone), zone.part()) {
        state.spawn_pickup(Loot::ShipPart(part), plan.mark(Mark::Part));
        events.push(GameEvent::DeviceUsed(zone));
    }
}

/// Reacts to a part being picked up.
pub fn taken(state: &mut GameState, part: ShipPart, events: &mut Vec<GameEvent>) {
    let unsealed = (state.lair(Zone::Ruins)).is_some_and(|lair| lair.puzzle == Puzzle::Unsealed);
    if part == ShipPart::Engine && unsealed {
        let puzzle = Puzzle::Collapsing {
            ticks_left: config::COLLAPSE_TICKS,
        };
        advance(state, Zone::Ruins, puzzle, events);
    }
}

pub fn step(state: &mut GameState, ground: &impl Ground, events: &mut Vec<GameEvent>) {
    for zone in Zone::LAIRS {
        let Some(lair) = state.lair_mut(zone) else {
            continue;
        };
        match &mut lair.puzzle {
            Puzzle::Hoisting { ticks_left } if *ticks_left > 1 => {
                *ticks_left -= 1;
                // It can be heard in the whole ship.
                if let Some(plan) = cave_env::plan(zone) {
                    state.make_noise(plan.mark(Mark::Hoist), config::LOUD_NOISE);
                }
            }
            Puzzle::Draining { ticks_left } if *ticks_left > 1 => *ticks_left -= 1,
            Puzzle::Hoisting { .. } | Puzzle::Draining { .. } => {
                release(state, zone, events);
                advance(state, zone, Puzzle::Solved, events);
            }
            Puzzle::Collapsing { ticks_left } if *ticks_left > 1 => {
                *ticks_left -= 1;
                let falls = ticks_left.is_multiple_of(config::ROCKFALL_EVERY);
                if falls && state.below() == Some(zone) {
                    drop_rock(state, ground);
                }
            }
            Puzzle::Collapsing { .. } => bury(state, zone, events),
            Puzzle::Dials { .. }
            | Puzzle::Hoist
            | Puzzle::Valves { .. }
            | Puzzle::Switches { .. }
            | Puzzle::Unsealed
            | Puzzle::Solved => {}
        }
    }
    for rock in &mut state.rocks {
        rock.ticks_left -= 1;
        if rock.ticks_left == 0 {
            events.push(GameEvent::RocksFell);
            let hit = combat::within_melee(rock.at, state.player.position, config::ROCKFALL_RADIUS);
            if hit && !state.player.is_dodging() {
                combat::wound(&mut state.player, config::ROCKFALL_DAMAGE, events);
            }
        }
    }
    state.rocks.retain(|rock| rock.ticks_left > 0);
}

/// Loosens rocks near where the player is heading.
fn drop_rock(state: &mut GameState, ground: &impl Ground) {
    let spread = Vec3::new(
        random(&mut state.rng) - 0.5,
        0.0,
        random(&mut state.rng) - 0.5,
    ) * 7.0;
    let ahead = state.player.velocity.with_y(0.0) * 0.8;
    let at = state.player.position + ahead + spread;
    state.rocks.push(Rockfall {
        at: at.with_y(
            ground
                .height_at(at.x, at.z)
                .min(state.player.position.y + 1.0),
        ),
        ticks_left: config::ROCKFALL_TICKS,
    });
}

/// The end of the temple, its lord, and whoever is still inside.
fn bury(state: &mut GameState, zone: Zone, events: &mut Vec<GameEvent>) {
    if let Some(lair) = state.lair_mut(zone) {
        lair.puzzle = Puzzle::Solved;
        lair.open = false;
    }
    events.push(GameEvent::TempleFell);
    for boss in &mut state.bosses {
        if boss.kind.zone() == zone && boss.state != BossState::Defeated {
            boss.hp = 0.0;
            boss.state = BossState::Defeated;
            events.push(GameEvent::BossDefeated(boss.kind));
        }
    }
    if state.below() == Some(zone) && state.run == RunState::Surviving {
        state.player.hp = 0.0;
    }
    state
        .pickups
        .retain(|p| cave_env::lair_at(p.position) != Some(zone));
    state.rocks.clear();
}
