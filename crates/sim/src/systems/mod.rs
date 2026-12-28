//! The rules, run in a fixed order once per tick by [`GameState::step`].

mod day_night;
mod loot;
mod player;

use crate::model::{GameEvent, GameState, PlayerInput, RunState};

/// What the simulation needs to know about the terrain.
pub trait Ground {
    /// Ground height at world `x`, `z`. Must be finite and continuous.
    fn height_at(&self, x: f32, z: f32) -> f32;
}

impl GameState {
    /// Advances the game by one tick and appends what happened to `events`.
    ///
    /// Does nothing once the run has ended.
    pub fn step(&mut self, input: &PlayerInput, ground: &impl Ground, events: &mut Vec<GameEvent>) {
        match self.run {
            RunState::Escaped | RunState::Dead => return,
            RunState::Surviving | RunState::Departing { .. } => {}
        }
        self.tick += 1;
        day_night::step(&mut self.day_night, events);
        let sea_level = self.tide_level();
        player::step(&mut self.player, input, ground, sea_level);
        if input.interact {
            loot::interact(self, events);
        }
    }
}
