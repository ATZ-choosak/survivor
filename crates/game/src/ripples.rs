//! Rings that spread on the water around whoever moves in it. Plain data, no GPU.

use glam::{Vec2, Vec3Swizzles};
use sim::{GameEvent, GameState};

/// As many as the shaders know. Must match shaders/common.wgsl.
pub const RINGS: usize = 12;
/// Seconds after which one has flattened out.
const LIFE: f32 = 3.2;
/// Somebody in the water makes one after moving this far, in metres.
const STRIDE: f32 = 0.55;
/// Seconds between two of somebody who stands still.
const CALM: f32 = 1.1;

#[derive(Debug, Clone, Copy, Default)]
struct Ring {
    at: Vec2,
    /// Seconds since it began.
    age: f32,
    /// How high it is: 1 for a body that falls in.
    strength: f32,
}

#[derive(Debug, Default)]
pub struct Ripples {
    rings: [Ring; RINGS],
    /// Where the last one of the player began, and how long ago.
    last: Vec2,
    since: f32,
}

impl Ripples {
    /// Moves on by the length of a frame.
    pub fn advance(&mut self, seconds: f32, state: &GameState) {
        for ring in &mut self.rings {
            ring.age += seconds;
            if ring.age > LIFE {
                ring.strength = 0.0;
            }
        }
        self.since += seconds;
        let player = &state.player;
        let at = player.position.xz();
        let under = player.depth > sim::config::BODY_HEIGHT + 0.3;
        if player.depth < 0.04 || under || state.below().is_some() {
            self.last = at;
            return;
        }
        let moved = at.distance(self.last);
        if moved > STRIDE || self.since > CALM {
            let speed = player.velocity.length();
            // Shins make small ones, and arms large ones.
            let size = (player.depth / 0.9).clamp(0.15, 1.0);
            let strength = size * (0.10 + 0.14 * speed).min(0.75);
            self.add(at, strength);
        }
    }

    /// Moves on without a player, with a new ring at a place in the water.
    pub fn stir(&mut self, seconds: f32, ring: Option<(Vec2, f32)>) {
        for ring in &mut self.rings {
            ring.age += seconds;
        }
        if let Some((at, strength)) = ring {
            self.add(at, strength);
        }
    }

    pub fn notice(&mut self, event: &GameEvent, state: &GameState) {
        if let GameEvent::Splashed { speed } = event {
            self.add(state.player.position.xz(), (0.45 + 0.12 * speed).min(1.6));
        }
    }

    fn add(&mut self, at: Vec2, strength: f32) {
        let left = |ring: &Ring| ring.strength * (1.0 - ring.age / LIFE);
        let weakest = (self.rings.iter_mut()).min_by(|a, b| left(a).total_cmp(&left(b)));
        if let Some(ring) = weakest {
            *ring = Ring {
                at,
                age: 0.0,
                strength,
            };
        }
        (self.last, self.since) = (at, 0.0);
    }

    /// Place, age and strength of every ring, for the shaders.
    pub fn packed(&self) -> [[f32; 4]; RINGS] {
        (self.rings).map(|ring| [ring.at.x, ring.at.y, ring.age, ring.strength])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn walking_in_water_leaves_rings_that_vanish() {
        let mut state = GameState::new(1, Vec3::ZERO, Vec3::X * 50.0, |_| Vec3::Z * 900.0);
        let mut ripples = Ripples::default();
        let count = |ripples: &Ripples| ripples.packed().iter().filter(|r| r[3] > 0.0).count();
        ripples.advance(0.1, &state);
        assert_eq!(count(&ripples), 0, "nothing on dry land");
        state.player.depth = 0.8;
        for i in 0..400 {
            state.player.position.x = i as f32 * 0.05;
            ripples.advance(1.0 / 60.0, &state);
        }
        assert_eq!(count(&ripples), RINGS);
        state.player.depth = 0.0;
        ripples.advance(LIFE + 0.1, &state);
        assert_eq!(count(&ripples), 0);
    }
}
