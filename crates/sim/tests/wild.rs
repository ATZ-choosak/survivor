//! Ore caves, old places, animals, rain and the cold of the mountains.

use glam::{Vec2, Vec3, Vec3Swizzles};
use sim::{
    config::{self, seconds},
    *,
};

/// Flat, with a mountain in the far west and a river in the east.
struct Land;

impl Ground for Land {
    fn height_at(&self, x: f32, _: f32) -> f32 {
        if x < -500.0 { 130.0 } else { 6.0 }
    }

    fn river_at(&self, x: f32, _: f32) -> Option<f32> {
        (400.0..420.0).contains(&x).then_some(6.8)
    }
}

const PLACES: [Vec3; 9] = {
    [
        Vec3::new(60.0, 6.0, 0.0),
        Vec3::new(0.0, 6.0, 80.0),
        Vec3::new(-90.0, 6.0, 0.0),
        Vec3::new(0.0, 6.0, -100.0),
        Vec3::new(120.0, 6.0, 0.0),
        Vec3::new(0.0, 6.0, 150.0),
        Vec3::new(-150.0, 6.0, 0.0),
        Vec3::new(0.0, 6.0, -170.0),
        Vec3::new(190.0, 6.0, 0.0),
    ]
};

fn island() -> GameState {
    let spot = Vec3::new(10.0, 6.0, 10.0);
    let mut state = GameState::new(7, spot, Vec3::new(0.0, 6.0, 0.0), |_| {
        Vec3::new(300.0, 6.0, 300.0)
    });
    state.settle(&PLACES);
    state.scatter_resources(&Land);
    state.open_lairs();
    state
}

fn run(state: &mut GameState, input: PlayerInput, ticks: u32) -> Vec<GameEvent> {
    let mut events = Vec::new();
    for _ in 0..ticks {
        state.step(&input, &Land, &mut events);
    }
    events
}

const USE: PlayerInput = PlayerInput {
    interact: true,
    movement: Vec2::ZERO,
    yaw: 0.0,
    pitch: 0.0,
    climb: 0.0,
    sprint: false,
    jump: false,
    dodge: false,
    attack: false,
    hold_breath: false,
    command: None,
};

#[test]
fn most_ore_is_in_caves_that_can_be_walked_through() {
    let state = island();
    assert_eq!(state.caverns.len(), 2);
    let is_ore = |node: &&Node| matches!(node.kind, NodeKind::IronVein | NodeKind::CoalSeam);
    let (below, above): (Vec<_>, Vec<_>) =
        (state.nodes.iter().filter(is_ore)).partition(|node| lair_at(node.position).is_some());
    assert!(below.len() >= 20, "{}", below.len());
    assert!(above.len() as u32 <= config::SURFACE_ORE.0);
    let open = Doors {
        gate: true,
        crack: true,
    };
    for plan in &plans()[Zone::LAIRS.len()..] {
        assert_eq!(plan.zone, Zone::Caverns);
        let entry = plan.mark(Mark::Entry);
        assert!(!plan.is_solid(plan.tile_at(entry.xz()), open));
        for (mark, at) in plan.marks() {
            assert!(
                plan.next_step(at.xz(), entry.xz(), open).is_some(),
                "{mark:?}"
            );
        }
    }
    for node in &below {
        let plan = plan_at(node.position).unwrap();
        let entry = plan.mark(Mark::Entry).xz();
        assert!(plan.next_step(entry, node.position.xz(), open).is_some());
        assert!(node.position.xz().distance(entry) > 2.5);
    }
    // Nothing grows in front of the mouths.
    for place in PLACES {
        let near = |node: &&Node| node.position.xz().distance(place.xz()) < 6.0;
        assert_eq!(state.nodes.iter().filter(near).count(), 0);
    }
}

