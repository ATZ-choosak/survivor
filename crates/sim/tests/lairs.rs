//! The places under the island: their plans, mechanisms, hunters, and what the dark does.

use glam::{Vec2, Vec3, Vec3Swizzles};
use sim::{config::*, save, *};

struct Meadow;

impl Ground for Meadow {
    fn height_at(&self, _: f32, _: f32) -> f32 {
        2.0
    }
}

const SHIP: Vec3 = Vec3::new(40.0, 2.0, 0.0);
const INTERACT: PlayerInput = PlayerInput {
    movement: Vec2::ZERO,
    yaw: 0.0,
    pitch: 0.0,
    climb: 0.0,
    sprint: false,
    jump: false,
    dodge: false,
    attack: false,
    interact: true,
    hold_breath: false,
    command: None,
};

fn new_game() -> GameState {
    let start = Vec3::new(1.0, 2.0, 1.0);
    let mut state = GameState::new(3, start, SHIP, |kind| {
        Vec3::new(-100.0, 2.0, 60.0 * kind.zone() as u8 as f32)
    });
    state.open_lairs();
    state
}

/// Without anybody to disturb the work.
fn quiet_game() -> GameState {
    let mut state = new_game();
    for boss in &mut state.bosses {
        boss.hp = 0.0;
        boss.state = BossState::Defeated;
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

fn stand(state: &mut GameState, zone: Zone, mark: Mark) {
    let plan = plan(zone).unwrap();
    let mut at = plan.mark(mark);
    // Marks on a wall are used from beside it.
    let doors = state.lair(zone).unwrap().doors();
    if plan.height_at(at.xz(), doors) > at.y + 0.01 {
        let beside = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z]
            .map(|way| at + way * 1.6)
            .into_iter()
            .find(|p| plan.height_at(p.xz(), doors) < plan.floor_at(p.xz()) + 0.01);
        at = beside.unwrap_or_else(|| panic!("{zone:?} {mark:?} is walled in"));
    }
    state.player.position = at.with_y(plan.floor_at(at.xz()));
    state.player.velocity = Vec3::ZERO;
}

const OPEN: Doors = Doors {
    gate: true,
    crack: true,
};
const SHUT: Doors = Doors {
    gate: false,
    crack: false,
};

/// Follows the way between two places. `None` if there is none.
fn walk(plan: &Plan, from: Vec3, to: Vec3, doors: Doors) -> Option<f32> {
    let mut at = from.xz();
    let mut length = 0.0;
    while at.distance(to.xz()) > 1.5 {
        let next = plan.next_step(at, to.xz(), doors)?;
        let step = (next - at).clamp_length_max(0.5);
        at += step;
        length += step.length();
        assert!(length < 400.0, "going in circles near {at}");
    }
    Some(length)
}

#[test]
fn every_place_in_a_lair_can_be_reached_once_the_doors_are_open() {
    for zone in Zone::LAIRS {
        let plan = plan(zone).unwrap();
        let entry = plan.mark(Mark::Entry);
        for (mark, _) in plan.marks() {
            let mut state = quiet_game();
            if zone == Zone::Forest || zone == Zone::Ruins {
                state.lairs[zone.lair().unwrap()].puzzle = Puzzle::Solved;
            }
            stand(&mut state, zone, mark);
            let at = state.player.position;
            assert!(walk(plan, entry, at, OPEN).is_some(), "{zone:?} {mark:?}");
            assert_eq!(lair_at(at), Some(zone));
        }
        let part = plan.mark(Mark::Part);
        let barred = walk(plan, entry, part, SHUT).is_none();
        assert_eq!(barred, zone != Zone::TidalCave, "{zone:?}");
        for index in 0..3 {
            let mut state = quiet_game();
            stand(&mut state, zone, Mark::Device(index));
            let way = walk(plan, entry, state.player.position, SHUT);
            assert!(way.is_some(), "{zone:?} device {index}");
        }
    }
}

#[test]
fn walls_stop_the_player_everywhere() {
    for zone in Zone::LAIRS {
        let plan = plan(zone).unwrap();
        let mut state = quiet_game();
        state.player.position = plan.mark(Mark::Entry);
        state.lairs[1].puzzle = Puzzle::Solved;
        let doors = state.lair(zone).unwrap().doors();
        for i in 0..4000 {
            let turn = (i / 90) as f32 * 2.4;
            let input = PlayerInput {
                movement: Vec2::Y,
                sprint: true,
                jump: i % 50 == 0,
                yaw: turn,
                ..Default::default()
            };
            run(&mut state, input, 1);
            let at = state.player.position;
            assert!(
                !plan.is_solid(plan.tile_at(at.xz()), doors),
                "{zone:?} {at}"
            );
            state.player.hp = PLAYER_MAX_HP;
        }
    }
}

#[test]
fn a_lair_takes_its_tool_and_the_cave_low_water() {
    let mut state = quiet_game();
    for (index, zone) in Zone::LAIRS.into_iter().enumerate() {
        let gear = zone.gear().unwrap();
        state.player.position = state.lairs[index].entrance;
        state.player.inventory.gear.clear();
        // The tide is out in the third quarter.
        state.tick = u64::from(TIDE_PERIOD_TICKS / 4 * 3);
        let events = run(&mut state, INTERACT, 1);
        let needs = GameEvent::CommandRejected(Rejection::NeedsGear(gear));
        assert_eq!(events, [needs]);
        state.player.inventory.gear.insert(gear);
        if zone == Zone::TidalCave {
            state.tick = u64::from(TIDE_PERIOD_TICKS / 4);
            let events = run(&mut state, INTERACT, 1);
            let flooded = GameEvent::CommandRejected(Rejection::TideTooHigh);
            assert_eq!(events, [flooded]);
            state.tick = u64::from(TIDE_PERIOD_TICKS / 4 * 3);
        }
        assert_eq!(run(&mut state, INTERACT, 1), [GameEvent::LairOpened(zone)]);
        assert_eq!(run(&mut state, INTERACT, 1), [GameEvent::LairEntered(zone)]);
        assert_eq!(state.below(), Some(zone));
        assert_eq!(run(&mut state, INTERACT, 1), [GameEvent::LairLeft(zone)]);
        assert_eq!(state.below(), None);
    }
}

#[test]
fn the_rudder_takes_the_code_and_a_hoist() {
    let mut state = quiet_game();
    let code = state.code();
    for (index, number) in code.into_iter().enumerate() {
        stand(&mut state, Zone::Forest, Mark::Device(index));
        // Right at this dial, not the one beside it.
        let dial = plan(Zone::Forest).unwrap().mark(Mark::Device(index));
        state.player.position.x = dial.x;
        assert_eq!(state.handle(), Some(Handle::Device(Zone::Forest, index)));
        run(&mut state, INTERACT, u32::from(number) - 1);
    }
    assert_eq!(state.lairs[0].puzzle, Puzzle::Hoist);
    stand(&mut state, Zone::Forest, Mark::Hoist);
    let poor = GameEvent::CommandRejected(Rejection::NotEnoughResources);
    assert_eq!(run(&mut state, INTERACT, 1), [poor]);
    let resources = &mut state.player.inventory.resources;
    resources.extend([(ResourceKind::Rope, 1), (ResourceKind::Pulley, 1)]);
    run(&mut state, INTERACT, 1);
    assert!(state.pickups.is_empty());
    run(&mut state, PlayerInput::default(), HOIST_TICKS);
    assert_eq!(state.lairs[0].puzzle, Puzzle::Solved);
    stand(&mut state, Zone::Forest, Mark::Part);
    run(&mut state, INTERACT, 1);
    assert!(
        state
            .player
            .inventory
            .ship_parts
            .contains(&ShipPart::Rudder)
    );
    assert_eq!(state.goal(), Goal::Leave(Zone::Forest));
}

#[test]
fn the_valves_drain_the_cave_only_in_the_right_order() {
    let mut state = quiet_game();
    let order = state.valve_order();
    let part = plan(Zone::TidalCave).unwrap().mark(Mark::Part);
    assert!(state.sea_at(part) > part.y + MOUTH_HEIGHT);
    let turn = |state: &mut GameState, index: usize| {
        stand(state, Zone::TidalCave, Mark::Device(index));
        run(state, INTERACT, 1)
    };
    turn(&mut state, order[0]);
    let events = turn(&mut state, order[2]);
    assert!(events.contains(&GameEvent::PuzzleFailed(Zone::TidalCave)));
    assert_eq!(state.lairs[1].puzzle, Puzzle::Valves { turned: 0 });
    for index in order {
        turn(&mut state, index);
    }
    run(&mut state, PlayerInput::default(), DRAIN_TICKS);
    assert_eq!(state.lairs[1].puzzle, Puzzle::Solved);
    assert!(state.sea_at(part) < part.y);
    stand(&mut state, Zone::TidalCave, Mark::Part);
    run(&mut state, INTERACT, 1);
    assert!(state.player.inventory.ship_parts.contains(&ShipPart::Sail));
}

/// With the engine in hand and the temple about to fall.
fn thief() -> GameState {
    let mut state = quiet_game();
    for index in 0..3 {
        stand(&mut state, Zone::Ruins, Mark::Device(index));
        run(&mut state, INTERACT, 1);
    }
    assert_eq!(state.lairs[2].puzzle, Puzzle::Unsealed);
    stand(&mut state, Zone::Ruins, Mark::Part);
    run(&mut state, INTERACT, 1);
    assert!(
        state
            .player
            .inventory
            .ship_parts
            .contains(&ShipPart::Engine)
    );
    state
}

#[test]
fn the_temple_falls_on_whoever_stays() {
    let mut state = thief();
    // Rocks alone do not kill anybody who is healthy.
    while state.lairs[2].puzzle != Puzzle::Solved {
        state.player.hp = PLAYER_MAX_HP;
        run(&mut state, PlayerInput::default(), 1);
    }
    assert_eq!(state.run, RunState::Dead);

    let mut state = thief();
    stand(&mut state, Zone::Ruins, Mark::Entry);
    run(&mut state, INTERACT, 1);
    let events = run(&mut state, PlayerInput::default(), COLLAPSE_TICKS);
    assert!(events.contains(&GameEvent::TempleFell));
    assert_eq!(state.run, RunState::Surviving);
    // Nobody gets in again.
    assert_eq!(state.handle(), None);
}

#[test]
fn a_boss_hears_follows_and_hunts_but_not_whoever_hides_and_holds_their_breath() {
    let zone = Zone::Forest;
    let layout = plan(zone).unwrap();
    let mut state = new_game();
    state
        .player
        .inventory
        .tools
        .insert(ToolKind::Torch, ToolTier::Wood);
    state.player.light = Some(ToolKind::Torch);
    state.player.position = layout.centre((21, 4)).extend(10.0).xzy();
    state.bosses[0].position = layout.centre((21, 11)).extend(10.0).xzy();
    state.bosses[0].state = BossState::Patrol {
        waypoint: state.bosses[0].position,
    };
    run(&mut state, PlayerInput::default(), 2);
    assert!(matches!(state.bosses[0].state, BossState::Stalk { .. }));
    let events = run(&mut state, PlayerInput::default(), STALK_TICKS);
    assert!(events.contains(&GameEvent::BossHunts(BossKind::WreckWarden)));

    // In a niche without a light, it passes by.
    for silent in [true, false] {
        state.player.light = None;
        state.player.hp = PLAYER_MAX_HP;
        state.player.breath_ticks = BREATH_TICKS;
        state.player.position = layout.centre((19, 6)).extend(10.0).xzy();
        state.player.velocity = Vec3::ZERO;
        state.bosses[0].position = layout.centre((20, 6)).extend(10.0).xzy();
        state.bosses[0].state = BossState::Search {
            at: state.bosses[0].position,
            ticks_left: 100,
        };
        let input = PlayerInput {
            hold_breath: silent,
            ..Default::default()
        };
        run(&mut state, input, 20);
        assert!(state.is_hidden());
        let searching = matches!(state.bosses[0].state, BossState::Search { .. });
        assert_eq!(searching, silent);
    }
}

#[test]
fn a_flare_drives_a_boss_away() {
    let layout = plan(Zone::Ruins).unwrap();
    let mut state = new_game();
    state.player.position = layout.centre((11, 6)).extend(10.0).xzy();
    // Looking along +z.
    let input = PlayerInput {
        yaw: std::f32::consts::PI,
        command: Some(PlayerCommand::Throw),
        ..Default::default()
    };
    let none = GameEvent::CommandRejected(Rejection::NotUsable);
    assert_eq!(run(&mut state, input, 1), [none]);
    state.player.inventory.supplies.insert(SupplyKind::Flare, 1);
    state.bosses[2].position = layout.centre((11, 12)).extend(10.0).xzy();
    state.bosses[2].state = BossState::Chase;
    let mut events = run(&mut state, input, 1);
    let idle = PlayerInput {
        yaw: std::f32::consts::PI,
        ..Default::default()
    };
    events.extend(run(&mut state, idle, 40));
    assert!(
        events.contains(&GameEvent::BossFlees(BossKind::IslandLord)),
        "{events:?}"
    );
    assert_eq!(state.player.hp, PLAYER_MAX_HP);
}

#[test]
fn the_body_and_the_mind_need_care() {
    let mut state = quiet_game();
    let vitals = &mut state.player.vitals;
    vitals.thirst = 0.0;
    vitals
        .ailments
        .insert(Ailment::Bleeding, Ailment::Bleeding.ticks());
    run(&mut state, PlayerInput::default(), 10 * TICK_HZ);
    let expected = 10.0 * (STARVING_DAMAGE + Ailment::Bleeding.damage());
    assert!((PLAYER_MAX_HP - state.player.hp - expected).abs() < 0.5);
    let supplies = &mut state.player.inventory.supplies;
    supplies.extend([(SupplyKind::Water, 1), (SupplyKind::Bandage, 1)]);
    for kind in [SupplyKind::Water, SupplyKind::Bandage] {
        let input = PlayerInput {
            command: Some(PlayerCommand::Use(kind)),
            ..Default::default()
        };
        assert!(run(&mut state, input, 1).contains(&GameEvent::SupplyUsed(kind)));
    }
    assert!(state.player.vitals.is_healthy());

    // The dark chills and frightens, a torch helps against both.
    let below = plan(Zone::Forest)
        .unwrap()
        .centre((21, 5))
        .extend(10.0)
        .xzy();
    let after = |torch: bool| {
        let mut state = quiet_game();
        state.player.position = below;
        if torch {
            state
                .player
                .inventory
                .tools
                .insert(ToolKind::Torch, ToolTier::Wood);
            state.player.light = Some(ToolKind::Torch);
        }
        let events = run(&mut state, PlayerInput::default(), 200 * TICK_HZ);
        (state.player.vitals.clone(), events)
    };
    let (dark, events) = after(false);
    let (lit, calm) = after(true);
    assert!(dark.sanity < DREAD && dark.warmth < lit.warmth && lit.sanity == VITAL_MAX);
    assert!(events.contains(&GameEvent::Whisper));
    assert!(!calm.contains(&GameEvent::Whisper));
}

#[test]
fn secret_recipes_take_their_page() {
    let mut state = quiet_game();
    let flare = Recipe::Supply(SupplyKind::Flare);
    let needs = Err(Rejection::NeedsNote(NoteId::LastWatch));
    assert_eq!(state.can_craft(flare).map(|_| ()), needs);
    state.player.position = state.note_place(NoteId::LastWatch).unwrap();
    let events = run(&mut state, INTERACT, 1);
    assert_eq!(events, [GameEvent::NoteFound(NoteId::LastWatch)]);
    let other = Err(Rejection::NeedsStation(Station::Campfire));
    assert_eq!(state.can_craft(flare).map(|_| ()), other);
}

#[test]
fn lairs_survive_saving_and_open_in_old_games() {
    let mut state = thief();
    run(&mut state, PlayerInput::default(), 200);
    let json = save::to_json(&state, 1).unwrap();
    assert_eq!(save::from_json(&json, 1).unwrap(), state);

    // A game from before the lairs, with the rudder already on the ship.
    let mut old = GameState::new(3, Vec3::Y * 2.0, SHIP, |_| Vec3::new(-100.0, 2.0, 0.0));
    old.shipyard.installed.insert(ShipPart::Rudder);
    old.bosses[0].hp = 0.0;
    old.bosses[0].state = BossState::Defeated;
    old.open_lairs();
    assert_eq!(old.lairs[0].puzzle, Puzzle::Solved);
    assert_eq!(old.lairs[1].puzzle, Puzzle::Valves { turned: 0 });
    assert_eq!(lair_at(old.bosses[1].position), Some(Zone::TidalCave));
}

#[test]
fn there_is_a_way_from_every_corner_to_the_face_of_every_wall() {
    for zone in Zone::LAIRS {
        let plan = plan(zone).unwrap();
        for tile in (0..24).flat_map(|z| (0..24).map(move |x| (x, z))) {
            if plan.is_solid(tile, OPEN) {
                continue;
            }
            for (dx, dz) in [(-1.1, -1.1), (-1.1, 1.1), (1.1, -1.1), (1.1, 1.1)] {
                let from = plan.centre(tile) + glam::Vec2::new(dx, dz);
                for (mark, to) in plan.marks() {
                    let way = walk(plan, from.extend(0.0).xzy(), to, OPEN);
                    assert!(way.is_some(), "{zone:?} {tile:?} {mark:?}");
                }
            }
        }
    }
}
