//! Maps the time of day to the light in the world. Plain maths, no GPU.
//!
//! Everything follows from the height of the sun, which moves in a circle through day and night
//! without a jump. That makes sunrise and sunset mirror images and keeps the light continuous
//! where one phase of the day turns into the next.

use std::f32::consts::PI;

use glam::Vec3;
use sim::{DayPhase, GameState};

/// How far the sun's path leans south from straight overhead, so it peaks at 55 degrees.
const SUN_PATH_TILT: f32 = 35f32.to_radians();

const NOON_SUN: Vec3 = Vec3::new(1.25, 1.175, 1.025);
const LOW_SUN: Vec3 = Vec3::new(1.25, 0.60, 0.24);
const MOON: Vec3 = Vec3::new(0.10, 0.135, 0.21);

/// Light for one moment. Colors are linear RGB.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lighting {
    /// Unit vector towards the sun, also while it is below the horizon. The moon is opposite.
    pub to_sun: Vec3,
    /// Unit vector towards whichever of sun and moon is up; it casts the shadows. Jumps when
    /// they swap, at which point `light` is black.
    pub to_light: Vec3,
    /// Color and strength of the light from `to_light`.
    pub light: Vec3,
    /// Color of the visible disc of the sun.
    pub sun_disc: Vec3,
    pub sky: SkyColors,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkyColors {
    pub zenith: Vec3,
    /// At eye level; also the fog.
    pub horizon: Vec3,
    /// Added around the sun.
    pub glow: Vec3,
    /// Ambient light on surfaces facing up and down.
    pub sky_light: Vec3,
    pub ground_light: Vec3,
}

/// Sky colors by height of the sun (the sine of its elevation), lowest first.
const SKY: [(f32, SkyColors); 5] = [
    (
        -0.30,
        SkyColors {
            zenith: Vec3::new(0.0035, 0.0065, 0.018),
            horizon: Vec3::new(0.011, 0.019, 0.040),
            glow: Vec3::ZERO,
            sky_light: Vec3::new(0.032, 0.045, 0.080),
            ground_light: Vec3::new(0.014, 0.017, 0.025),
        },
    ),
    (
        -0.12,
        SkyColors {
            zenith: Vec3::new(0.012, 0.024, 0.070),
            horizon: Vec3::new(0.085, 0.070, 0.105),
            glow: Vec3::new(0.30, 0.10, 0.03),
            sky_light: Vec3::new(0.065, 0.075, 0.12),
            ground_light: Vec3::new(0.026, 0.026, 0.033),
        },
    ),
    (
        0.0,
        SkyColors {
            zenith: Vec3::new(0.050, 0.10, 0.26),
            horizon: Vec3::new(0.36, 0.25, 0.24),
            glow: Vec3::new(0.62, 0.24, 0.05),
            sky_light: Vec3::new(0.15, 0.16, 0.22),
            ground_light: Vec3::new(0.060, 0.055, 0.052),
        },
    ),
    (
        0.16,
        SkyColors {
            zenith: Vec3::new(0.085, 0.21, 0.50),
            horizon: Vec3::new(0.46, 0.49, 0.54),
            glow: Vec3::new(0.40, 0.22, 0.07),
            sky_light: Vec3::new(0.25, 0.30, 0.39),
            ground_light: Vec3::new(0.11, 0.10, 0.085),
        },
    ),
    (
        0.45,
        SkyColors {
            zenith: Vec3::new(0.095, 0.26, 0.60),
            horizon: Vec3::new(0.40, 0.60, 0.80),
            glow: Vec3::new(0.14, 0.11, 0.07),
            sky_light: Vec3::new(0.30, 0.38, 0.50),
            ground_light: Vec3::new(0.14, 0.13, 0.11),
        },
    ),
];

