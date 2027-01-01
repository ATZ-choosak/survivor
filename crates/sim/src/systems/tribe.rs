//! The masked people in their villages and the frozen ones around the beacon. They stay at home
//! by day and by night: whoever comes near is warned first, and whoever stays is driven out.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, Vec3Swizzles};

use super::{
    Ground, combat, tactics,
    wildlife::{stride, turn},
};
use crate::{
    config::{self, seconds},
    model::{Animal, AnimalKind, GameEvent, GameState, Home, Landmark, LandmarkKind, Mood},
};

impl GameState {
    /// Puts the beacon on the summit and people into their villages. Does nothing if it has been
    /// done; older games get them too, where nothing of the player is in the way.
    pub fn inhabit(&mut self, summit: Option<Vec3>, villages: &[Vec3]) {
        let done = |landmark: &Landmark| landmark.kind.territory() > 0.0;
        if self.landmarks.iter().any(done) {
            return;
        }
        let ship = self.shipyard.position.xz();
        let homes = (summit.iter().map(|&at| (LandmarkKind::Beacon, at)))
            .chain(villages.iter().map(|&at| (LandmarkKind::Village, at)));
        for (kind, position) in homes {
            let built = |at: Vec3| self.buildings.iter().any(|b| b.distance(at.xz()) < 30.0);
            if kind == LandmarkKind::Village && built(position) {
                continue;
            }
            self.landmarks.push(Landmark {
                kind,
                position,
                facing: (ship - position.xz()).normalize_or(Vec2::X),
                searched: false,
                fallen: 0,
            });
            for node in &mut self.nodes {
                if node.position.xz().distance(position.xz()) < kind.clearing() {
                    node.hp = 0.0;
                    node.back_on_day = u32::MAX;
                }
            }
        }
    }

    /// The fire on the summit, if this island has one.
    pub fn beacon(&self) -> Option<(usize, &Landmark)> {
        (self.landmarks.iter().enumerate()).find(|(_, l)| l.kind == LandmarkKind::Beacon)
    }

    /// Whether nothing shows the ship the way out through the fog.
    pub fn is_beacon_dark(&self) -> bool {
        self.beacon().is_some_and(|(_, beacon)| !beacon.searched)
    }

    /// Whether the fire on the summit warms the player.
    pub(super) fn is_by_beacon(&self) -> bool {
        let at = self.player.position;
        (self.beacon()).is_some_and(|(_, beacon)| {
            beacon.searched && beacon.position.distance(at) < config::FIRE_RANGE
        })
    }
}

fn is_calm(mood: Mood) -> bool {
    match mood {
        Mood::Graze { .. } | Mood::Roam { .. } | Mood::Flee { .. } => true,
        Mood::Threaten { .. } | Mood::Charge { .. } | Mood::Strike { .. } => false,
    }
}

/// Where this one stands when nothing is wrong.
fn post(landmark: &Landmark, slot: u32) -> Vec2 {
    let count = landmark.kind.folk().len().max(1);
    let angle = (slot as f32 + 0.5) / count as f32 * TAU;
    landmark.position.xz() + Vec2::from_angle(angle) * landmark.kind.ring()
}

/// Lets people come into sight, and raises the alarm among them.
pub fn step(state: &mut GameState, ground: &impl Ground) {
    if !state.tick.is_multiple_of(seconds(1).into()) {
        return;
    }
    let player = state.player.position;
    for index in 0..state.landmarks.len() {
        let landmark = state.landmarks[index];
        let folk = landmark.kind.folk();
        if folk.is_empty() || landmark.position.distance(player) > config::FOLK_NEAR {
            continue;
        }
        let lives_here =
            |animal: &Animal| (animal.home).is_some_and(|home| home.landmark as usize == index);
        for (slot, &kind) in folk.iter().enumerate() {
            let home = Home {
                landmark: index as u32,
                slot: slot as u32,
            };
            let gone = landmark.fallen & 1 << slot != 0
                || (kind == AnimalKind::Frozen && landmark.searched)
                || state.animals.iter().any(|a| a.home == Some(home));
            if gone {
                continue;
            }
            let at = post(&landmark, home.slot);
            let id = state.allocate_id();
            state.animals.push(Animal {
                id,
                kind,
                position: Vec3::new(at.x, ground.height_at(at.x, at.y), at.y),
                facing: (at - landmark.position.xz()).normalize_or(Vec2::X),
                hp: kind.spec().max_hp,
                mood: Mood::Graze {
                    ticks_left: seconds(3 + 2 * home.slot),
                },
                home: Some(home),
            });
        }
        let fights = |a: &Animal| matches!(a.mood, Mood::Charge { .. } | Mood::Strike { .. });
        if state.animals.iter().any(|a| lives_here(a) && fights(a)) {
            for animal in &mut state.animals {
                if lives_here(animal) && !fights(animal) {
                    animal.mood = Mood::Charge { ticks_left: 1 };
                }
            }
        }
    }
}

