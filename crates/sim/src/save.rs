//! Versioned JSON saves. File access belongs to the caller.

use std::fmt;

use serde::{Deserialize, Serialize};

use glam::Vec3;

use crate::{config, model::GameState};

/// Bump whenever a change to [`GameState`] makes older saves unreadable.
pub const SAVE_VERSION: u32 = 1;

#[derive(Debug)]
pub enum SaveError {
    UnsupportedVersion(u32),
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

pub fn to_json(state: &GameState) -> Result<String, SaveError> {
    #[derive(Serialize)]
    struct SaveFile<'a> {
        version: u32,
        state: &'a GameState,
    }
    Ok(serde_json::to_string(&SaveFile {
        version: SAVE_VERSION,
        state,
    })?)
}

pub fn from_json(json: &str) -> Result<GameState, SaveError> {
    #[derive(Deserialize)]
    struct Header {
        version: u32,
    }
    #[derive(Deserialize)]
    struct SaveFile {
        state: GameState,
    }
    // Read the version alone first: an old save may not match today's `GameState`.
    let Header { version } = serde_json::from_str(json)?;
    if version != SAVE_VERSION {
        return Err(SaveError::UnsupportedVersion(version));
    }
    let SaveFile { state } = serde_json::from_str(json)?;
    validate(&state)?;
    Ok(state)
}

/// Rejects corrupt values that would later overflow a counter or escape the world.
fn validate(state: &GameState) -> Result<(), SaveError> {
    const MAX_COUNT: u32 = u32::MAX / 2;
    const MAX_COORDINATE: f32 = 100_000.0;
    let in_world = |p: Vec3| p.abs().max_element() <= MAX_COORDINATE;
    let player = &state.player;
    let day_night = &state.day_night;
    let ids = (state.buildings.iter().map(|b| b.id))
        .chain(state.pickups.iter().map(|p| p.id))
        .chain(state.enemies.iter().map(|e| e.id));
    let positions = [player.position, player.velocity, state.shipyard.position]
        .into_iter()
        .chain(state.pickups.iter().map(|p| p.position))
        .chain(state.enemies.iter().map(|e| e.position))
        .chain(state.bosses.iter().map(|b| b.position));

    let checks = [
        (state.tick <= u64::MAX / 2, "tick"),
        ((1..=MAX_COUNT).contains(&day_night.day), "day"),
        (
            day_night.elapsed_ticks < day_night.phase.duration_ticks(),
            "time of day",
        ),
        (state.next_id <= MAX_COUNT, "next id"),
        (ids.into_iter().all(|id| id.0 < state.next_id), "id"),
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
