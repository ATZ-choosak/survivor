//! Crafting, building, fighting and night waves.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Vec2, Vec3, Vec3Swizzles};
use sim::{Spot, Stance, config::*, save, *};

/// Level land, one metre above the sea.
struct Meadow;

impl Ground for Meadow {
    fn height_at(&self, _x: f32, _z: f32) -> f32 {
        1.0
    }
}

struct Land<F>(F);

impl<F: Fn(f32, f32) -> f32> Ground for Land<F> {
    fn height_at(&self, x: f32, z: f32) -> f32 {
        (self.0)(x, z)
    }
}

const IDLE: PlayerInput = PlayerInput {
    movement: Vec2::ZERO,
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
const FORWARD: PlayerInput = PlayerInput {
    movement: Vec2::Y,
    ..IDLE
};
const ATTACK: PlayerInput = PlayerInput {
    attack: true,
    ..IDLE
};
const START: Vec3 = Vec3::new(1.0, 1.0, 1.0);
const AHEAD: GridCell = GridCell { x: 0, z: -2 };

fn new_game() -> GameState {
    let mut state = GameState::new(7, START, Vec3::new(0.0, 1.0, 100.0), |_| Vec3::Z * 10_000.0);
    run(&mut state, IDLE, 1);
    state
}

fn rich_game() -> GameState {
    let mut state = new_game();
    for kind in ResourceKind::ALL {
        state.player.inventory.resources.insert(kind, 1_000);
    }
    state
}

fn run(state: &mut GameState, input: PlayerInput, ticks: u32) -> Vec<GameEvent> {
    let mut events = Vec::new();
    for _ in 0..ticks {
        state.step(&input, &Meadow, &mut events);
    }
    events
}

fn order(state: &mut GameState, command: PlayerCommand) -> Vec<GameEvent> {
    let input = PlayerInput {
        command: Some(command),
        ..IDLE
    };
    run(state, input, 1)
}

fn build(kind: BuildingKind, cell: GridCell) -> PlayerCommand {
    PlayerCommand::Build {
        kind,
        spot: Spot::of_cell(cell, 0),
    }
}

/// Runs `action` with every station out of the way but close enough, and every part installed.
fn with_stations<T>(state: &mut GameState, action: impl FnOnce(&mut GameState) -> T) -> T {
    const FIRST: u32 = 1_000_000;
    let here = GridCell::containing(state.player.position.x, state.player.position.z);
    let kinds = [
        BuildingKind::Campfire,
        BuildingKind::Bench,
        BuildingKind::Forge,
        BuildingKind::CartographyTable,
    ];
    for (i, kind) in kinds.into_iter().enumerate() {
        state.buildings.push(Building {
            id: EntityId(FIRST + i as u32),
            kind,
            spot: Spot::of_cell(
                GridCell {
                    x: here.x + i as i32 - 2,
                    z: here.z + 1,
                },
                0,
            ),
            hp: kind.spec().max_hp,
            condition: Condition::Active { ticks_left: 60 },
        });
    }
    let installed = std::mem::replace(
        &mut state.shipyard.installed,
        ShipPart::ALL.into_iter().collect(),
    );
    let result = action(state);
    state.shipyard.installed = installed;
    state.buildings.retain(|b| b.id.0 < FIRST);
    result
}

fn place(state: &mut GameState, kind: BuildingKind, cell: GridCell) -> EntityId {
    let build = |state: &mut GameState| match order(state, build(kind, cell))[..] {
        [GameEvent::BuildingPlaced { id, .. }] => id,
        ref other => panic!("not built: {other:?}"),
    };
    if kind.spec().station.is_none() {
        return build(state);
    }
    with_stations(state, build)
}

fn add_enemy(state: &mut GameState, kind: EnemyKind, position: Vec3) -> EntityId {
    let id = state.allocate_id();
    state.enemies.push(Enemy {
        id,
        kind,
        position,
        hp: kind.spec().max_hp,
        target: EnemyTarget::Player,
        attack_cooldown_ticks: 0,
        venom_ticks: 0,
        held_ticks: 0,
        stance: Stance::Rush,
        facing: Vec2::NEG_Y,
        velocity: Vec3::ZERO,
        wary_ticks: 0,
    });
    id
}

fn rejected(reason: Rejection) -> Vec<GameEvent> {
    vec![GameEvent::CommandRejected(reason)]
}

fn wood(state: &GameState) -> u32 {
    state.player.inventory.resources[&ResourceKind::Wood]
}

#[test]
fn crafting_pays_the_exact_cost_once_and_only_upgrades() {
    let recipe = |tier| Recipe::Tool(ToolKind::Spear, tier);
    let craft = |tier| PlayerCommand::Craft(recipe(tier));
    let order = |state: &mut GameState, command| with_stations(state, |s| order(s, command));
    let cost = |tier| recipe(tier).spec().unwrap().cost;
    for tier in ToolTier::ALL {
        let mut state = new_game();
        for &(kind, amount) in cost(tier) {
            state.player.inventory.resources.insert(kind, amount);
        }
        // One unit short of any single resource buys nothing and takes nothing.
        for &(kind, _) in cost(tier) {
            let mut short = state.clone();
            *short.player.inventory.resources.get_mut(&kind).unwrap() -= 1;
            let before = short.player.inventory.clone();
            assert_eq!(
                order(&mut short, craft(tier)),
                rejected(Rejection::NotEnoughResources)
            );
            assert_eq!(short.player.inventory, before);
        }
        assert_eq!(
            order(&mut state, craft(tier)),
            [GameEvent::ToolCrafted {
                tool: ToolKind::Spear,
                tier
            }]
        );
        assert!(state.player.inventory.resources.values().all(|&n| n == 0));
    }

    let mut state = rich_game();
    order(&mut state, craft(ToolTier::Stone));
    for tier in [ToolTier::Wood, ToolTier::Stone] {
        assert_eq!(
            order(&mut state, craft(tier)),
            rejected(Rejection::NotAnUpgrade)
        );
    }
    order(&mut state, craft(ToolTier::Metal));
    assert_eq!(
        state.player.inventory.tools[&ToolKind::Spear],
        ToolTier::Metal
    );
}

#[test]
fn building_needs_reach_room_and_level_dry_ground() {
    let mut state = rich_game();
    let fence = |cell| build(BuildingKind::Fence, cell);
    place(&mut state, BuildingKind::Fence, AHEAD);
    let paid = wood(&state);
    let own_cell = GridCell::containing(START.x, START.z);
    let far = GridCell { x: 0, z: -4 };
    let behind = GridCell { x: 0, z: 2 };
    add_enemy(&mut state, EnemyKind::Brute, Vec3::new(1.0, 1.0, 5.0));
    for (cell, reason) in [
        (AHEAD, Rejection::Occupied),
        (own_cell, Rejection::Occupied),
        (behind, Rejection::Occupied),
        (far, Rejection::OutOfReach),
    ] {
        assert_eq!(order(&mut state, fence(cell)), rejected(reason), "{cell:?}");
    }
    assert_eq!(wood(&state), paid);
    assert_eq!(state.buildings.len(), 1);

    for ground in [
        Land::<fn(f32, f32) -> f32>(|_, _| -0.5),
        Land(|x, _| 50.0 + 0.9 * x),
    ] {
        let mut state = rich_game();
        state.player.position.y = 50.9;
        let mut events = Vec::new();
        let input = PlayerInput {
            command: Some(fence(AHEAD)),
            ..IDLE
        };
        state.step(&input, &ground, &mut events);
        assert_eq!(events, rejected(Rejection::BadGround));
    }
}

#[test]
fn repair_takes_a_hammer_and_wood_and_stops_at_full() {
    let mut state = rich_game();
    let id = place(&mut state, BuildingKind::Fence, AHEAD);
    let repair = PlayerCommand::Repair(id);
    let max = BuildingKind::Fence.spec().max_hp;
    state.buildings[0].hp = max - 50.0;
    assert_eq!(order(&mut state, repair), rejected(Rejection::NeedsHammer));
    state
        .player
        .inventory
        .tools
        .insert(ToolKind::Hammer, ToolTier::Wood);
    let before = wood(&state);
    for hp in [max - 10.0, max] {
        assert_eq!(
            order(&mut state, repair),
            [GameEvent::BuildingRepaired { id }]
        );
        assert_eq!(state.buildings[0].hp, hp);
    }
    assert_eq!(
        order(&mut state, repair),
        rejected(Rejection::NothingToRepair)
    );
    assert_eq!(wood(&state), before - 2);

    state.buildings[0].hp = 1.0;
    state.player.position.z = 50.0;
    assert_eq!(order(&mut state, repair), rejected(Rejection::OutOfReach));
}

#[test]
fn fences_stop_walking_from_every_side_but_can_be_jumped_onto() {
    let centre = AHEAD.centre();
    for yaw in [0.0, FRAC_PI_2, PI, -FRAC_PI_2] {
        let mut state = rich_game();
        place(&mut state, BuildingKind::Fence, AHEAD);
        let back = Vec2::new(yaw.sin(), yaw.cos());
        let from = centre + back * 3.0;
        state.player.position = Vec3::new(from.x, 1.0, from.y);
        let forward = PlayerInput { yaw, ..FORWARD };
        run(&mut state, forward, TICK_HZ);
        let gap = state.player.position.xz().distance(centre) - BUILDING_CELL / 2.0;
        assert!((BODY_RADIUS - 0.01..0.5).contains(&gap), "{gap} at {yaw}");

        run(
            &mut state,
            PlayerInput {
                jump: true,
                ..forward
            },
            1,
        );
        run(&mut state, forward, TICK_HZ / 2);
        assert_eq!(state.player.position.y, 2.0, "not on top");
        run(&mut state, forward, TICK_HZ);
        assert_eq!(state.player.position.y, 1.0, "did not walk off");
    }
}

#[test]
fn nobody_gets_stuck_beside_a_fence_on_a_slope() {
    let hill = Land(|x: f32, z: f32| 50.0 + 0.2 * x + 0.1 * z);
    for heading in 0..16 {
        let mut state = rich_game();
        state.player.position = Vec3::new(1.0, 50.0 + 0.3, 1.0);
        let mut events = Vec::new();
        let input = PlayerInput {
            command: Some(build(BuildingKind::Fence, AHEAD)),
            ..IDLE
        };
        state.step(&input, &hill, &mut events);
        assert_eq!(state.buildings.len(), 1);
        // Press against the fence, then leave in any direction that is not towards it.
        for _ in 0..TICK_HZ {
            state.step(&FORWARD, &hill, &mut events);
        }
        let before = state.player.position;
        let yaw = heading as f32 * PI / 8.0;
        let input = PlayerInput { yaw, ..FORWARD };
        for _ in 0..TICK_HZ {
            state.step(&input, &hill, &mut events);
        }
        let moved = state.player.position.distance(before);
        assert!(
            moved > 1.5 || heading == 0,
            "{moved} m at heading {heading}"
        );
    }
}

#[test]
fn a_swing_hits_everything_in_front_once_and_nothing_else() {
    let mut state = rich_game();
    state
        .player
        .inventory
        .tools
        .insert(ToolKind::Spear, ToolTier::Wood);
    let near = add_enemy(&mut state, EnemyKind::Brute, START + Vec3::NEG_Z * 1.4);
    let side = add_enemy(
        &mut state,
        EnemyKind::Brute,
        START + Vec3::new(1.0, 0.0, -0.9),
    );
    add_enemy(&mut state, EnemyKind::Brute, START + Vec3::Z * 1.4);
    // Only the player acts.
    for enemy in &mut state.enemies {
        enemy.attack_cooldown_ticks = EnemyKind::Brute.attack_ticks();
    }
    let mut events = run(&mut state, ATTACK, 1);
    // Pressing again during the swing does nothing.
    events.extend(run(&mut state, ATTACK, ATTACK_TICKS - 1));
    let hits: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            GameEvent::Damaged {
                target: Target::Enemy(id),
                amount,
            } => Some((*id, *amount)),
            _ => None,
        })
        .collect();
    let damage = ToolTier::Wood.spear_damage();
    assert_eq!(hits, [(near, damage), (side, damage)]);
}

