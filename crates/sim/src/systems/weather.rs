//! Acid rain, the cold of the night, and what rest does.

use super::{combat, random};
use crate::{
    config,
    model::{BuildingKind, DayPhase, GameEvent, GameState, Gear, Weather},
};

pub fn step(state: &mut GameState, events: &mut Vec<GameEvent>) {
    state.weather = match state.weather {
        Weather::Clear { ticks_left } if ticks_left > 1 => Weather::Clear {
            ticks_left: ticks_left - 1,
        },
        Weather::Clear { .. } => {
            events.push(GameEvent::StormStarted);
            Weather::AcidRain {
                ticks_left: config::STORM_TICKS,
            }
        }
        Weather::AcidRain { ticks_left } if ticks_left > 1 => {
            let second = state.tick.is_multiple_of(config::TICK_HZ.into());
            if second && !state.is_sheltered() {
                combat::wound(&mut state.player, config::ACID_DAMAGE, events);
            }
            Weather::AcidRain {
                ticks_left: ticks_left - 1,
            }
        }
        Weather::AcidRain { .. } => {
            events.push(GameEvent::StormEnded);
            let range = config::CLEAR_MAX_TICKS - config::CLEAR_MIN_TICKS;
            Weather::Clear {
                ticks_left: config::CLEAR_MIN_TICKS
                    + (random(&mut state.rng) * range as f32) as u32,
            }
        }
    };
    let healed = state.healing_per_second() * config::TICK_SECONDS;
    state.player.hp = (state.player.hp + healed).min(config::PLAYER_MAX_HP);
}

impl GameState {
    pub fn is_sheltered(&self) -> bool {
        self.below().is_some() || self.is_near(BuildingKind::Tent, config::SHELTER_RANGE)
    }

    pub fn is_raining(&self) -> bool {
        matches!(self.weather, Weather::AcidRain { .. })
    }

    /// Whether the player freezes, which slows the recovery of stamina.
    pub fn is_cold(&self) -> bool {
        match self.day_night.phase {
            DayPhase::Day => false,
            DayPhase::Night => {
                let warm = self.player.inventory.gear.contains(&Gear::WarmCoat)
                    || self.player.light.is_some();
                !warm && !self.is_by_fire()
            }
        }
    }

    /// Factor on the recovery of stamina.
    pub(super) fn recovery(&self) -> f32 {
        let cold = if self.is_cold() {
            config::COLD_FACTOR
        } else {
            1.0
        };
        let cold = cold * self.player.vitals.vigour();
        if self.player.inventory.gear.contains(&Gear::WaterBag) {
            cold * config::WATER_BAG_FACTOR
        } else {
            cold
        }
    }

    fn healing_per_second(&self) -> f32 {
        if self.is_raining() && !self.is_sheltered() {
            return 0.0;
        }
        if !self.player.vitals.is_healthy() {
            return 0.0;
        }
        let rested = match self.day_night.phase {
            DayPhase::Day => true,
            DayPhase::Night => self.is_by_fire(),
        };
        let base = if rested { config::HEAL_PER_SECOND } else { 0.0 };
        if self.is_near(BuildingKind::Hammock, config::SHELTER_RANGE) {
            base + config::HAMMOCK_HEAL_PER_SECOND
        } else {
            base
        }
    }
}
