//! Versioned JSON saves. File access belongs to the caller.

use std::{collections::BTreeSet, f32::consts::TAU, fmt};

use serde::{Deserialize, Serialize};

use glam::{Vec2, Vec3};

use crate::{
    config,
    model::{
        Animal, Blueprint, Boss, BossState, BuildingKind, Condition, Enemy, GameState, Lair, Mood,
        PlayerAction, Puzzle, RunState, Shower, Spot, Stance, Weather, Zone,
    },
    systems::CAVERNS,
};

/// Bump whenever a change to [`GameState`] makes older saves unreadable.
pub const SAVE_VERSION: u32 = 4;

#[derive(Debug)]
pub enum SaveError {
    UnsupportedVersion(u32),
    /// Made for an island whose shape is now different.
    OtherTerrain(u32),
    Json(serde_json::Error),
    /// Readable, but holding values the rules can never produce.
    Invalid(&'static str),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedVersion(v) => {
                write!(
                    f,
                    "save version {v} is not supported (expected {SAVE_VERSION})"
                )
            }
            Self::OtherTerrain(v) => write!(f, "the island has changed since terrain version {v}"),
            Self::Json(e) => write!(f, "invalid save data: {e}"),
            Self::Invalid(what) => write!(f, "save data has an impossible {what}"),
        }
    }
}

impl std::error::Error for SaveError {}

impl From<serde_json::Error> for SaveError {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e)
    }
}

/// `terrain` is the version of the rules that shape the island. A save holds only its seed, so
/// it fits no other version.
pub fn to_json(state: &GameState, terrain: u32) -> Result<String, SaveError> {
    #[derive(Serialize)]
    struct SaveFile<'a> {
        version: u32,
        terrain: u32,
        state: &'a GameState,
    }
    Ok(serde_json::to_string(&SaveFile {
        version: SAVE_VERSION,
        terrain,
        state,
    })?)
}

/// Refuses a save made with another version of the terrain; see [`to_json`].
pub fn from_json(json: &str, terrain: u32) -> Result<GameState, SaveError> {
    #[derive(Deserialize)]
    struct Header {
        version: u32,
        /// Missing in saves from before it was recorded, which all have the first terrain.
        #[serde(default = "first_terrain")]
        terrain: u32,
    }
    #[derive(Deserialize)]
    struct SaveFile {
        state: GameState,
    }
    // Read the version alone first: an old save may not match today's `GameState`.
    let Header {
        version,
        terrain: made_for,
    } = serde_json::from_str(json)?;
    if version != SAVE_VERSION {
        return Err(SaveError::UnsupportedVersion(version));
    }
    if made_for != terrain {
        return Err(SaveError::OtherTerrain(made_for));
    }
    let SaveFile { state } = serde_json::from_str(json)?;
    validate(&state)?;
    Ok(state)
}

fn first_terrain() -> u32 {
    1
}

fn boss_fits(boss: &Boss) -> bool {
    let state_fits = match boss.state {
        BossState::Patrol { waypoint } => waypoint.distance(boss.home) <= 1_000.0 && boss.hp > 0.0,
        BossState::Chase => boss.hp > 0.0,
        BossState::Stalk { ticks_left } => ticks_left <= config::STALK_TICKS && boss.hp > 0.0,
        BossState::Search { at, ticks_left } => {
            at.abs().max_element() <= 100_000.0
                && ticks_left <= config::SEARCH_TICKS
                && boss.hp > 0.0
        }
        BossState::Flee { ticks_left } => ticks_left <= config::FLEE_TICKS && boss.hp > 0.0,
        BossState::Telegraph { attack, ticks_left } => {
            ticks_left <= attack.spec().telegraph_ticks && boss.hp > 0.0
        }
        BossState::Attack { attack, ticks_left } => {
            ticks_left <= attack.spec().attack_ticks && boss.hp > 0.0
        }
        BossState::Stagger { ticks_left } => {
            ticks_left <= config::BOSS_CRASH_TICKS && boss.hp > 0.0
        }
        BossState::Defeated => boss.hp == 0.0,
    };
    state_fits
        && (0.0..=boss.kind.spec().max_hp).contains(&boss.hp)
        && (boss.facing.length() - 1.0).abs() < 1e-3
}