impl Lighting {
    /// In the lairs, where neither sun nor moon gets to. Just enough to guess where the walls are.
    pub fn underground() -> Self {
        let dark = Vec3::new(0.0012, 0.0016, 0.0022);
        Self {
            to_sun: Vec3::NEG_Y,
            to_light: Vec3::Y,
            light: Vec3::ZERO,
            sun_disc: Vec3::ZERO,
            sky: SkyColors {
                zenith: dark,
                horizon: dark,
                glow: Vec3::ZERO,
                sky_light: Vec3::new(0.013, 0.016, 0.022),
                ground_light: Vec3::new(0.007, 0.008, 0.010),
            },
        }
    }

    /// `progress` is how far through `phase` the game is, from 0 to 1. The sun rises in the
    /// east (+X) at the start of the day and sets in the west at its end.
    pub fn at(phase: DayPhase, progress: f32) -> Self {
        let half_turns = match phase {
            DayPhase::Day => progress,
            DayPhase::Night => 1.0 + progress,
        };
        let (up, east) = (half_turns * PI).sin_cos();
        let to_sun = Vec3::new(east, up * SUN_PATH_TILT.cos(), up * SUN_PATH_TILT.sin());
        let height = to_sun.y;

        // Both lights fade to nothing at the horizon, so swapping them there is invisible.
        let warmth = 1.0 - smoothstep(0.0, 0.40, height);
        let sun_color = NOON_SUN.lerp(LOW_SUN, warmth);
        let (to_light, light) = if height >= 0.0 {
            (to_sun, sun_color * smoothstep(0.0, 0.10, height))
        } else {
            (-to_sun, MOON * smoothstep(0.0, 0.25, -height))
        };
        Self {
            to_sun,
            to_light,
            light,
            sun_disc: sun_color,
            sky: SkyColors::at(height),
        }
    }
}

impl Lighting {
    /// The same moment below a closed layer of clouds. `thick` runs from 0 to 1.
    pub fn overcast(self, thick: f32) -> Self {
        let gray = |color: Vec3, tint: Vec3, share: f32| {
            let bright = color.dot(Vec3::new(0.25, 0.60, 0.15));
            color.lerp(tint * bright, share * thick)
        };
        let cloud = Vec3::new(0.95, 1.0, 1.07);
        Self {
            light: self.light * (1.0 - 0.80 * thick),
            sun_disc: self.sun_disc * (1.0 - thick),
            sky: SkyColors {
                zenith: gray(self.sky.zenith, cloud * 1.25, 0.9),
                horizon: gray(self.sky.horizon, cloud * 0.80, 0.9),
                glow: self.sky.glow * (1.0 - 0.9 * thick),
                sky_light: gray(self.sky.sky_light, cloud, 0.8),
                ground_light: self.sky.ground_light,
            },
            ..self
        }
    }

    /// The same moment under the trees of the forest, see [`crate::meadow::forest_at`]. The sky is
    /// pale and has no color of its own, and less of it reaches the ground.
    pub fn misty(self, forest: f32) -> Self {
        let bright = |color: Vec3| color.dot(Vec3::new(0.25, 0.60, 0.15));
        let pale = Vec3::new(0.955, 1.03, 0.915);
        let above = self.to_light.y.max(0.0).sqrt();
        let mist = pale * (1.22 * bright(self.sky.horizon)) + self.light * (0.09 * above);
        // The low sun still colors it a little.
        let mist = mist.lerp(self.sky.horizon, 0.18);
        let shade = Vec3::new(0.92, 1.0, 0.88);
        // At night the little light there is comes from everywhere.
        let night = 1.0 - smoothstep(0.08, 0.17, bright(self.sky.sky_light));
        Self {
            light: self.light * (1.0 + 0.45 * forest),
            sun_disc: self.sun_disc * (1.0 - 0.80 * forest),
            sky: SkyColors {
                zenith: self.sky.zenith.lerp(mist * 0.86, 0.96 * forest),
                horizon: self.sky.horizon.lerp(mist, forest),
                glow: self.sky.glow.lerp(self.light * 0.42, 0.8 * forest),
                sky_light: (self.sky.sky_light).lerp(
                    shade * bright(self.sky.sky_light) * (1.10 + 0.8 * night),
                    forest,
                ),
                ground_light: (self.sky.ground_light)
                    .lerp(shade * bright(self.sky.ground_light) * 0.62, forest),
            },
            ..self
        }
    }
}

