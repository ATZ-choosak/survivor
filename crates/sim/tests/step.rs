use glam::{Vec2, Vec3};
use sim::{config::*, save, *};

struct Plane {
    /// Rise per metre along +x.
    slope: f32,
}

impl Ground for Plane {
    fn height_at(&self, x: f32, _z: f32) -> f32 {
        self.slope * x
    }
}

const FLAT: Plane = Plane { slope: 0.0 };
const SHIP: Vec3 = Vec3::new(0.0, 0.0, 100.0);
const FORWARD: PlayerInput = PlayerInput {
    movement: Vec2::Y,
    yaw: 0.0,
    sprint: false,
    jump: false,
    dodge: false,
    attack: false,
    interact: false,
};
const INTERACT: PlayerInput = PlayerInput {
    movement: Vec2::ZERO,
    interact: true,
    ..FORWARD
};
/// Faces +x.
const EAST: PlayerInput = PlayerInput {
    yaw: -std::f32::consts::FRAC_PI_2,
    ..FORWARD
};

fn new_game() -> GameState {
    GameState::new(7, Vec3::ZERO, SHIP, |_| Vec3::ZERO)
}

fn run(
    state: &mut GameState,
    input: PlayerInput,
    ground: &impl Ground,
    ticks: u32,
) -> Vec<GameEvent> {
    let mut events = Vec::new();
    for _ in 0..ticks {
        state.step(&input, ground, &mut events);
    }
    events
}

fn assert_near(actual: f32, expected: f32, tolerance: f32) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} is not within {tolerance} of {expected}"
    );
}

#[test]
fn directions_follow_yaw() {
    let after_one_second = |movement, yaw| {
        let mut state = new_game();
        run(
            &mut state,
            PlayerInput {
                movement,
                yaw,
                ..FORWARD
            },
            &FLAT,
            TICK_HZ,
        );
        state.player.position
    };
    let left = std::f32::consts::FRAC_PI_2;
    for (movement, yaw, expected) in [
        (Vec2::Y, 0.0, Vec3::NEG_Z),
        (Vec2::X, 0.0, Vec3::X),
        (Vec2::Y, left, Vec3::NEG_X),
        (Vec2::X, left, Vec3::NEG_Z),
    ] {
        let position = after_one_second(movement, yaw);
        assert!(
            position.distance(expected * WALK_SPEED) < 1e-3,
            "{movement} at yaw {yaw} went to {position}"
        );
    }
}

#[test]
fn diagonal_is_as_fast_as_straight() {
    let mut state = new_game();
    let diagonal = PlayerInput {
        movement: Vec2::ONE,
        ..FORWARD
    };
    run(&mut state, diagonal, &FLAT, TICK_HZ);
    assert_near(state.player.position.length(), WALK_SPEED, 1e-3);
}

#[test]
fn sprint_drains_stamina_then_falls_back_to_walking() {
    let sprint = PlayerInput {
        sprint: true,
        ..FORWARD
    };
    let mut state = new_game();
    run(&mut state, sprint, &FLAT, TICK_HZ);
    assert_near(-state.player.position.z, SPRINT_SPEED, 1e-3);
    assert_near(
        state.player.stamina,
        PLAYER_MAX_STAMINA - SPRINT_STAMINA_PER_SECOND,
        1e-3,
    );

    run(&mut state, sprint, &FLAT, 10 * TICK_HZ);
    assert!(state.player.stamina >= 0.0);
    let before = state.player.position;
    run(&mut state, sprint, &FLAT, TICK_HZ);
    assert_near(state.player.position.distance(before), WALK_SPEED, 1e-3);

    run(&mut state, PlayerInput::default(), &FLAT, 20 * TICK_HZ);
    assert_eq!(state.player.stamina, PLAYER_MAX_STAMINA);
}

#[test]
fn holding_sprint_while_standing_is_free() {
    let mut state = new_game();
    let input = PlayerInput {
        sprint: true,
        ..PlayerInput::default()
    };
    run(&mut state, input, &FLAT, TICK_HZ);
    assert_eq!(state.player.stamina, PLAYER_MAX_STAMINA);
}

