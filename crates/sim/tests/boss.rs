//! Every state change of a boss, and the way from the first blow to the installed ship part.

mod common;

use common::duel;
use glam::{Vec2, Vec3};
use sim::{config::*, save, *};

struct Land<F>(F);

impl<F: Fn(f32, f32) -> f32> Ground for Land<F> {
    fn height_at(&self, x: f32, z: f32) -> f32 {
        (self.0)(x, z)
    }
}

const MEADOW: Land<fn(f32, f32) -> f32> = Land(|_, _| 1.0);
const HOME: Vec3 = Vec3::new(1.0, 1.0, 1.0);
const SHIP: Vec3 = Vec3::new(1.0, 1.0, 60.0);
const WARDEN: BossKind = BossKind::WreckWarden;

/// The player stands `distance` south of the boss `kind`, which has not noticed them yet.
fn meet(kind: BossKind, distance: f32) -> GameState {
    let player = HOME + Vec3::Z * distance;
    let mut state = GameState::new(7, player, SHIP, |other| {
        if other == kind {
            HOME
        } else {
            Vec3::X * 10_000.0
        }
    });
    state.player.grounded = true;
    state
}

fn boss(state: &mut GameState, kind: BossKind) -> &mut Boss {
    state.bosses.iter_mut().find(|b| b.kind == kind).unwrap()
}

fn state_of(state: &GameState, kind: BossKind) -> BossState {
    state.bosses.iter().find(|b| b.kind == kind).unwrap().state
}

