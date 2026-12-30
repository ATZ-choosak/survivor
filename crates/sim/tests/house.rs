//! Marking out and building houses.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Vec2, Vec3, Vec3Swizzles};
use sim::{config::*, *};

const GROUND: f32 = 1.0;

struct Flat;

impl Ground for Flat {
    fn height_at(&self, _x: f32, _z: f32) -> f32 {
        GROUND
    }
}

fn new_game() -> GameState {
    let at = Vec3::new(0.0, GROUND, 0.0);
    let far = Vec3::new(500.0, GROUND, 0.0);
    let mut state = GameState::new(1, at, far, |_| far);
    for kind in ResourceKind::ALL {
        state.player.inventory.resources.insert(kind, 200);
    }
    state
}

fn order(state: &mut GameState, command: PlayerCommand) -> Vec<GameEvent> {
    let input = PlayerInput {
        command: Some(command),
        ..Default::default()
    };
    let mut events = Vec::new();
    state.step(&input, &Flat, &mut events);
    events
}

fn walk(state: &mut GameState, yaw: f32, ticks: u32) {
    let input = PlayerInput {
        movement: Vec2::Y,
        yaw,
        ..Default::default()
    };
    for _ in 0..ticks {
        state.step(&input, &Flat, &mut Vec::new());
    }
}

/// Puts something up past the rules, from where the player stands now.
fn raise(state: &mut GameState, kind: BuildingKind, spot: Spot) -> EntityId {
    let id = state.allocate_id();
    state.buildings.push(Building {
        id,
        kind,
        spot,
        hp: kind.spec().max_hp,
        condition: Condition::Ready,
    });
    id
}

fn at(x: f32, base: f32, z: f32, yaw: f32) -> Spot {
    Spot {
        middle: Vec2::new(x, z),
        base: Some(base),
        yaw,
    }
}

/// A room of one storey around `z = -4`, with a way in from the south.
fn room(state: &mut GameState, entrance: BuildingKind) -> EntityId {
    let top = GROUND + 0.08;
    raise(
        state,
        BuildingKind::Foundation,
        at(0.0, top - FOUNDATION, -4.0, 0.0),
    );
    raise(state, BuildingKind::Wall, at(0.0, top, -5.5, 0.0));
    raise(state, BuildingKind::Wall, at(-1.5, top, -4.0, FRAC_PI_2));
    raise(state, BuildingKind::Wall, at(1.5, top, -4.0, FRAC_PI_2));
    let door = raise(state, entrance, at(0.0, top, -2.5, 0.0));
    raise(state, BuildingKind::Floor, at(0.0, top + STOREY, -4.0, 0.0));
    door
}

#[test]
fn a_blueprint_is_free_and_grows_with_every_piece_that_is_brought() {
    let mut state = new_game();
    let before = state.player.inventory.clone();
    // Stands freely, at any angle.
    let spot = Spot::on_ground(Vec2::new(0.3, -2.7), 0.7);
    let kind = BuildingKind::Wall;
    order(&mut state, PlayerCommand::Plan { kind, spot });
    assert_eq!(state.player.inventory, before);
    assert!(state.buildings.is_empty());
    let id = state.blueprints[0].id;
    let wanted: u32 = kind.spec().cost.iter().map(|(_, n)| n).sum();
    for n in 1..wanted {
        let events = order(&mut state, PlayerCommand::Supply(id));
        assert!(matches!(events[0], GameEvent::Supplied { .. }));
        let share = n as f32 / wanted as f32;
        assert!((state.blueprints[0].progress() - share).abs() < 1e-6);
    }
    let json = save::to_json(&state, 1).unwrap();
    assert_eq!(save::from_json(&json, 1).unwrap(), state);
    let events = order(&mut state, PlayerCommand::Supply(id));
    assert!(events.contains(&GameEvent::BuildingPlaced { id, kind }));
    assert!(state.blueprints.is_empty());
    assert_eq!(state.buildings[0].spot, spot);
    let paid = before.count(ResourceKind::Wood) - state.player.inventory.count(ResourceKind::Wood);
    assert_eq!(paid, 5);
}