#[test]
fn a_cave_is_entered_mined_and_left() {
    let mut state = island();
    let mouth = state.caverns[0];
    state.player.position = mouth;
    assert_eq!(state.handle(), Some(Handle::Cavern(0)));
    let events = run(&mut state, USE, 1);
    assert!(events.contains(&GameEvent::LairEntered(Zone::Caverns)));
    assert_eq!(state.below(), Some(Zone::Caverns));
    assert_eq!(state.cavern(), Some(0));
    assert!(state.is_dark() && state.is_sheltered());
    assert_eq!(state.handle(), Some(Handle::WayOut(0)));
    let vein = (state.nodes.iter())
        .find(|n| plan_at(n.position).and_then(Plan::cavern) == Some(0))
        .unwrap()
        .clone();
    let towards = plan_at(vein.position).unwrap();
    // From the open side, which is where the middle of its tile lies.
    let tile = towards.centre(towards.tile_at(vein.position.xz()));
    let out = (tile - vein.position.xz()).normalize();
    let at = vein.position.xz() + out * 1.6;
    state.player.position = Vec3::new(at.x, towards.floor_at(at), at.y);
    assert!(state.node_ahead(-out).is_some());
    state.player.position = towards.mark(Mark::Entry);
    run(&mut state, PlayerInput::default(), 1);
    let events = run(&mut state, USE, 1);
    assert!(events.contains(&GameEvent::LairLeft(Zone::Caverns)));
    assert!(state.player.position.distance(mouth) < 1.0);
    let saved = save::to_json(&state, 0).unwrap();
    assert_eq!(save::from_json(&saved, 0).unwrap(), state);
}

#[test]
fn a_chest_is_emptied_once_and_walls_stand_in_the_way() {
    let mut state = island();
    for index in 0..state.landmarks.len() {
        let landmark = state.landmarks[index];
        let chest = landmark.chest();
        // Nobody is kept from the chest.
        for (middle, radius) in landmark.solids() {
            assert!(middle.distance(chest) > radius + 0.3, "{:?}", landmark.kind);
            assert!(middle.distance(landmark.position.xz()) + radius < Landmark::REACH);
        }
        state.player.position = Vec3::new(chest.x, 6.0, chest.y);
        assert_eq!(state.handle(), Some(Handle::Chest(index)));
        let events = run(&mut state, USE, 1);
        assert!(events.contains(&GameEvent::LandmarkSearched(landmark.kind)));
        assert!(!state.player.inventory.supplies.is_empty());
        assert!(state.handle().is_none());
    }
    let (pillar, radius) = state.landmarks[0].solids().next().unwrap();
    state.player.position = Vec3::new(pillar.x, 6.0, pillar.y + 3.0);
    let ahead = PlayerInput {
        movement: Vec2::Y,
        ..PlayerInput::default()
    };
    let mut events = Vec::new();
    for _ in 0..200 {
        state.step(&ahead, &Land, &mut events);
        assert!(state.player.position.xz().distance(pillar) >= radius + 0.3);
    }
}

fn animal(state: &mut GameState, kind: AnimalKind, position: Vec3) {
    let id = state.allocate_id();
    state.animals = vec![Animal {
        id,
        kind,
        position,
        facing: Vec2::X,
        hp: kind.spec().max_hp,
        mood: Mood::Graze { ticks_left: 640 },
        home: None,
    }];
}

#[test]
fn deer_run_away_and_boars_defend_themselves() {
    let mut state = island();
    state.nodes.clear();
    let at = state.player.position + Vec3::new(0.0, 0.0, -10.0);
    animal(&mut state, AnimalKind::Deer, at);
    run(&mut state, PlayerInput::default(), seconds(4));
    let away = |state: &GameState| state.animals[0].position.distance(state.player.position);
    assert!(away(&state) > 25.0, "{}", away(&state));

    let at = state.player.position + Vec3::new(0.0, 0.0, -20.0);
    animal(&mut state, AnimalKind::Boar, at);
    run(&mut state, PlayerInput::default(), seconds(3));
    assert_eq!(state.player.hp, config::PLAYER_MAX_HP);
    state.animals[0].position = state.player.position + Vec3::new(0.0, 0.0, -4.0);
    let events = run(&mut state, PlayerInput::default(), seconds(4));
    let bitten = |event: &GameEvent| {
        let target = Target::Player;
        matches!(event, GameEvent::Damaged { target: t, .. } if *t == target)
    };
    assert_eq!(events.iter().filter(|event| bitten(event)).count(), 1);
}