fn run_on(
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

fn idle(state: &mut GameState, ticks: u32) -> Vec<GameEvent> {
    run_on(state, PlayerInput::default(), &MEADOW, ticks)
}

fn begin(state: &mut GameState, kind: BossKind, attack: BossAttack, facing: Vec2) {
    let boss = boss(state, kind);
    boss.facing = facing;
    boss.state = BossState::Telegraph {
        attack,
        ticks_left: 1,
    };
}

fn hurt(events: &[GameEvent], target: Target) -> Vec<f32> {
    events
        .iter()
        .filter_map(|event| match event {
            GameEvent::Damaged { target: t, amount } if *t == target => Some(*amount),
            _ => None,
        })
        .collect()
}

#[test]
fn it_patrols_its_home_until_it_sees_the_player() {
    let mut state = meet(WARDEN, BOSS_SIGHT + BOSS_PATROL_RADIUS + 1.0);
    let mut furthest = 0.0f32;
    for _ in 0..60 * TICK_HZ {
        idle(&mut state, 1);
        assert!(matches!(state_of(&state, WARDEN), BossState::Patrol { .. }));
        furthest = furthest.max(boss(&mut state, WARDEN).position.distance(HOME));
    }
    assert!((1.0..=BOSS_PATROL_RADIUS + 0.1).contains(&furthest));

    state.player.position = HOME + Vec3::Z * 5.0;
    idle(&mut state, 1);
    assert_eq!(state_of(&state, WARDEN), BossState::Chase);
}

#[test]
fn it_gives_up_far_from_home_and_recovers() {
    let mut state = meet(WARDEN, BOSS_SIGHT + BOSS_PATROL_RADIUS + 1.0);
    boss(&mut state, WARDEN).state = BossState::Chase;
    boss(&mut state, WARDEN).hp = 100.0;
    idle(&mut state, 1);
    assert_eq!(state_of(&state, WARDEN), BossState::Chase);
    boss(&mut state, WARDEN).position = HOME + Vec3::Z * (BOSS_LEASH + 0.5);
    state.player.position = HOME + Vec3::Z * (BOSS_LEASH + 13.0);
    idle(&mut state, 1);
    assert_eq!(
        state_of(&state, WARDEN),
        BossState::Patrol { waypoint: HOME }
    );
    idle(&mut state, (1.0 / BOSS_HEAL_PER_SECOND) as u32 * TICK_HZ);
    assert!(matches!(state_of(&state, WARDEN), BossState::Patrol { .. }));
    assert_eq!(boss(&mut state, WARDEN).hp, WARDEN.spec().max_hp);
}

#[test]
fn each_attack_is_telegraphed_performed_and_recovered_from_on_the_exact_ticks() {
    for (kind, attack, distance) in [
        (WARDEN, BossAttack::Swipe, 2.0),
        (WARDEN, BossAttack::Charge, 8.0),
        (BossKind::CoralGolem, BossAttack::Slam, 3.9),
    ] {
        let spec = attack.spec();
        let mut state = meet(kind, distance);
        boss(&mut state, kind).state = BossState::Chase;
        idle(&mut state, 1);
        assert_eq!(
            state_of(&state, kind),
            BossState::Telegraph {
                attack,
                ticks_left: spec.telegraph_ticks
            }
        );
        let events = idle(&mut state, spec.telegraph_ticks);
        assert!(events.is_empty(), "hurt during the telegraph");
        assert_eq!(
            state_of(&state, kind),
            BossState::Attack {
                attack,
                ticks_left: spec.attack_ticks
            }
        );
        // Out of the way, so that a charge runs its full length.
        state.player.position += Vec3::X * 20.0;
        idle(&mut state, spec.attack_ticks);
        assert_eq!(
            state_of(&state, kind),
            BossState::Stagger {
                ticks_left: spec.recovery_ticks
            }
        );
        idle(&mut state, spec.recovery_ticks);
        assert_eq!(state_of(&state, kind), BossState::Chase);
    }
}

#[test]
fn attacks_only_reach_where_they_were_aimed() {
    let swipe = BossAttack::Swipe;
    let slam = BossAttack::Slam;
    let golem = BossKind::CoralGolem;
    for (kind, attack, facing, distance, hit) in [
        (WARDEN, swipe, Vec2::Y, 3.0, true),
        (WARDEN, swipe, Vec2::NEG_Y, 3.0, false),
        (WARDEN, swipe, Vec2::Y, 4.6, false),
        (golem, slam, Vec2::NEG_Y, 4.5, true),
        (golem, slam, Vec2::Y, 5.5, false),
    ] {
        let mut state = meet(kind, distance);
        begin(&mut state, kind, attack, facing);
        let events = idle(&mut state, 2);
        let expected = kind.spec().damage * attack.spec().damage_factor;
        let expected = if hit { vec![expected] } else { vec![] };
        assert_eq!(
            hurt(&events, Target::Player),
            expected,
            "{attack:?} {distance}"
        );
    }
}

#[test]
fn a_slam_misses_whoever_jumps_and_a_dodge_avoids_everything() {
    let golem = BossKind::CoralGolem;
    for (attack, input) in [
        (
            BossAttack::Slam,
            PlayerInput {
                jump: true,
                ..Default::default()
            },
        ),
        (
            BossAttack::Slam,
            PlayerInput {
                dodge: true,
                ..Default::default()
            },
        ),
        (
            BossAttack::Swipe,
            PlayerInput {
                dodge: true,
                ..Default::default()
            },
        ),
    ] {
        let mut state = meet(golem, 2.0);
        begin(&mut state, golem, attack, Vec2::Y);
        let events = run_on(&mut state, input, &MEADOW, 2);
        assert!(events.is_empty(), "{attack:?}: {events:?}");
    }
}

#[test]
fn a_charge_hits_once_in_a_straight_line() {
    let mut state = meet(WARDEN, 8.0);
    begin(&mut state, WARDEN, BossAttack::Charge, Vec2::Y);
    let events = idle(&mut state, 60);
    let damage = WARDEN.spec().damage * BossAttack::Charge.spec().damage_factor;
    assert_eq!(hurt(&events, Target::Player), [damage]);
    assert!(matches!(
        state_of(&state, WARDEN),
        BossState::Stagger { .. }
    ));

    let mut state = meet(WARDEN, 8.0);
    state.player.position.x += 3.0;
    begin(&mut state, WARDEN, BossAttack::Charge, Vec2::Y);
    let events = idle(&mut state, 1 + BossAttack::Charge.spec().attack_ticks);
    assert!(events.is_empty());
    let run = boss(&mut state, WARDEN).position.z - HOME.z;
    let ticks = BossAttack::Charge.spec().attack_ticks as f32;
    assert!((run - BOSS_CHARGE_SPEED * ticks * TICK_SECONDS).abs() < 0.01);
}

#[test]
fn charging_into_a_fence_or_a_cliff_stuns_for_longer() {
    let cell = GridCell { x: 0, z: 2 };
    let mut state = meet(WARDEN, 12.0);
    let id = state.allocate_id();
    state.buildings.push(Building {
        id,
        kind: BuildingKind::Fence,
        cell,
        rotation: 0,
        hp: BuildingKind::Fence.spec().max_hp,
        condition: Condition::Ready,
    });
    let stunned = BossState::Stagger {
        ticks_left: BOSS_CRASH_TICKS,
    };
    let crash = |state: &mut GameState, ground: &Land<fn(f32, f32) -> f32>| {
        begin(state, WARDEN, BossAttack::Charge, Vec2::Y);
        let mut events = Vec::new();
        for _ in 0..40 {
            state.step(&PlayerInput::default(), ground, &mut events);
            if state_of(state, WARDEN) == stunned {
                return events;
            }
        }
        panic!("no crash");
    };
    let events = crash(&mut state, &MEADOW);
    assert_eq!(hurt(&events, Target::Building(id)).len(), 1);
    assert!(boss(&mut state, WARDEN).position.z < 4.0);

    let cliff = Land((|_, z| if z > 5.0 { 9.0 } else { 1.0 }) as fn(f32, f32) -> f32);
    let mut state = meet(WARDEN, 12.0);
    crash(&mut state, &cliff);
    assert!(boss(&mut state, WARDEN).position.z <= 5.0);
}

#[test]
fn it_breaks_through_fences_to_reach_the_player() {
    let mut state = meet(WARDEN, 4.5);
    for x in -3..=3 {
        let id = state.allocate_id();
        state.buildings.push(Building {
            id,
            kind: BuildingKind::Fence,
            cell: GridCell { x, z: 1 },
            rotation: 0,
            hp: 30.0,
            condition: Condition::Ready,
        });
    }
    let events = idle(&mut state, 15 * TICK_HZ);
    let broken = |e: &GameEvent| matches!(e, GameEvent::BuildingDestroyed { .. });
    assert!(events.iter().any(broken));
    assert!(!hurt(&events, Target::Player).is_empty());
}

#[test]
fn blows_wake_it_and_hurt_more_while_it_staggers() {
    let swing = PlayerInput {
        attack: true,
        ..Default::default()
    };
    let ticks = ATTACK_TICKS - ATTACK_HIT_TICKS_LEFT + 1;
    for (before, factor) in [
        (BossState::Patrol { waypoint: HOME }, 1.0),
        (
            BossState::Stagger {
                ticks_left: BOSS_CRASH_TICKS,
            },
            STAGGER_BONUS,
        ),
    ] {
        let mut state = meet(WARDEN, 3.0);
        boss(&mut state, WARDEN).state = before;
        let events = run_on(&mut state, swing, &MEADOW, ticks);
        assert_eq!(
            hurt(&events, Target::Boss(WARDEN)),
            [BARE_HANDS_DAMAGE * factor]
        );
        assert!(!matches!(
            state_of(&state, WARDEN),
            BossState::Patrol { .. }
        ));
    }
}

#[test]
fn the_first_boss_can_be_beaten_and_its_part_reaches_the_ship() {
    let mut state = meet(WARDEN, 10.0);
    let tools = &mut state.player.inventory.tools;
    tools.insert(ToolKind::Spear, ToolTier::Metal);
    let mut events = Vec::new();
    let mut ticks = 0;
    while state_of(&state, WARDEN) != BossState::Defeated {
        let input = duel(&state, WARDEN);
        state.step(&input, &MEADOW, &mut events);
        ticks += 1;
        assert_eq!(
            state.run,
            RunState::Surviving,
            "lost after {ticks} ticks to {:?}",
            state.bosses[0]
        );
        assert!(ticks < 5 * 60 * TICK_HZ, "took too long");
        if ticks % 97 == 0 {
            let loaded = save::from_json(&save::to_json(&state, 1).unwrap(), 1).unwrap();
            assert_eq!(loaded, state);
        }
    }
    let defeats = |events: &[GameEvent]| {
        let defeat = GameEvent::BossDefeated(WARDEN);
        events.iter().filter(|&&e| e == defeat).count()
    };
    assert_eq!(defeats(&events), 1);
    assert_eq!(state.pickups.len(), 2);

    // The dead stay dead and drop nothing more.
    state.player.position = state.pickups[0].position;
    let swing = PlayerInput {
        attack: true,
        ..Default::default()
    };
    let events = run_on(&mut state, swing, &MEADOW, 5 * TICK_HZ);
    assert_eq!(defeats(&events), 0);
    assert!(hurt(&events, Target::Boss(WARDEN)).is_empty());
    assert_eq!(state.pickups.len(), 2);
    state.shipyard.slipway = true;

    let interact = PlayerInput {
        interact: true,
        ..Default::default()
    };
    run_on(&mut state, interact, &MEADOW, 1);
    state.player.position = SHIP;
    let events = run_on(&mut state, interact, &MEADOW, 1);
    assert_eq!(events, [GameEvent::ShipPartInstalled(ShipPart::Rudder)]);
    assert_eq!(state.shipyard.progress(), (1, 3));
}

#[test]
fn standing_still_in_front_of_any_boss_is_fatal() {
    for kind in BossKind::ALL {
        let mut state = meet(kind, 6.0);
        let events = idle(&mut state, 120 * TICK_HZ);
        assert_eq!(events.last(), Some(&GameEvent::PlayerDied), "{kind:?}");
    }
}

#[test]
fn impossible_bosses_are_rejected_on_load() {
    let breaks: [fn(&mut Boss); 5] = [
        |b| b.hp = 0.0,
        |b| b.hp = 1e9,
        |b| b.facing = Vec2::ZERO,
        |b| b.state = BossState::Defeated,
        |b| {
            b.state = BossState::Stagger {
                ticks_left: u32::MAX,
            }
        },
    ];
    for (index, break_it) in breaks.into_iter().enumerate() {
        let mut state = meet(WARDEN, 5.0);
        break_it(boss(&mut state, WARDEN));
        let result = save::from_json(&save::to_json(&state, 1).unwrap(), 1);
        assert!(
            matches!(result, Err(save::SaveError::Invalid("boss"))),
            "{index}"
        );
    }
}

fn add_fence(state: &mut GameState, x: i32, z: i32, hp: f32) -> EntityId {
    let id = state.allocate_id();
    state.buildings.push(Building {
        id,
        kind: BuildingKind::Fence,
        cell: GridCell { x, z },
        rotation: 0,
        hp,
        condition: Condition::Ready,
    });
    id
}

#[test]
fn no_boss_can_be_poked_from_beyond_its_own_attacks() {
    for kind in BossKind::ALL {
        for step in 0..=36 {
            let mut state = meet(kind, step as f32 / 10.0);
            boss(&mut state, kind).state = BossState::Chase;
            idle(&mut state, 1);
            let state = state_of(&state, kind);
            assert!(
                matches!(state, BossState::Telegraph { .. }),
                "{kind:?} {step}"
            );
        }
    }
}

#[test]
fn it_fights_back_when_hit_from_outside_its_territory() {
    let mut state = meet(WARDEN, BOSS_LEASH + 1.0);
    let near_edge = HOME + Vec3::Z * (BOSS_LEASH - 1.0);
    boss(&mut state, WARDEN).position = near_edge;
    boss(&mut state, WARDEN).state = BossState::Patrol {
        waypoint: near_edge,
    };
    idle(&mut state, 1);
    // Out of its territory, the player is not noticed.
    assert!(matches!(state_of(&state, WARDEN), BossState::Patrol { .. }));
    let swing = PlayerInput {
        attack: true,
        ..Default::default()
    };
    run_on(&mut state, swing, &MEADOW, ATTACK_TICKS);
    assert!(matches!(
        state_of(&state, WARDEN),
        BossState::Telegraph { .. }
    ));
    idle(&mut state, 2 * TICK_HZ);
    assert!(state.player.hp < PLAYER_MAX_HP);
}

#[test]
fn a_patrol_breaks_out_of_fences() {
    let mut state = meet(WARDEN, 300.0);
    for x in -1..=1 {
        for z in -1..=1 {
            if (x, z) != (0, 0) {
                add_fence(&mut state, x, z, 1.0);
            }
        }
    }
    idle(&mut state, 60 * TICK_HZ);
    assert!(state.buildings.len() < 8);
}

#[test]
fn the_aim_is_fixed_when_the_telegraph_begins() {
    let mut state = meet(WARDEN, 3.0);
    boss(&mut state, WARDEN).state = BossState::Chase;
    idle(&mut state, 1);
    state.player.position = HOME + Vec3::X * 3.0;
    let spec = BossAttack::Swipe.spec();
    let events = idle(&mut state, spec.telegraph_ticks + spec.attack_ticks);
    assert!(events.is_empty(), "{events:?}");
    assert_eq!(boss(&mut state, WARDEN).facing, Vec2::Y);
}

#[test]
fn a_dodge_lets_a_charge_pass() {
    let mut state = meet(WARDEN, 4.0);
    // Dodging into it, so that they meet.
    let dodge = PlayerInput {
        dodge: true,
        movement: Vec2::Y,
        ..Default::default()
    };
    boss(&mut state, WARDEN).facing = Vec2::Y;
    boss(&mut state, WARDEN).state = BossState::Attack {
        attack: BossAttack::Charge,
        ticks_left: BossAttack::Charge.spec().attack_ticks,
    };
    let mut events = run_on(&mut state, dodge, &MEADOW, 1);
    events.extend(idle(&mut state, DODGE_TICKS - 1));
    assert!(events.is_empty(), "{events:?}");
    let passed = boss(&mut state, WARDEN).position.z - state.player.position.z;
    assert!(passed > 0.0, "never met");
}

#[test]
fn height_separates_a_boss_from_players_and_fences() {
    let cliff = Land(|_, z| if z > 2.5 { 6.0 } else { 1.0 });
    let mut state = meet(WARDEN, 3.0);
    state.player.position.y = 6.0;
    boss(&mut state, WARDEN).state = BossState::Chase;
    run_on(&mut state, PlayerInput::default(), &cliff, TICK_HZ);
    assert_eq!(state_of(&state, WARDEN), BossState::Chase);

    // Fences above, behind and in front; only the last is hit.
    let mut state = meet(WARDEN, 300.0);
    add_fence(&mut state, 0, 1, 1.0);
    let behind = add_fence(&mut state, 0, -1, 1.0);
    begin(&mut state, WARDEN, BossAttack::Swipe, Vec2::Y);
    run_on(&mut state, PlayerInput::default(), &cliff, 2);
    assert_eq!(state.buildings.len(), 2);
    begin(&mut state, WARDEN, BossAttack::Swipe, Vec2::Y);
    idle(&mut state, 2);
    assert_eq!(state.buildings.len(), 1);
    assert_eq!(state.buildings[0].id, behind);
}

#[test]
fn nothing_solid_is_built_on_a_living_boss() {
    for (alive, built) in [(true, 0), (false, 1)] {
        let mut state = meet(WARDEN, 4.0);
        let wood = (ResourceKind::Wood, 100);
        state.player.inventory.resources.extend([wood]);
        if !alive {
            boss(&mut state, WARDEN).hp = 0.0;
            boss(&mut state, WARDEN).state = BossState::Defeated;
        }
        let input = PlayerInput {
            command: Some(PlayerCommand::Build {
                kind: BuildingKind::Fence,
                cell: GridCell { x: 0, z: 0 },
                rotation: 0,
            }),
            ..Default::default()
        };
        run_on(&mut state, input, &MEADOW, 1);
        assert_eq!(state.buildings.len(), built);
    }
}

#[test]
fn a_charge_stops_at_deep_water_without_a_crash() {
    let shore = Land(|_, z| if z > 6.0 { -3.0 } else { 1.0 });
    let mut state = meet(WARDEN, 300.0);
    begin(&mut state, WARDEN, BossAttack::Charge, Vec2::Y);
    run_on(&mut state, PlayerInput::default(), &shore, 30);
    match state_of(&state, WARDEN) {
        BossState::Stagger { ticks_left } => {
            assert!(ticks_left <= BossAttack::Charge.spec().recovery_ticks);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_golem_is_shielded_while_the_sea_covers_its_feet() {
    let golem = BossKind::CoralGolem;
    let swing = PlayerInput {
        attack: true,
        ..Default::default()
    };
    let shore = Land(|_, _| 0.0);
    let quarter = u64::from(TIDE_PERIOD_TICKS / 4);
    for (tick, factor) in [(quarter, GOLEM_WET_FACTOR), (3 * quarter, 1.0)] {
        for (kind, factor) in [(golem, factor), (WARDEN, 1.0)] {
            let mut state = meet(kind, 3.0);
            state.tick = tick;
            boss(&mut state, kind).state = BossState::Stagger {
                ticks_left: BOSS_CRASH_TICKS,
            };
            boss(&mut state, kind).home.y = 0.0;
            // Lured uphill, it is still shielded.
            boss(&mut state, kind).position.y = 0.0;
            state.player.position.y = 0.0;
            let events = run_on(&mut state, swing, &shore, ATTACK_TICKS);
            let expected = BARE_HANDS_DAMAGE * STAGGER_BONUS * factor;
            assert_eq!(hurt(&events, Target::Boss(kind)), [expected]);
        }
    }
}

#[test]
fn a_raging_lord_is_faster() {
    let distance = |share: f32| {
        let lord = BossKind::IslandLord;
        // Between its attacks, so that it walks.
        let mut state = meet(lord, 4.9);
        boss(&mut state, lord).hp = lord.spec().max_hp * share;
        boss(&mut state, lord).state = BossState::Chase;
        idle(&mut state, 4);
        boss(&mut state, lord).position.distance(HOME)
    };
    assert!((distance(0.4) / distance(1.0) - LORD_RAGE_SPEED).abs() < 0.01);
}

#[test]
fn only_the_island_lord_rages_and_only_below_half() {
    let telegraph = |kind: BossKind, share: f32| {
        let mut state = meet(kind, 2.0);
        boss(&mut state, kind).hp = kind.spec().max_hp * share;
        boss(&mut state, kind).state = BossState::Chase;
        idle(&mut state, 1);
        match state_of(&state, kind) {
            BossState::Telegraph { attack, ticks_left } => {
                ticks_left as f32 / attack.spec().telegraph_ticks as f32
            }
            other => panic!("{other:?}"),
        }
    };
    for kind in BossKind::ALL {
        assert_eq!(telegraph(kind, 0.51), 1.0);
        let raging = telegraph(kind, 0.49) < 0.7;
        assert_eq!(raging, kind == BossKind::IslandLord);
    }
}
