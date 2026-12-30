use glam::{Vec2, Vec3};
use sim::{Blueprint, Spot, Stance, config::*, save, *};

struct Plane {
    /// Rise per metre along +x.
    slope: f32,
}

impl Ground for Plane {
    fn height_at(&self, x: f32, _z: f32) -> f32 {
        self.slope * x
    }
}

struct Land<F>(F);

impl<F: Fn(f32, f32) -> f32> Ground for Land<F> {
    fn height_at(&self, x: f32, z: f32) -> f32 {
        (self.0)(x, z)
    }
}

const LOW_TIDE: u64 = TIDE_PERIOD_TICKS as u64 * 3 / 4;
const HIGH_TIDE: u64 = TIDE_PERIOD_TICKS as u64 / 4;

const FLAT: Plane = Plane { slope: 0.0 };
const SHIP: Vec3 = Vec3::new(0.0, 0.0, 100.0);
const FORWARD: PlayerInput = PlayerInput {
    movement: Vec2::Y,
    yaw: 0.0,
    pitch: 0.0,
    climb: 0.0,
    sprint: false,
    jump: false,
    dodge: false,
    attack: false,
    interact: false,
    hold_breath: false,
    command: None,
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
    GameState::new(7, Vec3::ZERO, SHIP, |_| Vec3::Z * 10_000.0)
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
    // Above the tide.
    let dry = Land(|_, _| 2.0);
    let mut state = new_game();
    run(&mut state, sprint, &dry, TICK_HZ);
    assert_near(-state.player.position.z, SPRINT_SPEED, 1e-3);
    assert_near(
        state.player.stamina,
        PLAYER_MAX_STAMINA - SPRINT_STAMINA_PER_SECOND,
        1e-3,
    );

    run(&mut state, sprint, &dry, 10 * TICK_HZ);
    assert!(state.player.stamina >= 0.0);
    let before = state.player.position;
    run(&mut state, sprint, &dry, TICK_HZ);
    assert_near(state.player.position.distance(before), WALK_SPEED, 1e-3);

    run(&mut state, PlayerInput::default(), &dry, 20 * TICK_HZ);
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
fn day_and_night_change_on_the_exact_tick() {
    let mut state = new_game();
    let idle = PlayerInput::default();
    assert!(run(&mut state, idle, &FLAT, DAY_TICKS - 1).is_empty());
    assert_eq!(state.day_night.phase, DayPhase::Day);
    assert_eq!(
        run(&mut state, idle, &FLAT, 1),
        [
            GameEvent::PhaseChanged {
                day: 1,
                phase: DayPhase::Night
            },
            GameEvent::WaveStarted { day: 1 }
        ]
    );
    for _ in 1..NIGHT_TICKS {
        // The wave is not the subject here.
        state.enemies.clear();
        state.player.vitals = Vitals::default();
        assert!(run(&mut state, idle, &FLAT, 1).is_empty());
    }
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
    state.shipyard.slipway = true;
    assert_eq!(
        run(&mut state, INTERACT, &FLAT, 1),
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
    let ground = Land(|x: f32, z: f32| (x * 0.1).sin() + (z * 0.07).cos());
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
    let mut loaded = save::from_json(&save::to_json(&original, 1).unwrap(), 1).unwrap();
    let (mut a, mut b) = (Vec::new(), Vec::new());
    for tick in 1_000..DAY_TICKS + 100 {
        original.step(&script(tick), &ground, &mut a);
        loaded.step(&script(tick), &ground, &mut b);
    }
    assert_eq!(original, loaded);
    assert_eq!(a, b);
}

fn heading(yaw: f32) -> PlayerInput {
    PlayerInput { yaw, ..FORWARD }
}

#[test]
fn no_heading_climbs_a_cliff() {
    for slope in [1.1, 2.0, 4.0, 10.0] {
        for degrees in (0..360).step_by(5) {
            let mut state = new_game();
            run(&mut state, PlayerInput::default(), &Plane { slope }, 1);
            let input = heading((degrees as f32).to_radians());
            run(&mut state, input, &Plane { slope }, 3 * TICK_HZ);
            let height = state.player.position.y;
            assert!(height < 0.05, "climbed {height} at {degrees}° on {slope}");
        }
    }
}

#[test]
fn tide_never_changes_how_far_out_the_player_gets() {
    let shore = Plane { slope: 0.1 };
    for tick in [LOW_TIDE, HIGH_TIDE] {
        let mut state = new_game();
        state.tick = tick;
        run(
            &mut state,
            heading(std::f32::consts::FRAC_PI_2),
            &shore,
            90 * TICK_HZ,
        );
        assert!(state.player.swimming);
        assert_near(state.player.position.x, -10.0 * SWIM_LIMIT, 0.2);
        run(&mut state, EAST, &shore, 90 * TICK_HZ);
        assert!(!state.player.swimming && state.player.position.y > 1.0);
    }
}

#[test]
fn walking_into_the_water_line_slides_along_any_shore() {
    for degrees in [0.0_f32, 33.0, 70.0] {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let straight = Land(move |x: f32, z: f32| 0.1 * (x * cos + z * sin));
        let curved = Land(move |x: f32, z: f32| {
            // An island whose water line is 50 m from its centre.
            0.1 * (50.0 - Vec2::new(x + 50.0 * cos, z + 50.0 * sin).length()) + 0.3
        });
        let distance = |ground: &dyn Fn(f32, f32) -> f32, yaw: f32| {
            let mut state = new_game();
            run(&mut state, heading(yaw), &Land(ground), 10 * TICK_HZ);
            state.player.position.length()
        };
        // Yaw facing straight out to sea, then turned 45 degrees off it.
        let seaward = cos.atan2(sin) - std::f32::consts::FRAC_PI_4;
        assert!(
            distance(&straight.0, seaward) > 25.0,
            "straight, {degrees}°"
        );
        let inland = seaward + std::f32::consts::PI;
        assert!(distance(&curved.0, inland) > 15.0, "curved, {degrees}°");
    }
}

#[test]
fn walking_off_a_ledge_falls_and_low_ledges_can_be_jumped_onto() {
    let ledge =
        |height: f32| Land(move |x: f32, _z: f32| if x > 2.0 { 10.0 + height } else { 10.0 });
    let on_ledge = || {
        let mut state = new_game();
        state.player.position.y = 10.0;
        state
    };
    let mut state = on_ledge();
    let drop = ledge(-5.0);
    run(&mut state, EAST, &drop, TICK_HZ / 2);
    assert!(!state.player.grounded);
    assert!(state.player.position.y > 5.0);
    run(&mut state, EAST, &drop, TICK_HZ);
    assert_eq!(state.player.position.y, 5.0);

    for (height, reachable) in [(0.8, true), (2.0, false)] {
        let mut state = on_ledge();
        run(&mut state, EAST, &ledge(height), TICK_HZ);
        assert!(state.player.position.x < 2.1, "walked up {height} m");
        run(
            &mut state,
            PlayerInput { jump: true, ..EAST },
            &ledge(height),
            1,
        );
        run(&mut state, EAST, &ledge(height), TICK_HZ);
        assert_eq!(
            state.player.position.y == 10.0 + height,
            reachable,
            "{height} m"
        );
    }
}

#[test]
fn a_run_up_a_slope_never_helps_to_jump_a_wall() {
    let limit = JUMP_SPEED * JUMP_SPEED / (2.0 * GRAVITY);
    for slope in [0.0, 0.5, 0.9] {
        // A ramp that ends at a wall, 8 m from the start.
        let ramp = Land(|x: f32, _z: f32| {
            let wall = if x > 8.0 { limit + 0.1 } else { 0.0 };
            slope * x.min(8.0) + wall
        });
        // Every take-off point along the last metres of the ramp.
        for take_off in 0..60 {
            let mut state = new_game();
            for tick in 0..2 * TICK_HZ {
                let input = PlayerInput {
                    sprint: true,
                    jump: tick == take_off,
                    ..EAST
                };
                run(&mut state, input, &ramp, 1);
            }
            let x = state.player.position.x;
            assert!(
                x < 8.1,
                "cleared the wall from slope {slope}, tick {take_off}"
            );
        }
    }
}

#[test]
fn jumping_works_while_sprinting_uphill() {
    let hill = Plane { slope: 0.5 };
    let sprint = PlayerInput {
        sprint: true,
        ..EAST
    };
    let mut state = new_game();
    run(&mut state, sprint, &hill, 10);
    run(
        &mut state,
        PlayerInput {
            jump: true,
            ..sprint
        },
        &hill,
        1,
    );
    run(&mut state, sprint, &hill, 10);
    assert!(!state.player.grounded);
}

#[test]
fn velocity_reports_the_actual_movement() {
    let mut state = new_game();
    run(&mut state, EAST, &FLAT, 2);
    assert!(state.player.velocity.distance(Vec3::X * WALK_SPEED) < 1e-3);
    state.player.position = Vec3::ZERO;
    run(&mut state, EAST, &Plane { slope: 3.0 }, 2);
    assert!(state.player.velocity.length() < 1e-3);
}

#[test]
fn parts_install_only_within_ship_range() {
    for (distance, installed) in [(SHIP_RANGE - 0.1, 1), (SHIP_RANGE + 0.1, 0)] {
        let mut state = new_game();
        state.player.position = SHIP + Vec3::X * distance;
        state.shipyard.slipway = true;
        state.player.inventory.ship_parts.insert(ShipPart::Sail);
        run(&mut state, INTERACT, &FLAT, 1);
        assert_eq!(state.shipyard.progress().0, installed);
    }
}

#[test]
fn saves_with_impossible_values_are_rejected() {
    type Break = fn(&mut GameState);
    let cases: [(&str, Break); 24] = [
        ("tick", |s| s.tick = u64::MAX),
        ("day", |s| s.day_night.day = u32::MAX),
        ("time of day", |s| s.day_night.elapsed_ticks = DAY_TICKS),
        ("hp", |s| s.player.hp = -5.0),
        ("stamina", |s| s.player.stamina = 1e30),
        ("position", |s| s.player.position.x = 1e38),
        ("id", |s| s.pickups[0].id = EntityId(3)),
        ("duplicate id", |s| s.pickups[0].id = s.enemies[0].id),
        ("building", |s| s.buildings[0].spot.yaw = 7.0),
        ("building", |s| s.buildings[0].spot.middle.x = 1e30),
        ("building", |s| s.buildings[0].spot.base = Some(1e30)),
        ("building condition", |s| {
            s.buildings[0].condition = Condition::Open;
        }),
        ("blueprint", |s| {
            let id = s.allocate_id();
            let (kind, spot) = (BuildingKind::Wall, s.buildings[0].spot);
            let delivered = vec![5];
            s.blueprints.push(Blueprint {
                id,
                kind,
                spot,
                delivered,
            });
        }),
        ("building hp", |s| s.buildings[0].hp = 0.0),
        ("enemy hp", |s| s.enemies[0].hp = 1e9),
        ("enemy cooldown", |s| {
            s.enemies[0].attack_cooldown_ticks = u32::MAX;
        }),
        ("player action", |s| {
            s.player.action = PlayerAction::Attack {
                ticks_left: u32::MAX,
            };
        }),
        ("enemy ailment", |s| s.enemies[0].held_ticks = u32::MAX),
        ("building condition", |s| {
            s.buildings[0].condition = Condition::Active { ticks_left: 1 };
        }),
        ("node", |s| s.nodes[0].hp = f32::MAX),
        ("weather", |s| {
            s.weather = Weather::AcidRain {
                ticks_left: u32::MAX,
            };
        }),
        ("tool in hand", |s| s.player.light = Some(ToolKind::Axe)),
        ("tool in hand", |s| s.player.held = Some(ToolKind::Torch)),
        ("inventory", |s| {
            s.player
                .inventory
                .supplies
                .insert(SupplyKind::Meal, u32::MAX);
        }),
    ];
    for (expected, break_it) in cases {
        let mut state = new_game();
        state.spawn_pickup(Loot::ShipPart(ShipPart::Sail), Vec3::ZERO);
        let id = state.allocate_id();
        state.buildings.push(Building {
            id,
            kind: BuildingKind::Fence,
            spot: Spot::of_cell(GridCell { x: 0, z: 0 }, 0),
            hp: 1.0,
            condition: Condition::Ready,
        });
        let id = state.allocate_id();
        state.enemies.push(Enemy {
            id,
            kind: EnemyKind::Crawler,
            position: Vec3::ZERO,
            hp: 1.0,
            target: EnemyTarget::Player,
            attack_cooldown_ticks: 0,
            venom_ticks: 0,
            held_ticks: 0,
            stance: Stance::Rush,
            facing: Vec2::NEG_Y,
            velocity: Vec3::ZERO,
            wary_ticks: 0,
        });
        state.nodes.push(Node {
            kind: NodeKind::Palm,
            position: Vec3::ZERO,
            hp: 1.0,
            back_on_day: 0,
        });
        assert!(save::from_json(&save::to_json(&state, 1).unwrap(), 1).is_ok());
        break_it(&mut state);
        match save::from_json(&save::to_json(&state, 1).unwrap(), 1) {
            Err(save::SaveError::Invalid(what)) => assert_eq!(what, expected),
            other => panic!("{expected}: {other:?}"),
        }
    }
}
