//! What chopping and digging look like: notches in trunks, falling trees, and chips. It only
//! follows what the simulation reports. Plain data, no GPU.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Vec2, Vec3, Vec3Swizzles};
use sim::{GameEvent, GameState, NodeKind};
use worldgen::Heightmap;

use crate::{
    flora::{self, CUT, Plant},
    meadow::Sprout,
    models::chance,
};

/// How long something shakes after a blow, in seconds.
const SHAKE: f32 = 0.5;
/// How long a tree takes to fall, how long it lies there, and how long it takes to vanish.
const FALL: f32 = 1.9;
const LIE: f32 = 2.6;
const VANISH: f32 = 1.4;
/// Most trees that fall and most clouds of chips at the same time. The oldest makes room.
const FALLS: usize = 8;
const BURSTS: usize = 24;
/// Chips are gone after this many seconds.
const CHIPS: f32 = 2.2;

/// What flies off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chip {
    Wood,
    Leaf,
    Stone,
    Rust,
    Coal,
    Dust,
    Water,
    Venom,
}

#[derive(Debug, Clone, Copy)]
struct Burst {
    at: Vec3,
    /// Where most of them fly.
    way: Vec3,
    /// How far from `at` they start.
    spread: f32,
    chip: Chip,
    count: u32,
    begin: f64,
}

/// One chip in the air or on the ground.
#[derive(Debug, Clone, Copy)]
pub struct Flying {
    pub at: Vec3,
    pub chip: Chip,
    /// Around 1.
    pub size: f32,
    /// How far it has turned, around an axis that depends on `seed`.
    pub turn: f32,
    pub seed: f32,
    /// From 0 when it flies off to 1 when it is gone.
    pub age: f32,
}

#[derive(Debug, Clone, Copy)]
struct Fall {
    plant: Plant,
    sprout: Sprout,
    /// Direction on the ground in which the top goes.
    way: Vec2,
    /// How far it tips over, in radians.
    end: f32,
    /// How far it rolls meanwhile, in radians.
    roll: f32,
    begin: f64,
    landed: bool,
}

#[derive(Debug, Default)]
pub struct Felling {
    /// The last blow: which node, and when.
    struck: Option<(usize, f64)>,
    /// From which side nodes have been struck, as an angle.
    cuts: Vec<(usize, f32)>,
    falls: Vec<Fall>,
    bursts: Vec<Burst>,
    seconds: f64,
}

impl Felling {
    /// Moves on to a point in time.
    pub fn advance(&mut self, seconds: f64, map: &Heightmap) {
        self.seconds = seconds;
        for i in 0..self.falls.len() {
            let fall = self.falls[i];
            if fall.landed || ((seconds - fall.begin) as f32) < FALL {
                continue;
            }
            self.falls[i].landed = true;
            let long = fall.plant.height() * fall.sprout.scale;
            for (share, spread, chip, count) in [
                (0.30, 1.0, Chip::Dust, 6),
                (0.75, 2.0, Chip::Dust, 10),
                (0.85, 1.8, Chip::Leaf, 26),
            ] {
                let at = fall.sprout.place.xz() + fall.way * long * share;
                self.burst(Burst {
                    at: Vec3::new(at.x, map.height_at(at.x, at.y) + 0.3, at.y),
                    way: Vec3::Y * 0.6,
                    spread,
                    chip,
                    count,
                    begin: seconds,
                });
            }
        }
        let done = f64::from(FALL + LIE + VANISH);
        self.falls.retain(|fall| seconds - fall.begin < done);
        self.bursts
            .retain(|burst| seconds - burst.begin < f64::from(CHIPS));
    }

    pub fn notice(&mut self, event: &GameEvent, state: &GameState, map: &Heightmap) {
        if let GameEvent::NodeStruck { index } = event {
            self.strike(*index, state);
        }
        if let GameEvent::Splashed { speed } = event {
            let player = &state.player;
            let surface = player.position.y + player.depth;
            self.burst(Burst {
                at: player.position.with_y(surface) + ahead(state) * 0.45,
                way: Vec3::Y * (0.55 + 0.09 * speed) + ahead(state) * 0.2,
                spread: 0.28,
                chip: Chip::Water,
                count: 12 + (speed * 5.0).min(34.0) as u32,
                begin: self.seconds,
            });
        }
        if let GameEvent::SpitBurst(at) = event {
            self.burst(Burst {
                at: *at,
                way: Vec3::Y * 0.5,
                spread: 0.12,
                chip: Chip::Venom,
                count: 14,
                begin: self.seconds,
            });
        }
        // The blow that did it has just been reported.
        if let GameEvent::Harvested(kind) = event
            && let Some((index, _)) = self.struck
        {
            self.fell(index, *kind, state, map);
        }
    }

