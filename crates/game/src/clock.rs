//! Turns frame times into fixed simulation ticks.

use std::time::Duration;

use sim::config::TICK_HZ;

const TICK: Duration = Duration::from_nanos(1_000_000_000 / TICK_HZ as u64);
const _: () = assert!(
    1_000_000_000 % TICK_HZ == 0,
    "a tick must be a whole number of nanoseconds, or the simulation drifts from real time"
);

/// Longest frame time that is simulated. After a longer stall the game loses time instead of
/// spending the next frame catching up.
pub const MAX_FRAME: Duration = Duration::from_millis(250);

#[derive(Debug, Default)]
pub struct TickClock {
    /// Time not yet covered by a tick; always shorter than one tick.
    pending: Duration,
}

impl TickClock {
    /// Adds the time of one frame and returns how many ticks to run now, which can be zero.
    pub fn advance(&mut self, frame: Duration) -> u32 {
        self.pending += frame.min(MAX_FRAME);
        let mut ticks = 0;
        while self.pending >= TICK {
            self.pending -= TICK;
            ticks += 1;
        }
        ticks
    }

    /// How far the present is from the latest tick towards the next one, in `0.0..1.0`.
    pub fn fraction(&self) -> f32 {
        // `pending` is below a tick, so the quotient cannot round up to 1 in f32.
        self.pending.as_secs_f32() / TICK.as_secs_f32()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tick_matches_the_simulation() {
        assert_eq!(TICK.as_secs_f32(), sim::config::TICK_SECONDS);
    }

    #[test]
    fn frames_of_any_length_add_up_to_the_same_ticks() {
        for micros in [1, 700, 6_944, 15_625, 16_667, 33_333, 200_000] {
            let frame = Duration::from_micros(micros);
            let mut clock = TickClock::default();
            let (mut time, mut ticks) = (Duration::ZERO, 0);
            for _ in 0..500 {
                time += frame;
                ticks += clock.advance(frame);
                assert_eq!(u128::from(ticks), time.as_nanos() / TICK.as_nanos());
                assert!((0.0..1.0).contains(&clock.fraction()));
            }
        }
    }

    #[test]
    fn short_frames_only_move_the_fraction() {
        let mut clock = TickClock::default();
        assert_eq!(clock.advance(TICK / 4), 0);
        assert_eq!(clock.fraction(), 0.25);
        assert_eq!(clock.advance(TICK / 2), 0);
        assert_eq!(clock.fraction(), 0.75);
        assert_eq!(clock.advance(TICK / 2), 1);
        assert_eq!(clock.fraction(), 0.25);
        assert_eq!(clock.advance(TICK - Duration::from_nanos(1) - TICK / 4), 0);
        assert!(clock.fraction() < 1.0);
    }

    #[test]
    fn a_long_stall_is_not_caught_up() {
        let mut clock = TickClock::default();
        assert_eq!(clock.advance(Duration::from_secs(3600)), TICK_HZ / 4);
        assert_eq!(clock.advance(TICK), 1);
    }
}