fn bites(events: &[GameEvent]) -> usize {
    let bitten = |event: &&GameEvent| {
        matches!(
            event,
            GameEvent::Damaged {
                target: Target::Player,
                ..
            }
        )
    };
    events.iter().filter(bitten).count()
}

#[test]
fn every_animal_keeps_to_its_manner() {
    for kind in AnimalKind::ALL {
        // Those with a home have tests of their own.
        if kind.swims() || kind.manner() == Manner::Warder {
            continue;
        }
        let mut state = island();
        state.nodes.clear();
        let near = state.player.position + Vec3::new(0.0, 0.0, -4.0);
        animal(&mut state, kind, near);
        let events = run(&mut state, PlayerInput::default(), seconds(4));
        let first = &state.animals[0];
        let away = first.position.distance(state.player.position);
        match kind.manner() {
            Manner::Shy => assert!(bites(&events) == 0 && away > 20.0, "{kind:?} {away}"),
            Manner::Proud | Manner::Hunter | Manner::Warder => {
                assert!(bites(&events) >= 1, "{kind:?}");
            }
        }
    }
}

#[test]
fn wolves_hunt_at_night_and_alligators_stay_near() {
    let far = Vec3::new(0.0, 0.0, -18.0);
    for (phase, hunts) in [(DayPhase::Day, false), (DayPhase::Night, true)] {
        let mut state = island();
        state.nodes.clear();
        state.start_at(phase, 0);
        let place = state.player.position + far;
        animal(&mut state, AnimalKind::Wolf, place);
        // Only the wolf, and none of the creatures of the night.
        let mut bitten = 0;
        for _ in 0..seconds(6) {
            state.enemies.clear();
            state.animals.truncate(1);
            bitten += bites(&run(&mut state, PlayerInput::default(), 1));
        }
        assert_eq!(bitten > 0, hunts, "{phase:?}");
    }
    // Whoever gets away from the alligator is not followed.
    let mut state = island();
    state.nodes.clear();
    let place = state.player.position + Vec3::new(0.0, 0.0, -6.0);
    animal(&mut state, AnimalKind::Alligator, place);
    run(&mut state, PlayerInput::default(), seconds(1) + 8);
    assert!(matches!(state.animals[0].mood, Mood::Charge { .. }));
    state.player.position.z += 20.0;
    run(&mut state, PlayerInput::default(), 1);
    assert!(matches!(state.animals[0].mood, Mood::Graze { .. }));
}

#[test]
fn animals_live_where_they_belong() {
    let kinds = |x: f32, day: u32| {
        let mut state = island();
        state.day_night.day = day;
        state.player.position = Vec3::new(x, Land.height_at(x, 200.0), 200.0);
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..80 {
            state.player.hp = config::PLAYER_MAX_HP;
            state.animals.clear();
            state.enemies.clear();
            run(&mut state, PlayerInput::default(), seconds(2));
            seen.extend(state.animals.iter().map(|a| a.kind));
        }
        seen
    };
    let first_day = kinds(250.0, 1);
    assert!(first_day.contains(&AnimalKind::Rabbit));
    for kind in [AnimalKind::Bear, AnimalKind::Wolf, AnimalKind::Alligator] {
        assert!(!first_day.contains(&kind), "{kind:?}");
    }
    let river = kinds(410.0, 3);
    let meadow = kinds(200.0, 3);
    assert!(river.contains(&AnimalKind::Alligator));
    assert!(!meadow.contains(&AnimalKind::Alligator));
    assert!(meadow.contains(&AnimalKind::Bear) && meadow.contains(&AnimalKind::Wolf));
    assert!(!meadow.contains(&AnimalKind::Goat));
}