impl SkyColors {
    fn at(sun_height: f32) -> Self {
        let above = SKY.partition_point(|&(height, _)| height < sun_height);
        if above == 0 {
            return SKY[0].1;
        }
        let (low_height, low) = SKY[above - 1];
        let Some(&(high_height, high)) = SKY.get(above) else {
            return low;
        };
        let t = (sun_height - low_height) / (high_height - low_height);
        Self {
            zenith: low.zenith.lerp(high.zenith, t),
            horizon: low.horizon.lerp(high.horizon, t),
            glow: low.glow.lerp(high.glow, t),
            sky_light: low.sky_light.lerp(high.sky_light, t),
            ground_light: low.ground_light.lerp(high.ground_light, t),
        }
    }
}

fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Moves a new game to a time on a 24-hour clock, where the day phase runs from 6 to 18. The
/// tide moves along as if the game had been played until then. For captures and testing.
pub fn start_at_hour(state: &mut GameState, hour: f32) {
    let since_sunrise = (hour - 6.0).rem_euclid(24.0);
    let (phase, progress) = if since_sunrise < 12.0 {
        (DayPhase::Day, since_sunrise / 12.0)
    } else {
        (DayPhase::Night, since_sunrise / 12.0 - 1.0)
    };
    // The last tick of a phase already belongs to the next one.
    let duration = phase.duration_ticks();
    let elapsed = ((progress * duration as f32) as u32).min(duration - 1);
    state.start_at(phase, elapsed);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything the renderer uses, with the light as an amount per direction, because a
    /// direction without light does not matter.
    fn values(l: &Lighting) -> [Vec3; 11] {
        [
            l.to_sun,
            l.sun_disc,
            l.to_light * l.light.x,
            l.to_light * l.light.y,
            l.to_light * l.light.z,
            l.light,
            l.sky.zenith,
            l.sky.horizon,
            l.sky.glow,
            l.sky.sky_light,
            l.sky.ground_light,
        ]
    }

    fn difference(a: &Lighting, b: &Lighting) -> f32 {
        let pairs = values(a).into_iter().zip(values(b));
        pairs
            .map(|(a, b)| (a - b).abs().max_element())
            .fold(0.0, f32::max)
    }

    #[test]
    fn phases_meet_without_a_jump_in_both_directions() {
        for (ending, starting) in [
            (DayPhase::Day, DayPhase::Night),
            (DayPhase::Night, DayPhase::Day),
        ] {
            let jump = difference(&Lighting::at(ending, 1.0), &Lighting::at(starting, 0.0));
            assert!(jump < 1e-5, "{ending:?} to {starting:?}: {jump}");
        }
    }

    #[test]
    fn light_changes_gradually_over_a_whole_cycle() {
        let mut before = Lighting::at(DayPhase::Night, 1.0);
        for phase in [DayPhase::Day, DayPhase::Night] {
            let ticks = phase.duration_ticks();
            for tick in 0..=ticks {
                let now = Lighting::at(phase, tick as f32 / ticks as f32);
                let step = difference(&before, &now);
                // Less than one step of an 8-bit display per tick.
                assert!(step < 1.0 / 256.0, "{phase:?} {tick}: {step}");
                assert!((now.to_sun.length() - 1.0).abs() < 1e-5);
                assert!(now.to_light.y >= -1e-6, "light from below the horizon");
                before = now;
            }
        }
    }

    #[test]
    fn mist_takes_the_blue_out_of_the_sky_and_comes_gradually() {
        for hour in 0..24 {
            let phase = if hour < 12 {
                DayPhase::Day
            } else {
                DayPhase::Night
            };
            let clear = Lighting::at(phase, (hour % 12) as f32 / 12.0);
            assert_eq!(clear.misty(0.0), clear);
            let sky = clear.misty(1.0).sky;
            let blue = |color: Vec3| color.z / color.y;
            assert!(blue(sky.horizon) < blue(clear.sky.horizon), "{hour}");
            // Moonlight keeps some of it.
            let most = if phase == DayPhase::Day { 1.0 } else { 1.3 };
            assert!(blue(sky.horizon) < most, "{hour}: {}", sky.horizon);
            let brighter = sky.horizon.y / clear.sky.horizon.y;
            assert!((0.7..2.0).contains(&brighter), "{hour}: {brighter}");
            for i in 0..100 {
                let at = |i: i32| clear.misty(i as f32 / 100.0);
                assert!(difference(&at(i), &at(i + 1)) < 0.03);
            }
        }
    }

    #[test]
    fn dawn_mirrors_dusk() {
        for i in 0..=20 {
            let progress = i as f32 / 20.0;
            for phase in [DayPhase::Day, DayPhase::Night] {
                let (a, b) = (
                    Lighting::at(phase, progress),
                    Lighting::at(phase, 1.0 - progress),
                );
                assert!((a.to_sun.x + b.to_sun.x).abs() < 1e-5);
                assert!((a.sky.horizon - b.sky.horizon).abs().max_element() < 1e-5);
                assert!((a.light - b.light).abs().max_element() < 1e-5);
            }
        }
    }

    #[test]
    fn nights_are_dark_but_never_black() {
        let brightness = |l: &Lighting| (l.light * l.to_light.y + l.sky.sky_light).element_sum();
        let noon = brightness(&Lighting::at(DayPhase::Day, 0.5));
        let midnight = Lighting::at(DayPhase::Night, 0.5);
        assert!(brightness(&midnight) < noon * 0.2);
        for i in 0..=100 {
            let night = Lighting::at(DayPhase::Night, i as f32 / 100.0);
            assert!(brightness(&night) >= noon * 0.04, "too dark at {i}%");
        }
        assert!(midnight.light.z > midnight.light.x, "moonlight is blue");
    }

    #[test]
    fn sky_keys_are_sorted_and_reached() {
        assert!(SKY.is_sorted_by(|a, b| a.0 < b.0));
        assert_eq!(Lighting::at(DayPhase::Night, 0.5).sky, SKY[0].1);
        assert_eq!(Lighting::at(DayPhase::Day, 0.5).sky, SKY[4].1);
    }

    #[test]
    fn hours_map_to_phases_and_ticks() {
        let mut state = GameState::new(1, Vec3::ZERO, Vec3::ZERO, |_| Vec3::ZERO);
        let day = u64::from(DayPhase::Day.duration_ticks());
        let night = u64::from(DayPhase::Night.duration_ticks());
        for (hour, phase, progress, tick) in [
            (6.0, DayPhase::Day, 0.0, 0),
            (12.0, DayPhase::Day, 0.5, day / 2),
            (0.0, DayPhase::Night, 0.5, day + night / 2),
            (3.0, DayPhase::Night, 0.75, day + night * 3 / 4),
        ] {
            start_at_hour(&mut state, hour);
            assert_eq!(state.day_night.phase, phase, "{hour}");
            assert_eq!(state.day_night.progress(), progress, "{hour}");
            assert_eq!(state.tick, tick, "{hour}");
        }
        // The next tick is the first of the night, with everything that happens then.
        start_at_hour(&mut state, 18.0);
        assert_eq!(state.tick, day - 1);
        for hour in [5.99999, 17.99999] {
            start_at_hour(&mut state, hour);
            assert!(state.day_night.progress() < 1.0);
        }
    }
}