#[test]
fn nothing_is_brought_without_material_or_from_afar_and_blueprints_block_nobody() {
    let mut state = new_game();
    let spot = Spot::on_ground(Vec2::new(0.0, -3.0), 0.0);
    let kind = BuildingKind::Wall;
    order(&mut state, PlayerCommand::Plan { kind, spot });
    let id = state.blueprints[0].id;
    let wood = state.player.inventory.resources.remove(&ResourceKind::Wood);
    let rejected = |reason| vec![GameEvent::CommandRejected(reason)];
    let events = order(&mut state, PlayerCommand::Supply(id));
    assert_eq!(events, rejected(Rejection::NotEnoughResources));
    walk(&mut state, 0.0, 3 * TICK_HZ);
    assert!(state.player.position.z < -10.0, "held up by a ghost");
    (state.player.inventory.resources).insert(ResourceKind::Wood, wood.unwrap());
    let events = order(&mut state, PlayerCommand::Supply(id));
    assert_eq!(events, rejected(Rejection::OutOfReach));
}

#[test]
fn taking_a_blueprint_away_gives_everything_back() {
    let mut state = new_game();
    let before = state.player.inventory.clone();
    let spot = Spot::on_ground(Vec2::new(0.0, -3.0), 0.0);
    let kind = BuildingKind::Door;
    order(&mut state, PlayerCommand::Plan { kind, spot });
    let id = state.blueprints[0].id;
    for _ in 0..4 {
        order(&mut state, PlayerCommand::Supply(id));
    }
    order(&mut state, PlayerCommand::Dismantle(id));
    assert!(state.blueprints.is_empty());
    assert_eq!(state.player.inventory, before);
}

/// What the player would get who looks at `target` with a piece in the hand.
fn aimed(state: &GameState, kind: BuildingKind, target: Vec3, yaw: f32) -> Spot {
    let eye = state.player.position + Vec3::Y * 1.65;
    let look = (target - eye).normalize();
    state.snapped(kind, eye, look, target.with_y(GROUND), yaw, &Flat)
}

#[test]
fn pieces_snap_to_what_stands_close_and_stay_free_elsewhere() {
    let mut state = new_game();
    let top = GROUND + 0.08;
    let first = aimed(
        &state,
        BuildingKind::Foundation,
        Vec3::new(0.4, 1.0, -3.1),
        0.3,
    );
    assert!((first.yaw - 0.3).abs() < 1e-6 && first.middle.distance(Vec2::new(0.4, -3.1)) < 1e-4);
    raise(&mut state, BuildingKind::Foundation, first);
    state
        .can_plan(BuildingKind::Wall, &first, &Flat)
        .unwrap_err();

    // Beside the first one, in line with it.
    let beside = first.place(Vec2::new(MODULE, 0.0));
    let close = Vec3::new(beside.x + 0.3, GROUND, beside.y + 0.2);
    let next = aimed(&state, BuildingKind::Foundation, close, 1.0);
    assert!(next.middle.distance(beside) < 1e-3, "{next:?}");
    let turn = (next.yaw - first.yaw).rem_euclid(FRAC_PI_2);
    assert!(turn.min(FRAC_PI_2 - turn) < 1e-3);
    assert_eq!(
        state.can_plan(BuildingKind::Foundation, &next, &Flat),
        Ok(())
    );

    // A wall on its edge.
    let edge = first.place(Vec2::new(0.0, 1.5));
    let wall = aimed(
        &state,
        BuildingKind::Wall,
        Vec3::new(edge.x, 2.2, edge.y),
        0.3,
    );
    assert!(wall.middle.distance(edge) < 1e-3, "{wall:?}");
    assert!((wall.base.unwrap() - top).abs() < 1e-3);
    assert_eq!(state.can_plan(BuildingKind::Wall, &wall, &Flat), Ok(()));
    raise(&mut state, BuildingKind::Wall, wall);
    assert_eq!(
        state.can_plan(BuildingKind::Wall, &wall, &Flat),
        Err(Rejection::Occupied)
    );
    // Not on top of the one that is there.
    let other = aimed(
        &state,
        BuildingKind::Wall,
        Vec3::new(edge.x, 2.2, edge.y),
        0.3,
    );
    assert!(other.middle.distance(edge) > 1.0 || other.base.unwrap() > top + 1.0);

    // Far from everything it goes where the player looks.
    state.player.position = Vec3::new(40.0, GROUND, 40.0);
    let free = aimed(
        &state,
        BuildingKind::Wall,
        Vec3::new(41.0, GROUND, 37.0),
        0.4,
    );
    assert_eq!(free, Spot::on_ground(Vec2::new(41.0, 37.0), 0.4));
    assert_eq!(state.can_plan(BuildingKind::Wall, &free, &Flat), Ok(()));
}

