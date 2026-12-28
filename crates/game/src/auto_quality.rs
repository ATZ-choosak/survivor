//! Picks the quality level that a machine can keep up with.
//!
//! Frames are judged in windows of a second or two. Slow windows step down soon; stepping up
//! takes a long time with a lot of room to spare. A level that turned out too slow is tried
//! again only after ever longer waits, so the level settles instead of going back and forth.

use crate::settings::Level;

/// 95% of the frames should take at most this long, in milliseconds.
pub const TARGET_MS: f32 = 16.6;
/// Length of one window in seconds.
const WINDOW: f32 = 1.5;
const SLOW_WINDOWS: u32 = 2;
const FAST_WINDOWS: u32 = 6;
/// The next level up can cost more than twice as much, so it takes this much room.
const FAST_SHARE: f32 = 0.35;
/// Upward attempts at a level that failed this often are given up.
const MAX_FAILURES: u32 = 4;
/// Frames right after a change also pay for the change itself.
const SETTLE: f32 = 1.0;

/// What one frame cost.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FrameCost {
    /// Milliseconds of real work, whichever of CPU and GPU was slower.
    Work(f32),
    /// Only the time between two frames is known. It includes waiting for the display, so it
    /// can show that a machine is too slow, but never that it has room to spare.
    Interval(f32),
}

#[derive(Debug, Clone)]
pub struct AutoQuality {
    level: Level,
    /// Costs of the current window in milliseconds; reused.
    window: Vec<f32>,
    window_seconds: f32,
    /// Whether every cost in the window was [`FrameCost::Work`].
    exact: bool,
    settling: f32,
    slow: u32,
    fast: u32,
    /// How often each level turned out too slow.
    failures: [u32; Level::ALL.len()],
}

impl AutoQuality {
    pub fn new(level: Level) -> Self {
        Self {
            level,
            window: Vec::new(),
            window_seconds: 0.0,
            exact: true,
            settling: SETTLE,
            slow: 0,
            fast: 0,
            failures: [0; Level::ALL.len()],
        }
    }

    pub fn level(&self) -> Level {
        self.level
    }

    /// Forgets unfinished measurements. Call it whenever play stops or the settings change.
    pub fn interrupt(&mut self) {
        self.start_window();
        self.settling = SETTLE;
        self.slow = 0;
        self.fast = 0;
    }

    fn start_window(&mut self) {
        self.window.clear();
        self.window_seconds = 0.0;
        self.exact = true;
    }

    /// Adds one frame of play that lasted `seconds`. Returns the new level when it changes.
    pub fn record(&mut self, seconds: f32, cost: FrameCost) -> Option<Level> {
        if self.settling > 0.0 {
            self.settling -= seconds;
            return None;
        }
        self.window.push(match cost {
            FrameCost::Work(ms) => ms,
            FrameCost::Interval(ms) => {
                self.exact = false;
                ms
            }
        });
        self.window_seconds += seconds;
        if self.window_seconds < WINDOW {
            return None;
        }
        self.window.sort_unstable_by(f32::total_cmp);
        let p95 = self.window[(self.window.len() * 95).div_ceil(100) - 1];
        let exact = self.exact;
        self.start_window();
        let level = self.judge(p95, exact)?;
        log::info!(
            "automatic quality: {:?} -> {level:?}, p95 {p95:.1} ms",
            self.level
        );
        self.level = level;
        self.interrupt();
        Some(level)
    }

