use super::{departure, puzzles};
use crate::{
    config,
    model::{GameEvent, GameState, Loot, PlayerAction},
};

/// Takes the nearest pickup in reach; else uses what is there, or works on the ship. See
/// [`departure::work_on_ship`].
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
                inventory.add(kind, amount);
            }
            Loot::ShipPart(part) => {
                inventory.ship_parts.insert(part);
                puzzles::taken(state, part, events);
            }
            Loot::Supply { kind, amount } => {
                let owned = inventory.supplies.entry(kind).or_default();
                *owned = owned.saturating_add(amount);
            }
            Loot::Tool(tool, tier) => {
                inventory.add_tool(tool, tier);
                // Somebody with empty hands keeps it in them.
                if !tool.is_light()
                    && state.player.weapon().is_none_or(|held| held == tool)
                    && !matches!(state.player.action, PlayerAction::Attack { .. })
                {
                    state.player.held = Some(tool);
                }
            }
        }
        events.push(GameEvent::LootPickedUp(loot));
    } else if let Some(handle) = state.handle() {
        if let Err(reason) = puzzles::work(state, handle, events) {
            events.push(GameEvent::CommandRejected(reason));
        }
    } else if state.shipyard.position.distance(feet) <= config::SHIP_RANGE {
        departure::work_on_ship(state, events);
    }
}