#[test]
fn a_whole_house_can_be_marked_out_and_built_from_the_ground_up() {
    let mut state = new_game();
    let kinds = [
        BuildingKind::Foundation,
        BuildingKind::Wall,
        BuildingKind::Roof,
        BuildingKind::Gable,
    ];
    let eye = Vec3::new(0.0, 2.65, 0.0);
    for (kind, target) in kinds.into_iter().zip([
        Vec3::new(0.0, 1.0, -3.2),
        Vec3::new(0.0, 2.4, -4.6),
        Vec3::new(0.0, 4.6, -3.0),
        Vec3::new(0.0, 4.6, -4.7),
    ]) {
        let look = (target - eye).normalize();
        let free = target.with_y(GROUND);
        let spot = state.snapped(kind, eye, look, free, 0.0, &Flat);
        assert_eq!(
            state.can_plan(kind, &spot, &Flat),
            Ok(()),
            "{kind:?} {spot:?}"
        );
        order(&mut state, PlayerCommand::Plan { kind, spot });
    }
    assert_eq!(state.blueprints.len(), 4);
    // The roof waits for its wall.
    state.player.position.z = -1.4;
    let ids: Vec<_> = state.blueprints.iter().map(|b| b.id).collect();
    let events = order(&mut state, PlayerCommand::Supply(ids[2]));
    assert_eq!(
        events,
        [GameEvent::CommandRejected(Rejection::NeedsSupport)]
    );
    for id in ids {
        for _ in 0..12 {
            order(&mut state, PlayerCommand::Supply(id));
        }
    }
    assert!(state.blueprints.is_empty(), "{:?}", state.blueprints);
    assert_eq!(state.buildings.len(), 4);
    let json = save::to_json(&state, 1).unwrap();
    assert_eq!(save::from_json(&json, 1).unwrap(), state);
}

#[test]
fn every_part_of_a_house_has_a_place() {
    for kind in BuildingKind::ALL {
        let mut state = new_game();
        let top = GROUND + 0.08;
        if kind != BuildingKind::Foundation {
            raise(
                &mut state,
                BuildingKind::Foundation,
                at(0.0, top - FOUNDATION, -4.0, 0.0),
            );
        }
        let spot = match kind.form() {
            Form::Thing | Form::Barrier => continue,
            Form::Foundation => at(0.0, top - FOUNDATION, -4.0, 0.0),
            Form::Side => at(0.0, top, -5.5, 0.0),
            Form::Pillar | Form::Stairs => aimed(&state, kind, Vec3::new(0.0, 1.5, -4.0), 0.0),
            Form::Floor | Form::Roof | Form::Gable => {
                raise(&mut state, BuildingKind::Wall, at(0.0, top, -5.5, 0.0));
                aimed(&state, kind, Vec3::new(0.0, 3.9, -5.0), 0.0)
            }
        };
        assert!(spot.base.is_some(), "{kind:?} found nothing to hold on to");
        assert_eq!(
            state.can_plan(kind, &spot, &Flat),
            Ok(()),
            "{kind:?} {spot:?}"
        );
    }
}

