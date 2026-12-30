//! The sea: one plane at the tide level. The shader does the rest.

use std::{f32::consts::TAU, fmt::Write};

use super::{Layer, PipelineBuilder, WAVE_PERIOD};
use crate::settings::WaterQuality;

struct Wave {
    /// Radians from the +X axis.
    heading: f32,
    /// Metres.
    length: f32,
    /// The largest slope.
    steepness: f32,
}

const fn wave(heading: f32, length: f32, steepness: f32) -> Wave {
    Wave {
        heading,
        length,
        steepness,
    }
}

/// Longest first, so that leaving out the last ones loses the least.
const WAVES: [Wave; 11] = [
    wave(0.10, 23.0, 0.030),
    wave(-0.55, 15.7, 0.034),
    wave(0.62, 10.9, 0.036),
    wave(-0.18, 7.3, 0.040),
    wave(1.05, 5.1, 0.042),
    wave(-0.92, 3.7, 0.044),
    wave(0.33, 2.61, 0.046),
    wave(-1.35, 1.83, 0.046),
    wave(1.48, 1.31, 0.046),
    wave(-0.41, 0.93, 0.046),
    wave(0.80, 0.64, 0.042),
];
const GRAVITY: f32 = 9.81;

/// Number of waves drawn.
pub fn wave_count(quality: WaterQuality) -> usize {
    match quality {
        WaterQuality::Simple => 5,
        WaterQuality::Full => WAVES.len(),
    }
}

/// The shader, with everything about the waves that never changes worked out beforehand.
pub fn shader() -> String {
    let count = WAVES.len();
    let (mut waves, mut cycles, mut left_out) = (String::new(), String::new(), String::new());
    for wave in &WAVES {
        let (y, x) = wave.heading.sin_cos();
        let k = TAU / wave.length;
        // The animation repeats, so every wave has to come round a whole number of times.
        let rounds = ((GRAVITY * k).sqrt() * WAVE_PERIOD as f32 / TAU).round();
        // Direction, wave number and steepness.
        let steepness = wave.steepness;
        let _ = writeln!(waves, "    vec4<f32>({x:?}, {y:?}, {k:?}, {steepness:?}),");
        let _ = write!(cycles, "{rounds:?}, ");
    }
    for drawn in 0..=count {
        let variance = |wave: &Wave| 0.5 * wave.steepness * wave.steepness;
        let sum: f32 = WAVES[drawn..].iter().map(variance).sum();
        let _ = write!(left_out, "{:.9}, ", sum.max(0.0));
    }
    format!(
        "const WAVE_PERIOD = {WAVE_PERIOD:.1};\n\
         const WAVES = array<vec4<f32>, {count}>(\n{waves});\n\
         const CYCLES = array<f32, {count}>({cycles});\n\
         const LEFT_OUT = array<f32, {}>({left_out});\n{}{}{}",
        count + 1,
        super::BED,
        super::RIPPLES,
        include_str!("shaders/water.wgsl")
    )
}

pub struct Water {
    pipeline: wgpu::RenderPipeline,
}

impl Water {
    pub fn new(device: &wgpu::Device, pipelines: &PipelineBuilder) -> Self {
        Self {
            pipeline: pipelines.build(
                device,
                "water",
                &shader(),
                &[],
                // Not culled, so the surface also shows from below.
                wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    ..Default::default()
                },
                Layer::Transparent,
            ),
        }
    }

    /// Expects the globals bind group to be set, and the terrain to be drawn.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.draw(0..4, 0..1);
    }
}