#[test]
fn melee_does_not_reach_up_a_cliff() {
    for (height, hit) in [(4.0, false), (1.5, true)] {
        let cliff = Land(move |_x: f32, z: f32| if z < -0.8 { 1.0 + height } else { 1.0 });
        let mut state = new_game();
        let above = Vec3::new(1.0, 1.0 + height, 1.0 - 2.4);
        add_enemy(&mut state, EnemyKind::Brute, above);
        let mut events = Vec::new();
        for _ in 0..=ATTACK_TICKS - ATTACK_HIT_TICKS_LEFT {
            state.step(&ATTACK, &cliff, &mut events);
        }
        assert_eq!(!events.is_empty(), hit, "{height} m: {events:?}");
    }
}

#[test]
fn killed_enemies_drop_loot_and_disappear() {
    let mut state = new_game();
    let id = add_enemy(&mut state, EnemyKind::Crawler, START + Vec3::NEG_Z);
    state.enemies[0].hp = 1.0;
    let events = run(&mut state, ATTACK, ATTACK_TICKS);
    let kind = EnemyKind::Crawler;
    assert!(events.contains(&GameEvent::EnemyDefeated { id, kind }));
    assert!(state.enemies.is_empty());
    let loot: Vec<_> = state.pickups.iter().map(|p| p.loot).collect();
    let (part, amount) = kind.remains(id.0);
    let remains = Loot::Resource { kind: part, amount };
    assert_eq!(loot, [kind.drops(), remains]);
}

