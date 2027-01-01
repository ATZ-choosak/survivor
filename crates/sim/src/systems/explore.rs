//! Ore caves and old places: where they are, and what is found in them.

use glam::{Vec2, Vec3, Vec3Swizzles};

use super::{
    cave_env::{self, CAVERNS, Mark},
    tribe,
};
use crate::{
    config,
    model::{GameEvent, GameState, Landmark, LandmarkKind, Loot, Zone},
};

/// Every so many places there is a cave.
const CAVE_EVERY: usize = 4;

impl GameState {
    /// Puts ore caves and old places where there is room for them. Do this before the forest
    /// grows. On the sea floor there are sunken ships. Does nothing if it has been done; the trees of older games make room.
    pub fn settle(&mut self, places: &[Vec3]) {
        if !self.caverns.is_empty() || !self.landmarks.is_empty() {
            return;
        }
        for (index, &place) in places.iter().enumerate() {
            let sunken = place.y < -config::MAX_WADE_DEPTH;
            if !sunken && index % CAVE_EVERY == 1 && self.caverns.len() < CAVERNS {
                self.caverns.push(place);
                continue;
            }
            let nth = self.landmarks.len();
            let turn = (self.world_seed.wrapping_add(nth as u32)).wrapping_mul(0x9E37_79B9) >> 16;
            self.landmarks.push(Landmark {
                kind: if sunken {
                    LandmarkKind::SunkenShip
                } else {
                    LandmarkKind::ON_LAND[nth % LandmarkKind::ON_LAND.len()]
                },
                position: place,
                facing: Vec2::from_angle(turn as f32 * 0.001),
                searched: false,
                fallen: 0,
            });
        }
        let taken = |at: Vec2| {
            (self.caverns.iter())
                .chain(self.landmarks.iter().map(|landmark| &landmark.position))
                .any(|place| place.xz().distance(at) < config::PLACE_CLEARING)
        };
        for node in &mut self.nodes {
            if taken(node.position.xz()) {
                node.hp = 0.0;
                node.back_on_day = u32::MAX;
            }
        }
    }

    /// Where the ground is kept free for caves and old places.
    pub(super) fn is_settled(&self, at: Vec2) -> bool {
        (self.caverns.iter()).any(|place| place.xz().distance(at) < config::PLACE_CLEARING)
            || (self.landmarks.iter())
                .any(|place| place.position.xz().distance(at) < place.kind.clearing())
    }

    /// The ore cave that the player is in.
    pub fn cavern(&self) -> Option<usize> {
        cave_env::plan_at(self.player.position)?.cavern()
    }
}

pub fn enter(state: &mut GameState, index: usize, events: &mut Vec<GameEvent>) {
    if let Some(plan) = cave_env::cavern(index) {
        cave_env::travel(state, plan.mark(Mark::Entry));
        events.push(GameEvent::LairEntered(Zone::Caverns));
    }
}

pub fn leave(state: &mut GameState, index: usize, events: &mut Vec<GameEvent>) {
    if let Some(&mouth) = state.caverns.get(index) {
        cave_env::travel(state, mouth);
        events.push(GameEvent::LairLeft(Zone::Caverns));
    }
}

/// Takes everything out of the chest of an old place.
pub fn search(state: &mut GameState, index: usize, events: &mut Vec<GameEvent>) {
    if state.landmarks[index].kind == LandmarkKind::Beacon {
        return tribe::light_beacon(state, index, events);
    }
    let landmark = &mut state.landmarks[index];
    landmark.searched = true;
    let kind = landmark.kind;
    events.push(GameEvent::LandmarkSearched(kind));
    let (resources, supplies) = kind.treasure();
    for &(kind, amount) in resources {
        state.player.inventory.add(kind, amount);
        events.push(GameEvent::LootPickedUp(Loot::Resource { kind, amount }));
    }
    for &(kind, amount) in supplies {
        *state.player.inventory.supplies.entry(kind).or_default() += amount;
    }
}

/// Drinks from the river that the player stands in.
pub fn drink(state: &mut GameState, events: &mut Vec<GameEvent>) {
    let thirst = &mut state.player.vitals.thirst;
    *thirst = (*thirst + config::RIVER_DRINK).min(config::VITAL_MAX);
    events.push(GameEvent::Drank);
}
