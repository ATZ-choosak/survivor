//! Window lifecycle, input and the frame loop.

use std::{
    error::Error,
    sync::Arc,
    time::{Duration, Instant},
};

use glam::Vec3;
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{DeviceEvent, DeviceId, ElementState, KeyEvent, MouseButton, WindowEvent},
    event_loop::ActiveEventLoop,
    keyboard::{KeyCode, PhysicalKey},
    window::{CursorGrabMode, Fullscreen, Window, WindowId},
};
use worldgen::Heightmap;

use crate::{
    camera::{Camera, FlyKeys},
    cli::Options,
    render::{DrawStats, Renderer},
    stats::FrameTimes,
};

/// Height of the start camera above the spawn point.
const START_HEIGHT: f32 = 12.0;
/// Longest time one frame may move the camera, so that a stall does not make it jump.
const MAX_STEP: Duration = Duration::from_millis(100);

pub struct App {
    options: Options,
    map: Heightmap,
    /// When the program started, until the first frame has been shown.
    loading_since: Option<Instant>,
    running: Option<Running>,
    error: Option<Box<dyn Error>>,
}

struct Running {
    window: Arc<Window>,
    renderer: Renderer,
    camera: Camera,
    keys: FlyKeys,
    mouse_look: bool,
    last_frame: Instant,
    frame_times: FrameTimes,
}

impl App {
    pub fn new(options: Options, map: Heightmap, started: Instant) -> Self {
        Self {
            options,
            map,
            loading_since: Some(started),
            running: None,
            error: None,
        }
    }

    /// The error that stopped the event loop, if any.
    pub fn into_result(self) -> Result<(), Box<dyn Error>> {
        self.error.map_or(Ok(()), Err)
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, error: Box<dyn Error>) {
        self.error = Some(error);
        event_loop.exit();
    }

    fn start(&mut self, event_loop: &ActiveEventLoop) -> Result<(), Box<dyn Error>> {
        let running = Running::new(event_loop, &self.options, &self.map)?;
        if let Some(path) = &self.options.capture {
            let stats = running.renderer.capture(&running.camera, path)?;
            log::info!("saved {}: {stats:?}", path.display());
            event_loop.exit();
        } else {
            running.window.request_redraw();
            self.running = Some(running);
        }
        Ok(())
    }
}

impl Running {
    fn new(
        event_loop: &ActiveEventLoop,
        options: &Options,
        map: &Heightmap,
    ) -> Result<Self, Box<dyn Error>> {
        let window = Arc::new(
            event_loop.create_window(
                Window::default_attributes()
                    .with_title("Survivor")
                    .with_inner_size(LogicalSize::new(1280, 720))
                    .with_fullscreen(options.fullscreen.then_some(Fullscreen::Borderless(None)))
                    .with_visible(options.capture.is_none()),
            )?,
        );
        let renderer = pollster::block_on(Renderer::new(
            window.clone(),
            event_loop.owned_display_handle(),
            map,
            options.vsync,
        ))?;
        Ok(Self {
            window,
            renderer,
            camera: options.pose.unwrap_or_else(|| start_camera(map)),
            keys: FlyKeys::default(),
            mouse_look: false,
            last_frame: Instant::now(),
            frame_times: FrameTimes::default(),
        })
    }

    /// Captures or releases the cursor.
    fn set_mouse_look(&mut self, on: bool) {
        if on == self.mouse_look {
            return;
        }
        let grabbed = if on {
            self.window
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| self.window.set_cursor_grab(CursorGrabMode::Confined))
        } else {
            self.window.set_cursor_grab(CursorGrabMode::None)
        };
        if let Err(error) = grabbed {
            log::warn!("cannot change the cursor grab: {error}");
            if on {
                return;
            }
        }
        self.window.set_cursor_visible(!on);
        self.mouse_look = on;
    }

    /// Moves the camera and draws. Returns whether a frame was shown.
    fn frame(&mut self) -> Result<bool, Box<dyn Error>> {
        let now = Instant::now();
        let elapsed = now - self.last_frame;
        self.last_frame = now;
        self.keys
            .fly(&mut self.camera, elapsed.min(MAX_STEP).as_secs_f32());

        let Some(DrawStats { triangles, chunks }) = self.renderer.render(&self.camera)? else {
            return Ok(false);
        };
        if let Some(times) = self.frame_times.record(elapsed) {
            let line = format!(
                "{:.0} FPS, {:.2} ms (p95 {:.2}, p99 {:.2}, max {:.2}), {triangles} triangles, \
                 {chunks} chunks",
                times.fps, times.mean_ms, times.p95_ms, times.p99_ms, times.max_ms,
            );
            self.window.set_title(&format!("Survivor - {line}"));
            log::info!("{line}");
        }
        Ok(true)
    }
}

/// Above the spawn point, facing the middle of the island.
fn start_camera(map: &Heightmap) -> Camera {
    let ground = map.find_spawn_point().unwrap_or_else(|| {
        log::warn!("this island has no spawn point, starting at its centre");
        [0.0, map.height_at(0.0, 0.0).max(worldgen::SEA_LEVEL), 0.0]
    });
    Camera::facing(Vec3::from(ground) + Vec3::Y * START_HEIGHT, Vec3::ZERO)
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.running.is_none()
            && let Err(error) = self.start(event_loop)
        {
            self.fail(event_loop, error);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(running) = &mut self.running else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                running.renderer.resize(size);
                // Time spent minimized is not a frame.
                running.last_frame = Instant::now();
                running.window.request_redraw();
            }
            WindowEvent::Focused(false) => {
                // Key releases go to another window from here on.
                running.keys = FlyKeys::default();
                running.set_mouse_look(false);
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => running.set_mouse_look(true),
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(key),
                        state,
                        ..
                    },
                ..
            } => {
                if key == KeyCode::Escape {
                    running.set_mouse_look(false);
                }
                running.keys.set(key, state.is_pressed());
            }
            WindowEvent::RedrawRequested => match running.frame() {
                Ok(shown) => {
                    if shown && let Some(started) = self.loading_since.take() {
                        log::info!("first frame after {:.0?}", started.elapsed());
                    }
                    // A minimized window has nothing to draw; `Resized` restarts the loop.
                    if !running.renderer.is_minimized() {
                        running.window.request_redraw();
                    }
                }
                Err(error) => self.fail(event_loop, error),
            },
            _ => {}
        }
    }

    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        if let (Some(running), DeviceEvent::MouseMotion { delta }) = (&mut self.running, event)
            && running.mouse_look
        {
            running.camera.look(delta);
        }
    }
}
