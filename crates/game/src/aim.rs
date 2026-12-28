//! What the player is looking at, and what a press would do there.
//!
//! The rules themselves live in `sim`. These copies only choose what to show; a test compares
//! them with what the simulation really does.

use glam::{Vec2, Vec3, Vec3Swizzles};
use sim::{
    Building, BuildingKind, GameState, GridCell, Loot, RunState,
    config::{self, BUILD_RANGE, BUILDING_CELL},
};
use worldgen::Heightmap;

use crate::camera::Camera;

/// The cell under the crosshair, or the furthest one in reach along the view.
pub fn cell(camera: &Camera, map: &Heightmap) -> GridCell {
    const STEP: f32 = 0.1;
    // The middle of the cell has to be in range, and it is up to half a diagonal further.
    const REACH: f32 = BUILD_RANGE - 0.71 * BUILDING_CELL;
    let direction = camera.forward();
    let mut at = camera.position;
    let start = at.xz();
    // Looking up or down never leads further away, so this bounds the walk as well.
    for _ in 0..200 {
        let next = at + direction * STEP;
        if next.xz().distance(start) > REACH {
            break;
        }
        at = next;
        if at.y <= map.height_at(at.x, at.z) {
            break;
        }
    }
    if direction.y > 0.0 {
        let ahead = Vec2::new(camera.yaw.sin(), -camera.yaw.cos()) * REACH;
        at = Vec3::new(start.x + ahead.x, at.y, start.y + ahead.y);
    }
    GridCell::containing(at.x, at.z)
}

/// Height of a building as far as aiming at it is concerned.
fn height(kind: BuildingKind) -> f32 {
    match kind {
        BuildingKind::Fence => 1.2,
        BuildingKind::SpikeTrap => 0.5,
        BuildingKind::Torch => 1.7,
    }
}

/// The nearest building under the crosshair that is close enough to be worth naming.
pub fn building<'a>(
    camera: &Camera,
    buildings: &'a [Building],
    map: &Heightmap,
) -> Option<&'a Building> {
    const REACH: f32 = BUILD_RANGE + BUILDING_CELL;
    let direction = camera.forward();
    buildings
        .iter()
        .filter_map(|building| {
            let centre = building.cell.centre();
            let ground = map.height_at(centre.x, centre.y);
            let half = BUILDING_CELL / 2.0;
            let min = Vec3::new(centre.x - half, ground - 0.5, centre.y - half);
            let max = min + Vec3::new(BUILDING_CELL, 0.5 + height(building.kind), BUILDING_CELL);
            let distance = ray_box(camera.position, direction, min, max)?;
            (distance <= REACH).then_some((building, distance))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(building, _)| building)
}

/// Distance along a ray to a box, 0 from inside it.
fn ray_box(origin: Vec3, direction: Vec3, min: Vec3, max: Vec3) -> Option<f32> {
    // Division by zero gives infinities, which compare the right way.
    let a = (min - origin) / direction;
    let b = (max - origin) / direction;
    let enter = a.min(b).max_element().max(0.0);
    let leave = a.max(b).min_element();
    (enter <= leave).then_some(enter)
}

/// What the interact key would do right now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Interaction {
    PickUp(Loot),
    InstallParts,
    RepairShip,
    Depart,
    /// At the ship, but nothing can be done.
    PartsMissing,
}