    fn strike(&mut self, index: usize, state: &GameState) {
        let Some(node) = state.nodes.get(index) else {
            return;
        };
        self.struck = Some((index, self.seconds));
        let to_player = state.player.position.xz() - node.position.xz();
        let angle = to_player.y.atan2(to_player.x);
        if !self.cuts.iter().any(|cut| cut.0 == index) {
            self.cuts.push((index, angle));
        }
        let way = to_player.normalize_or(Vec2::X);
        let out = Vec3::new(way.x, 0.55, way.y);
        let radius = node.kind.radius();
        let scale = flora::standing(node).map_or(1.0, |(_, sprout)| sprout.scale);
        let (chip, height, spread, count) = match node.kind {
            NodeKind::Palm | NodeKind::Tree => (Chip::Wood, CUT * scale, 0.08, 9),
            NodeKind::Wreck => (Chip::Wood, 0.8, 0.3, 7),
            NodeKind::Rock => (Chip::Stone, 0.65, 0.2, 9),
            NodeKind::IronVein => (Chip::Rust, 0.65, 0.2, 10),
            NodeKind::CoalSeam => (Chip::Coal, 0.55, 0.2, 10),
        };
        let at = node.position + Vec3::new(way.x * radius, height, way.y * radius);
        let burst = Burst {
            at,
            way: out,
            spread,
            chip,
            count,
            begin: self.seconds,
        };
        self.burst(burst);
        match node.kind {
            // A few leaves come down with every blow.
            NodeKind::Palm | NodeKind::Tree => self.burst(Burst {
                at: node.position + Vec3::Y * 4.4 * scale,
                way: Vec3::NEG_Y * 0.1,
                spread: 1.5,
                chip: Chip::Leaf,
                count: 4,
                ..burst
            }),
            NodeKind::Rock | NodeKind::IronVein | NodeKind::CoalSeam => self.burst(Burst {
                chip: Chip::Dust,
                count: 2,
                ..burst
            }),
            NodeKind::Wreck => {}
        }
    }

    fn fell(&mut self, index: usize, kind: NodeKind, state: &GameState, map: &Heightmap) {
        let Some(node) = state.nodes.get(index) else {
            return;
        };
        let away = -Vec2::from_angle(self.cut_angle(index).unwrap_or(0.0));
        self.cuts.retain(|cut| cut.0 != index);
        let (chip, count) = match kind {
            NodeKind::Palm | NodeKind::Tree => {
                // As it stood right before.
                let before = sim::Node { hp: 1.0, ..*node };
                if let Some((plant, sprout)) = flora::standing(&before) {
                    if self.falls.len() == FALLS {
                        self.falls.remove(0);
                    }
                    let roll = roll(plant, &sprout, away);
                    self.falls.push(Fall {
                        plant,
                        sprout,
                        way: away,
                        end: tilt(plant, &sprout, away, roll, map),
                        roll,
                        begin: self.seconds,
                        landed: false,
                    });
                }
                return;
            }
            NodeKind::Wreck => (Chip::Wood, 16),
            NodeKind::Rock => (Chip::Stone, 26),
            NodeKind::IronVein => (Chip::Rust, 26),
            NodeKind::CoalSeam => (Chip::Coal, 26),
        };
        for (chip, count) in [(chip, count), (Chip::Dust, 9)] {
            self.burst(Burst {
                at: node.position + Vec3::Y * 0.6,
                way: Vec3::Y * 0.7,
                spread: 0.6,
                chip,
                count,
                begin: self.seconds,
            });
        }
    }

    fn burst(&mut self, burst: Burst) {
        if self.bursts.len() == BURSTS {
            self.bursts.remove(0);
        }
        self.bursts.push(burst);
    }

    fn cut_angle(&self, index: usize) -> Option<f32> {
        let cut = self.cuts.iter().find(|cut| cut.0 == index)?;
        Some(cut.1)
    }

