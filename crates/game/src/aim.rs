//! What the player is looking at, and what a press would do there.
//!
//! The rules themselves live in `sim`. These copies only choose what to show; a test compares
//! them with what the simulation really does.

use glam::{Vec2, Vec3, Vec3Swizzles};
use sim::{
    Building, BuildingKind, Condition, EntityId, GameState, GridCell, Handle, HerbKind, Loot,
    Marker, Operation, Patch, RunState, ShipWork, Station, ToolKind,
    config::{self, BUILD_RANGE, BUILDING_CELL, Cost},
};
use worldgen::Heightmap;

use crate::{camera::Camera, meadow};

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
        BuildingKind::Fence | BuildingKind::ThornFence => 1.6,
        BuildingKind::SpikeTrap | BuildingKind::SteelTrap | BuildingKind::PitchMoat => 0.4,
        BuildingKind::Torch | BuildingKind::Spotlight | BuildingKind::Bait => 1.8,
        BuildingKind::Campfire | BuildingKind::Tripwire | BuildingKind::NoiseAlarm => 0.8,
        BuildingKind::Bench | BuildingKind::CartographyTable | BuildingKind::Hammock => 1.1,
        BuildingKind::Forge | BuildingKind::Tent | BuildingKind::Generator => 1.8,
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

/// The nearest marker close enough to be pulled out.
pub fn marker(state: &GameState) -> Option<&Marker> {
    let away = |marker: &Marker| marker.position.distance(state.player.position);
    (state.markers.iter())
        .filter(|marker| away(marker) <= config::MARKER_REACH)
        .min_by(|a, b| away(a).total_cmp(&away(b)))
}

/// What the use key would do right now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    /// Handed to the simulation as it is.
    Interact(Interaction),
    /// A blow with the hammer.
    Repair(EntityId, BuildingKind),
    Tend(EntityId, BuildingKind, Operation, Cost),
    Open(Station),
    Gather(Patch, HerbKind),
}

/// What interacting does in the simulation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Interaction {
    PickUp(Loot),
    /// Pages, ways in and out, and the mechanisms in the lairs.
    Use(Handle),
    Ship(ShipWork),
    /// At the ship, but nothing can be done.
    PartsMissing,
}

/// Things to pick up go first, then the building under the crosshair, then the ship.
pub fn action(camera: &Camera, state: &GameState, map: &Heightmap) -> Option<Action> {
    let near = interaction(state);
    if let Some(found @ (Interaction::PickUp(_) | Interaction::Use(_))) = near {
        return Some(Action::Interact(found));
    }
    let at = state.player.position.xz();
    let aimed = building(camera, &state.buildings, map)
        .filter(|building| building.cell.centre().distance(at) <= BUILD_RANGE);
    if let Some(building) = aimed {
        let Building { id, kind, .. } = *building;
        let operation =
            (building.operation()).map(|(operation, cost)| Action::Tend(id, kind, operation, cost));
        // What does not work is seen to before what is only damaged. H always repairs.
        let urgent = match building.condition {
            Condition::Spent => true,
            Condition::Ready | Condition::Active { .. } => kind == BuildingKind::PitchMoat,
        };
        if urgent && operation.is_some() {
            return operation;
        }
        let has_hammer = (state.player.inventory.tools).contains_key(&ToolKind::Hammer);
        if building.hp < kind.spec().max_hp && has_hammer {
            return Some(Action::Repair(id, kind));
        }
        if operation.is_some() {
            return operation;
        }
        if let Some(station) = kind.station() {
            return Some(Action::Open(station));
        }
    }
    near.map(Action::Interact)
        .or_else(|| herb(camera, state, map).map(|(patch, kind)| Action::Gather(patch, kind)))
}

/// The small plant next to the crosshair, if it is in reach and has not been picked.
fn herb(camera: &Camera, state: &GameState, map: &Heightmap) -> Option<(Patch, HerbKind)> {
    /// How far from the middle of the view a plant may be, in metres.
    const NEAR: f32 = 0.55;
    if state.below().is_some() {
        return None;
    }
    let feet = state.player.position.xz();
    let here = Patch::containing(feet);
    let ahead = camera.forward();
    let mut best = None;
    let mut nearest = NEAR;
    for i in 0..25 {
        let patch = Patch {
            x: here.x + i % 5 - 2,
            z: here.z + i / 5 - 2,
        };
        let Some((kind, place)) = meadow::herb_in(map, state.shipyard.position, patch) else {
            continue;
        };
        let offset = place + Vec3::Y * 0.25 - camera.position;
        let aside = (offset - ahead * offset.dot(ahead).max(0.0)).length();
        let covered = || {
            let mut cells = state.buildings.iter().map(|building| building.cell);
            cells.any(|cell| cell.distance(place.xz()) < meadow::MARGIN)
        };
        let far = place.xz().distance(feet) > config::GATHER_REACH;
        if aside < nearest && !far && !state.is_picked(patch) && !covered() {
            nearest = aside;
            best = Some((patch, kind));
        }
    }
    best
}

