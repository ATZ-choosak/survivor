//! The rules, run in a fixed order once per tick by [`GameState::step`].

mod boss;
mod building;
mod combat;
mod crafting;
mod day_night;
mod departure;
mod enemies;
mod forage;
mod loot;
mod movement;
mod player;
mod wave;

use glam::Vec3Swizzles;
use rand_chacha::{ChaCha8Rng, rand_core::Rng};

use crate::model::{GameEvent, GameState, PlayerCommand, PlayerInput, Rejection, RunState};
use movement::Surroundings;

/// What the simulation needs to know about the terrain.
pub trait Ground {
    /// Ground height at world `x`, `z`. Must be finite and continuous.
    fn height_at(&self, x: f32, z: f32) -> f32;
}

/// Uniform from 0 to 1.
fn random(rng: &mut ChaCha8Rng) -> f32 {
    rng.next_u32() as f32 / u32::MAX as f32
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
        forage::step(self, ground);
        wave::step(self, ground, events);
        let around = Surroundings {
            ground,
            buildings: &self.buildings,
            ship: self.shipyard.position.xz(),
        };
        player::step(&mut self.player, input, &around);
        self.player.heal(self.day_night.phase);
        combat::drown(self, events);
        combat::swing(self, events);
        if input.interact {
            loot::interact(self, events);
        }
        if let Some(command) = input.command
            && let Err(reason) = self.carry_out(command, ground, events)
        {
            events.push(GameEvent::CommandRejected(reason));
        }
        enemies::step(self, ground, events);
        boss::step(self, ground, events);
        combat::spring_traps(self, events);
        combat::remove_destroyed(self, events);
        departure::step(self, events);
    }

    fn carry_out(
        &mut self,
        command: PlayerCommand,
        ground: &impl Ground,
        events: &mut Vec<GameEvent>,
    ) -> Result<(), Rejection> {
        match command {
            PlayerCommand::Craft { tool, tier } => {
                crafting::craft(&mut self.player.inventory, tool, tier, events)
            }
            PlayerCommand::Build {
                kind,
                cell,
                rotation,
            } => building::build(self, kind, cell, rotation, ground, events),
            PlayerCommand::Repair(id) => building::repair(self, id, events),
        }
    }
}
