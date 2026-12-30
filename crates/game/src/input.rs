//! Keyboard and mouse buttons, translated into what the player wants to do.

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
    using: bool,
    breaking: bool,
    /// Set by a press and cleared by the tick that uses it: a frame may run no tick at all, or
    /// several.
    presses: Presses,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Presses {
    jump: bool,
    interact: bool,
    dodge: bool,
    attack: bool,
    repair: bool,
}

/// What a press of the left mouse button did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    /// The cursor has to be captured. Such a click does nothing in the game.
    CaptureCursor,
    Used,
}

/// Keys that work at once, without waiting for a tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hotkey {
    /// A number key, counted from 0: a slot of the hotbar.
    Number(usize),
    /// A quarter turn of what is about to be placed.
    Rotate,
    /// Opens and closes the crafting book.
    Book,
    Journal,
    Flare,
    Marker,
}

impl Hotkey {
    pub fn of(key: KeyCode) -> Option<Self> {
        match key {
            KeyCode::Digit1 => Some(Self::Number(0)),
            KeyCode::Digit2 => Some(Self::Number(1)),
            KeyCode::Digit3 => Some(Self::Number(2)),
            KeyCode::Digit4 => Some(Self::Number(3)),
            KeyCode::Digit5 => Some(Self::Number(4)),
            KeyCode::Digit6 => Some(Self::Number(5)),
            KeyCode::Digit7 => Some(Self::Number(6)),
            KeyCode::Digit8 => Some(Self::Number(7)),
            KeyCode::KeyR => Some(Self::Rotate),
            KeyCode::KeyJ => Some(Self::Journal),
            KeyCode::KeyG => Some(Self::Flare),
            KeyCode::KeyM => Some(Self::Marker),
            KeyCode::KeyB | KeyCode::KeyI | KeyCode::Tab => Some(Self::Book),
            _ => None,
        }
    }
}

impl Controls {
    /// Records a key event. `fresh` is false when the key was already down, as in key repeat.
    pub fn set(&mut self, key: KeyCode, pressed: bool, fresh: bool) {
        let press = pressed && fresh;
        match key {
            KeyCode::KeyW => self.forward = pressed,
            KeyCode::KeyS => self.back = pressed,
            KeyCode::KeyA => self.left = pressed,
            KeyCode::KeyD => self.right = pressed,
            KeyCode::ControlLeft => self.down = pressed,
            KeyCode::ShiftLeft => self.fast = pressed,
            KeyCode::Space => {
                self.up = pressed;
                self.presses.jump |= press;
            }
            KeyCode::KeyE => {
                self.using = pressed;
                self.presses.interact |= press;
            }
            KeyCode::KeyX => self.breaking = pressed,
            KeyCode::KeyC | KeyCode::AltLeft => self.presses.dodge |= press,
            KeyCode::KeyH => self.presses.repair |= press,
            _ => {}
        }
    }

    /// Records a press of the left mouse button.
    pub fn click(&mut self, cursor_captured: bool) -> Click {
        if !cursor_captured {
            return Click::CaptureCursor;
        }
        self.presses.attack = true;
        Click::Used
    }

    /// Drops presses that no tick has used yet.
    pub fn clear_presses(&mut self) {
        self.presses = Presses::default();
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

    /// Whether the use key is held down.
    pub fn using(&self) -> bool {
        self.using
    }

    /// Whether the key that takes buildings apart is held down.
    pub fn breaking(&self) -> bool {
        self.breaking
    }

    /// Whether the repair key was pressed. Ask before [`Self::take_input`], which forgets it.
    pub fn repair(&self) -> bool {
        self.presses.repair
    }

    /// The input of one tick. Presses are handed out once.
    pub fn take_input(&mut self, yaw: f32) -> PlayerInput {
        let input = PlayerInput {
            movement: self.movement(),
            yaw,
            sprint: self.fast,
            jump: self.presses.jump,
            dodge: self.presses.dodge,
            attack: self.presses.attack,
            interact: self.presses.interact,
            hold_breath: self.down,
            pitch: 0.0,
            climb: self.vertical(),
            command: None,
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

    const PRESSED: [KeyCode; 4] = [KeyCode::Space, KeyCode::KeyE, KeyCode::KeyC, KeyCode::KeyH];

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
        for key in PRESSED {
            controls.set(key, true, true);
            controls.set(key, false, true);
        }
        assert_eq!(controls.click(true), Click::Used);
        assert!(controls.repair());
        let input = controls.take_input(0.5);
        assert!(input.jump && input.interact && input.dodge && input.attack);
        assert_eq!(input.yaw, 0.5);
        assert!(!controls.repair());
        let input = controls.take_input(0.5);
        assert!(!input.jump && !input.interact && !input.dodge && !input.attack);
    }

    #[test]
    fn both_dodge_keys_work() {
        for key in [KeyCode::KeyC, KeyCode::AltLeft] {
            let mut controls = Controls::default();
            controls.set(key, true, true);
            assert!(controls.take_input(0.0).dodge);
        }
    }

    #[test]
    fn key_repeat_does_not_press_again() {
        let mut controls = Controls::default();
        for key in PRESSED.into_iter().chain([KeyCode::KeyW]) {
            controls.set(key, true, false);
        }
        assert!(!controls.repair());
        let input = controls.take_input(0.0);
        assert!(!input.jump && !input.interact && !input.dodge);
        assert_eq!(input.movement, Vec2::Y, "a held key still counts as held");
    }

    #[test]
    fn the_click_that_captures_the_cursor_does_not_attack() {
        let mut controls = Controls::default();
        assert_eq!(controls.click(false), Click::CaptureCursor);
        assert!(!controls.take_input(0.0).attack);
        assert_eq!(controls.click(true), Click::Used);
        assert!(controls.take_input(0.0).attack);
    }
}
