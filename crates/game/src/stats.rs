//! Frame time measurement.

use std::time::Duration;

/// Collects frame times and summarizes them once a second.
#[derive(Default)]
pub struct FrameTimes {
    /// Milliseconds; reused between summaries.
    samples: Vec<f32>,
    total: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Summary {
    pub fps: f32,
    pub mean_ms: f32,
    pub p95_ms: f32,
    pub p99_ms: f32,
    pub max_ms: f32,
}

impl FrameTimes {
    /// Adds one frame. Returns a summary and starts over when a second has been collected.
    pub fn record(&mut self, frame: Duration) -> Option<Summary> {
        self.samples.push(frame.as_secs_f32() * 1000.0);
        self.total += frame;
        if self.total < Duration::from_secs(1) {
            return None;
        }
        self.samples.sort_unstable_by(f32::total_cmp);
        let count = self.samples.len();
        // Nearest-rank percentile.
        let percentile = |p: usize| self.samples[(count * p).div_ceil(100) - 1];
        let seconds = self.total.as_secs_f32();
        let summary = Summary {
            fps: count as f32 / seconds,
            mean_ms: seconds * 1000.0 / count as f32,
            p95_ms: percentile(95),
            p99_ms: percentile(99),
            max_ms: percentile(100),
        };
        self.samples.clear();
        self.total = Duration::ZERO;
        Some(summary)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_covers_one_second() {
        let mut times = FrameTimes::default();
        for _ in 0..2 {
            for _ in 0..96 {
                assert_eq!(times.record(Duration::from_millis(5)), None);
            }
            for _ in 0..3 {
                assert_eq!(times.record(Duration::from_millis(20)), None);
            }
            let summary = times.record(Duration::from_millis(460)).unwrap();
            assert!((summary.fps - 100.0).abs() < 0.01);
            assert!((summary.mean_ms - 10.0).abs() < 0.001);
            assert_eq!((summary.p95_ms, summary.p99_ms), (5.0, 20.0));
            assert_eq!(summary.max_ms, 460.0);
        }
    }

    #[test]
    fn a_single_long_frame_is_a_summary() {
        let summary = FrameTimes::default()
            .record(Duration::from_secs(2))
            .unwrap();
        assert_eq!((summary.p95_ms, summary.max_ms), (2000.0, 2000.0));
    }
}