/// The same order as in `sim`: pickups first, then handles, then the ship.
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
    if let Some(handle) = state.handle() {
        return Some(Interaction::Use(handle));
    }
    if state.shipyard.position.distance(feet) > config::SHIP_RANGE {
        return None;
    }
    match (state.ship_work(), state.run) {
        (Some(work), _) => Some(Interaction::Ship(work)),
        (None, RunState::Surviving) => Some(Interaction::PartsMissing),
        (None, RunState::Departing { .. } | RunState::Escaped | RunState::Dead) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{collision::Terrain, world::Generated};
    use sim::{Condition, GameEvent, PlayerInput, ResourceKind, ShipPart};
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
                condition: Condition::Ready,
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
        let ship = |work| Some(Interaction::Ship(work));
        let mut state = state();
        state.player.position = state.shipyard.position + Vec3::X * 2.0;
        for kind in ResourceKind::ALL {
            state.player.inventory.resources.insert(kind, 99);
        }
        state.player.inventory.ship_parts.insert(ShipPart::Sail);
        assert_eq!(interaction(&state), ship(ShipWork::Repair));
        assert_eq!(press(&state), [GameEvent::ShipRepaired]);

        state.shipyard.hp = config::SHIP_MAX_HP;
        assert_eq!(interaction(&state), ship(ShipWork::BuildSlipway));
        assert_eq!(press(&state), [GameEvent::SlipwayBuilt]);

        state.shipyard.slipway = true;
        assert_eq!(interaction(&state), ship(ShipWork::InstallParts));
        let installed = GameEvent::ShipPartInstalled(ShipPart::Sail);
        assert_eq!(press(&state), [installed]);

        let loot = Loot::ShipPart(ShipPart::Engine);
        state.spawn_pickup(loot, state.player.position);
        assert_eq!(interaction(&state), Some(Interaction::PickUp(loot)));
        assert_eq!(press(&state)[0], GameEvent::LootPickedUp(loot));

        state.pickups.clear();
        state.player.inventory.ship_parts.clear();
        assert_eq!(interaction(&state), Some(Interaction::PartsMissing));
        assert!(press(&state).is_empty());
        state.shipyard.installed.extend(ShipPart::ALL);
        assert_eq!(interaction(&state), ship(ShipWork::Depart));
        assert_eq!(press(&state)[0], GameEvent::DepartureStarted);

        state.player.position.x += 20.0;
        assert_eq!(interaction(&state), None);
    }

    #[test]
    fn plants_can_be_picked_once_until_they_are_back() {
        let map = &WORLD.map;
        let mut state = state();
        let ship = state.shipyard.position;
        let here = Patch::containing(ship.xz());
        let (patch, kind, place) = (0..40_000)
            .map(|i| Patch {
                x: here.x + i % 200 - 100,
                z: here.z + i / 200 - 100,
            })
            .find_map(|patch| {
                let (kind, place) = meadow::herb_in(map, ship, patch)?;
                Some((patch, kind, place))
            })
            .expect("something grows around the ship");
        state.player.position = place + Vec3::X * 1.5;
        let eye = state.player.position + Vec3::Y * 1.65;
        let target = place + Vec3::Y * 0.25;
        let pitch = (target - eye).normalize().y.asin();
        let camera = Camera::new(eye, Camera::facing(eye, target).yaw, pitch);
        let aimed = action(&camera, &state, map);
        assert_eq!(aimed, Some(Action::Gather(patch, kind)));

        let input = PlayerInput {
            command: Some(sim::PlayerCommand::Gather(patch, kind)),
            ..Default::default()
        };
        let mut events = Vec::new();
        state.step(&input, &Terrain(map), &mut events);
        assert!(events.contains(&GameEvent::Gathered(kind)));
        assert_ne!(action(&camera, &state, map), aimed);
        let level = Camera::new(eye, camera.yaw, 0.0);
        assert_eq!(action(&level, &state, map), None, "only what is looked at");
    }

    #[test]
    fn the_use_key_repairs_tends_and_opens_what_is_aimed_at() {
        let map = &WORLD.map;
        let mut state = state();
        let feet = WORLD.sites.spawn;
        state.player.position = feet;
        let cell = GridCell::containing(feet.x + 3.0, feet.z);
        let centre = cell.centre();
        let target = Vec3::new(centre.x, map.height_at(centre.x, centre.y) + 0.3, centre.y);
        let eye = feet + Vec3::Y * 1.65;
        let pitch = (target - eye).normalize().y.asin();
        let camera = Camera::new(eye, Camera::facing(eye, target).yaw, pitch);
        let id = EntityId(0);
        let kind = BuildingKind::Campfire;
        state.buildings.push(Building {
            id,
            kind,
            cell,
            rotation: 0,
            hp: 10.0,
            condition: Condition::Spent,
        });
        let tend = matches!(action(&camera, &state, map), Some(Action::Tend(..)));
        assert!(tend, "without a hammer there is no repair");
        let hammer = (ToolKind::Hammer, sim::ToolTier::Wood);
        state.player.inventory.tools.extend([hammer]);
        let tend = matches!(action(&camera, &state, map), Some(Action::Tend(..)));
        assert!(tend, "lighting a fire comes before mending it");
        state.buildings[0].condition = Condition::Active {
            ticks_left: kind.active_ticks(),
        };
        let repair = Some(Action::Repair(id, kind));
        assert_eq!(action(&camera, &state, map), repair);
        state.buildings[0].hp = kind.spec().max_hp;
        let open = Some(Action::Open(Station::Campfire));
        assert_eq!(action(&camera, &state, map), open);
    }
}