#[test]
fn walls_stop_from_both_sides_and_doors_let_through_once_open() {
    let mut state = new_game();
    let door = room(&mut state, BuildingKind::Door);
    walk(&mut state, 0.0, 2 * TICK_HZ);
    assert!(state.player.position.z > -2.5, "through a shut door");
    order(&mut state, PlayerCommand::Tend(door));
    walk(&mut state, 0.0, 2 * TICK_HZ);
    let inside = state.player.position;
    assert!((-5.1..-4.9).contains(&inside.z), "{inside}");
    assert!((inside.y - 1.08).abs() < 1e-3, "not on the floor");
    // Neither out of the sides.
    for yaw in [FRAC_PI_2, -FRAC_PI_2, 0.4] {
        walk(&mut state, yaw, 2 * TICK_HZ);
        assert!(state.player.position.x.abs() < 1.1);
        assert!(state.player.position.z > -5.2);
    }
    // Under a roof, nobody jumps through it.
    let jump = PlayerInput {
        jump: true,
        ..Default::default()
    };
    let mut highest: f32 = 0.0;
    for _ in 0..TICK_HZ {
        state.step(&jump, &Flat, &mut Vec::new());
        highest = highest.max(state.player.position.y);
    }
    assert!(highest + BODY_HEIGHT <= 1.08 + STOREY + 1e-3, "{highest}");
    assert!(state.is_roofed(state.player.position));
    assert!(state.is_sheltered());
}

#[test]
fn stairs_lead_up_and_down() {
    let mut state = new_game();
    let top = GROUND + 0.08;
    raise(
        &mut state,
        BuildingKind::Foundation,
        at(0.0, top - FOUNDATION, -4.0, 0.0),
    );
    raise(&mut state, BuildingKind::Stairs, at(0.0, top, -4.0, 0.0));
    raise(
        &mut state,
        BuildingKind::Floor,
        at(0.0, top + STOREY, -7.0, 0.0),
    );
    walk(&mut state, 0.0, 85);
    let up = state.player.position;
    assert!((up.y - (top + STOREY + SLAB)).abs() < 1e-3, "{up}");
    walk(&mut state, PI, 100);
    assert!((state.player.position.y - GROUND).abs() < 1e-3);
}

#[test]
fn what_stood_on_a_wall_falls_with_it() {
    let mut state = new_game();
    room(&mut state, BuildingKind::Doorway);
    state.player.position.x = 30.0;
    for building in &mut state.buildings {
        if building.kind == BuildingKind::Foundation {
            building.hp = 0.0;
        }
    }
    let mut events = Vec::new();
    state.step(&PlayerInput::default(), &Flat, &mut events);
    // The walls come to rest on the ground, which is just below them, and hold the ceiling.
    assert_eq!(state.buildings.len(), 5);
    for building in &mut state.buildings {
        if matches!(building.kind, BuildingKind::Wall | BuildingKind::Doorway) {
            building.hp = 0.0;
        }
    }
    state.step(&PlayerInput::default(), &Flat, &mut events);
    assert!(state.buildings.is_empty());
}

#[test]
fn old_saves_with_grid_cells_still_open() {
    let mut state = new_game();
    let cell = GridCell { x: 2, z: -3 };
    raise(&mut state, BuildingKind::Fence, Spot::of_cell(cell, 1));
    let json = save::to_json(&state, 1).unwrap();
    let start = json.find("\"spot\":").unwrap();
    let end = start + json[start..].find("\"hp\"").unwrap();
    let old = format!(
        "{}\"cell\":{{\"x\":2,\"z\":-3}},\"rotation\":1,{}",
        &json[..start],
        &json[end..]
    );
    let old = old.replace("\"blueprints\":[],", "");
    assert_eq!(save::from_json(&old, 1).unwrap(), state);
    assert_eq!(state.buildings[0].centre(), cell.centre());
    assert!(state.player.position.xz().is_finite());
}
