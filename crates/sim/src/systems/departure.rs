//! Work on the ship, and the end of a run: holding it, and leaving.

use glam::Vec3Swizzles;

use crate::{
    config,
    model::{GameEvent, GameState, Rejection, RunState, ShipUpgrade, Shipyard},
};

/// What the next piece of work on the ship is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShipWork {
    InstallParts,
    Repair,
    BuildSlipway,
    Depart,
}

impl GameState {
    /// What interacting with the ship does now. `None` if parts are missing or it is leaving.
    pub fn ship_work(&self) -> Option<ShipWork> {
        let ship = &self.shipyard;
        if ship.slipway && !self.player.inventory.ship_parts.is_empty() {
            return Some(ShipWork::InstallParts);
        }
        if ship.hp < config::SHIP_MAX_HP {
            return Some(ShipWork::Repair);
        }
        if !ship.slipway {
            return Some(ShipWork::BuildSlipway);
        }
        match self.run {
            RunState::Surviving if ship.is_complete() => Some(ShipWork::Depart),
            RunState::Surviving
            | RunState::Departing { .. }
            | RunState::Escaped
            | RunState::Dead => None,
        }
    }
}

/// How long the countdown of this ship takes.
pub fn duration(ship: &Shipyard) -> u32 {
    if ship.upgrades.contains(&ShipUpgrade::Windlass) {
        config::WINDLASS_DEPARTURE_TICKS
    } else {
        config::DEPARTURE_TICKS
    }
}

pub fn work_on_ship(state: &mut GameState, events: &mut Vec<GameEvent>) {
    let Some(work) = state.ship_work() else {
        return;
    };
    let dark = state.is_beacon_dark();
    let ship = &mut state.shipyard;
    let inventory = &mut state.player.inventory;
    let paid = match work {
        ShipWork::InstallParts => {
            while let Some(part) = inventory.ship_parts.pop_first() {
                ship.installed.insert(part);
                events.push(GameEvent::ShipPartInstalled(part));
            }
            true
        }
        ShipWork::Repair => {
            let paid = inventory.pay(config::SHIP_REPAIR_COST);
            if paid {
                ship.hp = (ship.hp + config::SHIP_REPAIR).min(config::SHIP_MAX_HP);
                events.push(GameEvent::ShipRepaired);
            }
            paid
        }
        ShipWork::BuildSlipway => {
            let paid = inventory.pay(config::SLIPWAY_COST);
            if paid {
                ship.slipway = true;
                events.push(GameEvent::SlipwayBuilt);
            }
            paid
        }
        ShipWork::Depart if dark => {
            events.push(GameEvent::CommandRejected(Rejection::BeaconDark));
            return;
        }
        ShipWork::Depart => {
            state.run = RunState::Departing {
                ticks_left: duration(ship),
            };
            events.push(GameEvent::DepartureStarted);
            true
        }
    };
    // The last part is what everybody waited for.
    if work == ShipWork::InstallParts && state.ship_work() == Some(ShipWork::Depart) {
        work_on_ship(state, events);
    }
    if !paid {
        events.push(GameEvent::CommandRejected(Rejection::NotEnoughResources));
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
