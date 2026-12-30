use std::collections::BTreeSet;

use glam::{Vec2, Vec3};
use rand_chacha::rand_core::Rng;
use sim::{
    Spot, Stance,
    save::{self, SaveError},
    *,
};

fn new_game() -> GameState {
    GameState::new(7, Vec3::new(1.0, 2.0, 3.0), Vec3::ZERO, |_| {
        Vec3::Z * 10_000.0
    })
}

#[test]
fn new_run_starts_on_day_one_with_an_empty_ship() {
    let state = new_game();
    assert_eq!(state.day_night.day, 1);
    assert_eq!(state.day_night.phase, DayPhase::Day);
    assert_eq!(state.shipyard.progress(), (0, 3));
    assert!(!state.shipyard.is_complete());
}

#[test]
fn ship_completes_only_with_all_three_parts() {
    let mut ship = Shipyard::new(Vec3::ZERO);
    for (i, part) in ShipPart::ALL.into_iter().enumerate() {
        assert!(!ship.is_complete());
        ship.installed.insert(part);
        ship.installed.insert(part);
        assert_eq!(ship.progress(), (i + 1, 3));
    }
    assert!(ship.is_complete());
}

#[test]
fn zone_bosses_drop_every_ship_part_exactly_once() {
    let drops: Vec<_> = Zone::ALL
        .into_iter()
        .filter_map(Zone::boss)
        .map(BossKind::drops)
        .collect();
    assert_eq!(drops.len(), ShipPart::ALL.len());
    assert_eq!(
        drops.into_iter().collect::<BTreeSet<_>>(),
        BTreeSet::from(ShipPart::ALL)
    );
}

#[test]
fn save_round_trip_preserves_everything_including_future_randomness() {
    let mut state = new_game();
    state.rng.next_u32();
    state.tick = 12_345;
    state.run = RunState::Departing { ticks_left: 99 };
    state.player.position = Vec3::new(0.1, -1.0 / 3.0, 1e-7);
    state.player.action = PlayerAction::Dodge {
        ticks_left: 5,
        direction: Vec2::X,
    };
    let inventory = &mut state.player.inventory;
    inventory.resources.insert(ResourceKind::Wood, 12);
    inventory.tools.insert(ToolKind::Axe, ToolTier::Stone);
    inventory.ship_parts.insert(ShipPart::Sail);
    state.shipyard.installed.insert(ShipPart::Rudder);
    state.bosses[1].state = BossState::Telegraph {
        attack: BossAttack::Slam,
        ticks_left: 30,
    };
    let id = state.allocate_id();
    state.buildings.push(Building {
        id,
        kind: BuildingKind::Fence,
        spot: Spot::of_cell(GridCell { x: -3, z: 4 }, 1),
        hp: 42.5,
        condition: Condition::Ready,
    });
    let id = state.allocate_id();
    state.enemies.push(Enemy {
        id,
        kind: EnemyKind::Brute,
        position: Vec3::ONE,
        hp: 1.0,
        target: EnemyTarget::Building(EntityId(0)),
        attack_cooldown_ticks: 3,
        venom_ticks: 0,
        held_ticks: 0,
        stance: Stance::Lurk { ticks_left: 9 },
        facing: Vec2::NEG_Y,
        velocity: Vec3::ZERO,
        wary_ticks: 0,
    });
    let id = state.allocate_id();
    state.pickups.push(Pickup {
        id,
        loot: Loot::ShipPart(ShipPart::Engine),
        position: Vec3::X,
    });

    let mut loaded = save::from_json(&save::to_json(&state, 1).unwrap(), 1).unwrap();
    assert_eq!(loaded, state);
    assert_eq!(loaded.rng.next_u64(), state.rng.next_u64());
    assert_eq!(loaded.allocate_id(), state.allocate_id());
}

#[test]
fn other_save_versions_are_rejected_before_reading_the_state() {
    let json = save::to_json(&new_game(), 2).unwrap();
    assert!(save::from_json(&json, 2).is_ok());
    assert!(matches!(
        save::from_json(&json, 3),
        Err(save::SaveError::OtherTerrain(2))
    ));
    // From before the terrain was recorded.
    let old = json.replacen("\"terrain\":2,", "", 1);
    assert_ne!(old, json);
    assert!(save::from_json(&old, 1).is_ok());
    assert!(matches!(
        save::from_json(&old, 2),
        Err(save::SaveError::OtherTerrain(1))
    ));

    let result = save::from_json(r#"{"version": 999, "state": "unknown layout"}"#, 1);
    assert!(matches!(result, Err(SaveError::UnsupportedVersion(999))));
}

#[test]
fn tide_stays_in_range_and_repeats() {
    let mut state = new_game();
    let period = u64::from(sim::config::TIDE_PERIOD_TICKS);
    let quarter = period / 4;
    state.tick = quarter;
    let high = state.tide_level();
    state.tick = quarter * 3;
    let low = state.tide_level();
    assert!((high - sim::config::TIDE_AMPLITUDE).abs() < 1e-3);
    assert!((low + sim::config::TIDE_AMPLITUDE).abs() < 1e-3);
    state.tick = quarter + period * 1_000_000;
    assert_eq!(state.tide_level(), high);
}