#[test]
fn hunting_gives_meat_that_is_roasted() {
    let mut state = island();
    state.nodes.clear();
    state.pickups.clear();
    let beside = state.player.position + Vec3::new(0.0, 0.0, -2.0);
    animal(&mut state, AnimalKind::Deer, beside);
    state.animals[0].hp = 1.0;
    let attack = PlayerInput {
        attack: true,
        ..PlayerInput::default()
    };
    let mut events = run(&mut state, attack, 1);
    events.extend(run(&mut state, PlayerInput::default(), 20));
    let killed = |event: &GameEvent| matches!(event, GameEvent::AnimalKilled { .. });
    assert!(events.iter().any(killed));
    let meat = |p: &&Pickup| {
        matches!(
            p.loot,
            Loot::Resource {
                kind: ResourceKind::Meat,
                ..
            }
        )
    };
    assert_eq!(state.pickups.iter().filter(meat).count(), 1);
    let roast = Recipe::Supply(SupplyKind::Roast).spec().unwrap();
    assert_eq!(roast.cost, &[(ResourceKind::Meat, 1)]);
}

#[test]
fn animals_live_around_the_player_but_not_at_the_ship() {
    let mut state = island();
    state.player.position = Vec3::new(-250.0, 6.0, 200.0);
    run(&mut state, PlayerInput::default(), seconds(60));
    assert!((4..=config::ANIMALS).contains(&state.animals.len()));
    let ship = state.shipyard.position;
    assert!(
        state
            .animals
            .iter()
            .all(|a| a.position.distance(ship) > 20.0)
    );
    let saved = save::to_json(&state, 0).unwrap();
    assert_eq!(save::from_json(&saved, 0).unwrap(), state);
    state.player.position = Vec3::new(250.0, 6.0, -200.0);
    run(&mut state, PlayerInput::default(), 1);
    assert!(state.animals.is_empty());
}

#[test]
fn it_rains_now_and_then_and_never_for_long() {
    let mut state = island();
    let mut wet = 0;
    let mut changes = 0;
    let mut before = false;
    for _ in 0..config::DAY_TICKS * 3 {
        state.player.hp = config::PLAYER_MAX_HP;
        state.enemies.clear();
        state.animals.clear();
        run(&mut state, PlayerInput::default(), 1);
        wet += u32::from(state.is_showering());
        changes += u32::from(before != state.is_showering());
        before = state.is_showering();
    }
    let share = wet as f32 / (config::DAY_TICKS * 3) as f32;
    assert!((0.08..0.45).contains(&share), "{share}");
    assert!(changes >= 4);
}

#[test]
fn it_is_cold_on_the_mountain_unless_one_is_dressed_for_it() {
    let mut state = island();
    let top = Vec3::new(-700.0, 130.0, 0.0);
    state.player.position = top;
    assert_eq!(state.frost(), 2.0);
    assert!(state.is_cold());
    run(&mut state, PlayerInput::default(), seconds(60));
    let freezing = state.player.vitals.warmth;
    assert!((30.0..70.0).contains(&freezing), "{freezing}");
    state.player.vitals.warmth = 100.0;
    state.player.inventory.gear.insert(Gear::WarmCoat);
    run(&mut state, PlayerInput::default(), seconds(60));
    assert!(state.player.vitals.warmth > 99.0);
    assert!(!state.is_cold());
}

#[test]
fn a_river_quenches_thirst() {
    let mut state = island();
    state.player.position = Vec3::new(410.0, 6.0, 0.0);
    state.player.vitals.thirst = 40.0;
    run(&mut state, PlayerInput::default(), 1);
    assert!(state.player.depth > 0.5);
    assert_eq!(state.handle(), Some(Handle::Drink));
    let events = run(&mut state, USE, 1);
    assert!(events.contains(&GameEvent::Drank));
    assert!(state.player.vitals.thirst > 60.0);
    state.player.vitals.thirst = 99.0;
    assert_eq!(state.handle(), None);
}