    /// Shows on something that stands what was done to it so far. `damage` runs from 0 to 1.
    pub fn mark(&self, index: usize, damage: f32, sprout: &mut Sprout) {
        if damage > 0.0 {
            // A game that was loaded does not remember the side.
            let angle = self.cut_angle(index).unwrap_or(sprout.turn[1] * PI);
            sprout.state = packed(damage, angle, 0.0, 0.0);
        }
        if let Some((struck, at)) = self.struck
            && struck == index
        {
            let age = (self.seconds - at) as f32;
            if age < SHAKE {
                sprout.lean = 0.03 * (age * 38.0).sin() * (1.0 - age / SHAKE);
            }
        }
    }

    /// The trees that are on their way down or lie on the ground.
    pub fn falling(&self) -> impl Iterator<Item = (Plant, Sprout)> {
        self.falls.iter().map(|fall| {
            let age = (self.seconds - fall.begin) as f32;
            let t = (age / FALL).min(1.0);
            // Slowly at first, and then ever faster, until it bounces once.
            let after = (age - FALL).clamp(0.0, 0.45) / 0.45;
            let bounce = 0.045 * (after * PI).sin() * (1.0 - after);
            let down = t.powf(2.8);
            let angle = fall.end * down - bounce;
            let turn = fall.sprout.turn[1].atan2(fall.sprout.turn[0]) + fall.roll * down;
            let gone = ((age - FALL - LIE) / VANISH).clamp(0.0, 0.95);
            let toward = (-fall.way).to_angle();
            let sprout = Sprout {
                turn: [turn.cos(), turn.sin()],
                state: packed(1.0, toward, angle.max(0.0), gone),
                ..fall.sprout
            };
            (fall.plant, sprout)
        })
    }

    /// Everything that flies around right now.
    pub fn chips(&self, map: &Heightmap) -> impl Iterator<Item = Flying> {
        self.bursts.iter().flat_map(move |burst| {
            let age = (self.seconds - burst.begin) as f32;
            let key = (burst.begin * 1000.0) as u32 ^ burst.chip as u32;
            (0..burst.count).map(move |i| {
                let wild = |k: u32| chance(key.wrapping_add(k * 7919), i) * 2.0 - 1.0;
                let start = burst.at + Vec3::new(wild(1), wild(2) * 0.6, wild(3)) * burst.spread;
                let (speed, fall, drag) = match burst.chip {
                    Chip::Wood => (2.6, 9.8, 0.5),
                    Chip::Stone | Chip::Rust | Chip::Coal => (2.9, 9.8, 0.3),
                    Chip::Leaf => (0.9, 1.6, 1.4),
                    Chip::Dust => (0.7, -0.25, 1.6),
                    Chip::Water => (3.4, 9.8, 0.9),
                    Chip::Venom => (2.2, 9.8, 0.8),
                };
                let velocity =
                    (burst.way + Vec3::new(wild(4), wild(5) * 0.7, wild(6)) * 0.75) * speed;
                let flown = (1.0 - (-drag * age).exp()) / drag;
                let mut at = start + velocity * flown - Vec3::Y * 0.5 * fall * age * age;
                if burst.chip == Chip::Leaf {
                    let phase = age * 3.0 + wild(7) * 3.0;
                    at += Vec3::new(phase.sin(), 0.0, phase.cos()) * 0.12;
                }
                let ground = map.height_at(at.x, at.z) + 0.015;
                let lies = at.y < ground;
                at.y = at.y.max(ground);
                Flying {
                    at,
                    chip: burst.chip,
                    size: 1.0 + 0.5 * wild(8),
                    turn: if lies {
                        wild(9)
                    } else {
                        age * (6.0 + 5.0 * wild(9))
                    },
                    seed: wild(10),
                    // Drops are gone once they are back in the water.
                    age: if burst.chip == Chip::Water && at.y < burst.at.y - 0.05 {
                        0.99
                    } else {
                        age / CHIPS
                    },
                }
            })
        })
    }
}

/// Where the player looks, along the ground.
fn ahead(state: &GameState) -> Vec3 {
    let (sin, cos) = state.player.yaw.sin_cos();
    Vec3::new(-sin, 0.0, -cos)
}

/// How far a bent trunk rolls so that its bend lies flat on the ground instead of holding the
/// crown up in the air.
fn roll(plant: Plant, sprout: &Sprout, way: Vec2) -> f32 {
    if plant.bend() == 0.0 {
        return 0.0;
    }
    let off = way.angle_to(Vec2::from(sprout.turn));
    FRAC_PI_2.copysign(off) - off
}

