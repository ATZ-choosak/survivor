//! Tide, the departure, and a whole run from the first day to the escape.

mod common;

use common::duel;
use glam::{Vec2, Vec3, Vec3Swizzles};
use sim::{Spot, Stance, config::*, save, *};

struct Land<F>(F);

impl<F: Fn(f32, f32) -> f32> Ground for Land<F> {
    fn height_at(&self, x: f32, z: f32) -> f32 {
        (self.0)(x, z)
    }
}

const MEADOW: Land<fn(f32, f32) -> f32> = Land(|_, _| 1.0);
const SHIP: Vec3 = Vec3::new(5.0, 1.0, 5.0);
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
const INTERACT: PlayerInput = PlayerInput {
    interact: true,
    ..IDLE
};

fn new_game() -> GameState {
    let start = Vec3::new(1.0, 1.0, 1.0);
    GameState::new(3, start, SHIP, |_| Vec3::X * 10_000.0)
}

/// At the ship with every part but the last installed, and the last in hand.
fn nearly_done() -> GameState {
    let mut state = new_game();
    state.shipyard.slipway = true;
    state.shipyard.hp = SHIP_MAX_HP;
    state.shipyard.installed.insert(ShipPart::Rudder);
    state.shipyard.installed.insert(ShipPart::Sail);
    state.player.inventory.ship_parts.insert(ShipPart::Engine);
    state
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

#[test]
fn the_sea_drowns_only_whoever_stays_under_for_too_long() {
    let seabed = Land(|_, _| -4.0);
    let breath = BREATH_TICKS * DIVER_BREATH as u32;
    let high = u64::from(TIDE_PERIOD_TICKS / 4);
    let mut state = new_game();
    state.player.position.y = -4.0;
    state.tick = high - u64::from(breath / 2);
    let down = PlayerInput {
        climb: -1.0,
        ..IDLE
    };
    run_on(&mut state, down, &seabed, breath - 4);
    assert_eq!(state.player.hp, PLAYER_MAX_HP);
    assert!((1..=2).contains(&state.player.breath_ticks));
    run_on(&mut state, down, &seabed, 6);
    // Dodging does not help.
    let dodge = PlayerInput {
        dodge: true,
        ..down
    };
    let events = run_on(&mut state, dodge, &seabed, 2 * TICK_HZ);
    assert_eq!(events.len(), 2, "{events:?}");
    assert!(state.player.hp < PLAYER_MAX_HP - DROWNING_DAMAGE);

    run_on(
        &mut state,
        IDLE,
        &MEADOW,
        BREATH_TICKS / BREATH_RECOVERY + 1,
    );
    // Standing on land that has risen under them.
    assert_eq!(state.player.breath_ticks, BREATH_TICKS);

    // Left alone, a body rises and floats with the head above the water.
    let mut afloat = new_game();
    afloat.player.position.y = -4.0;
    assert!(run_on(&mut afloat, IDLE, &seabed, 60 * TICK_HZ).is_empty());
    assert!(afloat.player.swimming);
    assert!((afloat.player.depth - FLOAT_DEPTH).abs() < 0.05);
    assert_eq!(afloat.player.breath_ticks, BREATH_TICKS);
}

#[test]
fn the_last_part_starts_the_countdown_and_the_ship_is_what_they_come_for() {
    let mut state = nearly_done();
    let events = run_on(&mut state, INTERACT, &MEADOW, 1);
    assert_eq!(
        events,
        [
            GameEvent::ShipPartInstalled(ShipPart::Engine),
            GameEvent::DepartureStarted
        ]
    );
    // Far from the ship, the player is left alone.
    state.player.position = Vec3::X * 300.0;
    let mut kinds = Vec::new();
    for _ in 0..30 * TICK_HZ {
        run_on(&mut state, IDLE, &MEADOW, 1);
        for enemy in &state.enemies {
            if !kinds.contains(&enemy.kind) {
                kinds.push(enemy.kind);
            }
            assert_eq!(enemy.target, EnemyTarget::Ship);
        }
    }
    assert_eq!(kinds.len(), 2);
    assert!(state.shipyard.hp < SHIP_MAX_HP);
    assert_eq!(state.player.hp, PLAYER_MAX_HP);
}

#[test]
fn a_wrecked_ship_ends_the_countdown_until_it_is_repaired() {
    let mut state = nearly_done();
    run_on(&mut state, INTERACT, &MEADOW, 1);
    state.shipyard.hp = 1.0;
    state.player.position = Vec3::X * 300.0;
    let events = run_on(&mut state, IDLE, &MEADOW, 30 * TICK_HZ);
    assert!(events.contains(&GameEvent::DepartureFailed));
    assert_eq!(state.run, RunState::Surviving);
    assert_eq!(state.shipyard.progress(), (3, 3));

    state.enemies.clear();
    state.player.position = SHIP;
    let events = run_on(&mut state, INTERACT, &MEADOW, 1);
    let poor = GameEvent::CommandRejected(Rejection::NotEnoughResources);
    assert_eq!(events, [poor]);
    let blows = (SHIP_MAX_HP / SHIP_REPAIR) as u32;
    let cost = SHIP_REPAIR_COST.iter().map(|&(kind, n)| (kind, blows * n));
    state.player.inventory.resources.extend(cost);
    let events = run_on(&mut state, INTERACT, &MEADOW, blows);
    assert_eq!(events, vec![GameEvent::ShipRepaired; blows as usize]);
    let events = run_on(&mut state, INTERACT, &MEADOW, 1);
    assert_eq!(events, [GameEvent::DepartureStarted]);
}

#[test]
fn a_departure_replaces_the_wave_and_outlasts_the_dawn() {
    let mut state = nearly_done();
    state.start_at(DayPhase::Day, DAY_TICKS - 10);
    run_on(&mut state, INTERACT, &MEADOW, 1);
    state.player.position = Vec3::X * 300.0;
    state.shipyard.hp = SHIP_MAX_HP;
    let events = run_on(&mut state, IDLE, &MEADOW, 20 * TICK_HZ);
    assert_eq!(state.day_night.phase, DayPhase::Night);
    let wave = |e: &GameEvent| matches!(e, GameEvent::WaveStarted { .. });
    assert!(!events.iter().any(wave));
    let attackers = (20 * TICK_HZ / DEPARTURE_SPAWN_TICKS) as usize;
    assert_eq!(state.enemies.len(), attackers);

    state.day_night.elapsed_ticks = NIGHT_TICKS - 1;
    run_on(&mut state, IDLE, &MEADOW, 1);
    assert_eq!(state.day_night.phase, DayPhase::Day);
    assert!(state.enemies.len() >= attackers);
}

#[test]
fn a_ship_lost_on_the_last_tick_does_not_leave_and_can_be_repaired_under_attack() {
    let mut state = nearly_done();
    run_on(&mut state, INTERACT, &MEADOW, 1);
    state.player.position = SHIP;
    state.shipyard.hp = 100.0;
    let cost = SHIP_REPAIR_COST.iter().copied();
    state.player.inventory.resources.extend(cost);
    let events = run_on(&mut state, INTERACT, &MEADOW, 1);
    assert_eq!(events, [GameEvent::ShipRepaired]);
    assert!(matches!(state.run, RunState::Departing { .. }));

    state.run = RunState::Departing { ticks_left: 1 };
    state.player.position = SHIP - Vec3::X * 4.0;
    state.shipyard.hp = 1.0;
    let id = state.allocate_id();
    state.enemies.push(Enemy {
        id,
        kind: EnemyKind::Brute,
        position: SHIP + Vec3::X * 4.0,
        hp: 1.0,
        target: EnemyTarget::Ship,
        attack_cooldown_ticks: 0,
        venom_ticks: 0,
        held_ticks: 0,
        stance: Stance::Rush,
        facing: Vec2::NEG_Y,
        velocity: Vec3::ZERO,
        wary_ticks: 0,
    });
    let events = run_on(&mut state, IDLE, &MEADOW, 1);
    assert_eq!(events.last(), Some(&GameEvent::DepartureFailed));
    assert_eq!(state.run, RunState::Surviving);
}

#[test]
fn a_crawler_on_its_way_to_the_ship_turns_on_a_player_close_by() {
    for (distance, target) in [
        (CRAWLER_DISTRACTION - 1.0, EnemyTarget::Player),
        (CRAWLER_DISTRACTION + 1.0, EnemyTarget::Ship),
    ] {
        let mut state = nearly_done();
        run_on(&mut state, INTERACT, &MEADOW, 1);
        let at = SHIP + Vec3::X * 40.0;
        state.player.position = at + Vec3::Z * distance;
        let id = state.allocate_id();
        state.enemies.push(Enemy {
            id,
            kind: EnemyKind::Crawler,
            position: at,
            hp: 1.0,
            target: EnemyTarget::Ship,
            attack_cooldown_ticks: 0,
            venom_ticks: 0,
            held_ticks: 0,
            stance: Stance::Rush,
            facing: Vec2::NEG_Y,
            velocity: Vec3::ZERO,
            wary_ticks: 0,
        });
        run_on(&mut state, IDLE, &MEADOW, 1);
        assert_eq!(state.enemies[0].target, target);
    }
}

#[test]
fn the_ship_leaves_on_the_exact_tick_but_waits_for_the_player() {
    for near in [true, false] {
        let mut state = nearly_done();
        run_on(&mut state, INTERACT, &MEADOW, 1);
        let distance = if near { 0.5 } else { 1.5 } * BOARDING_RANGE;
        state.player.position = SHIP + Vec3::X * distance;
        let step = |state: &mut GameState| {
            state.enemies.clear();
            run_on(state, IDLE, &MEADOW, 1)
        };
        // The tick that started it has already counted.
        for _ in 0..DEPARTURE_TICKS - 2 {
            assert!(step(&mut state).is_empty());
        }
        if near {
            assert_eq!(step(&mut state), [GameEvent::Escaped]);
            assert_eq!(state.run, RunState::Escaped);
            continue;
        }
        for _ in 0..10 {
            assert!(step(&mut state).is_empty());
        }
        assert_eq!(state.run, RunState::Departing { ticks_left: 0 });
        state.player.position = SHIP;
        assert_eq!(step(&mut state), [GameEvent::Escaped]);
    }
}

#[test]
fn impossible_endgames_are_rejected_on_load() {
    type Break = fn(&mut GameState);
    let cases: [(&str, Break); 4] = [
        ("departure", |s| {
            s.run = RunState::Departing {
                ticks_left: DEPARTURE_TICKS + 1,
            };
        }),
        ("ship hp", |s| s.shipyard.hp = -1.0),
        ("ship hp", |s| s.shipyard.hp = 1e9),
        ("breath", |s| s.player.breath_ticks = u32::MAX),
    ];
    for (expected, break_it) in cases {
        let mut state = new_game();
        break_it(&mut state);
        match save::from_json(&save::to_json(&state, 1).unwrap(), 1) {
            Err(save::SaveError::Invalid(what)) => assert_eq!(what, expected),
            other => panic!("{expected}: {other:?}"),
        }
    }
}

const FOREST: Vec3 = Vec3::new(120.0, 2.0, 0.0);
const CAVE: Vec3 = Vec3::new(0.0, 0.0, -200.0);
const RUINS: Vec3 = Vec3::new(-120.0, 2.0, 0.0);

/// Level land with a shallow basin around the cave.
fn island(x: f32, z: f32) -> f32 {
    let distance = Vec2::new(x - CAVE.x, z - CAVE.z).length();
    ((distance - 15.0) / 20.0).clamp(0.0, 2.0)
}

#[test]
fn wood_keeps_coming_even_if_nothing_else_is_collected() {
    let ground = Land(|_, _| 2.0);
    let mut state = new_game();
    state.scatter_resources(&ground);
    let part = Loot::ShipPart(ShipPart::Sail);
    state.spawn_pickup(part, SHIP);
    let is_wood = |p: &Pickup| {
        matches!(
            p.loot,
            Loot::Resource {
                kind: ResourceKind::Wood,
                ..
            }
        )
    };
    let (_, wood, _) = FORAGE[0];
    for _ in 0..10 {
        state.pickups.retain(|p| !is_wood(p));
        // A night of kills whose loot nobody wants.
        for _ in 0..40 {
            state.spawn_pickup(EnemyKind::Crawler.drops(), SHIP);
        }
        state.scatter_resources(&ground);
        assert_eq!(state.pickups.iter().filter(|p| is_wood(p)).count(), wood);
        assert_eq!(state.pickups.len(), forage_count() + 1);
        assert!(state.pickups.iter().any(|p| p.loot == part));
    }
}

fn forage_count() -> usize {
    FORAGE.iter().map(|&(_, count, _)| count).sum()
}

#[test]
fn resources_return_every_morning_on_dry_level_ground_and_never_pile_up() {
    // Sea in the west, a cliff in the east.
    let ground = Land(|x: f32, _z| {
        if x < 50.0 {
            2.0 + 0.1 * x
        } else {
            7.0 + 3.0 * (x - 50.0)
        }
    });
    let mut state = new_game();
    state.scatter_resources(&ground);
    assert!(state.pickups.len() > forage_count() / 2);
    for day in 0..3 {
        state.pickups.truncate(day * 20);
        state.day_night = DayNightState {
            day: 1,
            phase: DayPhase::Night,
            elapsed_ticks: NIGHT_TICKS - 1,
        };
        run_on(&mut state, IDLE, &ground, 1);
        assert!((forage_count() / 2..=forage_count()).contains(&state.pickups.len()));
        for pickup in &state.pickups {
            let Vec3 { x, y, z } = pickup.position;
            assert_eq!(y, ground.height_at(x, z));
            assert!(y > TIDE_AMPLITUDE && x < 50.5);
        }
    }
}

/// Plays by the rules only: it reads the state, and acts through inputs.
fn survivor(state: &GameState) -> PlayerInput {
    let at = state.player.position;
    let towards = |goal: Vec3| {
        let offset = goal - at;
        PlayerInput {
            yaw: (-offset.x).atan2(-offset.z),
            ..IDLE
        }
    };
    let walk_to = |goal: Vec3| PlayerInput {
        movement: Vec2::Y,
        // Over its own camp.
        jump: state.player.velocity.length() < 1.0,
        ..towards(goal)
    };
    let closest = |a: &&Enemy, b: &&Enemy| {
        let distance = |enemy: &Enemy| enemy.position.distance(at);
        distance(a).total_cmp(&distance(b))
    };
    // Swings as it comes into range, then steps back until the next swing.
    let strike = |enemy: &Enemy| {
        // Whoever has just missed is open.
        let open = (state.enemies.iter())
            .filter(|e| matches!(e.stance, Stance::Recover { ticks_left } if ticks_left > 12))
            .filter(|e| e.position.distance(at) < 4.5)
            .min_by(closest);
        if let Some(open) = open {
            let close = open.position.distance(at) < ATTACK_RANGE - 0.2;
            return PlayerInput {
                attack: close,
                movement: if close { Vec2::ZERO } else { Vec2::Y },
                ..towards(open.position)
            };
        }
        let distance = enemy.position.distance(at);
        // How far it comes closer before the swing connects.
        let lead = (ATTACK_TICKS - ATTACK_HIT_TICKS_LEFT) as f32 * TICK_SECONDS;
        let range = ATTACK_RANGE + enemy.kind.spec().speed * lead;
        let swinging = matches!(state.player.action, PlayerAction::Attack { .. });
        // Back from whoever winds up, and a dodge if that is not enough.
        let coming = (state.enemies.iter())
            .filter(|other| other.position.distance(at) < 5.0)
            .filter_map(|other| match other.stance {
                Stance::Windup { ticks_left, .. } => Some(ticks_left),
                Stance::Strike { .. } => Some(0),
                _ => None,
            })
            .min();
        let danger = coming.is_some_and(|ticks| ticks < 24);
        let caught = (state.enemies.iter()).any(|other| {
            matches!(other.stance, Stance::Strike { landed: false, .. })
                && other.position.distance(at) < 2.4
        });
        PlayerInput {
            attack: distance < range && !danger,
            dodge: caught && state.player.stamina >= DODGE_STAMINA,
            sprint: danger,
            movement: if danger || swinging && distance < ENEMY_REACH + 0.5 {
                Vec2::NEG_Y
            } else {
                Vec2::ZERO
            },
            ..towards(enemy.position)
        }
    };
    if let RunState::Departing { .. } = state.run {
        // Goes after whatever is about to reach the ship, and else waits beside it.
        let post = SHIP + Vec3::X * 4.0;
        let intruder = (state.enemies.iter())
            .filter(|enemy| enemy.position.distance(SHIP) < 20.0)
            .min_by(closest);
        return match intruder {
            Some(enemy) if enemy.position.distance(at) < 3.0 => strike(enemy),
            Some(enemy) => walk_to(enemy.position),
            None if at.distance(post) > 3.0 => walk_to(post),
            None => IDLE,
        };
    }
    let nearest_enemy = (state.enemies.iter())
        .filter(|enemy| enemy.position.distance(at) < 12.0)
        .min_by(closest);
    let hold = |tool| {
        let owned = state.player.inventory.tools.contains_key(&tool);
        let ready = state.player.action == PlayerAction::Free;
        (owned && ready && state.player.weapon() != Some(tool)).then_some(PlayerCommand::Hold(tool))
    };
    if let Some(enemy) = nearest_enemy {
        return PlayerInput {
            command: hold(ToolKind::Spear),
            ..strike(enemy)
        };
    }
    let duelling = |boss: &&Boss| {
        let engaged = !matches!(boss.state, BossState::Patrol { .. } | BossState::Defeated);
        engaged && boss.position.distance(at) < BOSS_LEASH
    };
    let dry = |boss: &Boss| !boss.is_shielded(state.tide_level() + 0.3);
    if let Some(boss) = state.bosses.iter().find(duelling) {
        return if dry(boss) {
            PlayerInput {
                command: hold(ToolKind::Spear),
                ..duel(state, boss.kind)
            }
        } else {
            PlayerInput {
                sprint: true,
                ..walk_to(SHIP)
            }
        };
    }
    let goal = state.goal();
    let shortage = state.shortage(goal);
    let wanted = |pickup: &&Pickup| match pickup.loot {
        Loot::ShipPart(_) => true,
        Loot::Supply { .. } | Loot::Tool(..) => pickup.position.distance(at) < PICKUP_RANGE,
        Loot::Resource { kind, .. } => {
            shortage.contains_key(&kind) || pickup.position.distance(at) < PICKUP_RANGE
        }
    };
    let nearest_pickup = (state.pickups.iter())
        .filter(wanted)
        .min_by(|a, b| a.position.distance(at).total_cmp(&b.position.distance(at)));
    if let Some(pickup) = nearest_pickup {
        return if pickup.position.distance(at) < PICKUP_RANGE - 0.5 {
            INTERACT
        } else {
            walk_to(pickup.position)
        };
    }
    // Asked once for each kind, because there are many thousand nodes.
    let useful: Vec<NodeKind> = [
        NodeKind::Palm,
        NodeKind::Tree,
        NodeKind::Rock,
        NodeKind::Wreck,
        NodeKind::IronVein,
        NodeKind::CoalSeam,
    ]
    .into_iter()
    .filter(|kind| kind.yields().iter().any(|c| shortage.contains_key(&c.0)))
    .collect();
    fn nearest<'a>(
        nodes: impl Iterator<Item = &'a Node>,
        useful: &[NodeKind],
        at: Vec3,
    ) -> Option<&'a Node> {
        let mut best = None;
        let mut least = f32::INFINITY;
        for node in nodes {
            let distance = node.position.distance_squared(at);
            if distance < least && useful.contains(&node.kind) && node.stands() {
                least = distance;
                best = Some(node);
            }
        }
        best
    }
    // The whole forest only if there is nothing close.
    const CLOSE: f32 = 40.0;
    let nearest_node = nearest(state.nodes_near(at.xz(), CLOSE), &useful, at)
        .filter(|node| node.position.distance(at) <= CLOSE)
        .or_else(|| nearest(state.nodes.iter(), &useful, at));
    if let Some(node) = nearest_node {
        let close = node.position.distance(at) < node.kind.radius() + HARVEST_REACH - 0.4;
        return PlayerInput {
            attack: close,
            movement: if close { Vec2::ZERO } else { Vec2::Y },
            command: hold(ToolKind::Axe),
            ..towards(node.position)
        };
    }
    let command = |command| PlayerInput {
        command: Some(command),
        ..IDLE
    };
    // Builds and crafts at one place beside the ship.
    let mut camp = SHIP + Vec3::new(-9.0, 0.0, 0.0);
    if let Goal::Craft(recipe) = goal {
        let station = recipe.spec().map(|spec| spec.station);
        let bench = (state.buildings.iter()).find(|b| b.kind.station() == station);
        camp = bench.map_or(camp, |b| b.centre().extend(0.0).xzy());
    }
    let ready = shortage.is_empty();
    match goal {
        Goal::Build(_) | Goal::Craft(_) | Goal::Rekindle
            if ready && at.xz().distance(camp.xz()) > 3.2 =>
        {
            return walk_to(camp);
        }
        Goal::Build(kind) if ready => {
            let here = GridCell::containing(at.x, at.z);
            let around = [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, -1)];
            let cell = (around.into_iter())
                .map(|(x, z)| GridCell {
                    x: here.x + x,
                    z: here.z + z,
                })
                .find(|cell| {
                    !state
                        .buildings
                        .iter()
                        .any(|b| b.distance(cell.centre()) == 0.0)
                })
                .unwrap();
            return command(PlayerCommand::Build {
                kind,
                spot: Spot::of_cell(cell, 0),
            });
        }
        Goal::Rekindle if ready => {
            let fire = (state.buildings.iter())
                .find(|b| b.kind == BuildingKind::Campfire)
                .unwrap();
            return command(PlayerCommand::Tend(fire.id));
        }
        Goal::Craft(recipe) if ready => return command(PlayerCommand::Craft(recipe)),
        Goal::RepairShip | Goal::BuildSlipway | Goal::InstallParts | Goal::Depart if ready => {
            return if at.distance(SHIP) < SHIP_RANGE - 1.0 {
                INTERACT
            } else {
                walk_to(SHIP)
            };
        }
        Goal::Build(_)
        | Goal::Craft(_)
        | Goal::Rekindle
        | Goal::RepairShip
        | Goal::BuildSlipway
        | Goal::LightBeacon
        | Goal::InstallParts
        | Goal::Depart
        | Goal::HoldOut
        | Goal::Read(_)
        | Goal::Enter(_)
        | Goal::Solve(_)
        | Goal::Take(_)
        | Goal::Leave(_) => return IDLE,
        Goal::Defeat(_) => {}
    }
    let clock = &state.day_night;
    let early = clock.phase == DayPhase::Day && clock.progress() < 0.75;
    let next = (state.bosses.iter())
        .find(|boss| boss.state != BossState::Defeated && dry(boss))
        .filter(|_| early && state.player.hp > 95.0);
    next.map_or(IDLE, |boss| walk_to(boss.position))
}

