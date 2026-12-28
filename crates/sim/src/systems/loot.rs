use super::departure;
use crate::{
    config,
    model::{GameEvent, GameState, Loot},
};

/// Takes the nearest pickup in reach; with none in reach, works on the ship: installs carried
/// parts, then repairs it or sets off.
pub fn interact(state: &mut GameState, events: &mut Vec<GameEvent>) {
    let feet = state.player.position;
    let nearest = state
        .pickups
        .iter()
        .enumerate()
        .map(|(index, pickup)| (index, pickup.position.distance_squared(feet)))
        .filter(|&(_, distance)| distance <= config::PICKUP_RANGE * config::PICKUP_RANGE)
        .min_by(|a, b| a.1.total_cmp(&b.1));

    let inventory = &mut state.player.inventory;
    if let Some((index, _)) = nearest {
        let loot = state.pickups.remove(index).loot;
        match loot {
            Loot::Resource { kind, amount } => {
                let owned = inventory.resources.entry(kind).or_default();
                *owned = owned.saturating_add(amount);
            }
            Loot::ShipPart(part) => {
                inventory.ship_parts.insert(part);
            }
        }
        events.push(GameEvent::LootPickedUp(loot));
    } else if state.shipyard.position.distance(feet) <= config::SHIP_RANGE {
        while let Some(part) = inventory.ship_parts.pop_first() {
            state.shipyard.installed.insert(part);
            events.push(GameEvent::ShipPartInstalled(part));
        }
        departure::prepare(state, events);
    }
}