fn stance_fits(enemy: &Enemy) -> bool {
    const LONG: u32 = config::seconds(60);
    let left = match enemy.stance {
        Stance::Rush | Stance::Climb { .. } => 0,
        Stance::Windup { strike, ticks_left } => {
            return ticks_left <= strike.spec().windup_ticks;
        }
        Stance::Strike {
            strike, ticks_left, ..
        } => return ticks_left <= strike.spec().ticks,
        Stance::Lurk { ticks_left }
        | Stance::Flank { ticks_left, .. }
        | Stance::Perch { ticks_left, .. }
        | Stance::Circle { ticks_left, .. }
        | Stance::Recover { ticks_left }
        | Stance::Sidestep { ticks_left, .. }
        | Stance::Guard { ticks_left }
        | Stance::Retreat { ticks_left } => ticks_left,
    };
    left <= LONG && enemy.wary_ticks <= config::WARY_TICKS
}

fn lair_fits(lair: &Lair) -> bool {
    match lair.puzzle {
        Puzzle::Dials { set } => set.iter().all(|n| (1..=config::DIAL_MAX).contains(n)),
        Puzzle::Valves { turned } => turned < 3,
        Puzzle::Hoisting { ticks_left } => ticks_left <= config::HOIST_TICKS,
        Puzzle::Draining { ticks_left } => ticks_left <= config::DRAIN_TICKS,
        Puzzle::Collapsing { ticks_left } => ticks_left <= config::COLLAPSE_TICKS,
        Puzzle::Hoist | Puzzle::Switches { .. } | Puzzle::Unsealed | Puzzle::Solved => true,
    }
}