#[test]
fn a_run_can_be_played_from_the_first_day_to_the_escape() {
    let ground = Land(island);
    let start = Vec3::new(1.0, 1.0, 1.0);
    let mut state = GameState::new(11, start, SHIP, |kind| match kind {
        BossKind::WreckWarden => FOREST,
        BossKind::CoralGolem => CAVE,
        BossKind::IslandLord => RUINS,
    });
    state.scatter_resources(&ground);
    // So late that the run has to last through a night.
    state.start_at(DayPhase::Day, DAY_TICKS / 2);
    let mut events = Vec::new();
    let limit = 30 * (DAY_TICKS + NIGHT_TICKS);
    let mut ticks = 0;
    while !matches!(state.run, RunState::Escaped | RunState::Dead) && ticks < limit {
        let mut input = survivor(&state);
        input.command = input.command.or(state.care().map(PlayerCommand::Use));
        state.step(&input, &ground, &mut events);
        ticks += 1;
        // Rarely, because a long run would spend most of its time on this.
        if ticks % 9_973 == 0 {
            state = save::from_json(&save::to_json(&state, 1).unwrap(), 1).unwrap();
            // As the game does, or every search would go through the whole forest.
            state.grow_nodes(&ground);
        }
    }
    let beaten = events
        .iter()
        .filter(|e| matches!(e, GameEvent::BossDefeated(_)))
        .count();
    assert_eq!(
        state.run,
        RunState::Escaped,
        "day {}, {beaten} bosses beaten, player {:?} {}, bosses {:?}",
        state.day_night.day,
        state.player.position,
        state.player.hp,
        state.bosses
    );
    assert_eq!(beaten, 3);
    assert!(state.day_night.day >= 2);
    assert!(events.contains(&GameEvent::WaveStarted { day: 1 }));
    let departure = (events.iter())
        .position(|e| *e == GameEvent::DepartureStarted)
        .unwrap();
    let kills = (events[departure..].iter())
        .filter(|e| matches!(e, GameEvent::EnemyDefeated { .. }))
        .count();
    assert!(kills >= 10, "only {kills} attackers were beaten");
    assert!(at_ship(&state));
}

fn at_ship(state: &GameState) -> bool {
    let distance = state.player.position.xz().distance(SHIP.xz());
    distance <= BOARDING_RANGE
}
