//! Acid rain, the cold of the night, and what rest does.

use super::{combat, random};
use crate::{
    config,
    model::{BuildingKind, DayPhase, GameEvent, GameState, Gear, Shower, Weather},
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
    shower(state);
    let healed = state.healing_per_second() * config::TICK_SECONDS;
    state.player.hp = (state.player.hp + healed).min(config::PLAYER_MAX_HP);
}

/// Harmless rain, which waits while it rains acid. How long it lasts follows from the time alone.
fn shower(state: &mut GameState) {
    let length = |(least, most): (u32, u32)| {
        let own = u64::from(state.world_seed).wrapping_add(state.tick) ^ 0x5DEE_CE66;
        let own = (own.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) as u32;
        least + own % (most - least)
    };
    state.shower = match state.shower {
        Shower::Dry { ticks_left } if ticks_left > 1 => Shower::Dry {
            ticks_left: ticks_left - 1,
        },
        Shower::Falling { ticks_left } if ticks_left > 1 && !state.is_raining() => {
            Shower::Falling {
                ticks_left: ticks_left - 1,
            }
        }
        Shower::Dry { .. } if state.is_raining() => state.shower,
        Shower::Dry { .. } => Shower::Falling {
            ticks_left: length(config::SHOWER_TICKS),
        },
        Shower::Falling { .. } => Shower::Dry {
            ticks_left: length(config::DRY_TICKS),
        },
    };
}

impl GameState {
    /// Whether harmless rain falls, which is snow high up.
    pub fn is_showering(&self) -> bool {
        matches!(self.shower, Shower::Falling { .. })
    }

    /// Cold of the heights: 0 below the tree line, 1 for trees that no longer grow, and up to 2
    /// in the snow.
    pub fn frost(&self) -> f32 {
        if self.below().is_some() {
            return 0.0;
        }
        let up = self.player.position.y - config::TREE_LINE;
        if up <= 0.0 {
            return 0.0;
        }
        1.0 + (up / (config::SNOW_LINE - config::TREE_LINE)).min(1.0)
    }

    pub fn is_sheltered(&self) -> bool {
        self.below().is_some()
            || self.is_near(BuildingKind::Tent, config::SHELTER_RANGE)
            || self.is_roofed(self.player.position)
    }

    pub fn is_raining(&self) -> bool {
        matches!(self.weather, Weather::AcidRain { .. })
    }

    /// Whether the player freezes, which slows the recovery of stamina.
    pub fn is_cold(&self) -> bool {
        let cold = match self.day_night.phase {
            DayPhase::Day => self.frost() > 0.0,
            DayPhase::Night => true,
        };
        let warm =
            self.player.inventory.gear.contains(&Gear::WarmCoat) || self.player.light.is_some();
        cold && !warm && !self.is_by_fire()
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
        let rests = [BuildingKind::Hammock, BuildingKind::Bed]
            .into_iter()
            .any(|kind| self.is_near(kind, config::SHELTER_RANGE));
        if rests {
            base + config::HAMMOCK_HEAL_PER_SECOND
        } else {
            base
        }
    }
}
