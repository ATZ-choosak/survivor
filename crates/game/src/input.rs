//! Keyboard state, translated into what the player wants to do.

use glam::Vec2;
use sim::PlayerInput;
use winit::keyboard::KeyCode;

/// Held keys, and presses waiting for a tick.
#[derive(Debug, Default)]
pub struct Controls {
    forward: bool,
    back: bool,
    left: bool,
    right: bool,
    up: bool,
    down: bool,
    fast: bool,
    /// Set by a press and cleared by the tick that uses it: a frame may run no tick at all, or
    /// several.
    jump: bool,
    interact: bool,
}

impl Controls {
    /// Records a key event. `fresh` is false when the key was already down, as in key repeat.
    pub fn set(&mut self, key: KeyCode, pressed: bool, fresh: bool) {
        match key {
            KeyCode::KeyW => self.forward = pressed,
            KeyCode::KeyS => self.back = pressed,
            KeyCode::KeyA => self.left = pressed,
            KeyCode::KeyD => self.right = pressed,
            KeyCode::ControlLeft => self.down = pressed,
            KeyCode::ShiftLeft => self.fast = pressed,
            KeyCode::Space => {
                self.up = pressed;
                self.jump |= pressed && fresh;
            }
            KeyCode::KeyE => self.interact |= pressed && fresh,
            _ => {}
        }
    }

    /// Drops presses that no tick has used yet.
    pub fn clear_presses(&mut self) {
        self.jump = false;
        self.interact = false;
    }

    /// x is right and y is forward, with a length of at most 1.
    pub fn movement(&self) -> Vec2 {
        Vec2::new(axis(self.right, self.left), axis(self.forward, self.back)).normalize_or_zero()
    }

    /// Up or down, for the fly camera.
    pub fn vertical(&self) -> f32 {
        axis(self.up, self.down)
    }

    pub fn fast(&self) -> bool {
        self.fast
    }

    /// The input of one tick. Presses are handed out once.
    pub fn take_input(&mut self, yaw: f32) -> PlayerInput {
        let input = PlayerInput {
            movement: self.movement(),
            yaw,
            sprint: self.fast,
            jump: self.jump,
            interact: self.interact,
            ..Default::default()
        };
        self.clear_presses();
        input
    }
}

fn axis(positive: bool, negative: bool) -> f32 {
    f32::from(i8::from(positive) - i8::from(negative))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn movement_follows_the_held_keys() {
        let mut controls = Controls::default();
        controls.set(KeyCode::KeyW, true, true);
        assert_eq!(controls.movement(), Vec2::Y);
        controls.set(KeyCode::KeyD, true, true);
        assert!((controls.movement() - Vec2::splat(0.5f32.sqrt())).length() < 1e-6);
        controls.set(KeyCode::KeyW, false, true);
        assert_eq!(controls.movement(), Vec2::X);
        controls.set(KeyCode::KeyA, true, true);
        assert_eq!(controls.movement(), Vec2::ZERO);
    }

    #[test]
    fn a_press_fires_once_even_after_release() {
        let mut controls = Controls::default();
        for key in [KeyCode::Space, KeyCode::KeyE] {
            controls.set(key, true, true);
            controls.set(key, false, true);
        }
        let input = controls.take_input(0.5);
        assert!(input.jump && input.interact);
        assert_eq!(input.yaw, 0.5);
        let input = controls.take_input(0.5);
        assert!(!input.jump && !input.interact);
    }

    #[test]
    fn key_repeat_does_not_press_again() {
        let mut controls = Controls::default();
        for key in [KeyCode::Space, KeyCode::KeyE, KeyCode::KeyW] {
            controls.set(key, true, false);
        }
        let input = controls.take_input(0.0);
        assert!(!input.jump && !input.interact);
        assert_eq!(input.movement, Vec2::Y, "a held key still counts as held");
    }
}
