//! How the creatures of the night hunt.

use glam::{Vec2, Vec3, Vec3Swizzles};
use sim::{config::*, *};

struct Flat;

impl Ground for Flat {
    fn height_at(&self, _x: f32, _z: f32) -> f32 {
        1.0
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

/// The player looks north at the enemy, which is so far away.
fn meet(kind: EnemyKind, distance: f32, stance: Stance) -> GameState {
    let at = Vec3::new(0.0, 1.0, 0.0);
    let mut state = GameState::new(5, at, Vec3::new(0.0, 1.0, 300.0), |_| Vec3::X * 9_000.0);
    // A forest somewhere else, or one would grow here.
    plant(&mut state, Vec2::new(400.0, 400.0));
    state.day_night.day = 3;
    add(&mut state, kind, Vec3::new(0.0, 1.0, -distance), stance);
    state
}

fn plant(state: &mut GameState, at: Vec2) {
    state.nodes.push(Node {
        kind: NodeKind::Tree,
        position: Vec3::new(at.x, 1.0, at.y),
        hp: 60.0,
        back_on_day: 0,
    });
    state.grow_nodes(&Flat);
}

fn add(state: &mut GameState, kind: EnemyKind, at: Vec3, stance: Stance) {
    let id = state.allocate_id();
    let mut enemy = Enemy::new(id, kind, at);
    enemy.stance = stance;
    enemy.facing = Vec2::Y;
    state.enemies.push(enemy);
}

fn run(state: &mut GameState, input: PlayerInput, ticks: u32) -> Vec<GameEvent> {
    let mut events = Vec::new();
    for _ in 0..ticks {
        state.step(&input, &Flat, &mut events);
    }
    events
}

fn windup(strike: Strike) -> Stance {
    Stance::Windup {
        strike,
        ticks_left: strike.spec().windup_ticks,
    }
}

#[test]
fn every_strike_hurts_whoever_stands_still_and_misses_whoever_reacts() {
    let aside = PlayerInput {
        movement: Vec2::X,
        sprint: true,
        ..IDLE
    };
    let back = PlayerInput {
        movement: Vec2::NEG_Y,
        sprint: true,
        ..IDLE
    };
    for (kind, strike, distance, answer) in [
        (EnemyKind::Crawler, Strike::Bite, 1.4, back),
        (EnemyKind::Crawler, Strike::Lunge, 5.0, aside),
        (EnemyKind::Crawler, Strike::Pounce, 7.0, aside),
        (EnemyKind::Crawler, Strike::Spit, 11.0, aside),
        (EnemyKind::Brute, Strike::Sweep, 1.8, back),
        (EnemyKind::Brute, Strike::Charge, 9.0, aside),
        (EnemyKind::Brute, Strike::Slam, 2.5, back),
    ] {
        let spec = strike.spec();
        // Venom flies on for a while.
        let time = spec.windup_ticks + spec.ticks + if strike == Strike::Spit { 60 } else { 0 };
        let mut state = meet(kind, distance, windup(strike));
        run(&mut state, IDLE, time);
        assert!(state.player.hp < PLAYER_MAX_HP, "{strike:?} misses");
        let mut state = meet(kind, distance, windup(strike));
        run(&mut state, IDLE, spec.windup_ticks / 3);
        run(&mut state, answer, time - spec.windup_ticks / 3);
        assert_eq!(
            state.player.hp, PLAYER_MAX_HP,
            "{strike:?} cannot be avoided"
        );
    }
}

#[test]
fn walking_aside_is_enough_without_any_stamina() {
    for (strike, distance) in [
        (Strike::Pounce, 5.0),
        (Strike::Pounce, 8.0),
        (Strike::Lunge, 5.0),
    ] {
        let mut state = meet(EnemyKind::Crawler, distance, windup(strike));
        state.player.stamina = 0.0;
        let spec = strike.spec();
        run(&mut state, IDLE, spec.windup_ticks / 3);
        let aside = PlayerInput {
            movement: Vec2::X,
            ..IDLE
        };
        run(&mut state, aside, spec.windup_ticks + spec.ticks);
        assert_eq!(state.player.hp, PLAYER_MAX_HP, "{strike:?} from {distance}");
    }
}

#[test]
fn a_jump_saves_from_a_slam() {
    let mut state = meet(EnemyKind::Brute, 2.5, windup(Strike::Slam));
    run(&mut state, IDLE, Strike::Slam.spec().windup_ticks - 4);
    let jump = PlayerInput { jump: true, ..IDLE };
    run(&mut state, jump, 1);
    run(&mut state, IDLE, 4 + Strike::Slam.spec().ticks);
    assert_eq!(state.player.hp, PLAYER_MAX_HP);
}

#[test]
fn who_waits_stays_in_the_dark_behind_a_tree() {
    let mut state = meet(EnemyKind::Crawler, 18.0, Stance::Lurk { ticks_left: 600 });
    plant(&mut state, Vec2::new(3.0, -15.0));
    run(&mut state, IDLE, 500);
    let at = state.enemies[0].position.xz();
    let tree = Vec2::new(3.0, -15.0);
    assert!(at.distance(tree) < 1.4, "{at}");
    assert!(at.length() > tree.length(), "on the side of the player");
}

#[test]
fn a_crawler_climbs_a_tree_and_jumps_down_at_the_player() {
    let mut state = meet(EnemyKind::Crawler, 9.0, Stance::Climb { node: 1 });
    plant(&mut state, Vec2::new(0.0, -6.0));
    let node = state
        .nodes
        .iter()
        .position(|n| n.position.z == -6.0)
        .unwrap() as u32;
    state.enemies[0].stance = Stance::Climb { node };
    let mut highest: f32 = 0.0;
    let mut events = Vec::new();
    for _ in 0..8 * TICK_HZ {
        events.extend(run(&mut state, IDLE, 1));
        highest = highest.max(state.enemies[0].position.y);
        if state.player.hp < PLAYER_MAX_HP {
            break;
        }
    }
    let id = state.enemies[0].id;
    let strike = Strike::Pounce;
    assert!(highest >= 1.0 + PERCH_HEIGHT, "{highest}");
    assert!(events.contains(&GameEvent::EnemyThreatens { id, strike }));
    assert!(state.player.hp < PLAYER_MAX_HP);
    run(&mut state, IDLE, TICK_HZ);
    assert!((state.enemies[0].position.y - 1.0).abs() < 0.05);
}

#[test]
fn a_blow_or_an_axe_brings_it_down_again() {
    let perch = |state: &mut GameState| {
        plant(state, Vec2::new(0.0, -2.0));
        let node = state
            .nodes
            .iter()
            .position(|n| n.position.z == -2.0)
            .unwrap() as u32;
        let ticks_left = 40;
        state.enemies[0].stance = Stance::Perch { node, ticks_left };
        state.enemies[0].position.y = 1.0 + PERCH_HEIGHT;
        node
    };
    let mut state = meet(EnemyKind::Crawler, 1.2, Stance::Rush);
    let node = perch(&mut state);
    state.nodes[node as usize].hp = 0.0;
    state.nodes[node as usize].back_on_day = 9;
    run(&mut state, IDLE, TICK_HZ);
    assert!(matches!(state.enemies[0].stance, Stance::Recover { .. }));
    assert!((state.enemies[0].position.y - 1.0).abs() < 0.05);
}

#[test]
fn a_pack_takes_turns() {
    for (day, turns) in [(1, 1), (4, 2), (9, 3)] {
        let mut state = meet(EnemyKind::Crawler, 5.0, Stance::Rush);
        state.day_night.day = day;
        for i in 1..8 {
            let way = Vec2::from_angle(i as f32 * 0.8) * 5.0;
            let at = Vec3::new(way.x, 1.0, way.y);
            add(&mut state, EnemyKind::Crawler, at, Stance::Rush);
        }
        let mut most = 0;
        for _ in 0..10 * TICK_HZ {
            state.player.hp = PLAYER_MAX_HP;
            run(&mut state, IDLE, 1);
            most = most.max(state.enemies.iter().filter(|e| e.has_the_turn()).count());
        }
        assert_eq!(most, turns, "day {day}");
    }
}

#[test]
fn raised_arms_stop_blows_from_the_front_only() {
    let blow = |facing: Vec2| {
        let mut state = meet(EnemyKind::Brute, 1.5, Stance::Guard { ticks_left: 40 });
        state.enemies[0].facing = facing;
        state.player.action = PlayerAction::Attack {
            ticks_left: ATTACK_HIT_TICKS_LEFT + 1,
        };
        let events = run(&mut state, IDLE, 1);
        let guarded = |e: &GameEvent| matches!(e, GameEvent::EnemyGuarded { .. });
        let lost = EnemyKind::Brute.spec().max_hp - state.enemies[0].hp;
        (events.iter().any(guarded), lost)
    };
    let (front, weak) = blow(Vec2::Y);
    let (behind, full) = blow(Vec2::NEG_Y);
    assert!(front && !behind);
    assert!((weak - full * GUARD_FACTOR).abs() < 1e-3);
}

#[test]
fn a_charge_ends_at_a_wall_and_leaves_the_brute_open() {
    let mut state = meet(EnemyKind::Brute, 8.0, windup(Strike::Charge));
    let id = state.allocate_id();
    let kind = BuildingKind::Wall;
    state.buildings.push(Building {
        id,
        kind,
        spot: Spot::on_ground(Vec2::new(0.0, -3.0), 0.0),
        hp: kind.spec().max_hp,
        condition: Condition::Ready,
    });
    let spec = Strike::Charge.spec();
    run(&mut state, IDLE, spec.windup_ticks + spec.ticks);
    assert_eq!(state.player.hp, PLAYER_MAX_HP);
    assert!(state.buildings[0].hp < kind.spec().max_hp);
    assert!(matches!(state.enemies[0].stance, Stance::Recover { .. }));
}

#[test]
fn a_crawler_steps_back_from_some_blows() {
    let mut evaded = 0;
    for seed in 0..40 {
        let mut state = meet(EnemyKind::Crawler, 2.2, Stance::Rush);
        for _ in 0..seed {
            // Another place in the same row of random numbers.
            state.scatter_resources(&Flat);
        }
        state.enemies[0].stance = Stance::Circle {
            ticks_left: 60,
            left: true,
        };
        let attack = PlayerInput {
            attack: true,
            ..IDLE
        };
        let mut events = run(&mut state, attack, 1);
        events.extend(run(&mut state, IDLE, ATTACK_TICKS));
        let evades = |e: &GameEvent| matches!(e, GameEvent::EnemyEvaded { .. });
        evaded += u32::from(events.iter().any(evades));
    }
    assert!((8..32).contains(&evaded), "{evaded} of 40");
}

#[test]
fn a_fight_can_be_saved_at_any_time() {
    let mut state = meet(EnemyKind::Crawler, 9.0, Stance::Rush);
    add(
        &mut state,
        EnemyKind::Brute,
        Vec3::new(9.0, 1.0, 0.0),
        Stance::Rush,
    );
    add(
        &mut state,
        EnemyKind::Crawler,
        Vec3::new(0.0, 1.0, 12.0),
        windup(Strike::Spit),
    );
    let mut kinds = std::collections::BTreeSet::new();
    for _ in 0..60 {
        run(&mut state, IDLE, 13);
        state.player.hp = PLAYER_MAX_HP;
        for enemy in &state.enemies {
            kinds.insert(
                format!("{:?}", enemy.stance)
                    .split(' ')
                    .next()
                    .unwrap()
                    .to_owned(),
            );
        }
        let json = save::to_json(&state, 1).unwrap();
        assert_eq!(save::from_json(&json, 1).unwrap(), state);
    }
    assert!(kinds.len() >= 5, "{kinds:?}");
}
