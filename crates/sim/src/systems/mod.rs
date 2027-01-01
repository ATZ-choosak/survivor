//! The rules, run in a fixed order once per tick by [`GameState::step`].

mod boss;
mod building_defense;
mod cave_env;
mod combat;
mod crafting;
mod day_night;
mod departure;
mod enemies;
mod explore;
mod forage;
mod guide;
mod harvest;
mod loot;
mod markers;
mod movement;
mod player;
mod puzzles;
mod stalker;
mod structures;
mod survival;
mod tactics;
mod tribe;
mod wave;
mod weather;
mod wildlife;

use glam::{Vec2, Vec3Swizzles};
use rand_chacha::{ChaCha8Rng, rand_core::Rng};

use crate::{
    config,
    model::{GameEvent, GameState, PlayerCommand, PlayerInput, Rejection, RunState},
};
pub use building_defense::Operation;
pub use cave_env::{
    CAVERNS, Depths, Doors, Handle, Mark, Plan, TILE, TILES, Tile, lair_at, plan, plan_at, plans,
};
pub use crafting::mend_cost;
pub use departure::ShipWork;
pub use guide::Goal;
use movement::Surroundings;
pub use movement::keel;

/// What the simulation needs to know about the terrain.
pub trait Ground {
    /// Ground height at world `x`, `z`. Must be finite and continuous.
    fn height_at(&self, x: f32, z: f32) -> f32;

    /// Height of the surface of a river here, if there is one. The sea is not part of this.
    fn river_at(&self, _x: f32, _z: f32) -> Option<f32> {
        None
    }

    /// Speed and `(x, z)` direction of the water of a river here, in metres per second.
    fn flow_at(&self, _x: f32, _z: f32) -> Vec2 {
        Vec2::ZERO
    }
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
        // The walls and doors of the lairs are ground like any other.
        let ground = &Depths::new(ground, &self.lairs);
        self.tick += 1;
        self.sound = None;
        self.player.silent = input.hold_breath && self.player.breath_ticks > 0;
        day_night::step(&mut self.day_night, events);
        forage::step(self, ground);
        wave::step(self, ground, events);
        let around = Surroundings {
            ground,
            buildings: &self.buildings,
            ship: self.shipyard.position.xz(),
            nodes: &self.nodes,
            grid: &self.grid,
            landmarks: &self.landmarks,
            deepest: config::SWIM_LIMIT,
        };
        let recovery = self.recovery();
        // The water in the lairs is no place to swim.
        let at = self.player.position;
        let water = (self.below().is_none()).then(|| player::Water {
            surface: self.water_at(at, ground),
            flow: ground.flow_at(at.x, at.z),
        });
        let before = self.player.depth;
        let fall = -self.player.velocity.y;
        player::step(&mut self.player, input, recovery, &around, water);
        self.player.depth = self.depth_at(self.player.position, ground);
        // Not when the tide comes to somebody who stands there.
        let moves = fall > 0.5 || self.player.velocity.xz().length() > 1.0;
        if moves && before < config::SPLASH_DEPTH && self.player.depth >= config::SPLASH_DEPTH {
            events.push(GameEvent::Splashed {
                speed: fall.max(0.0),
            });
        }
        survival::footsteps(self, input);
        survival::step(self, input, ground, events);
        cave_env::burn_flares(self, ground);
        weather::step(self, events);
        crafting::burn(self, events);
        combat::drown(self, events);
        combat::swing(self, ground, events);
        if input.interact {
            loot::interact(self, events);
        }
        if let Some(command) = input.command
            && let Err(reason) = self.carry_out(command, ground, events)
        {
            events.push(GameEvent::CommandRejected(reason));
        }
        puzzles::step(self, ground, events);
        enemies::step(self, ground, events);
        tactics::fly(self, ground, events);
        boss::step(self, ground, events);
        building_defense::step(self, events);
        wildlife::step(self, ground, events);
        combat::suffer(self, events);
        if combat::remove_destroyed(self, events) {
            structures::settle(self, ground, events);
        }
        wildlife::remove_dead(self, events);
        departure::step(self, events);
    }

    fn carry_out(
        &mut self,
        command: PlayerCommand,
        ground: &impl Ground,
        events: &mut Vec<GameEvent>,
    ) -> Result<(), Rejection> {
        match command {
            PlayerCommand::Craft(recipe) => crafting::craft(self, recipe, events),
            PlayerCommand::Mend(tool) => crafting::mend(self, tool, events),
            PlayerCommand::Hold(tool) => crafting::hold(self, tool),
            PlayerCommand::Light(tool) => crafting::light(self, tool),
            PlayerCommand::Throw => cave_env::throw_flare(self, events),
            PlayerCommand::PlantMarker => markers::plant(self, ground, events),
            PlayerCommand::TakeMarker(number) => markers::take(self, number, events),
            PlayerCommand::Gather(patch, kind) => harvest::gather(self, patch, kind, events),
            PlayerCommand::Use(kind) => survival::use_supply(self, kind, events),
            PlayerCommand::Tend(id) => building_defense::tend(self, id, events),
            PlayerCommand::Build { kind, spot } => {
                structures::build(self, kind, spot, ground, events)
            }
            PlayerCommand::Plan { kind, spot } => {
                structures::plan(self, kind, spot, ground, events)
            }
            PlayerCommand::Supply(id) => structures::supply(self, id, ground, events),
            PlayerCommand::Dismantle(id) => structures::dismantle(self, id, ground, events),
            PlayerCommand::Repair(id) => building_defense::repair(self, id, events),
        }
    }
}