#[test]
fn dodging_moves_fast_costs_stamina_and_avoids_damage() {
    let mut state = new_game();
    let dodge = PlayerInput {
        dodge: true,
        ..FORWARD
    };
    run(&mut state, dodge, 1);
    let at = state.player.position;
    add_enemy(&mut state, EnemyKind::Brute, at);
    // Turning during the dodge does not steer it.
    let turned = PlayerInput { yaw: PI, ..FORWARD };
    run(&mut state, turned, DODGE_TICKS - 1);
    let expected = DODGE_SPEED * DODGE_TICKS as f32 * TICK_SECONDS;
    assert!((START.z - state.player.position.z - expected).abs() < 1e-3);
    assert_eq!(state.player.hp, PLAYER_MAX_HP);
    assert!((state.player.stamina - (PLAYER_MAX_STAMINA - DODGE_STAMINA)).abs() < 1e-3);
    run(&mut state, IDLE, 5 * TICK_HZ);
    assert!(state.player.hp < PLAYER_MAX_HP, "vulnerable again");

    let mut tired = new_game();
    tired.player.stamina = 0.0;
    run(
        &mut tired,
        PlayerInput {
            dodge: true,
            ..ATTACK
        },
        1,
    );
    assert_eq!(tired.player.action, PlayerAction::Free);
}