/// A bay, eight metres deep everywhere.
struct Bay;

impl Ground for Bay {
    fn height_at(&self, _: f32, _: f32) -> f32 {
        -8.0
    }
}

fn swim(state: &mut GameState, input: PlayerInput, ticks: u32) -> Vec<GameEvent> {
    let mut events = Vec::new();
    for _ in 0..ticks {
        state.step(&input, &Bay, &mut events);
    }
    events
}

fn afloat(places: &[Vec3]) -> GameState {
    let mut state = GameState::new(7, Vec3::NEG_Y, Vec3::X * 300.0, |_| Vec3::X * 400.0);
    state.settle(places);
    state
}

#[test]
fn a_sunken_ship_is_searched_by_diving() {
    let mut state = afloat(&[Vec3::new(0.0, -8.0, 0.0)]);
    let wreck = state.landmarks[0];
    assert_eq!(wreck.kind, LandmarkKind::SunkenShip);
    for (middle, radius) in wreck.solids() {
        assert!(middle.distance(wreck.chest()) > radius + config::BODY_RADIUS);
        assert!(middle.distance(wreck.position.xz()) + radius < Landmark::REACH);
    }
    let chest = wreck.chest();
    state.player.position = Vec3::new(chest.x, -1.5, chest.y);
    let tools = &mut state.player.inventory.tools;
    tools.insert(ToolKind::Torch, ToolTier::Wood);
    state.player.light = Some(ToolKind::Torch);
    swim(&mut state, PlayerInput::default(), 10);
    assert!(state.player.swimming && state.handle().is_none());
    assert!(state.player.light.is_some());
    // Straight down, by looking there.
    let dive = PlayerInput {
        movement: Vec2::Y,
        pitch: -1.5,
        ..PlayerInput::default()
    };
    swim(&mut state, dive, seconds(4));
    assert!(state.player.position.y < -6.5, "{}", state.player.position);
    assert!(state.player.light.is_none(), "a torch burns under water");
    assert_eq!(state.handle(), Some(Handle::Chest(0)));
    let events = swim(&mut state, USE, 1);
    assert!(events.contains(&GameEvent::LandmarkSearched(LandmarkKind::SunkenShip)));
    assert!(state.player.breath_ticks > config::BREATH_TICKS / 2);
    let saved = save::to_json(&state, 0).unwrap();
    assert_eq!(save::from_json(&saved, 0).unwrap(), state);
}

#[test]
fn sharks_circle_before_they_bite_and_turtles_never_do() {
    let mut state = afloat(&[]);
    for (kind, bites) in [(AnimalKind::Turtle, false), (AnimalKind::Shark, true)] {
        state.player.hp = config::PLAYER_MAX_HP;
        animal(&mut state, kind, Vec3::new(0.0, -4.0, -10.0));
        swim(&mut state, PlayerInput::default(), seconds(4));
        assert_eq!(state.player.hp, config::PLAYER_MAX_HP, "{kind:?}");
        swim(&mut state, PlayerInput::default(), seconds(11));
        assert_eq!(state.player.hp < config::PLAYER_MAX_HP, bites, "{kind:?}");
        for animal in &state.animals {
            assert!((-7.5..-0.5).contains(&animal.position.y), "{animal:?}");
        }
    }
    // Nothing of the sea comes on land, and nothing of the land into the sea.
    let fish = (state.animals.iter())
        .filter(|a| a.kind == AnimalKind::Fish)
        .count();
    let sea = state.animals.iter().filter(|a| a.kind.swims()).count();
    assert!(sea == state.animals.len() && sea - fish <= config::SEA_ANIMALS);
    assert!(fish <= config::FISH);
    let mut state = island();
    run(&mut state, PlayerInput::default(), seconds(30));
    assert!(state.animals.iter().all(|a| !a.kind.swims()));
}

/// A bank at height 6 in the west, and a river with a bed at 5.2 that flows to the south.
struct River;