/// How far a tree tips before its trunk or its crown rests on the ground.
fn tilt(plant: Plant, sprout: &Sprout, way: Vec2, roll: f32, map: &Heightmap) -> f32 {
    let foot = sprout.place + Vec3::Y * CUT * sprout.scale;
    let long = (plant.height() - CUT) * sprout.scale;
    let side = Vec2::from_angle(roll).rotate(Vec2::from(sprout.turn)) * plant.bend();
    // The crown is soft, but keeps the trunk off the ground.
    [(0.5, 0.28, 0.2), (0.75, 0.6, 0.25), (1.0, 1.0, 0.55)]
        .into_iter()
        .map(|(share, bent, rest)| {
            let at = foot.xz() + way * long * share + side * bent * sprout.scale;
            let drop = foot.y - map.height_at(at.x, at.y) - rest * sprout.scale;
            FRAC_PI_2 + (drop / (long * share)).clamp(-0.9, 0.9).asin()
        })
        .fold(2.4, f32::min)
        .max(0.5)
}

/// See `state` in [`Sprout`].
fn packed(cut: f32, angle: f32, fall: f32, gone: f32) -> [u16; 4] {
    let whole = |x: f32| (x.clamp(0.0, 1.0) * 65535.0).round() as u16;
    [
        whole(cut),
        whole(angle.rem_euclid(TAU) / TAU),
        whole(fall / PI),
        whole(gone),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::Node;

    fn game() -> (GameState, Heightmap) {
        let map = Heightmap::generate(&worldgen::WorldConfig::with_seed(3)).unwrap();
        // Somewhere flat, as the ground is where trees grow.
        let ground = |x: f32| map.height_at(x, 0.0);
        let x = (0..400)
            .map(|i| i as f32)
            .find(|x| {
                ground(*x) > 3.0
                    && (-28..4).all(|d| (ground(x + d as f32) - ground(*x)).abs() < 2.0)
            })
            .unwrap();
        let at = Vec3::new(x, ground(x), 0.0);
        let mut state = GameState::new(3, at, at + Vec3::X * 60.0, |_| Vec3::Z * 900.0);
        state.nodes.push(Node {
            kind: NodeKind::Tree,
            position: at - Vec3::X * 2.0,
            hp: 30.0,
            back_on_day: 0,
        });
        (state, map)
    }

    #[test]
    fn a_tree_falls_away_from_who_cut_it_and_vanishes() {
        let (state, map) = game();
        let mut felling = Felling::default();
        felling.advance(10.0, &map);
        felling.notice(&GameEvent::NodeStruck { index: 0 }, &state, &map);
        assert!(felling.chips(&map).count() > 8);
        let mut sprout = flora::standing(&state.nodes[0]).unwrap().1;
        felling.mark(0, 0.5, &mut sprout);
        // The notch faces the player, who stands towards +X.
        assert!(
            sprout.state[0] > 30_000 && sprout.state[1] < 10,
            "{sprout:?}"
        );
        felling.notice(&GameEvent::Harvested(NodeKind::Tree), &state, &map);
        let angle = |felling: &Felling| felling.falling().next().map(|(_, s)| s.state[2]);
        let mut last = angle(&felling).unwrap();
        assert_eq!(last, 0);
        for step in 1..19 {
            felling.advance(10.0 + 0.1 * f64::from(step), &map);
            let next = angle(&felling).unwrap();
            assert!(next >= last);
            last = next;
        }
        assert!(last > 25_000, "{last}");
        felling.advance(12.0, &map);
        assert!(felling.chips(&map).any(|chip| chip.chip == Chip::Leaf));
        felling.advance(20.0, &map);
        assert_eq!(angle(&felling), None);
        assert_eq!(felling.chips(&map).count(), 0);
    }

    #[test]
    fn a_bent_trunk_rolls_until_its_bend_lies_flat() {
        for i in 0..16 {
            let turn = Vec2::from_angle(i as f32 * 0.4);
            let sprout = Sprout {
                place: Vec3::ZERO,
                scale: 1.0,
                turn: turn.to_array(),
                tint: 1.0,
                lean: 0.0,
                state: [0; 4],
            };
            let roll = roll(Plant::Palm, &sprout, Vec2::Y);
            assert!(roll.abs() <= FRAC_PI_2 + 1e-3);
            assert!(Vec2::from_angle(roll).rotate(turn).dot(Vec2::Y).abs() < 1e-3);
            assert_eq!(super::roll(Plant::Tree, &sprout, Vec2::Y), 0.0);
        }
    }
}