#[test]
fn an_enemy_walks_up_winds_up_and_strikes_until_the_player_dies() {
    for kind in [EnemyKind::Crawler, EnemyKind::Brute] {
        let mut state = new_game();
        add_enemy(&mut state, kind, START + Vec3::X * 10.0);
        let spec = kind.spec();
        let strike = kind.plain_strike();
        let arrival = ((10.0 - strike.spec().to) / spec.speed * TICK_HZ as f32) as u32;
        assert!(run(&mut state, IDLE, arrival - 2).is_empty());
        // First it shows what is coming.
        let threat = run(&mut state, IDLE, 4);
        let id = state.enemies[0].id;
        assert_eq!(threat, [GameEvent::EnemyThreatens { id, strike }]);
        let events = run(&mut state, IDLE, strike.spec().windup_ticks - 5);
        assert!(events.is_empty(), "{events:?}");
        run(&mut state, IDLE, 4 + strike.spec().ticks);
        assert!(state.player.hp < PLAYER_MAX_HP);

        let events = run(&mut state, IDLE, 60 * TICK_HZ);
        assert_eq!(events.last(), Some(&GameEvent::PlayerDied));
        assert_eq!(state.run, RunState::Dead);
        assert_eq!(state.player.hp, 0.0);
    }
}

/// Closes a ring of fences around the player.
fn fence_in(state: &mut GameState) {
    for x in -1..=1 {
        for z in -1..=1 {
            if (x, z) != (0, 0) {
                place(state, BuildingKind::Fence, GridCell { x, z });
            }
        }
    }
}

#[test]
fn enemies_chew_through_a_closed_ring_before_they_reach_the_player() {
    let mut state = rich_game();
    fence_in(&mut state);
    add_enemy(&mut state, EnemyKind::Crawler, Vec3::new(9.0, 1.0, 4.0));
    let events = run(&mut state, IDLE, 60 * TICK_HZ);
    let first = |wanted: fn(&GameEvent) -> bool| events.iter().position(wanted).unwrap();
    let broken = first(|e| matches!(e, GameEvent::BuildingDestroyed { .. }));
    let bitten = first(|e| {
        matches!(
            e,
            GameEvent::Damaged {
                target: Target::Player,
                ..
            }
        )
    });
    assert!(broken < bitten);
    assert_eq!(state.buildings.len(), 7);
}

#[test]
fn enemies_slide_along_a_fence_that_only_grazes_their_way() {
    let mut state = rich_game();
    place(&mut state, BuildingKind::Fence, AHEAD);
    state.player.position.x = 3.5;
    add_enemy(&mut state, EnemyKind::Crawler, Vec3::new(1.4, 1.0, -9.0));
    let events = run(&mut state, IDLE, 5 * TICK_HZ);
    assert!(state.player.hp < PLAYER_MAX_HP);
    assert!(!events.iter().any(|e| matches!(
        e,
        GameEvent::Damaged {
            target: Target::Building(_),
            ..
        }
    )));
}

#[test]
fn brutes_smash_buildings_first() {
    let mut state = rich_game();
    let torch = place(&mut state, BuildingKind::Torch, AHEAD);
    add_enemy(&mut state, EnemyKind::Brute, Vec3::new(8.0, 1.0, -3.0));
    let events = run(&mut state, IDLE, 5 * TICK_HZ);
    assert_eq!(
        events[0],
        GameEvent::Damaged {
            target: Target::Building(torch),
            amount: EnemyKind::Brute.spec().damage
        }
    );
}

#[test]
fn traps_hurt_enemies_wear_out_and_ignore_the_player() {
    let mut state = rich_game();
    place(&mut state, BuildingKind::SpikeTrap, AHEAD);
    let centre = AHEAD.centre();
    state.player.position = Vec3::new(centre.x, 1.0, centre.y);
    run(&mut state, IDLE, 2 * TRAP_INTERVAL_TICKS);
    assert_eq!(state.player.hp, PLAYER_MAX_HP);
    assert_eq!(state.buildings[0].hp, BuildingKind::SpikeTrap.spec().max_hp);

    let at = state.player.position;
    let id = add_enemy(&mut state, EnemyKind::Crawler, at);
    // It would step out of there.
    state.enemies[0].held_ticks = STEEL_TRAP_TICKS;
    let hits = (EnemyKind::Crawler.spec().max_hp / TRAP_DAMAGE).ceil();
    let events = run(&mut state, IDLE, hits as u32 * TRAP_INTERVAL_TICKS);
    assert!(events.contains(&GameEvent::EnemyDefeated {
        id,
        kind: EnemyKind::Crawler
    }));
    assert_eq!(
        state.buildings[0].hp,
        BuildingKind::SpikeTrap.spec().max_hp - hits * TRAP_WEAR
    );
}

