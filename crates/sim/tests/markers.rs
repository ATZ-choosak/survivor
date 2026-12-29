//! Planting stakes to find the way back.

use glam::Vec3;
use sim::{config::*, save, *};

struct Meadow;

impl Ground for Meadow {
    /// Level land with the sea in the west.
    fn height_at(&self, x: f32, _z: f32) -> f32 {
        if x < -20.0 { -1.0 } else { 1.0 }
    }
}

fn run(state: &mut GameState, command: Option<PlayerCommand>) -> Vec<GameEvent> {
    let input = PlayerInput {
        command,
        ..Default::default()
    };
    let mut events = Vec::new();
    state.step(&input, &Meadow, &mut events);
    events
}

fn game(markers: u32) -> GameState {
    let ship = Vec3::new(0.0, 1.0, 100.0);
    let mut state = GameState::new(7, Vec3::Y, ship, |_| Vec3::Z * 10_000.0);
    run(&mut state, None);
    (state.player.inventory.supplies).insert(SupplyKind::Marker, markers);
    state
}

const PLANT: Option<PlayerCommand> = Some(PlayerCommand::PlantMarker);

#[test]
fn markers_are_planted_ahead_and_taken_back() {
    let mut state = game(1);
    assert_eq!(run(&mut state, PLANT), [GameEvent::MarkerPlanted(1)]);
    let at = state.markers[0].position;
    assert!((at - Vec3::new(0.0, 1.0, -MARKER_AHEAD)).length() < 1e-3);
    assert_eq!(state.player.inventory.supply(SupplyKind::Marker), 0);
    let none = GameEvent::CommandRejected(Rejection::NoMarkers);
    assert_eq!(run(&mut state, PLANT), [none]);

    let json = save::to_json(&state, 1).unwrap();
    assert_eq!(save::from_json(&json, 1).unwrap().markers, state.markers);

    state.player.position.x = 50.0;
    let far = GameEvent::CommandRejected(Rejection::OutOfReach);
    let take = Some(PlayerCommand::TakeMarker(1));
    assert_eq!(run(&mut state, take), [far]);
    state.player.position.x = 0.0;
    assert_eq!(run(&mut state, take), [GameEvent::MarkerTaken(1)]);
    assert!(state.markers.is_empty());
    assert_eq!(state.player.inventory.supply(SupplyKind::Marker), 1);
}

#[test]
fn numbers_are_reused_and_limited() {
    let mut state = game(100);
    for i in 0..MARKER_MAX {
        state.player.position.x = i as f32 * (MARKER_SPACING + 0.5);
        let planted = GameEvent::MarkerPlanted(i as u32 + 1);
        assert_eq!(run(&mut state, PLANT), [planted]);
    }
    state.player.position.x = 200.0;
    let full = GameEvent::CommandRejected(Rejection::TooManyMarkers);
    assert_eq!(run(&mut state, PLANT), [full]);
    state.markers.remove(2);
    assert_eq!(run(&mut state, PLANT), [GameEvent::MarkerPlanted(3)]);
}

#[test]
fn markers_need_room_and_dry_land() {
    let mut state = game(9);
    run(&mut state, PLANT);
    let taken = GameEvent::CommandRejected(Rejection::Occupied);
    assert_eq!(run(&mut state, PLANT), [taken]);
    state.player.position = Vec3::new(-19.9, 1.0, 0.0);
    state.player.yaw = std::f32::consts::FRAC_PI_2;
    let input = PlayerInput {
        yaw: state.player.yaw,
        command: PLANT,
        ..Default::default()
    };
    let mut events = Vec::new();
    state.step(&input, &Meadow, &mut events);
    assert_eq!(events, [GameEvent::CommandRejected(Rejection::BadGround)]);
    assert_eq!(state.markers.len(), 1);
}

#[test]
fn a_fire_and_a_little_wood_are_enough_to_make_them() {
    let recipe = Recipe::Supply(SupplyKind::Marker);
    assert!(Recipe::ALL.contains(&recipe));
    let spec = recipe.spec().unwrap();
    assert_eq!((spec.station, spec.part), (Station::Campfire, None));
    assert_eq!(spec.note, None);
}
