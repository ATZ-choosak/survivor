//! Stakes with a flag that the player makes and plants to find the way back. Nothing on the
//! island is shown on the screen by itself; only these are.

use glam::Vec3Swizzles;

use super::Ground;
use crate::{
    config,
    model::{GameEvent, GameState, Marker, Rejection, SupplyKind},
};

/// Drives one into the ground right in front of the player.
pub fn plant(
    state: &mut GameState,
    ground: &impl Ground,
    events: &mut Vec<GameEvent>,
) -> Result<(), Rejection> {
    if state.player.inventory.supply(SupplyKind::Marker) == 0 {
        return Err(Rejection::NoMarkers);
    }
    if state.markers.len() >= config::MARKER_MAX {
        return Err(Rejection::TooManyMarkers);
    }
    let player = &state.player;
    let (sin, cos) = player.yaw.sin_cos();
    let ahead = glam::Vec3::new(-sin, 0.0, -cos) * config::MARKER_AHEAD;
    let at = player.position + ahead;
    let position = at.with_y(ground.height_at(at.x, at.z));
    let dry = position.y > state.sea_at(position)
        && ground
            .river_at(at.x, at.z)
            .is_none_or(|level| level <= position.y);
    let level = (position.y - player.position.y).abs() <= config::MARKER_AHEAD;
    if state.below().is_some() || !player.grounded || player.swimming || !dry || !level {
        return Err(Rejection::BadGround);
    }
    let close =
        |marker: &Marker| marker.position.xz().distance(position.xz()) < config::MARKER_SPACING;
    if state.markers.iter().any(close) {
        return Err(Rejection::Occupied);
    }
    // The lowest number that is free, so that they stay small.
    let number = (1..)
        .find(|number| state.markers.iter().all(|m| m.number != *number))
        .unwrap_or(1);
    if let Some(left) = (state.player.inventory.supplies).get_mut(&SupplyKind::Marker) {
        *left -= 1;
    }
    state.markers.push(Marker { number, position });
    events.push(GameEvent::MarkerPlanted(number));
    Ok(())
}

/// Pulls one out again to use it somewhere else.
pub fn take(
    state: &mut GameState,
    number: u32,
    events: &mut Vec<GameEvent>,
) -> Result<(), Rejection> {
    let index = (state.markers.iter())
        .position(|marker| marker.number == number)
        .ok_or(Rejection::NothingToDo)?;
    let distance = state.markers[index]
        .position
        .distance(state.player.position);
    if distance > config::MARKER_REACH {
        return Err(Rejection::OutOfReach);
    }
    state.markers.remove(index);
    let supplies = &mut state.player.inventory.supplies;
    let owned = supplies.entry(SupplyKind::Marker).or_default();
    *owned = owned.saturating_add(1);
    events.push(GameEvent::MarkerTaken(number));
    Ok(())
}