impl Ground for River {
    fn height_at(&self, x: f32, _: f32) -> f32 {
        6.0 - 0.16 * (x - 3.0).clamp(0.0, 5.0)
    }

    fn river_at(&self, x: f32, _: f32) -> Option<f32> {
        (x > 3.0).then_some(6.05)
    }

    fn flow_at(&self, x: f32, _: f32) -> Vec2 {
        if x > 3.0 { Vec2::Y } else { Vec2::ZERO }
    }
}

fn at_the_river(x: f32) -> GameState {
    let mut state = island();
    state.player.position = Vec3::new(x, River.height_at(x, 40.0), 40.0);
    state.animals.clear();
    state
}

fn wade(state: &mut GameState, input: PlayerInput, ticks: u32) -> Vec<GameEvent> {
    let mut events = Vec::new();
    for _ in 0..ticks {
        state.step(&input, &River, &mut events);
    }
    events
}

#[test]
fn fish_live_in_rivers_flee_from_haste_and_end_on_a_spear() {
    let mut state = at_the_river(9.0);
    let still = PlayerInput::default();
    wade(&mut state, still, seconds(20));
    let fish = |state: &GameState| {
        (state.animals.iter())
            .filter(|a| a.kind == AnimalKind::Fish)
            .map(|a| a.position)
            .collect::<Vec<_>>()
    };
    let shoal = fish(&state);
    assert!((4..=config::FISH).contains(&shoal.len()), "{shoal:?}");
    for at in &shoal {
        assert!(at.x > 3.0 && at.y < 6.05 && at.y > River.height_at(at.x, at.z));
    }

    let try_it = |hasty: bool| {
        let mut state = at_the_river(9.0);
        let place = state.player.position + Vec3::new(0.0, 0.4, -1.6);
        animal(&mut state, AnimalKind::Fish, place);
        state.animals[0].mood = Mood::Graze { ticks_left: 500 };
        if hasty {
            let back_and_forth = |state: &mut GameState, way: f32| {
                let input = PlayerInput {
                    movement: Vec2::Y * way,
                    ..still
                };
                wade(state, input, 20);
            };
            back_and_forth(&mut state, 1.0);
            back_and_forth(&mut state, -1.0);
        }
        let attack = PlayerInput {
            attack: true,
            ..still
        };
        let events = wade(&mut state, attack, config::ATTACK_TICKS);
        let caught = state.player.inventory.count(ResourceKind::Fish);
        let kind = AnimalKind::Fish;
        let killed =
            |e: &GameEvent| matches!(e, GameEvent::AnimalKilled { kind: k, .. } if *k == kind);
        assert_eq!(events.iter().any(killed), caught > 0);
        caught
    };
    assert_eq!(try_it(false), 1);
    assert_eq!(try_it(true), 0);
}

#[test]
fn water_slows_a_wader_and_a_river_takes_them_along() {
    let walk = PlayerInput {
        movement: Vec2::Y,
        ..PlayerInput::default()
    };
    let way = |x: f32, input: PlayerInput| {
        let mut state = at_the_river(x);
        let from = state.player.position;
        wade(&mut state, input, seconds(1));
        state.player.position.z - from.z
    };
    let dry = -way(-20.0, walk);
    let wet = -way(20.0, walk);
    assert!((dry - config::WALK_SPEED).abs() < 0.1, "{dry}");
    assert!(wet < dry * 0.75 && wet > dry * 0.4, "{wet}");
    let drift = way(20.0, PlayerInput::default());
    assert!((0.05..0.6).contains(&drift), "{drift}");
    assert_eq!(way(-20.0, PlayerInput::default()), 0.0);
}