#[test]
fn a_game_started_at_nightfall_gets_its_whole_wave() {
    let mut state = new_game();
    state.start_at(DayPhase::Night, 0);
    let events = run(&mut state, IDLE, 1);
    assert!(events.contains(&GameEvent::WaveStarted { day: 1 }));
    assert_eq!(state.enemies.len(), 1);
    assert_eq!(state.tick, u64::from(DAY_TICKS));
}

#[test]
fn waves_grow_come_spread_out_and_end_at_dawn() {
    let spawned = |day: u32| {
        let mut state = new_game();
        state.day_night = DayNightState {
            day,
            phase: DayPhase::Day,
            elapsed_ticks: DAY_TICKS - 1,
        };
        let (mut crawlers, mut brutes) = (0, 0);
        for _ in 0..NIGHT_TICKS {
            run(&mut state, IDLE, 1);
            assert!(state.enemies.len() <= 1, "more than one at once");
            for enemy in state.enemies.drain(..) {
                let distance = enemy.position.distance(state.player.position);
                assert!((SPAWN_MIN_DISTANCE - 1.0..=SPAWN_MAX_DISTANCE + 1.0).contains(&distance));
                match enemy.kind {
                    EnemyKind::Crawler => crawlers += 1,
                    EnemyKind::Brute => brutes += 1,
                }
            }
        }
        add_enemy(&mut state, EnemyKind::Crawler, Vec3::new(30.0, 1.0, 0.0));
        run(&mut state, IDLE, 1);
        assert_eq!(state.day_night.phase, DayPhase::Day);
        assert!(state.enemies.is_empty(), "outlasted the night");
        (crawlers, brutes)
    };
    assert_eq!(spawned(1), (WAVE_BASE + WAVE_GROWTH, 0));
    assert_eq!(spawned(2), (6, 2));
    let (crawlers, brutes) = spawned(1_000_000);
    assert_eq!(crawlers + brutes, WAVE_MAX);
}

#[test]
fn enemies_never_appear_in_deep_water_or_on_cliffs() {
    // A narrow beach: sea to the west, a cliff to the east.
    let beach = Land(|x: f32, _z: f32| {
        if x < 12.0 {
            0.1 * x
        } else {
            1.2 + 3.0 * (x - 12.0)
        }
    });
    for seed in 0..20 {
        let start = Vec3::new(6.0, 0.6, 0.0);
        let mut state = GameState::new(seed, start, Vec3::Z * 100.0, |_| Vec3::Z * 10_000.0);
        state.day_night.elapsed_ticks = DAY_TICKS - 1;
        let mut events = Vec::new();
        let mut count = 0;
        for _ in 0..30 * TICK_HZ {
            state.step(&IDLE, &beach, &mut events);
            for enemy in state.enemies.drain(..) {
                count += 1;
                assert!((-12.0..12.3).contains(&enemy.position.x), "{enemy:?}");
            }
        }
        assert!(count >= 4, "only {count} came with seed {seed}");
    }
}

fn step_on(state: &mut GameState, input: PlayerInput, ground: &impl Ground, ticks: u32) {
    let mut events = Vec::new();
    for _ in 0..ticks {
        state.step(&input, ground, &mut events);
    }
}

fn start_night(state: &mut GameState, day: u32) {
    state.day_night = DayNightState {
        day,
        phase: DayPhase::Day,
        elapsed_ticks: DAY_TICKS - 1,
    };
}

#[test]
fn waves_reach_a_player_who_hides_in_the_shallows() {
    let shallows = Land(|_, _| -0.5);
    let mut state = new_game();
    start_night(&mut state, 1);
    step_on(&mut state, IDLE, &shallows, 60 * TICK_HZ);
    assert!(state.player.hp < PLAYER_MAX_HP);
}

#[test]
fn enemies_appear_where_the_way_is_open() {
    // A deep trench closes off the north.
    let trench = Land(|_x, z: f32| {
        if (-20.0..-10.0).contains(&z) {
            -5.0
        } else {
            1.0
        }
    });
    let mut state = new_game();
    start_night(&mut state, 20);
    let mut seen = 0;
    for _ in 0..WAVE_MAX * WAVE_SPAWN_TICKS {
        step_on(&mut state, IDLE, &trench, 1);
        for enemy in state.enemies.drain(..) {
            seen += 1;
            assert!(enemy.position.z > -10.0, "{enemy:?}");
        }
    }
    assert_eq!(seen, WAVE_MAX);
}

#[test]
fn nothing_appears_inside_a_building() {
    let mut state = new_game();
    // Every other column of cells around the player is fenced.
    for x in (-20..20).step_by(2) {
        for z in -20..20 {
            let id = state.allocate_id();
            state.buildings.push(Building {
                id,
                kind: BuildingKind::Fence,
                spot: Spot::of_cell(GridCell { x, z }, 0),
                hp: BuildingKind::Fence.spec().max_hp,
                condition: Condition::Ready,
            });
        }
    }
    start_night(&mut state, 20);
    for _ in 0..WAVE_MAX * WAVE_SPAWN_TICKS {
        run(&mut state, IDLE, 1);
        for enemy in state.enemies.drain(..) {
            let cell = GridCell::containing(enemy.position.x, enemy.position.z);
            assert_ne!(cell.x.rem_euclid(2), 0, "{enemy:?}");
        }
    }
}