/// One tick in the life of somebody who guards a home.
pub fn dwell(
    state: &mut GameState,
    animal: &mut Animal,
    roll: &mut impl FnMut() -> f32,
    ground: &impl Ground,
    events: &mut Vec<GameEvent>,
) {
    let Some((home, landmark)) =
        (animal.home).and_then(|home| Some((home, *state.landmarks.get(home.landmark as usize)?)))
    else {
        return;
    };
    let kind = animal.kind;
    let middle = landmark.position.xz();
    let player = state.player.position;
    let offset = player.xz() - animal.position.xz();
    let distance = offset.length();
    let inside = |range: f32| player.xz().distance(middle) < range;
    // Whoever holds their breath gets closer.
    let sight = kind.shyness() * if state.player.silent { 0.5 } else { 1.0 };
    let bothers = inside(landmark.kind.territory()) && distance < sight;
    let spec = kind.spec();
    let back = Mood::Roam {
        to: post(&landmark, home.slot),
        ticks_left: seconds(20),
    };
    let (goal, pace) = match &mut animal.mood {
        Mood::Graze { .. } | Mood::Roam { .. } | Mood::Flee { .. } if bothers => {
            animal.mood = Mood::Threaten {
                ticks_left: kind.warning_ticks(),
            };
            // One shout is enough for all of them.
            let warned = state.animals.iter().any(|other| {
                let same = other.home.map(|h| h.landmark) == Some(home.landmark);
                same && other.id != animal.id && !is_calm(other.mood)
            });
            if !warned {
                events.push(GameEvent::FolkWarn {
                    id: animal.id,
                    kind,
                });
            }
            return;
        }
        Mood::Graze { ticks_left } | Mood::Flee { ticks_left } => {
            *ticks_left = ticks_left.saturating_sub(1);
            if *ticks_left == 0 {
                // The frozen wait where they died.
                let to = if kind == AnimalKind::Frozen {
                    post(&landmark, home.slot)
                } else {
                    let ring = landmark.kind.ring() * (0.7 + 0.5 * roll());
                    middle + Vec2::from_angle(roll() * TAU) * ring
                };
                animal.mood = Mood::Roam {
                    to,
                    ticks_left: seconds(12),
                };
            }
            return;
        }
        Mood::Roam { to, ticks_left } => {
            *ticks_left = ticks_left.saturating_sub(1);
            let left = *to - animal.position.xz();
            if *ticks_left == 0 || left.length() < 0.6 {
                animal.mood = Mood::Graze {
                    ticks_left: seconds(4) + (roll() * 640.0) as u32,
                };
                return;
            }
            let far = left.length() > landmark.kind.ring() * 2.0;
            (left, if far { 0.6 } else { 0.22 })
        }
        Mood::Threaten { ticks_left } => {
            *ticks_left = ticks_left.saturating_sub(1);
            let over = *ticks_left == 0;
            if distance < kind.patience() || over && bothers {
                animal.mood = Mood::Charge { ticks_left: 1 };
            } else if over {
                animal.mood = back;
            }
            turn(animal, offset);
            return;
        }
        Mood::Charge { ticks_left } => {
            // Until the next blow.
            *ticks_left = ticks_left.saturating_sub(1).max(1);
            let ready = *ticks_left == 1;
            if !inside(landmark.kind.territory() + config::FOLK_LEASH) {
                animal.mood = back;
                return;
            }
            let throws = kind == AnimalKind::Shaman;
            let reached = if throws {
                distance < config::SHAMAN_RANGE.1
            } else {
                combat::within_melee(animal.position, player, kind.reach())
            };
            // Two at a time, until they have caught their breath, so that there is always a gap.
            let busy = (state.animals.iter())
                .filter(|a| {
                    let fights = match a.mood {
                        Mood::Strike { .. } => true,
                        Mood::Charge { ticks_left } => ticks_left > 1,
                        Mood::Graze { .. }
                        | Mood::Roam { .. }
                        | Mood::Flee { .. }
                        | Mood::Threaten { .. } => false,
                    };
                    a.id != animal.id && a.kind != AnimalKind::Shaman && fights
                })
                .count();
            let free = throws || busy < config::FOLK_ATTACKERS;
            if ready && reached && free {
                animal.mood = Mood::Strike {
                    ticks_left: config::FOLK_STRIKE_TICKS,
                };
                events.push(GameEvent::FolkStrike {
                    id: animal.id,
                    kind,
                });
                return;
            }
            let side = offset.perp() * if animal.id.0 % 2 == 0 { 1.0 } else { -1.0 };
            let (near, far) = if throws {
                config::SHAMAN_RANGE
            } else if ready && free {
                // Not into the face of the player.
                (config::FOLK_ROOM, config::FOLK_ROOM)
            } else {
                (2.2, 3.4)
            };
            if distance < near {
                (-offset, 0.7)
            } else if distance < far {
                (side, 0.35)
            } else {
                (offset, 1.0)
            }
        }
        Mood::Strike { ticks_left } => {
            *ticks_left = ticks_left.saturating_sub(1);
            let left = *ticks_left;
            if left > config::FOLK_HIT_TICKS {
                turn(animal, offset);
            } else if left == config::FOLK_HIT_TICKS {
                if kind == AnimalKind::Shaman {
                    let hand = animal.position + Vec3::Y * 1.5 + animal.facing.extend(0.0).xzy();
                    state.spits.push(tactics::spit(hand, player));
                } else {
                    let ahead = animal.facing.dot(offset.normalize_or_zero()) > 0.35;
                    let reach = kind.reach() + 0.35;
                    if ahead && combat::within_melee(animal.position, player, reach) {
                        let dodged = state.player.is_dodging();
                        combat::hurt_player(&mut state.player, spec.damage, events);
                        if kind == AnimalKind::Frozen && !dodged {
                            let warmth = &mut state.player.vitals.warmth;
                            *warmth = (*warmth - config::FROZEN_CHILL).max(0.0);
                        }
                    }
                }
            } else if left == 0 {
                animal.mood = Mood::Charge {
                    ticks_left: kind.recovery_ticks(),
                };
            }
            return;
        }
    };
    // Fire is all that the frozen remember to fear.
    let dread = if kind == AnimalKind::Frozen && state.player.light.is_some() {
        config::FROZEN_DREAD
    } else {
        1.0
    };
    // Nor into each other.
    let apart: Vec2 = (state.animals.iter())
        .filter(|other| other.id != animal.id && other.home.is_some())
        .map(|other| animal.position.xz() - other.position.xz())
        .filter(|away| away.length_squared() < config::FOLK_ROOM * config::FOLK_ROOM)
        .map(|away| away.normalize_or(Vec2::from_angle(animal.id.0 as f32)))
        .sum();
    turn(animal, goal.normalize_or_zero() + apart);
    let before = animal.position;
    stride(state, animal, spec.speed * pace * dread, ground);
    // They cannot turn on the spot, but nobody walks through the player.
    let left = player.xz().distance(animal.position.xz());
    if left < config::FOLK_ROOM * 0.8 && left < distance {
        animal.position = before;
    }
    // Facing whom it fights, also on its way around.
    if matches!(animal.mood, Mood::Charge { .. }) && distance < 3.4 {
        animal.facing = offset.normalize_or(animal.facing);
    }
}

/// Lights the fire on the summit. The frozen find their peace.
pub fn light_beacon(state: &mut GameState, index: usize, events: &mut Vec<GameEvent>) {
    state.player.inventory.pay(config::BEACON_COST);
    state.landmarks[index].searched = true;
    for animal in &mut state.animals {
        if animal.kind == AnimalKind::Frozen {
            animal.hp = 0.0;
        }
    }
    events.push(GameEvent::BeaconLit);
}
