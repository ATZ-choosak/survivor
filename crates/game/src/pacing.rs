//! Spreads frames evenly when their number per second is limited.

use std::time::{Duration, Instant};

/// Menus never need more than this, and an idle GPU stays quiet.
const MENU_LIMIT: u32 = 120;

/// The limit that counts right now.
pub fn effective_limit(setting: Option<u32>, playing: bool) -> Option<u32> {
    if playing {
        setting
    } else {
        Some(setting.unwrap_or(MENU_LIMIT).min(MENU_LIMIT))
    }
}

#[derive(Debug, Default)]
pub struct Pacer {
    /// When the frame that was just finished should have started.
    due: Option<Instant>,
}

impl Pacer {
    /// Call after every frame. Returns when to start the next one, or `None` for at once.
    pub fn after_frame(&mut self, now: Instant, limit: Option<u32>) -> Option<Instant> {
        let Some(limit) = limit else {
            self.due = None;
            return None;
        };
        // Counting from the due time instead of from now keeps lateness from adding up.
        let next = self.due.unwrap_or(now) + Duration::from_secs(1) / limit.max(1);
        if next <= now {
            self.due = Some(now);
            return None;
        }
        self.due = Some(next);
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_keep_the_limit_although_each_wakes_up_late() {
        let start = Instant::now();
        let mut pacer = Pacer::default();
        let mut now = start;
        for _ in 0..600 {
            now += Duration::from_millis(3);
            if let Some(next) = pacer.after_frame(now, Some(60)) {
                now = next + Duration::from_micros(800);
            }
        }
        let fps = 600.0 / (now - start).as_secs_f32();
        assert!((fps - 60.0).abs() < 0.5, "{fps}");
    }

    #[test]
    fn slow_frames_do_not_wait_and_are_not_caught_up() {
        let mut now = Instant::now();
        let mut pacer = Pacer::default();
        for _ in 0..10 {
            now += Duration::from_millis(40);
            pacer.after_frame(now, Some(60));
        }
        assert_eq!(
            pacer.after_frame(now + Duration::from_millis(40), Some(60)),
            None
        );
        // Back to speed: at most one frame comes early.
        now += Duration::from_millis(41);
        assert!(pacer.after_frame(now, Some(60)).is_some());
    }

    #[test]
    fn menus_are_always_limited() {
        assert_eq!(effective_limit(None, true), None);
        assert_eq!(effective_limit(None, false), Some(120));
        assert_eq!(effective_limit(Some(60), false), Some(60));
        assert_eq!(effective_limit(Some(240), false), Some(120));
        assert_eq!(effective_limit(Some(240), true), Some(240));
        assert_eq!(Pacer::default().after_frame(Instant::now(), None), None);
    }
}