#[test]
fn a_brute_walks_into_traps_but_smashes_what_it_sees() {
    let mut state = rich_game();
    place(&mut state, BuildingKind::SpikeTrap, AHEAD);
    add_enemy(&mut state, EnemyKind::Brute, Vec3::new(1.0, 1.0, -9.0));
    run(&mut state, IDLE, 7 * TICK_HZ);
    let trap = BuildingKind::SpikeTrap.spec().max_hp;
    assert!(state.buildings[0].hp < trap);
    assert!(state.enemies[0].hp < EnemyKind::Brute.spec().max_hp);
    assert!(state.player.hp < PLAYER_MAX_HP);

    // Beyond its sight, a building does not distract it.
    for (distance, distracted) in [(BRUTE_SIGHT - 1.0, true), (BRUTE_SIGHT + 1.0, false)] {
        let mut state = rich_game();
        place(&mut state, BuildingKind::Torch, AHEAD);
        let edge = AHEAD.centre() - Vec2::Y * (BUILDING_CELL / 2.0 + distance);
        add_enemy(&mut state, EnemyKind::Brute, Vec3::new(edge.x, 1.0, edge.y));
        run(&mut state, IDLE, 1);
        let is_building = matches!(state.enemies[0].target, EnemyTarget::Building(_));
        assert_eq!(is_building, distracted);
    }
}

#[test]
fn a_torch_on_a_cliff_neither_gets_bitten_nor_holds_a_brute() {
    let cliff = Land(|x: f32, _z| if x > 4.0 { 10.0 } else { 1.0 });
    let mut state = new_game();
    let id = state.allocate_id();
    state.buildings.push(Building {
        id,
        kind: BuildingKind::Torch,
        spot: Spot::of_cell(GridCell { x: 2, z: 0 }, 0),
        hp: 1.0,
        condition: Condition::Ready,
    });
    add_enemy(&mut state, EnemyKind::Brute, Vec3::new(3.5, 1.0, 1.0));
    step_on(&mut state, IDLE, &cliff, 10 * TICK_HZ);
    assert_eq!(state.buildings.len(), 1);
    assert!(state.player.hp < PLAYER_MAX_HP);
}

#[test]
fn enemies_keep_apart() {
    let mut state = new_game();
    for i in 0..4 {
        let at = START + Vec3::new(i as f32 * 0.1, 0.0, 20.0);
        add_enemy(&mut state, EnemyKind::Crawler, at);
    }
    run(&mut state, IDLE, 3 * TICK_HZ);
    for (i, a) in state.enemies.iter().enumerate() {
        for b in &state.enemies[i + 1..] {
            assert!(a.position.distance(b.position) > ENEMY_SPACING / 2.0);
        }
    }
}

#[test]
fn a_fence_stands_on_the_ground_of_its_own_cell() {
    let hill = Land(|_x, z: f32| 50.0 - 0.3 * z);
    let mut state = rich_game();
    state.player.position.y = 49.7;
    let input = PlayerInput {
        command: Some(build(BuildingKind::Fence, AHEAD)),
        ..IDLE
    };
    step_on(&mut state, input, &hill, 1);
    step_on(&mut state, FORWARD, &hill, TICK_HZ);
    assert!(
        state.player.position.z > 1.0 - BUILDING_CELL - 1.0,
        "walked through"
    );
    let centre = AHEAD.centre();
    let top = hill.height_at(centre.x, centre.y) + 1.0;
    state.player.position = Vec3::new(centre.x, top + 1.0, centre.y);
    step_on(&mut state, IDLE, &hill, TICK_HZ);
    assert_eq!(state.player.position.y, top);
}

#[test]
fn sliding_along_a_fence_does_not_lead_into_deep_water() {
    // Deep water begins east of x = 1.5, along the front of the fence.
    let shore = Land(|x: f32, _z| if x > 1.5 { -20.0 } else { 1.0 });
    let mut state = rich_game();
    place(&mut state, BuildingKind::Fence, AHEAD);
    let diagonal = PlayerInput {
        yaw: -0.8,
        ..FORWARD
    };
    step_on(&mut state, diagonal, &shore, 2 * TICK_HZ);
    assert!(state.player.position.x <= 1.5);
}

#[test]
fn a_fence_top_is_footing_even_when_it_overhangs_a_cliff() {
    let cliff = Land(|x: f32, _z| 1.0 - 3.0 * (x - 2.0).max(0.0));
    let mut state = rich_game();
    place(&mut state, BuildingKind::Fence, AHEAD);
    state.player.position = Vec3::new(2.25, 2.0, AHEAD.centre().y);
    step_on(&mut state, IDLE, &cliff, 1);
    assert!(state.player.grounded);
    let jump = PlayerInput { jump: true, ..IDLE };
    step_on(&mut state, jump, &cliff, 1);
    assert!(!state.player.grounded);
}

