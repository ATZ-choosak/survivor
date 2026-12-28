//! Versioned JSON saves. File access belongs to the caller.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::model::GameState;

/// Bump whenever a change to [`GameState`] makes older saves unreadable.
pub const SAVE_VERSION: u32 = 1;

#[derive(Debug)]
pub enum SaveError {
    UnsupportedVersion(u32),
    Json(serde_json::Error),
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
    Ok(serde_json::from_str::<SaveFile>(json)?.state)
}