    /// Judges one window. Returns the level to change to, if any.
    fn judge(&mut self, p95: f32, exact: bool) -> Option<Level> {
        // Waiting for a 60 Hz display takes 16.7 ms and a bit, which is not slow.
        let slow_from = if exact { TARGET_MS } else { TARGET_MS * 1.25 };
        self.slow = if p95 > slow_from { self.slow + 1 } else { 0 };
        self.fast = if exact && p95 < TARGET_MS * FAST_SHARE {
            self.fast + 1
        } else {
            0
        };
        if self.slow >= SLOW_WINDOWS {
            let lower = self.level.lower()?;
            self.failures[self.level as usize] += 1;
            return Some(lower);
        }
        let higher = self.level.higher()?;
        let failures = self.failures[higher as usize];
        let patience = FAST_WINDOWS << (2 * failures.min(MAX_FAILURES));
        (failures < MAX_FAILURES && self.fast >= patience).then_some(higher)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays on a machine where each level takes a fixed time per frame. Returns every change
    /// with the time it happened.
    fn play(auto: &mut AutoQuality, costs: [f32; 4], seconds: f32) -> Vec<(f32, Level)> {
        let mut changes = Vec::new();
        let mut time = 0.0;
        while time < seconds {
            let cost = costs[auto.level() as usize];
            let frame = cost.max(8.3) / 1000.0;
            time += frame;
            if let Some(level) = auto.record(frame, FrameCost::Work(cost)) {
                changes.push((time, level));
            }
        }
        changes
    }

    #[test]
    fn slow_machines_step_down_until_it_fits_and_stay() {
        let mut auto = AutoQuality::new(Level::High);
        let changes = play(&mut auto, [9.0, 24.0, 40.0, 90.0], 600.0);
        let levels: Vec<_> = changes.iter().map(|c| c.1).collect();
        assert_eq!(levels, [Level::Medium, Level::Low]);
        assert!(changes[1].0 < 12.0, "too slow to react: {changes:?}");
    }

    #[test]
    fn fast_machines_step_up_one_level_at_a_time() {
        let mut auto = AutoQuality::new(Level::Low);
        let changes = play(&mut auto, [0.3, 0.5, 1.0, 3.0], 120.0);
        let levels: Vec<_> = changes.iter().map(|c| c.1).collect();
        assert_eq!(levels, [Level::Medium, Level::High, Level::Ultra]);
        assert!(changes[0].0 > 8.0, "too eager: {changes:?}");
    }

    #[test]
    fn it_does_not_oscillate_around_a_level_that_is_too_slow() {
        // High looks easy, but Ultra does not fit.
        let mut auto = AutoQuality::new(Level::High);
        let hour = play(&mut auto, [1.0, 3.0, 5.0, 25.0], 3600.0);
        assert!(hour.len() <= 2 * MAX_FAILURES as usize, "{hour:?}");
        assert_eq!(auto.level(), Level::High);
        assert!(play(&mut auto, [1.0, 3.0, 5.0, 25.0], 3600.0).is_empty());
    }

    #[test]
    fn comfortable_levels_are_kept() {
        for cost in [6.5, 10.0, 16.0] {
            let mut auto = AutoQuality::new(Level::Medium);
            assert!(play(&mut auto, [cost; 4], 300.0).is_empty(), "{cost}");
        }
    }

    #[test]
    fn single_hitches_do_not_count() {
        let mut auto = AutoQuality::new(Level::High);
        for i in 0..20_000 {
            let cost = if i % 200 == 0 { 80.0 } else { 9.0 };
            assert_eq!(auto.record(0.0083, FrameCost::Work(cost)), None);
        }
    }

    #[test]
    fn interruptions_start_over() {
        let mut auto = AutoQuality::new(Level::High);
        for _ in 0..100 {
            // Just short of two slow windows, then a menu opens.
            for _ in 0..110 {
                assert_eq!(auto.record(0.03, FrameCost::Work(30.0)), None);
            }
            auto.interrupt();
        }
    }

    #[test]
    fn frame_intervals_alone_can_only_step_down() {
        let mut auto = AutoQuality::new(Level::Medium);
        for _ in 0..10_000 {
            assert_eq!(auto.record(0.0167, FrameCost::Interval(16.9)), None);
            assert_eq!(auto.record(0.004, FrameCost::Interval(4.0)), None);
        }
        let stepped = (0..1000).find_map(|_| auto.record(0.03, FrameCost::Interval(30.0)));
        assert_eq!(stepped, Some(Level::Low));
    }
}