#[test]
fn whoever_falls_into_deep_water_goes_under_and_comes_up_again() {
    struct Sea;
    impl Ground for Sea {
        fn height_at(&self, _: f32, _: f32) -> f32 {
            -9.0
        }
    }
    let mut state = island();
    state.player.position = Vec3::new(700.0, 9.0, 0.0);
    state.player.grounded = false;
    let mut events = Vec::new();
    let mut deepest: f32 = 0.0;
    for _ in 0..seconds(12) {
        state.step(&PlayerInput::default(), &Sea, &mut events);
        deepest = deepest.max(state.player.depth);
    }
    let splashes: Vec<_> = (events.iter())
        .filter_map(|e| match e {
            GameEvent::Splashed { speed } => Some(*speed),
            _ => None,
        })
        .collect();
    assert_eq!(splashes.len(), 1);
    assert!(splashes[0] > 8.0);
    assert!((2.2..6.0).contains(&deepest), "{deepest}");
    assert!((state.player.depth - config::FLOAT_DEPTH).abs() < 0.1);
}

const VILLAGE: Vec3 = Vec3::new(-300.0, 6.0, 250.0);
const SUMMIT: Vec3 = Vec3::new(-600.0, 130.0, 0.0);

/// An island where people live, seen from a place beside one of their homes.
fn visit(kind: LandmarkKind, away: f32) -> GameState {
    let mut state = island();
    state.inhabit(Some(SUMMIT), &[VILLAGE]);
    state.nodes.clear();
    let home = state.landmarks.iter().find(|l| l.kind == kind).unwrap();
    state.player.position = home.position + Vec3::X * away;
    state
}

/// Keeps everybody else away. Returns how often the player was hit.
fn spend(state: &mut GameState, input: PlayerInput, ticks: u32) -> usize {
    let mut events = Vec::new();
    for _ in 0..ticks {
        state.enemies.clear();
        state.animals.retain(|animal| animal.home.is_some());
        state.player.vitals.warmth = config::VITAL_MAX;
        state.player.hp = config::PLAYER_MAX_HP;
        state.step(&input, &Land, &mut events);
    }
    state.animals.retain(|animal| animal.home.is_some());
    bites(&events)
}

#[test]
fn people_are_settled_once_and_saved() {
    let mut state = visit(LandmarkKind::Village, 50.0);
    let count = state.landmarks.len();
    state.inhabit(Some(SUMMIT), &[VILLAGE]);
    assert_eq!(state.landmarks.len(), count);
    spend(&mut state, PlayerInput::default(), seconds(2));
    assert_eq!(state.animals.len(), LandmarkKind::Village.folk().len());
    let saved = save::to_json(&state, 0).unwrap();
    assert_eq!(save::from_json(&saved, 0).unwrap(), state);
    // Whoever is far away is forgotten until the player comes back.
    state.player.position = Vec3::new(0.0, 6.0, 0.0);
    spend(&mut state, PlayerInput::default(), seconds(8));
    assert!(state.animals.is_empty());
}

#[test]
fn the_masked_people_never_hunt() {
    for phase in [DayPhase::Day, DayPhase::Night] {
        let mut state = visit(LandmarkKind::Village, 40.0);
        state.start_at(phase, 0);
        assert_eq!(spend(&mut state, PlayerInput::default(), seconds(40)), 0);
        for folk in &state.animals {
            assert!(folk.position.distance(VILLAGE) < 12.0, "{folk:?}");
            assert!(matches!(folk.mood, Mood::Graze { .. } | Mood::Roam { .. }));
        }
    }
}