#[test]
fn a_body_inside_a_fence_can_always_walk_out() {
    for yaw in [0.0, FRAC_PI_2, PI, -FRAC_PI_2] {
        let mut state = rich_game();
        place(&mut state, BuildingKind::Fence, AHEAD);
        let forward = Vec2::new(-yaw.sin(), -yaw.cos());
        let from = AHEAD.centre() + forward * 0.1;
        state.player.position = Vec3::new(from.x, 1.0, from.y);
        run(&mut state, PlayerInput { yaw, ..FORWARD }, TICK_HZ);
        assert!(AHEAD.distance(state.player.position.xz()) > 2.0);
    }
}

#[test]
fn odd_requests_leave_a_state_that_can_be_saved() {
    let mut state = rich_game();
    let input = PlayerInput {
        command: Some(PlayerCommand::Build {
            kind: BuildingKind::Fence,
            spot: Spot::of_cell(AHEAD, 7),
        }),
        ..IDLE
    };
    run(&mut state, input, 1);
    let turn = state.buildings[0].spot.yaw;
    assert!((turn - 3.0 * FRAC_PI_2).abs() < 1e-3);
    for tiny in [1e-24, 1e-22, 1e-5] {
        let mut state = state.clone();
        let input = PlayerInput {
            movement: Vec2::Y * tiny,
            dodge: true,
            ..IDLE
        };
        run(&mut state, input, 3);
        assert_eq!(
            save::from_json(&save::to_json(&state, 1).unwrap(), 1).unwrap(),
            state
        );
    }
}

#[test]
fn the_ship_keeps_its_place() {
    let mut state = rich_game();
    let cell = GridCell::containing(0.5, 100.5);
    state.shipyard.position = Vec3::new(0.5, 1.0, 100.5);
    state.player.position = Vec3::new(0.5, 1.0, 97.0);
    let command = build(BuildingKind::Torch, cell);
    assert_eq!(order(&mut state, command), rejected(Rejection::Occupied));
}

#[test]
fn dodges_start_from_the_ground_and_go_back_without_a_direction() {
    let dodge = PlayerInput {
        dodge: true,
        ..IDLE
    };
    let mut state = new_game();
    run(&mut state, dodge, DODGE_TICKS);
    assert!(state.player.position.z > START.z + 1.0);

    let mut state = new_game();
    run(&mut state, PlayerInput { jump: true, ..IDLE }, 1);
    run(&mut state, dodge, 1);
    assert_eq!(state.player.action, PlayerAction::Free);
}

#[test]
fn swinging_costs_stamina_and_needs_it() {
    let mut state = new_game();
    run(&mut state, ATTACK, 1);
    assert!(state.player.stamina < PLAYER_MAX_STAMINA - ATTACK_STAMINA + 1.0);
    let mut state = new_game();
    state.player.stamina = 0.0;
    run(&mut state, ATTACK, 1);
    assert_eq!(state.player.action, PlayerAction::Free);
}

#[test]
fn a_worn_out_trap_hurts_only_once_more() {
    let mut state = rich_game();
    place(&mut state, BuildingKind::SpikeTrap, AHEAD);
    state.buildings[0].hp = TRAP_WEAR;
    let centre = AHEAD.centre();
    for _ in 0..2 {
        add_enemy(
            &mut state,
            EnemyKind::Brute,
            Vec3::new(centre.x, 1.0, centre.y),
        );
    }
    run(&mut state, IDLE, TRAP_INTERVAL_TICKS);
    let hurt = state
        .enemies
        .iter()
        .filter(|e| e.hp < EnemyKind::Brute.spec().max_hp)
        .count();
    assert_eq!(hurt, 1);
    assert!(state.buildings.is_empty());
}

/// Fights like a careful beginner: faces the nearest enemy and swings when it is close.
fn fight(state: &GameState) -> PlayerInput {
    let at = state.player.position;
    let nearest = state
        .enemies
        .iter()
        .map(|enemy| enemy.position - at)
        .min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
    match nearest {
        Some(offset) => PlayerInput {
            yaw: (-offset.x).atan2(-offset.z),
            attack: offset.length() < ATTACK_RANGE,
            ..IDLE
        },
        None => IDLE,
    }
}

fn prepared_for_night() -> GameState {
    let mut state = rich_game();
    let spear = (ToolKind::Spear, ToolTier::Wood);
    state.player.inventory.tools.extend([spear]);
    fence_in(&mut state);
    state.day_night.elapsed_ticks = DAY_TICKS - 1;
    state
}

/// Plays until the end of the night, or until death.
fn play_night(state: &mut GameState) -> Vec<GameEvent> {
    let mut events = Vec::new();
    for _ in 0..=NIGHT_TICKS {
        let input = fight(state);
        state.step(&input, &Meadow, &mut events);
        assert!(state.player.position.is_finite());
        for enemy in &state.enemies {
            assert!(enemy.position.is_finite() && enemy.hp > 0.0);
        }
    }
    events
}