/// The same order as in `sim`: pickups first, then the ship.
pub fn interaction(state: &GameState) -> Option<Interaction> {
    let feet = state.player.position;
    let nearest = state
        .pickups
        .iter()
        .map(|pickup| (pickup.loot, pickup.position.distance(feet)))
        .filter(|&(_, distance)| distance <= config::PICKUP_RANGE)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((loot, _)) = nearest {
        return Some(Interaction::PickUp(loot));
    }
    let ship = &state.shipyard;
    if ship.position.distance(feet) > config::SHIP_RANGE {
        return None;
    }
    if !state.player.inventory.ship_parts.is_empty() {
        return Some(Interaction::InstallParts);
    }
    if !ship.is_complete() {
        return Some(Interaction::PartsMissing);
    }
    if ship.hp < config::SHIP_MAX_HP {
        return Some(Interaction::RepairShip);
    }
    match state.run {
        RunState::Surviving => Some(Interaction::Depart),
        RunState::Departing { .. } | RunState::Escaped | RunState::Dead => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{collision::Terrain, world::Generated};
    use sim::{GameEvent, PlayerInput, ShipPart};
    use std::sync::LazyLock;

    static WORLD: LazyLock<crate::world::World> =
        LazyLock::new(|| Generated::new(1).unwrap().world);

    fn state() -> GameState {
        let sites = &WORLD.sites;
        GameState::new(1, sites.spawn, sites.ship, |kind| sites.boss(kind))
    }

    #[test]
    fn the_aimed_cell_is_ahead_and_in_reach() {
        let map = &WORLD.map;
        let feet = WORLD.sites.spawn;
        for i in 0..64 {
            let yaw = i as f32 * 0.7;
            for pitch in [-1.5, -0.8, -0.3, 0.0, 0.6, 1.5] {
                let camera = Camera::new(feet + Vec3::Y * 1.65, yaw, pitch);
                let centre = cell(&camera, map).centre();
                let offset = centre - feet.xz();
                assert!(offset.length() <= BUILD_RANGE, "{offset}");
                if pitch > -0.3 {
                    let ahead = Vec2::new(yaw.sin(), -yaw.cos());
                    assert!(offset.normalize().dot(ahead) > 0.8, "{offset} at {yaw}");
                }
            }
        }
    }

    #[test]
    fn the_nearest_building_under_the_crosshair_is_found() {
        let map = &WORLD.map;
        let feet = WORLD.sites.spawn;
        let near = GridCell::containing(feet.x + 3.0, feet.z);
        let buildings: Vec<_> = [near.x + 1, near.x, near.x - 6]
            .into_iter()
            .enumerate()
            .map(|(i, x)| Building {
                id: sim::EntityId(i as u32),
                kind: BuildingKind::Fence,
                cell: GridCell { x, z: near.z },
                rotation: 0,
                hp: 50.0,
            })
            .collect();
        let eye = feet + Vec3::Y * 1.65;
        let centre = near.centre();
        let target = Vec3::new(centre.x, map.height_at(centre.x, centre.y) + 0.5, centre.y);
        let level = Camera::facing(eye, target);
        let pitch = (target - eye).normalize().y.asin();
        let camera = Camera::new(eye, level.yaw, pitch);
        assert_eq!(building(&camera, &buildings, map).unwrap().cell, near);
        let away = Camera::new(eye, level.yaw + 1.6, 0.0);
        assert!(building(&away, &buildings, map).is_none());
    }

    #[test]
    fn the_prompt_agrees_with_what_the_key_does() {
        let map = &WORLD.map;
        let press = |state: &GameState| {
            let mut state = state.clone();
            let mut events = Vec::new();
            let input = PlayerInput {
                interact: true,
                ..Default::default()
            };
            state.step(&input, &Terrain(map), &mut events);
            events
        };
        let mut state = state();
        state.player.position = state.shipyard.position + Vec3::X * 2.0;
        assert_eq!(interaction(&state), Some(Interaction::PartsMissing));
        assert!(press(&state).is_empty());

        state.player.inventory.ship_parts.insert(ShipPart::Sail);
        assert_eq!(interaction(&state), Some(Interaction::InstallParts));
        assert_eq!(
            press(&state)[0],
            GameEvent::ShipPartInstalled(ShipPart::Sail)
        );

        let loot = Loot::ShipPart(ShipPart::Engine);
        state.spawn_pickup(loot, state.player.position);
        assert_eq!(interaction(&state), Some(Interaction::PickUp(loot)));
        assert_eq!(press(&state)[0], GameEvent::LootPickedUp(loot));

        state.pickups.clear();
        state.player.inventory.ship_parts.clear();
        state.shipyard.installed.extend(ShipPart::ALL);
        assert_eq!(interaction(&state), Some(Interaction::Depart));
        assert_eq!(press(&state)[0], GameEvent::DepartureStarted);

        state.shipyard.hp -= 1.0;
        assert_eq!(interaction(&state), Some(Interaction::RepairShip));
        state.player.position.x += 20.0;
        assert_eq!(interaction(&state), None);
    }
}