#[test]
fn jump_rises_and_lands_once() {
    let mut state = new_game();
    run(&mut state, PlayerInput::default(), &FLAT, 1);
    assert!(state.player.grounded);
    let jump = PlayerInput {
        jump: true,
        ..PlayerInput::default()
    };
    run(&mut state, jump, &FLAT, 1);
    assert!(!state.player.grounded);

    let mut peak = 0.0_f32;
    let mut airborne = 1;
    while !state.player.grounded {
        // Jumping again in the air must do nothing.
        run(&mut state, jump, &FLAT, 1);
        peak = peak.max(state.player.position.y);
        airborne += 1;
        assert!(airborne < 2 * TICK_HZ, "never landed");
    }
    assert_near(peak, JUMP_SPEED * JUMP_SPEED / (2.0 * GRAVITY), 0.1);
    assert_eq!(state.player.position.y, 0.0);
}

#[test]
fn gentle_slopes_are_walked_without_leaving_the_ground() {
    for slope in [0.8, -0.8] {
        let ground = Plane { slope };
        let mut state = new_game();
        state.player.position = Vec3::new(10.0 * slope.signum(), 8.0, 0.0);
        run(&mut state, PlayerInput::default(), &ground, 1);
        for _ in 0..TICK_HZ {
            run(&mut state, EAST, &ground, 1);
            assert!(state.player.grounded);
            let p = state.player.position;
            assert_eq!(p.y, ground.height_at(p.x, p.z));
        }
    }
}

#[test]
fn cliffs_block_walking_and_jumping_up_but_allow_sliding_along() {
    let cliff = Plane { slope: 2.0 };
    let mut state = new_game();
    state.player.position = Vec3::new(5.0, 10.0, 0.0);
    let climb = PlayerInput { jump: true, ..EAST };
    run(&mut state, climb, &cliff, 5 * TICK_HZ);
    assert_near(state.player.position.x, 5.0, 1e-3);

    let diagonal = PlayerInput {
        yaw: -std::f32::consts::FRAC_PI_4,
        ..FORWARD
    };
    run(&mut state, diagonal, &cliff, TICK_HZ);
    assert_near(state.player.position.x, 5.0, 0.01);
    assert!(state.player.position.z < -3.0, "did not slide along");
}

#[test]
fn deep_water_stops_the_player_but_never_traps_them() {
    // Ground falls away toward -x; the sea level moves with the tide.
    let shore = Plane { slope: 0.1 };
    let west = PlayerInput {
        yaw: std::f32::consts::FRAC_PI_2,
        ..FORWARD
    };
    let mut state = new_game();
    run(&mut state, west, &shore, 60 * TICK_HZ);
    // High tide pushes the limit inland; low tide lets the player out furthest.
    let furthest = -(TIDE_AMPLITUDE + MAX_WADE_DEPTH) / shore.slope;
    assert!(
        state.player.position.x >= furthest - 0.1,
        "walked out to sea"
    );
    assert!(state.player.position.x < 0.0);

    let before = state.player.position.x;
    run(&mut state, EAST, &shore, TICK_HZ);
    assert_near(state.player.position.x - before, WALK_SPEED, 0.01);
}

#[test]
fn day_and_night_change_on_the_exact_tick() {
    let mut state = new_game();
    let idle = PlayerInput::default();
    assert!(run(&mut state, idle, &FLAT, DAY_TICKS - 1).is_empty());
    assert_eq!(state.day_night.phase, DayPhase::Day);
    assert_eq!(
        run(&mut state, idle, &FLAT, 1),
        [GameEvent::PhaseChanged {
            day: 1,
            phase: DayPhase::Night
        }]
    );
    assert!(run(&mut state, idle, &FLAT, NIGHT_TICKS - 1).is_empty());
    assert_eq!(
        run(&mut state, idle, &FLAT, 1),
        [GameEvent::PhaseChanged {
            day: 2,
            phase: DayPhase::Day
        }]
    );
    assert_eq!(state.tick, u64::from(DAY_TICKS + NIGHT_TICKS));
}