#[test]
fn whoever_stays_near_the_village_is_warned_then_driven_out() {
    let mut state = visit(LandmarkKind::Village, 15.0);
    let warning = AnimalKind::Masked.warning_ticks();
    let shouts = run(&mut state.clone(), PlayerInput::default(), warning);
    let shout = |event: &&GameEvent| matches!(event, GameEvent::FolkWarn { .. });
    assert_eq!(shouts.iter().filter(shout).count(), 1);
    assert_eq!(spend(&mut state, PlayerInput::default(), warning), 0);
    assert!((state.animals.iter()).any(|a| matches!(a.mood, Mood::Threaten { .. })));
    // Backing off in time is enough.
    let mut left = state.clone();
    left.player.position = VILLAGE + Vec3::X * 40.0;
    assert_eq!(spend(&mut left, PlayerInput::default(), seconds(20)), 0);
    assert!(spend(&mut state, PlayerInput::default(), seconds(12)) >= 2);
    for _ in 0..seconds(6) {
        spend(&mut state, PlayerInput::default(), 1);
        for folk in &state.animals {
            let away = folk.position.distance(state.player.position);
            assert!(away > 0.9, "{away} {folk:?}");
        }
    }
    // They do not follow for long, and go home.
    state.player.position = VILLAGE + Vec3::X * 60.0;
    // The venom of the shaman is a matter of its own.
    state.player.vitals.ailments.clear();
    state.spits.clear();
    assert_eq!(spend(&mut state, PlayerInput::default(), seconds(25)), 0);
    for folk in &state.animals {
        assert!(folk.position.distance(VILLAGE) < 12.0, "{folk:?}");
    }
}

#[test]
fn a_blow_can_be_dodged_and_the_slain_stay_dead() {
    let mut state = visit(LandmarkKind::Village, 15.0);
    spend(&mut state, PlayerInput::default(), seconds(2));
    for folk in &mut state.animals {
        if folk.kind == AnimalKind::Chief {
            folk.hp = 0.0;
        }
    }
    spend(&mut state, PlayerInput::default(), seconds(3));
    let count = LandmarkKind::Village.folk().len() - 1;
    assert_eq!(state.animals.len(), count);
    assert!(state.animals.iter().all(|a| a.kind != AnimalKind::Chief));
    let at = state.player.position;
    for (steps, hurts) in [(0.0, true), (6.0, false)] {
        state.animals.truncate(1);
        let folk = &mut state.animals[0];
        folk.kind = AnimalKind::Masked;
        folk.position = at - Vec3::X * 1.2;
        folk.facing = Vec2::X;
        folk.mood = Mood::Strike {
            ticks_left: config::FOLK_HIT_TICKS + 2,
        };
        state.player.position = at + Vec3::X * steps;
        let hit = spend(&mut state, PlayerInput::default(), 4) > 0;
        assert_eq!(hit, hurts);
    }
}

#[test]
fn the_beacon_has_to_burn_before_the_ship_can_leave() {
    let mut state = visit(LandmarkKind::Beacon, 30.0);
    let (index, beacon) = state.beacon().map(|(i, b)| (i, *b)).unwrap();
    assert!(state.is_beacon_dark());
    state.shipyard.installed.extend(ShipPart::ALL);
    state.shipyard.slipway = true;
    state.shipyard.hp = config::SHIP_MAX_HP;
    let ship = state.shipyard.position;
    state.player.position = ship + Vec3::X * 2.0;
    let events = run(&mut state, USE, 1);
    assert!(events.contains(&GameEvent::CommandRejected(Rejection::BeaconDark)));
    assert_eq!(state.run, RunState::Surviving);

    let chest = beacon.chest();
    state.player.position = Vec3::new(chest.x, beacon.position.y, chest.y);
    assert_eq!(state.handle(), Some(Handle::Chest(index)));
    assert!(state.can_use(Handle::Chest(index)).is_err());
    for &(kind, amount) in config::BEACON_COST {
        state.player.inventory.resources.insert(kind, amount);
    }
    spend(&mut state, PlayerInput::default(), seconds(1) + 1);
    assert_eq!(state.animals.len(), LandmarkKind::Beacon.folk().len());
    let events = run(&mut state, USE, 1);
    assert!(events.contains(&GameEvent::BeaconLit));
    run(&mut state, PlayerInput::default(), seconds(3));
    assert!(state.animals.iter().all(|a| a.home.is_none()));
    assert!(!state.is_beacon_dark());
    // It is warm up there now.
    state.player.vitals.warmth = 50.0;
    run(&mut state, PlayerInput::default(), seconds(4));
    assert!(state.player.vitals.warmth > 50.0);
}
