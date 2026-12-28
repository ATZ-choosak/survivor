//! The end of a run: repairing the complete ship, holding it, and leaving.

use glam::Vec3Swizzles;

use crate::{
    config,
    model::{GameEvent, GameState, Rejection, RunState},
};

/// Repairs the complete ship, or starts the countdown if it is whole.
pub fn prepare(state: &mut GameState, events: &mut Vec<GameEvent>) {
    let ship = &mut state.shipyard;
    if !ship.is_complete() {
        return;
    }
    if ship.hp < config::SHIP_MAX_HP {
        if state.player.inventory.pay(config::SHIP_REPAIR_COST) {
            ship.hp = (ship.hp + config::SHIP_REPAIR).min(config::SHIP_MAX_HP);
            events.push(GameEvent::ShipRepaired);
        } else {
            events.push(GameEvent::CommandRejected(Rejection::NotEnoughResources));
        }
        return;
    }
    match state.run {
        RunState::Surviving => {
            state.run = RunState::Departing {
                ticks_left: config::DEPARTURE_TICKS,
            };
            events.push(GameEvent::DepartureStarted);
        }
        RunState::Departing { .. } | RunState::Escaped | RunState::Dead => {}
    }
}

/// Counts down. Runs last in a tick, so a ship or player lost in it does not escape.
pub fn step(state: &mut GameState, events: &mut Vec<GameEvent>) {
    let RunState::Departing { ticks_left } = state.run else {
        return;
    };
    if state.shipyard.hp <= 0.0 {
        state.shipyard.hp = 0.0;
        state.run = RunState::Surviving;
        events.push(GameEvent::DepartureFailed);
        return;
    }
    let ticks_left = ticks_left.saturating_sub(1);
    let to_ship = state.player.position.xz() - state.shipyard.position.xz();
    state.run = if ticks_left == 0 && to_ship.length() <= config::BOARDING_RANGE {
        events.push(GameEvent::Escaped);
        RunState::Escaped
    } else {
        RunState::Departing { ticks_left }
    };
}