#[test]
fn interact_takes_only_the_nearest_reachable_pickup() {
    let wood = Loot::Resource {
        kind: ResourceKind::Wood,
        amount: 3,
    };
    let stone = Loot::Resource {
        kind: ResourceKind::Stone,
        amount: 1,
    };
    let mut state = new_game();
    state.spawn_pickup(stone, Vec3::X * 2.0);
    state.spawn_pickup(wood, Vec3::X);
    let far = state.spawn_pickup(wood, Vec3::X * (PICKUP_RANGE + 0.1));

    assert!(run(&mut state, PlayerInput::default(), &FLAT, 1).is_empty());
    assert_eq!(
        run(&mut state, INTERACT, &FLAT, 1),
        [GameEvent::LootPickedUp(wood)]
    );
    assert_eq!(
        run(&mut state, INTERACT, &FLAT, 5),
        [GameEvent::LootPickedUp(stone)]
    );
    let resources = &state.player.inventory.resources;
    assert_eq!(resources[&ResourceKind::Wood], 3);
    assert_eq!(resources[&ResourceKind::Stone], 1);
    assert_eq!(state.pickups.len(), 1);
    assert_eq!(state.pickups[0].id, far);
}

#[test]
fn carried_part_is_installed_only_at_the_ship() {
    let mut state = new_game();
    state.spawn_pickup(Loot::ShipPart(ShipPart::Rudder), Vec3::ZERO);
    run(&mut state, INTERACT, &FLAT, 2);
    assert_eq!(state.shipyard.progress(), (0, 3));
    assert!(
        state
            .player
            .inventory
            .ship_parts
            .contains(&ShipPart::Rudder)
    );

    state.player.position = SHIP;
    assert_eq!(
        run(&mut state, INTERACT, &FLAT, 2),
        [GameEvent::ShipPartInstalled(ShipPart::Rudder)]
    );
    assert_eq!(state.shipyard.progress(), (1, 3));
    assert!(state.player.inventory.ship_parts.is_empty());
}

#[test]
fn an_ended_run_is_frozen() {
    for end in [RunState::Escaped, RunState::Dead] {
        let mut state = new_game();
        state.run = end;
        let before = state.clone();
        assert!(run(&mut state, FORWARD, &FLAT, DAY_TICKS).is_empty());
        assert_eq!(state, before);
    }
}

#[test]
fn invalid_input_never_corrupts_the_state() {
    let mut state = new_game();
    let bad = PlayerInput {
        movement: Vec2::new(f32::NAN, f32::INFINITY),
        yaw: f32::NAN,
        ..FORWARD
    };
    run(&mut state, bad, &FLAT, 10);
    assert!(state.player.position.is_finite());
    assert!(state.player.yaw.is_finite());
}

#[test]
fn loading_a_save_continues_exactly_like_the_original() {
    let hills = |x: f32, z: f32| (x * 0.1).sin() + (z * 0.07).cos();
    struct Hills<F>(F);
    impl<F: Fn(f32, f32) -> f32> Ground for Hills<F> {
        fn height_at(&self, x: f32, z: f32) -> f32 {
            (self.0)(x, z)
        }
    }
    let ground = Hills(hills);
    let script = |tick: u32| PlayerInput {
        movement: Vec2::new((tick as f32 * 0.01).sin(), 1.0),
        yaw: tick as f32 * 0.003,
        sprint: tick % 200 < 120,
        jump: tick.is_multiple_of(97),
        interact: tick.is_multiple_of(10),
        ..PlayerInput::default()
    };
    let mut original = new_game();
    for i in 0..50 {
        let angle = i as f32;
        original.spawn_pickup(
            Loot::Resource {
                kind: ResourceKind::Fiber,
                amount: 1,
            },
            Vec3::new(angle.sin() * i as f32, 0.0, angle.cos() * i as f32),
        );
    }
    let mut events = Vec::new();
    for tick in 0..1_000 {
        original.step(&script(tick), &ground, &mut events);
    }
    let mut loaded = save::from_json(&save::to_json(&original).unwrap()).unwrap();
    let (mut a, mut b) = (Vec::new(), Vec::new());
    for tick in 1_000..DAY_TICKS + 100 {
        original.step(&script(tick), &ground, &mut a);
        loaded.step(&script(tick), &ground, &mut b);
    }
    assert_eq!(original, loaded);
    assert_eq!(a, b);
}