/// Rejects corrupt values that would later overflow a counter or escape the world.
fn validate(state: &GameState) -> Result<(), SaveError> {
    const MAX_COUNT: u32 = u32::MAX / 2;
    const MAX_COORDINATE: f32 = 100_000.0;
    let in_world = |p: Vec3| p.abs().max_element() <= MAX_COORDINATE;
    let player = &state.player;
    let day_night = &state.day_night;
    let ids = || {
        (state.buildings.iter().map(|b| b.id))
            .chain(state.blueprints.iter().map(|b| b.id))
            .chain(state.pickups.iter().map(|p| p.id))
            .chain(state.enemies.iter().map(|e| e.id))
            .chain(state.animals.iter().map(|a| a.id))
    };
    let unique_ids: BTreeSet<_> = ids().collect();
    let spot_fits = |spot: &Spot| {
        spot.middle.abs().max_element() <= MAX_COORDINATE
            && spot.base.is_none_or(|base| base.abs() <= MAX_COORDINATE)
            && (0.0..TAU).contains(&spot.yaw)
    };
    let blueprint_fits = |blueprint: &Blueprint| {
        let cost = blueprint.kind.spec().cost;
        spot_fits(&blueprint.spot)
            && blueprint.delivered.len() == cost.len()
            && (cost.iter().zip(&blueprint.delivered)).all(|((_, most), have)| have <= most)
            && !blueprint.is_complete()
    };
    let action_fits = match player.action {
        PlayerAction::Free => true,
        PlayerAction::Attack { ticks_left } => ticks_left <= config::ATTACK_MAX_TICKS,
        PlayerAction::Dodge {
            ticks_left,
            direction,
        } => ticks_left <= config::DODGE_TICKS && direction.length() <= 1.001,
    };
    let run_fits = match state.run {
        RunState::Departing { ticks_left } => ticks_left <= config::DEPARTURE_TICKS,
        RunState::Surviving | RunState::Escaped | RunState::Dead => true,
    };
    let weather_fits = match state.weather {
        Weather::Clear { ticks_left } => {
            ticks_left <= config::FIRST_STORM_TICKS.max(config::CLEAR_MAX_TICKS)
        }
        Weather::AcidRain { ticks_left } => ticks_left <= config::STORM_TICKS,
    };
    let shower_fits = match state.shower {
        Shower::Dry { ticks_left } => {
            ticks_left <= config::DRY_TICKS.1.max(config::FIRST_SHOWER_TICKS)
        }
        Shower::Falling { ticks_left } => ticks_left <= config::SHOWER_TICKS.1,
    };
    let is_way = |way: Vec2| (way.length() - 1.0).abs() < 1e-3;
    let animal_fits = |a: &Animal| {
        let mood = match a.mood {
            Mood::Roam { to, ticks_left } => {
                to.abs().max_element() <= MAX_COORDINATE && ticks_left <= config::DAY_TICKS
            }
            Mood::Graze { ticks_left }
            | Mood::Flee { ticks_left }
            | Mood::Threaten { ticks_left }
            | Mood::Charge { ticks_left }
            | Mood::Strike { ticks_left } => ticks_left <= config::DAY_TICKS,
        };
        let at_home = (a.kind.manner() == crate::model::Manner::Warder) == a.home.is_some()
            && a.home.is_none_or(|home| {
                (home.landmark as usize) < state.landmarks.len() && home.slot < 32
            });
        mood && at_home && is_way(a.facing) && a.hp > 0.0 && a.hp <= a.kind.spec().max_hp
    };
    let inventory = &player.inventory;
    let vitals = &player.vitals;
    let vital = |value: f32| (0.0..=config::VITAL_MAX).contains(&value);
    let vitals_fit = [vitals.hunger, vitals.thirst, vitals.warmth, vitals.sanity]
        .into_iter()
        .all(vital)
        && (vitals.ailments.iter()).all(|(ailment, left)| *left <= ailment.ticks());
    // Each of these counts down to 0 and is then gone.
    let counting = |left: u32, most: u32| (1..=most).contains(&left);
    let below_fits = (state.lairs.is_empty() || state.lairs.len() == Zone::LAIRS.len())
        && (state.lairs.iter().zip(Zone::LAIRS)).all(|(l, zone)| l.zone == zone && lair_fits(l))
        && (state.flares.iter()).all(|f| counting(f.ticks_left, config::FLARE_TICKS))
        && (state.rocks.iter()).all(|r| counting(r.ticks_left, config::ROCKFALL_TICKS))
        && (state.phantom.iter()).all(|p| counting(p.ticks_left, config::PHANTOM_TICKS));
    let hp_fits = |hp: f32, max: f32| hp > 0.0 && hp <= max;
    let positions = [player.position, player.velocity, state.shipyard.position]
        .into_iter()
        .chain(state.pickups.iter().map(|p| p.position))
        .chain((state.enemies.iter()).flat_map(|e| [e.position, e.velocity]))
        .chain((state.spits.iter()).flat_map(|s| [s.position, s.velocity]))
        .chain(state.nodes.iter().map(|n| n.position))
        .chain(state.lairs.iter().map(|l| l.entrance))
        .chain(state.caverns.iter().copied())
        .chain(state.landmarks.iter().map(|l| l.position))
        .chain(state.animals.iter().map(|a| a.position))
        .chain(state.flares.iter().flat_map(|f| [f.position, f.velocity]))
        .chain(state.markers.iter().map(|m| m.position))
        .chain(state.rocks.iter().map(|r| r.at))
        .chain(state.phantom.iter().map(|p| p.position))
        .chain(state.bosses.iter().flat_map(|b| [b.position, b.home]));

    let checks = [
        (state.tick <= u64::MAX / 2, "tick"),
        ((1..=MAX_COUNT).contains(&day_night.day), "day"),
        (
            day_night.elapsed_ticks < day_night.phase.duration_ticks(),
            "time of day",
        ),
        (
            state.markers.len() <= config::MARKER_MAX
                && (state.markers.iter().enumerate()).all(|(i, marker)| {
                    let others = &state.markers[..i];
                    marker.number > 0 && others.iter().all(|m| m.number != marker.number)
                }),
            "marker",
        ),
        (state.next_id <= MAX_COUNT, "next id"),
        (ids().all(|id| id.0 < state.next_id), "id"),
        (unique_ids.len() == ids().count(), "duplicate id"),
        (
            state.buildings.iter().all(|b| spot_fits(&b.spot)),
            "building",
        ),
        (
            state.blueprints.len() <= config::BLUEPRINT_MAX
                && state.blueprints.iter().all(blueprint_fits),
            "blueprint",
        ),
        (
            (state.buildings.iter()).all(|b| hp_fits(b.hp, b.kind.spec().max_hp)),
            "building hp",
        ),
        (
            (state.enemies.iter()).all(|e| hp_fits(e.hp, e.kind.spec().max_hp)),
            "enemy hp",
        ),
        (
            (state.enemies.iter()).all(|e| e.attack_cooldown_ticks <= e.kind.attack_ticks()),
            "enemy cooldown",
        ),
        (
            (state.enemies.iter()).all(|e| {
                e.venom_ticks <= config::VENOM_TICKS && e.held_ticks <= config::STEEL_TRAP_TICKS
            }),
            "enemy ailment",
        ),
        (
            (state.enemies.iter()).all(|e| is_way(e.facing) && stance_fits(e))
                && (state.spits.iter()).all(|s| counting(s.ticks_left, config::SPIT_TICKS)),
            "enemy stance",
        ),
        (
            (state.buildings.iter()).all(|b| match b.condition {
                Condition::Active { ticks_left } => ticks_left <= b.kind.active_ticks(),
                Condition::Ready | Condition::Spent => true,
                Condition::Open => b.kind == BuildingKind::Door,
            }),
            "building condition",
        ),
        (
            (state.nodes.iter())
                .all(|n| (0.0..=n.kind.max_hp()).contains(&n.hp) && n.back_on_day <= MAX_COUNT),
            "node",
        ),
        (weather_fits && shower_fits, "weather"),
        (
            state.caverns.len() <= CAVERNS && state.landmarks.iter().all(|l| is_way(l.facing)),
            "place",
        ),
        (
            state.animals.len() <= config::ANIMALS + config::SEA_ANIMALS + config::FISH
                && state.animals.iter().all(animal_fits),
            "animal",
        ),
        (
            player.light.is_none_or(|tool| tool.is_light())
                && player.held.is_none_or(|tool| !tool.is_light()),
            "tool in hand",
        ),
        (
            (inventory
                .resources
                .values()
                .chain(inventory.supplies.values()))
            .all(|&amount| amount <= MAX_COUNT),
            "inventory",
        ),
        (state.bosses.iter().all(boss_fits), "boss"),
        (run_fits, "departure"),
        (vitals_fit, "vital sign"),
        (below_fits, "lair"),
        (
            (0.0..=config::SHIP_MAX_HP).contains(&state.shipyard.hp),
            "ship hp",
        ),
        (player.breath_ticks <= config::BREATH_TICKS, "breath"),
        (action_fits, "player action"),
        (positions.into_iter().all(in_world), "position"),
        ((0.0..=config::PLAYER_MAX_HP).contains(&player.hp), "hp"),
        (
            (0.0..=config::PLAYER_MAX_STAMINA).contains(&player.stamina),
            "stamina",
        ),
    ];
    match checks.into_iter().find(|(ok, _)| !ok) {
        Some((_, what)) => Err(SaveError::Invalid(what)),
        None => Ok(()),
    }
}
