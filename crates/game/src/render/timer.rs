//! Measures how long the GPU works on a frame, on GPUs that can tell.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

const SIZE: u64 = 2 * size_of::<u64>() as u64;

/// What a device needs for a [`GpuTimer`].
pub const FEATURES: wgpu::Features =
    wgpu::Features::TIMESTAMP_QUERY.union(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS);

/// Times one frame after another, skipping those that start before the last result is back.
pub struct GpuTimer {
    queries: wgpu::QuerySet,
    resolved: wgpu::Buffer,
    readback: wgpu::Buffer,
    phase: Phase,
    /// Set once the result can be read.
    mapped: Arc<AtomicBool>,
    milliseconds_per_tick: f64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Idle,
    /// This frame is being timed.
    Recording,
    Waiting,
}

impl GpuTimer {
    /// `None` if the device was made without [`FEATURES`].
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(FEATURES) {
            return None;
        }
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("frame timer"),
                size: SIZE,
                usage,
                mapped_at_creation: false,
            })
        };
        Some(Self {
            queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("frame timer"),
                ty: wgpu::QueryType::Timestamp,
                count: 2,
            }),
            resolved: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            readback: buffer(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ),
            phase: Phase::Idle,
            mapped: Arc::default(),
            milliseconds_per_tick: f64::from(queue.get_timestamp_period()) / 1e6,
        })
    }

    pub fn begin(&mut self, encoder: &mut wgpu::CommandEncoder) {
        if self.phase == Phase::Idle {
            encoder.write_timestamp(&self.queries, 0);
            self.phase = Phase::Recording;
        }
    }

    pub fn end(&self, encoder: &mut wgpu::CommandEncoder) {
        if self.phase == Phase::Recording {
            encoder.write_timestamp(&self.queries, 1);
            encoder.resolve_query_set(&self.queries, 0..2, &self.resolved, 0);
            encoder.copy_buffer_to_buffer(&self.resolved, 0, &self.readback, 0, SIZE);
        }
    }

    /// Call after submitting the frame. Returns the milliseconds of an earlier frame when they
    /// arrive.
    pub fn collect(&mut self, device: &wgpu::Device) -> Option<f32> {
        if self.phase == Phase::Recording {
            let mapped = self.mapped.clone();
            self.readback
                .map_async(wgpu::MapMode::Read, .., move |result| {
                    if result.is_ok() {
                        mapped.store(true, Ordering::Release);
                    }
                });
            self.phase = Phase::Waiting;
        }
        // Errors here also show up when the next frame is drawn.
        let _ = device.poll(wgpu::PollType::Poll);
        if self.phase != Phase::Waiting || !self.mapped.swap(false, Ordering::Acquire) {
            return None;
        }
        let ticks = {
            let bytes = self.readback.get_mapped_range(..).ok()?;
            let ticks: [u64; 2] = bytemuck::pod_read_unaligned(&bytes);
            ticks
        };
        self.readback.unmap();
        self.phase = Phase::Idle;
        // Some drivers restart their clock now and then.
        let elapsed = ticks[1].checked_sub(ticks[0])?;
        Some((elapsed as f64 * self.milliseconds_per_tick) as f32)
    }
}
