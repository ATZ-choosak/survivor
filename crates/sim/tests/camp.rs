//! Stations, materials, wear, harvesting, traps, weather and warmth.

use glam::{Vec2, Vec3, Vec3Swizzles};
use sim::{Form, Stance, config::*, *};

struct Meadow;

impl Ground for Meadow {
    fn height_at(&self, _x: f32, _z: f32) -> f32 {
        1.0
    }
}

/// Rises from the beach towards the south.
struct Shore;

impl Ground for Shore {
    fn height_at(&self, _x: f32, z: f32) -> f32 {
        3.0 + 0.02 * z
    }
}

const START: Vec3 = Vec3::new(1.0, 1.0, 1.0);
const AHEAD: GridCell = GridCell { x: 0, z: -2 };

fn rich_game() -> GameState {
    let ship = Vec3::new(0.0, 1.0, 100.0);
    let mut state = GameState::new(7, START, ship, |_| Vec3::Z * 10_000.0);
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

fn wait(state: &mut GameState, ticks: u32) -> Vec<GameEvent> {
    run(state, PlayerInput::default(), ticks)
}

fn order(state: &mut GameState, command: PlayerCommand) -> Vec<GameEvent> {
    let input = PlayerInput {
        command: Some(command),
        ..Default::default()
    };
    run(state, input, 1)
}

fn put(state: &mut GameState, kind: BuildingKind, cell: GridCell, condition: Condition) {
    let id = state.allocate_id();
    state.buildings.push(Building {
        id,
        kind,
        spot: Spot::of_cell(cell, 0),
        hp: kind.spec().max_hp,
        condition,
    });
}

fn add_enemy(state: &mut GameState, kind: EnemyKind, at: GridCell) {
    let id = state.allocate_id();
    let centre = at.centre();
    state.enemies.push(Enemy {
        id,
        kind,
        position: Vec3::new(centre.x, 1.0, centre.y),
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
}

fn rejected(reason: Rejection) -> [GameEvent; 1] {
    [GameEvent::CommandRejected(reason)]
}

/// The building that is a station, burning if it has to.
fn put_station(state: &mut GameState, station: Station, cell: GridCell) {
    let kind = BuildingKind::ALL
        .into_iter()
        .find(|kind| kind.station() == Some(station));
    match kind {
        Some(kind) => put(state, kind, cell, Condition::Active { ticks_left: 640 }),
        None => {
            state.shipyard.slipway = true;
            state.shipyard.position = state.player.position + Vec3::X * 3.0;
        }
    }
}

#[test]
fn every_recipe_needs_its_station_and_part_and_makes_something() {
    for recipe in Recipe::ALL {
        let spec = recipe.spec().expect("a listed recipe can be made");
        let mut state = rich_game();
        let make = PlayerCommand::Craft(recipe);
        if let Some(note) = spec.note {
            let reason = Rejection::NeedsNote(note);
            assert_eq!(order(&mut state, make), rejected(reason), "{recipe:?}");
            state.notes.insert(note);
        }
        if let Some(part) = spec.part {
            let reason = Rejection::NeedsPart(part);
            assert_eq!(order(&mut state, make), rejected(reason), "{recipe:?}");
            state.shipyard.installed.insert(part);
        }
        let reason = Rejection::NeedsStation(spec.station);
        assert_eq!(order(&mut state, make), rejected(reason), "{recipe:?}");
        for other in Station::ALL {
            if other != spec.station && other != Station::Slipway {
                put_station(&mut state, other, AHEAD);
            }
        }
        assert_eq!(order(&mut state, make), rejected(reason), "{recipe:?}");
        put_station(&mut state, spec.station, AHEAD);
        let before = state.player.inventory.clone();
        let events = order(&mut state, make);
        let made =
            |e: &GameEvent| matches!(e, GameEvent::Crafted(_) | GameEvent::ToolCrafted { .. });
        assert!(events.iter().any(made), "{recipe:?}: {events:?}");
        for &(kind, amount) in spec.cost {
            let left = state.player.inventory.count(kind);
            assert_eq!(left, before.count(kind) - amount, "{recipe:?}");
        }
    }
}

/// Everything can be reached from what lies on the island and what creatures leave.
#[test]
fn the_whole_tree_grows_from_loot_without_a_dead_end() {
    use std::collections::BTreeSet;
    let mut found: BTreeSet<ResourceKind> = FORAGE.iter().map(|f| f.0).collect();
    for node in NodeKind::ALL {
        found.extend(node.yields().iter().map(|y| y.0));
    }
    found.extend((0..3).map(|id| EnemyKind::Crawler.remains(id).0));
    for kind in AnimalKind::ALL {
        found.extend(kind.remains().iter().map(|r| r.0));
    }
    let mut stations = BTreeSet::from([Station::Slipway]);
    loop {
        let before = (found.len(), stations.len());
        let payable = |cost: Cost, found: &BTreeSet<_>| cost.iter().all(|c| found.contains(&c.0));
        for kind in BuildingKind::ALL {
            let spec = kind.spec();
            let reachable = spec.station.is_none_or(|s| stations.contains(&s));
            if reachable && payable(spec.cost, &found) {
                stations.extend(kind.station());
            }
        }
        for recipe in Recipe::ALL {
            let spec = recipe.spec().unwrap();
            if let Recipe::Material(kind) = recipe
                && stations.contains(&spec.station)
                && payable(spec.cost, &found)
            {
                found.insert(kind);
            }
        }
        if before == (found.len(), stations.len()) {
            break;
        }
    }
    assert_eq!(stations.len(), Station::ALL.len());
    assert_eq!(found.len(), ResourceKind::ALL.len());
}

#[test]
fn buildings_need_a_station_and_the_part_that_unlocks_them() {
    // What a house is made of also needs something to stand on: see `house.rs`.
    let alone = |kind: &BuildingKind| matches!(kind.form(), Form::Thing | Form::Barrier);
    for kind in BuildingKind::ALL.into_iter().filter(alone) {
        let spec = kind.spec();
        let mut state = rich_game();
        let build = PlayerCommand::Build {
            kind,
            spot: Spot::of_cell(AHEAD, 0),
        };
        if let Some(part) = spec.part {
            assert_eq!(
                order(&mut state, build),
                rejected(Rejection::NeedsPart(part))
            );
            state.shipyard.installed.insert(part);
        }
        if let Some(station) = spec.station {
            let reason = Rejection::NeedsStation(station);
            assert_eq!(order(&mut state, build), rejected(reason));
            put_station(&mut state, station, GridCell { x: 6, z: 0 });
        }
        let events = order(&mut state, build);
        assert!(
            matches!(events[..], [GameEvent::BuildingPlaced { .. }]),
            "{kind:?}"
        );
    }
}

#[test]
fn a_cold_fire_is_no_station_until_it_is_fed() {
    let mut state = rich_game();
    let burning = Condition::Active { ticks_left: 2 };
    put(&mut state, BuildingKind::Campfire, AHEAD, burning);
    let id = state.buildings[0].id;
    let eat = PlayerCommand::Craft(Recipe::Supply(SupplyKind::Meal));
    wait(&mut state, 2);
    assert_eq!(state.buildings[0].condition, Condition::Spent);
    let reason = Rejection::NeedsStation(Station::Campfire);
    assert_eq!(order(&mut state, eat), rejected(reason));
    order(&mut state, PlayerCommand::Tend(id));
    assert_eq!(state.player.inventory.count(ResourceKind::Wood), 998);
    assert_eq!(
        order(&mut state, eat),
        [GameEvent::Crafted(Recipe::Supply(SupplyKind::Meal))]
    );
}

#[test]
fn tools_wear_out_do_less_and_are_mended() {
    let mut state = rich_game();
    let (tool, tier) = (ToolKind::Spear, ToolTier::Wood);
    state.player.inventory.tools.insert(tool, tier);
    let hit = |state: &mut GameState| {
        state.enemies.clear();
        add_enemy(state, EnemyKind::Brute, GridCell { x: 0, z: -1 });
        state.enemies[0].stance = Stance::Recover { ticks_left: 200 };
        state.player.stamina = PLAYER_MAX_STAMINA;
        let attack = PlayerInput {
            attack: true,
            ..Default::default()
        };
        let events = run(state, attack, 1);
        assert!(events.is_empty());
        let events = wait(state, ATTACK_TICKS);
        let dealt = events.iter().find_map(|event| match event {
            GameEvent::Damaged {
                target: Target::Enemy(_),
                amount,
            } => Some(*amount),
            _ => None,
        });
        (dealt.unwrap(), events)
    };
    assert_eq!(hit(&mut state).0, tier.spear_damage());
    assert_eq!(state.player.inventory.wear[&tool], 1);
    let uses = tool.max_uses(tier);
    state.player.inventory.wear.insert(tool, uses - 1);
    let (dealt, events) = hit(&mut state);
    assert!(dealt < 0.6 * tier.spear_damage());
    assert!(events.contains(&GameEvent::ToolBroke(tool)));
    assert_eq!(state.player.inventory.condition(tool), Some(0.0));

    let mend = PlayerCommand::Mend(tool);
    state.enemies.clear();
    let reason = Rejection::NeedsStation(Station::Campfire);
    assert_eq!(order(&mut state, mend), rejected(reason));
    put_station(&mut state, Station::Campfire, AHEAD);
    assert_eq!(order(&mut state, mend), [GameEvent::ToolMended(tool)]);
    assert_eq!(state.player.inventory.condition(tool), Some(1.0));
    let reason = Rejection::NothingToRepair;
    assert_eq!(order(&mut state, mend), rejected(reason));
}

#[test]
fn trees_fall_to_the_axe_give_wood_and_grow_back() {
    let mut state = rich_game();
    state.nodes.push(Node {
        kind: NodeKind::Tree,
        position: START + Vec3::NEG_Z * 1.8,
        hp: NodeKind::Tree.max_hp(),
        back_on_day: 0,
    });
    state.player.inventory.resources.clear();
    let chop = PlayerInput {
        attack: true,
        ..Default::default()
    };
    // Bare hands take far longer.
    run(&mut state, chop, 2 * ATTACK_TICKS);
    assert!(state.nodes[0].hp > 0.9 * NodeKind::Tree.max_hp());
    let axe = (ToolKind::Axe, ToolTier::Stone);
    state.player.inventory.tools.extend([axe]);
    order(&mut state, PlayerCommand::Hold(ToolKind::Axe));
    let events = run(&mut state, chop, 12 * ATTACK_TICKS);
    assert!(events.contains(&GameEvent::Harvested(NodeKind::Tree)));
    for &(kind, amount) in NodeKind::Tree.yields() {
        assert_eq!(state.player.inventory.count(kind), amount);
    }
    // The stump no longer blocks the way.
    let ahead = PlayerInput {
        movement: Vec2::Y,
        ..Default::default()
    };
    run(&mut state, ahead, 2 * TICK_HZ);
    assert!(state.player.position.z < START.z - 4.0);
    state.player.position = START + Vec3::X * 30.0;
    for (day, back) in [(REGROW_DAYS, false), (REGROW_DAYS + 1, true)] {
        state.day_night.day = day - 1;
        state.start_at(DayPhase::Night, NIGHT_TICKS - 1);
        state.day_night.day = day - 1;
        wait(&mut state, 1);
        assert_eq!(state.nodes[0].stands(), back, "day {day}");
    }
}

#[test]
fn ore_takes_a_stone_pickaxe_and_becomes_iron() {
    let mut state = rich_game();
    let vein = |kind: NodeKind| Node {
        kind,
        position: START + Vec3::NEG_Z * 2.0,
        hp: kind.max_hp(),
        back_on_day: 0,
    };
    state.player.inventory.resources.clear();
    let dig = PlayerInput {
        attack: true,
        ..Default::default()
    };
    let mut blows = Vec::new();
    for tier in [ToolTier::Wood, ToolTier::Stone] {
        state.nodes = vec![vein(NodeKind::IronVein)];
        (state.player.inventory.tools).insert(ToolKind::Pickaxe, tier);
        order(&mut state, PlayerCommand::Hold(ToolKind::Pickaxe));
        let events = run(&mut state, dig, 4 * ATTACK_TICKS);
        let struck = events
            .iter()
            .any(|e| matches!(e, GameEvent::NodeStruck { .. }));
        assert!(struck);
        blows.push(NodeKind::IronVein.max_hp() - state.nodes[0].hp);
    }
    assert!(blows[1] > 3.0 * blows[0], "{blows:?}");
    for kind in [NodeKind::IronVein, NodeKind::CoalSeam] {
        state.nodes = vec![vein(kind)];
        let events = run(&mut state, dig, 14 * ATTACK_TICKS);
        assert!(events.contains(&GameEvent::Harvested(kind)));
    }
    let count = |state: &GameState, kind| state.player.inventory.count(kind);
    assert_eq!(count(&state, ResourceKind::IronOre), 4);
    assert_eq!(count(&state, ResourceKind::Coal), 4);
    put_station(&mut state, Station::Forge, AHEAD);
    order(&mut state, PlayerCommand::Craft(Recipe::Smelt));
    assert_eq!(count(&state, ResourceKind::Iron), 2);
    assert_eq!(count(&state, ResourceKind::IronOre), 2);
}

#[test]
fn walking_straight_at_a_tree_goes_round_it() {
    let mut state = rich_game();
    state.nodes.push(Node {
        kind: NodeKind::Rock,
        position: START + Vec3::NEG_Z * 4.0,
        hp: 1.0,
        back_on_day: 0,
    });
    let ahead = PlayerInput {
        movement: Vec2::Y,
        ..Default::default()
    };
    let radius = NodeKind::Rock.radius() + BODY_RADIUS;
    for _ in 0..4 * TICK_HZ {
        run(&mut state, ahead, 1);
        let gap = state.player.position.distance(state.nodes[0].position);
        assert!(gap > radius - 0.02, "{gap}");
    }
    assert!(state.player.position.z < START.z - 6.0);
}

#[test]
fn a_tripwire_bursts_once_around_its_victim_until_it_is_armed_again() {
    let mut state = rich_game();
    let cell = GridCell { x: 0, z: 1 };
    put(&mut state, BuildingKind::Tripwire, cell, Condition::Ready);
    let id = state.buildings[0].id;
    let kind = BuildingKind::Tripwire;
    add_enemy(&mut state, EnemyKind::Brute, cell);
    add_enemy(&mut state, EnemyKind::Brute, GridCell { x: 1, z: 1 });
    add_enemy(&mut state, EnemyKind::Brute, GridCell { x: 9, z: 9 });
    let events = wait(&mut state, 10);
    let sprung = GameEvent::TrapSprung { id, kind };
    assert_eq!(events.iter().filter(|e| **e == sprung).count(), 1);
    let max = EnemyKind::Brute.spec().max_hp;
    let hp: Vec<_> = state.enemies.iter().map(|e| e.hp).collect();
    assert_eq!(hp, [max - SPLINTER_DAMAGE, max - SPLINTER_DAMAGE, max]);
    state.enemies.clear();
    let events = order(&mut state, PlayerCommand::Tend(id));
    assert_eq!(events, [GameEvent::BuildingTended { id, kind }]);
    assert_eq!(state.buildings[0].condition, Condition::Ready);
    let again = order(&mut state, PlayerCommand::Tend(id));
    assert_eq!(again, rejected(Rejection::NothingToDo));
}

#[test]
fn a_steel_trap_holds_one_enemy_for_a_while() {
    let mut state = rich_game();
    let cell = GridCell { x: 0, z: -9 };
    put(&mut state, BuildingKind::SteelTrap, cell, Condition::Ready);
    add_enemy(&mut state, EnemyKind::Brute, cell);
    let at = state.enemies[0].position;
    wait(&mut state, 1);
    let held = state.enemies[0].position;
    assert!(held.distance(at) < 0.1);
    wait(&mut state, STEEL_TRAP_TICKS - 2);
    assert_eq!(state.enemies[0].position, held);
    wait(&mut state, TICK_HZ);
    assert!(state.enemies[0].position.distance(held) > 0.5);
    assert_eq!(state.buildings[0].condition, Condition::Spent);
}

#[test]
fn lit_pitch_spreads_burns_whoever_stands_in_it_and_dies_down() {
    let mut state = rich_game();
    for x in 0..4 {
        let cell = GridCell { x, z: -2 };
        put(&mut state, BuildingKind::PitchMoat, cell, Condition::Ready);
    }
    let apart = GridCell { x: 8, z: -2 };
    put(&mut state, BuildingKind::PitchMoat, apart, Condition::Ready);
    let id = state.buildings[0].id;
    add_enemy(&mut state, EnemyKind::Brute, GridCell { x: 3, z: -2 });
    state.enemies[0].held_ticks = STEEL_TRAP_TICKS;
    order(&mut state, PlayerCommand::Tend(id));
    wait(&mut state, 4 * MOAT_SPREAD_TICKS + TRAP_INTERVAL_TICKS);
    let burning: Vec<_> = state.buildings.iter().map(Building::is_active).collect();
    assert_eq!(burning, [true, true, true, true, false]);
    assert!(state.enemies[0].hp < EnemyKind::Brute.spec().max_hp);
    let far = Vec3::X * 300.0;
    state.player.position += far;
    state.enemies.clear();
    wait(&mut state, BuildingKind::PitchMoat.active_ticks());
    assert_eq!(state.buildings[0].condition, Condition::Spent);
    state.player.position -= far;
    order(&mut state, PlayerCommand::Tend(id));
    assert_eq!(state.buildings[0].condition, Condition::Ready);
}

#[test]
fn enemies_are_slowed_by_pitch_light_and_venom() {
    let distance = |prepare: fn(&mut GameState)| {
        let mut state = rich_game();
        add_enemy(&mut state, EnemyKind::Crawler, GridCell { x: 0, z: -4 });
        prepare(&mut state);
        let from = state.enemies[0].position;
        wait(&mut state, TICK_HZ / 4);
        state.enemies[0].position.distance(from)
    };
    let free = distance(|_| {});
    let slowed = [
        distance(|s| {
            put(
                s,
                BuildingKind::PitchMoat,
                GridCell { x: 0, z: -4 },
                Condition::Ready,
            )
        }),
        distance(|s| s.enemies[0].venom_ticks = VENOM_TICKS),
        distance(|s| {
            let glow = (ToolKind::PhosphorTorch, ToolTier::Wood);
            s.player.inventory.tools.extend([glow]);
            s.player.light = Some(ToolKind::PhosphorTorch);
            s.player.position.z = -3.0;
        }),
        distance(|s| {
            let fuel = Condition::Active { ticks_left: 640 };
            put(
                s,
                BuildingKind::Spotlight,
                GridCell { x: 4, z: -4 },
                Condition::Ready,
            );
            put(s, BuildingKind::Generator, GridCell { x: 6, z: 0 }, fuel);
        }),
    ];
    for (i, moved) in slowed.into_iter().enumerate() {
        assert!(moved < 0.8 * free, "{i}: {moved} of {free}");
    }
    let dark = distance(|s| {
        put(
            s,
            BuildingKind::Spotlight,
            GridCell { x: 4, z: -4 },
            Condition::Ready,
        )
    });
    assert_eq!(dark, free);
}

#[test]
fn the_alarm_rings_once_per_visit_and_bait_draws_enemies_off() {
    let mut state = rich_game();
    let cell = GridCell { x: 0, z: -4 };
    put(&mut state, BuildingKind::NoiseAlarm, cell, Condition::Ready);
    let id = state.buildings[0].id;
    assert!(wait(&mut state, 10).is_empty());
    add_enemy(&mut state, EnemyKind::Crawler, GridCell { x: 0, z: -8 });
    let events = wait(&mut state, 10);
    assert_eq!(events, [GameEvent::AlarmRaised { id }]);

    let bait = GridCell { x: 5, z: -8 };
    put(&mut state, BuildingKind::Bait, bait, Condition::Ready);
    let id = state.buildings[1].id;
    wait(&mut state, 1);
    assert_eq!(state.enemies[0].target, EnemyTarget::Building(id));
}

#[test]
fn a_thorn_fence_bites_back() {
    let mut state = rich_game();
    put(
        &mut state,
        BuildingKind::ThornFence,
        AHEAD,
        Condition::Ready,
    );
    add_enemy(&mut state, EnemyKind::Brute, GridCell { x: 0, z: -3 });
    wait(&mut state, 2 * TICK_HZ);
    assert!(state.buildings[0].hp < BuildingKind::ThornFence.spec().max_hp);
    assert!(state.enemies[0].hp < EnemyKind::Brute.spec().max_hp);
}

#[test]
fn the_crossbow_hits_the_first_in_line_and_needs_bolts() {
    let mut state = rich_game();
    let crossbow = (ToolKind::Crossbow, ToolTier::Metal);
    state.player.inventory.tools.extend([crossbow]);
    order(&mut state, PlayerCommand::Hold(ToolKind::Crossbow));
    let shoot = |state: &mut GameState| {
        state.player.stamina = PLAYER_MAX_STAMINA;
        let attack = PlayerInput {
            attack: true,
            ..Default::default()
        };
        let mut events = run(state, attack, 1);
        events.extend(wait(state, ATTACK_TICKS));
        events
    };
    let empty = GameEvent::CommandRejected(Rejection::NoAmmunition);
    assert!(shoot(&mut state).contains(&empty));
    state
        .player
        .inventory
        .supplies
        .insert(SupplyKind::VenomBolt, 1);
    state.player.inventory.supplies.insert(SupplyKind::Bolt, 1);
    add_enemy(&mut state, EnemyKind::Brute, GridCell { x: 0, z: -9 });
    add_enemy(&mut state, EnemyKind::Brute, GridCell { x: 0, z: -7 });
    shoot(&mut state);
    let max = EnemyKind::Brute.spec().max_hp;
    assert_eq!(state.enemies[0].hp, max);
    assert!(state.enemies[1].hp < max);
    assert!(state.enemies[1].venom_ticks > 0);
    assert_eq!(state.player.inventory.supply(SupplyKind::VenomBolt), 0);
    assert_eq!(state.player.inventory.supply(SupplyKind::Bolt), 1);
    let before = state.enemies[1].hp;
    wait(&mut state, 2 * TICK_HZ);
    assert!(state.enemies[1].hp < before);
}

/// One whole attack with this tool, straight ahead.
fn attack_with(state: &mut GameState, tool: ToolKind, tier: ToolTier) -> Vec<GameEvent> {
    state.player.inventory.tools.insert(tool, tier);
    order(state, PlayerCommand::Hold(tool));
    state.player.stamina = PLAYER_MAX_STAMINA;
    let attack = PlayerInput {
        attack: true,
        ..Default::default()
    };
    let mut events = run(state, attack, 1);
    events.extend(wait(state, tool.attack().ticks));
    assert_eq!(state.player.action, PlayerAction::Free, "{tool:?}");
    events
}

#[test]
fn every_weapon_strikes_in_its_own_way() {
    let struck = |tool: ToolKind, tier: ToolTier| {
        let mut state = rich_game();
        add_enemy(&mut state, EnemyKind::Brute, GridCell { x: 0, z: -1 });
        state.enemies[0].position = START - Vec3::Z * 1.5;
        attack_with(&mut state, tool, tier);
        EnemyKind::Brute.spec().max_hp - state.enemies[0].hp
    };
    let spear = struck(ToolKind::Spear, ToolTier::Stone);
    let knife = struck(ToolKind::Knife, ToolTier::Stone);
    let club = struck(ToolKind::Club, ToolTier::Wood);
    assert!(0.0 < knife && knife < spear, "{knife} {spear}");
    assert!(club > struck(ToolKind::Spear, ToolTier::Wood), "{club}");
    for tool in [ToolKind::Machete, ToolKind::Cutlass] {
        assert!(struck(tool, ToolTier::Metal) > spear, "{tool:?}");
    }
    // What a knife lacks in force it has in speed.
    let [quick, usual, slow] =
        [ToolKind::Knife, ToolKind::Spear, ToolKind::Club].map(|tool| tool.attack().ticks);
    assert!(quick < usual && usual < slow);
    for tool in ToolKind::ALL {
        let attack = tool.attack();
        assert!(attack.hits_at < attack.ticks && attack.ticks <= ATTACK_MAX_TICKS);
    }
}

#[test]
fn a_club_takes_the_balance_of_crawlers_but_not_of_brutes() {
    for (kind, falters) in [(EnemyKind::Crawler, true), (EnemyKind::Brute, false)] {
        let mut state = rich_game();
        add_enemy(&mut state, kind, GridCell { x: 0, z: -1 });
        state.enemies[0].position = START - Vec3::Z * 1.5;
        state.enemies[0].hp = 1_000.0;
        let attack = ToolKind::Club.attack();
        state
            .player
            .inventory
            .tools
            .insert(ToolKind::Club, ToolTier::Wood);
        order(&mut state, PlayerCommand::Hold(ToolKind::Club));
        let input = PlayerInput {
            attack: true,
            ..Default::default()
        };
        run(&mut state, input, 1);
        let before = state.enemies[0].hp;
        for _ in 0..attack.ticks {
            wait(&mut state, 1);
            if state.enemies[0].hp < before {
                break;
            }
        }
        assert!(state.enemies[0].hp < before, "{kind:?} was not hit");
        let recovers = matches!(state.enemies[0].stance, Stance::Recover { .. });
        assert_eq!(recovers, falters, "{kind:?}");
    }
}

#[test]
fn a_club_does_not_help_up_what_lies_on_the_ground() {
    let mut state = rich_game();
    add_enemy(&mut state, EnemyKind::Crawler, GridCell { x: 0, z: -1 });
    state.enemies[0].position = START - Vec3::Z * 1.5;
    state.enemies[0].hp = 1_000.0;
    state.enemies[0].stance = Stance::Recover { ticks_left: 128 };
    attack_with(&mut state, ToolKind::Club, ToolTier::Wood);
    assert!(state.enemies[0].hp < 1_000.0);
    let Stance::Recover { ticks_left } = state.enemies[0].stance else {
        panic!("it got up: {:?}", state.enemies[0].stance);
    };
    assert!(ticks_left > STAGGER_TICKS, "{ticks_left}");
}

#[test]
fn the_bow_needs_arrows_and_does_not_reach_as_far_as_the_crossbow() {
    let empty = GameEvent::CommandRejected(Rejection::NoAmmunition);
    for (distance, hit) in [(10.0, true), (BOW_RANGE + 4.0, false)] {
        let mut state = rich_game();
        add_enemy(&mut state, EnemyKind::Brute, GridCell { x: 0, z: -1 });
        state.enemies[0].position = START - Vec3::Z * distance;
        let max = state.enemies[0].hp;
        // Bolts do not fit.
        state.player.inventory.supplies.insert(SupplyKind::Bolt, 5);
        assert!(attack_with(&mut state, ToolKind::Bow, ToolTier::Wood).contains(&empty));
        assert_eq!(state.enemies[0].hp, max);
        state.enemies[0].position = START - Vec3::Z * distance;
        state.player.inventory.supplies.insert(SupplyKind::Arrow, 2);
        attack_with(&mut state, ToolKind::Bow, ToolTier::Wood);
        assert_eq!(state.player.inventory.supply(SupplyKind::Arrow), 1);
        assert_eq!(state.player.inventory.supply(SupplyKind::Bolt), 5);
        assert_eq!(state.enemies[0].hp < max, hit, "at {distance} m");
    }
}

#[test]
fn a_game_begins_among_the_wreckage() {
    let mut state = rich_game();
    let before = state.pickups.len();
    state.scatter_wreckage(&Shore);
    let things: usize = WRECKAGE.iter().map(|(_, count)| count).sum();
    assert_eq!(state.pickups.len() - before, things);
    let ship = state.shipyard.position;
    for pickup in &state.pickups[before..] {
        let distance = pickup.position.xz().distance(ship.xz());
        let (near, far) = WRECKAGE_DISTANCE;
        assert!((near - 0.1..far + 0.1).contains(&distance), "{distance}");
    }
    // The same island always begins in the same way.
    let mut again = rich_game();
    again.scatter_wreckage(&Shore);
    let places = |state: &GameState| -> Vec<_> {
        (state.pickups[before..].iter().map(|p| (p.loot, p.position))).collect()
    };
    assert_eq!(places(&state), places(&again));
}

#[test]
fn tools_and_supplies_can_be_picked_up() {
    let mut state = rich_game();
    let take = PlayerInput {
        interact: true,
        ..Default::default()
    };
    state.player.inventory.tools.clear();
    state.player.held = None;
    let knife = Loot::Tool(ToolKind::Knife, ToolTier::Stone);
    let bandages = SupplyKind::Bandage;
    let found = Loot::Supply {
        kind: bandages,
        amount: 2,
    };
    for loot in [knife, found] {
        let had = state.player.inventory.supply(bandages);
        state.spawn_pickup(loot, START);
        assert!(run(&mut state, take, 1).contains(&GameEvent::LootPickedUp(loot)));
        wait(&mut state, 1);
        let gained = if loot == found { 2 } else { 0 };
        assert_eq!(state.player.inventory.supply(bandages), had + gained);
    }
    assert_eq!(state.player.held, Some(ToolKind::Knife));
    let tools = &state.player.inventory.tools;
    assert_eq!(tools.get(&ToolKind::Knife), Some(&ToolTier::Stone));
}

#[test]
fn acid_rain_burns_without_a_tent_and_passes() {
    for sheltered in [false, true] {
        let mut state = rich_game();
        state.weather = Weather::Clear { ticks_left: 1 };
        if sheltered {
            put(
                &mut state,
                BuildingKind::Tent,
                GridCell { x: 0, z: 0 },
                Condition::Ready,
            );
        }
        assert_eq!(wait(&mut state, 1), [GameEvent::StormStarted]);
        let events = wait(&mut state, STORM_TICKS);
        assert!(events.contains(&GameEvent::StormEnded));
        let lost = PLAYER_MAX_HP - state.player.hp;
        assert_eq!(lost > 10.0, !sheltered, "{lost}");
        assert!(lost < 50.0);
        assert!(!state.is_raining());
    }
}

#[test]
fn warmth_at_night_comes_from_fire_torch_or_coat() {
    let mut state = rich_game();
    assert!(!state.is_cold());
    state.start_at(DayPhase::Night, 0);
    wait(&mut state, 1);
    assert!(state.is_cold());
    state.player.stamina = 0.0;
    let mut warm = state.clone();
    warm.player.inventory.gear.insert(Gear::WarmCoat);
    assert!(!warm.is_cold());
    wait(&mut state, TICK_HZ);
    wait(&mut warm, TICK_HZ);
    assert!(warm.player.stamina > 1.5 * state.player.stamina);

    let torch = (ToolKind::Torch, ToolTier::Wood);
    state.player.inventory.tools.extend([torch]);
    order(&mut state, PlayerCommand::Light(ToolKind::Torch));
    assert!(!state.is_cold());
    let left = ToolKind::Torch.max_uses(ToolTier::Wood) - 3;
    state.player.inventory.wear.insert(ToolKind::Torch, left);
    let events = wait(&mut state, 3);
    assert!(events.contains(&GameEvent::ToolBroke(ToolKind::Torch)));
    assert!(state.is_cold() && !state.player.inventory.tools.contains_key(&ToolKind::Torch));

    put_station(&mut state, Station::Campfire, AHEAD);
    assert!(!state.is_cold());
    state.player.hp = 50.0;
    wait(&mut state, TICK_HZ);
    assert!(state.player.hp > 50.0);
}

#[test]
fn supplies_heal_once_each_and_are_not_wasted() {
    let mut state = rich_game();
    let bandage = PlayerCommand::Use(SupplyKind::Bandage);
    state
        .player
        .inventory
        .supplies
        .insert(SupplyKind::Bandage, 1);
    assert_eq!(order(&mut state, bandage), rejected(Rejection::NotUsable));
    state.player.hp = 10.0;
    assert_eq!(
        order(&mut state, bandage),
        [GameEvent::SupplyUsed(SupplyKind::Bandage)]
    );
    assert!(state.player.hp >= 50.0);
    assert_eq!(order(&mut state, bandage), rejected(Rejection::NotUsable));
}

#[test]
fn the_ship_is_mended_then_gets_its_slipway_then_its_parts() {
    let mut state = rich_game();
    state.player.position = state.shipyard.position;
    state.player.inventory.ship_parts.insert(ShipPart::Rudder);
    let interact = PlayerInput {
        interact: true,
        ..Default::default()
    };
    let blows = ((SHIP_MAX_HP - SHIP_FOUND_HP) / SHIP_REPAIR).ceil() as u32;
    let events = run(&mut state, interact, blows + 2);
    let mut expected = vec![GameEvent::ShipRepaired; blows as usize];
    expected.push(GameEvent::SlipwayBuilt);
    expected.push(GameEvent::ShipPartInstalled(ShipPart::Rudder));
    assert_eq!(events, expected);
}

#[test]
fn plating_and_windlass_help_at_the_end() {
    let mut state = rich_game();
    state.shipyard.slipway = true;
    state.shipyard.hp = SHIP_MAX_HP;
    state.shipyard.installed.extend(ShipPart::ALL);
    state.shipyard.upgrades.insert(ShipUpgrade::Windlass);
    state.player.position = state.shipyard.position;
    let interact = PlayerInput {
        interact: true,
        ..Default::default()
    };
    run(&mut state, interact, 1);
    let RunState::Departing { ticks_left } = state.run else {
        panic!("{:?}", state.run)
    };
    assert!(ticks_left <= WINDLASS_DEPARTURE_TICKS);
}

#[test]
fn a_windlass_made_during_the_countdown_shortens_it_and_calls_no_horde() {
    let mut state = rich_game();
    state.shipyard.slipway = true;
    state.shipyard.hp = SHIP_MAX_HP;
    state.shipyard.installed.extend(ShipPart::ALL);
    state.player.position = state.shipyard.position;
    state.run = RunState::Departing {
        ticks_left: DEPARTURE_TICKS - 10,
    };
    let command = Some(PlayerCommand::Craft(Recipe::Upgrade(ShipUpgrade::Windlass)));
    let craft = PlayerInput {
        command,
        ..Default::default()
    };
    run(&mut state, craft, 1);
    assert!(state.shipyard.upgrades.contains(&ShipUpgrade::Windlass));
    run(&mut state, PlayerInput::default(), 64);
    let RunState::Departing { ticks_left } = state.run else {
        panic!("{:?}", state.run)
    };
    assert!(ticks_left < WINDLASS_DEPARTURE_TICKS);
    assert!(state.enemies.len() <= 1, "{}", state.enemies.len());
}

#[test]
fn the_forest_is_the_same_for_a_seed_and_leaves_room() {
    let grown = || {
        let mut state = rich_game();
        state.grow_nodes(&Shore);
        state
    };
    let state = grown();
    assert_eq!(state.nodes, grown().nodes);
    assert!(state.nodes.len() > 500, "{}", state.nodes.len());
    for kind in [NodeKind::Palm, NodeKind::Rock, NodeKind::Wreck] {
        assert!(state.nodes.iter().any(|n| n.kind == kind), "{kind:?}");
    }
}

/// Hills with gentle slopes.
struct Hills;

impl Ground for Hills {
    fn height_at(&self, x: f32, z: f32) -> f32 {
        14.0 + 6.0 * (x * 0.05).sin() * (z * 0.05).cos()
    }
}

#[test]
fn ore_added_to_an_old_game_keeps_the_entrances_free() {
    // Where ore would grow if nothing were in its way.
    let mut state = rich_game();
    state.grow_nodes(&Hills);
    let ore: Vec<Vec3> = (state.nodes.iter())
        .filter(|n| n.kind == NodeKind::IronVein)
        .map(|n| n.position)
        .collect();
    let homes = std::cell::RefCell::new(ore.iter().copied());
    let ship = state.shipyard.position;
    let mut old = GameState::new(7, START, ship, |_| homes.borrow_mut().next().unwrap());
    old.open_lairs();
    assert_eq!(old.lairs.len(), 3);
    old.grow_nodes(&Hills);
    assert!(old.nodes.iter().any(|n| n.kind == NodeKind::IronVein));
    for lair in &old.lairs {
        for node in &old.nodes {
            let ore = matches!(node.kind, NodeKind::IronVein | NodeKind::CoalSeam);
            let away = node.position.xz().distance(lair.entrance.xz());
            assert!(!ore || away >= 10.0, "{away}");
        }
    }
}

#[test]
fn hills_have_ore_and_old_games_get_it_too() {
    let grown = || {
        let mut state = rich_game();
        state.grow_nodes(&Hills);
        state
    };
    let state = grown();
    for kind in [NodeKind::IronVein, NodeKind::CoalSeam] {
        let count = state.nodes.iter().filter(|n| n.kind == kind).count();
        // Enough for the first iron; the rest is in the caves.
        assert!((5..20).contains(&count), "{kind:?}: {count}");
    }
    // Ore comes last, and a game from before there was any gets the same.
    let mut old = grown();
    let forest = (old.nodes.iter()).take_while(|n| n.kind != NodeKind::IronVein);
    let forest = forest.count();
    assert!(
        old.nodes.len() - forest > 20,
        "{}",
        old.nodes.len() - forest
    );
    old.nodes.truncate(forest);
    old.grow_nodes(&Hills);
    assert_eq!(old.nodes, state.nodes);
    for node in &state.nodes {
        let at = node.position.xz();
        assert!(at.distance(state.shipyard.position.xz()) >= 10.0);
        assert!(at.distance(START.xz()) >= 10.0);
    }
}

#[test]
fn bare_hands_get_hurt_on_wood_and_cannot_break_stone() {
    let chop = PlayerInput {
        attack: true,
        ..Default::default()
    };
    let strike = |kind: NodeKind| {
        let mut state = rich_game();
        state.nodes.push(Node {
            kind,
            position: START + Vec3::NEG_Z * 1.8,
            hp: kind.max_hp(),
            back_on_day: 0,
        });
        let mut hurt = 0;
        for _ in 0..200 {
            state.nodes[0].hp = state.nodes[0].hp.max(kind.max_hp() / 2.0);
            state.player.hp = PLAYER_MAX_HP;
            state.player.stamina = PLAYER_MAX_STAMINA;
            let events = run(&mut state, chop, ATTACK_TICKS);
            let injury = |e: &&GameEvent| {
                matches!(e, GameEvent::Damaged { target: Target::Player, amount }
                    if *amount == BARE_HANDS_INJURY)
            };
            hurt += events.iter().filter(injury).count();
            if !kind.yields_to_hands() {
                let refused = GameEvent::CommandRejected(Rejection::NeedsPickaxe);
                assert!(events.contains(&refused), "{kind:?}: {events:?}");
            }
        }
        (state.nodes[0].hp < kind.max_hp(), hurt)
    };
    for kind in [NodeKind::Palm, NodeKind::Tree] {
        let (damaged, hurt) = strike(kind);
        assert!(damaged && (8..40).contains(&hurt), "{kind:?}: {hurt}");
    }
    for kind in [NodeKind::Rock, NodeKind::IronVein, NodeKind::CoalSeam] {
        assert_eq!(strike(kind), (false, 0), "{kind:?}");
    }
}

#[test]
fn small_plants_give_fiber_once_and_grow_back() {
    let mut state = rich_game();
    state.player.inventory.resources.clear();
    let patch = Patch::containing(START.xz() + Vec2::X * 1.5);
    let gather = PlayerCommand::Gather(patch, HerbKind::Bush);
    let events = order(&mut state, gather);
    assert!(events.contains(&GameEvent::Gathered(HerbKind::Bush)));
    let fiber = HerbKind::Bush.fiber();
    assert_eq!(state.player.inventory.count(ResourceKind::Fiber), fiber);
    let refused = |reason| [GameEvent::CommandRejected(reason)];
    assert_eq!(order(&mut state, gather), refused(Rejection::NothingToDo));
    let far = Patch {
        x: patch.x + 5,
        ..patch
    };
    let far = PlayerCommand::Gather(far, HerbKind::Grass);
    assert_eq!(order(&mut state, far), refused(Rejection::OutOfReach));
    assert_eq!(state.player.inventory.count(ResourceKind::Fiber), fiber);

    for (day, bare) in [(HERB_DAYS, true), (HERB_DAYS + 1, false)] {
        state.start_at(DayPhase::Night, NIGHT_TICKS - 1);
        state.day_night.day = day - 1;
        wait(&mut state, 1);
        assert_eq!(state.is_picked(patch), bare, "day {day}");
    }
}