#[test]
fn a_whole_night_is_identical_every_time_even_through_a_save() {
    let mut first = prepared_for_night();
    let mut second = first.clone();
    let events = play_night(&mut first);
    assert_eq!(play_night(&mut second), events);
    assert_eq!(first, second);

    let mut resumed = prepared_for_night();
    let mut resumed_events = Vec::new();
    for tick in 0..=NIGHT_TICKS {
        // Often enough to interrupt swings, bites and spawns.
        if tick % 501 == 0 {
            resumed = save::from_json(&save::to_json(&resumed, 1).unwrap(), 1).unwrap();
        }
        let input = fight(&resumed);
        resumed.step(&input, &Meadow, &mut resumed_events);
    }
    assert_eq!(resumed_events, events);
    assert_eq!(resumed, first);
}

#[test]
fn a_later_night_on_hills_with_brutes_and_repairs_is_identical_through_saves() {
    let hills = Land(|x: f32, z: f32| 5.0 + (x * 0.1).sin() + (z * 0.07).cos());
    let play = |interval: Option<u32>| {
        let mut state = prepared_for_night();
        state.day_night.elapsed_ticks = 0;
        for (kind, x) in [(BuildingKind::SpikeTrap, 2), (BuildingKind::Torch, -2)] {
            place(&mut state, kind, GridCell { x, z: 0 });
        }
        let inventory = &mut state.player.inventory;
        inventory.tools.insert(ToolKind::Hammer, ToolTier::Stone);
        inventory.tools.insert(ToolKind::Spear, ToolTier::Metal);
        start_night(&mut state, 3);
        let (mut events, mut brutes) = (Vec::new(), 0);
        for tick in 0..=NIGHT_TICKS {
            if interval.is_some_and(|interval| tick % interval == 0) {
                state = save::from_json(&save::to_json(&state, 1).unwrap(), 1).unwrap();
            }
            let mut input = fight(&state);
            let fence = state.buildings.iter().find(|b| b.hp < 60.0);
            input.command = fence.map(|b| PlayerCommand::Repair(b.id));
            state.step(&input, &hills, &mut events);
            brutes += usize::from(state.enemies.iter().any(|e| e.kind == EnemyKind::Brute));
        }
        assert!(brutes > 0);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, GameEvent::BuildingRepaired { .. }))
        );
        (state, events)
    };
    let expected = play(None);
    assert_eq!(play(None), expected);
    assert_eq!(play(Some(37)), expected);
}

#[test]
fn the_first_night_is_survived_by_fighting_and_lost_by_standing_still() {
    let mut fighter = prepared_for_night();
    let events = play_night(&mut fighter);
    let kills = events
        .iter()
        .filter(|e| matches!(e, GameEvent::EnemyDefeated { .. }))
        .count();
    assert_eq!(fighter.run, RunState::Surviving);
    assert_eq!(fighter.day_night.day, 2);
    assert_eq!(kills as u32, WAVE_BASE + WAVE_GROWTH);

    let mut idler = new_game();
    idler.day_night.elapsed_ticks = DAY_TICKS - 1;
    let events = run(&mut idler, IDLE, NIGHT_TICKS);
    assert_eq!(events.last(), Some(&GameEvent::PlayerDied));
}

#[test]
fn wounds_heal_by_day_but_not_at_night() {
    let mut state = new_game();
    state.player.hp = 50.0;
    run(&mut state, IDLE, 10 * TICK_HZ);
    assert!((state.player.hp - 50.0 - 10.0 * HEAL_PER_SECOND).abs() < 0.01);
    start_night(&mut state, 1);
    run(&mut state, IDLE, 1);
    let hp = state.player.hp;
    run(&mut state, IDLE, TICK_HZ);
    assert_eq!(state.player.hp, hp);
}

#[test]
fn the_ship_is_solid_but_lets_go_of_whoever_is_inside() {
    let away = SHIP_HULL + BODY_RADIUS;
    let forward = PlayerInput {
        movement: Vec2::Y,
        ..Default::default()
    };
    let ship = |state: &GameState| state.shipyard.position.xz();
    // Around it, even from straight ahead.
    for aside in [0.0, 1.0] {
        let mut state = new_game();
        // Yaw 0 walks along -Z.
        state.player.position = state.shipyard.position + Vec3::new(aside, 0.0, 6.0);
        for _ in 0..4 * TICK_HZ {
            run(&mut state, forward, 1);
            let at = state.player.position.xz();
            let distance = at.distance(keel(ship(&state), at));
            assert!(distance > away - 0.01, "{distance}");
        }
        assert!(state.player.position.z < ship(&state).y, "{aside}");
    }
    let mut state = new_game();
    state.player.position = state.shipyard.position;
    run(&mut state, forward, TICK_HZ);
    assert!(state.player.position.xz().distance(ship(&state)) > away);
}
