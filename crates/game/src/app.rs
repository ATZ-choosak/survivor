//! Window lifecycle, input and the frame loop.

use std::{error::Error, sync::Arc, time::Instant};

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
    cli::Options,
    render::{DrawStats, Renderer},
    session::{Session, spawn_point},
    stats::FrameTimes,
};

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
    session: Session,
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
            let view = running.session.view(&self.map);
            let session = &running.session;
            let stats =
                running
                    .renderer
                    .capture(&view, session.state(), session.seconds(), path)?;
            let [x, y, z] = view.position.to_array();
            log::info!(
                "saved {}: {stats:?}, camera {:.1} m above ground",
                path.display(),
                y - self.map.height_at(x, z)
            );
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
        let mut session = Session::new(map, spawn_point(map), options.pose);
        if let Some(hour) = options.time {
            session.start_at_hour(hour);
        }
        Ok(Self {
            window,
            renderer,
            session,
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

    /// Advances the game and draws. Returns whether a frame was shown.
    fn frame(&mut self, map: &Heightmap) -> Result<bool, Box<dyn Error>> {
        let now = Instant::now();
        let elapsed = now - self.last_frame;
        self.last_frame = now;
        self.session.advance(elapsed, map);

        let Some(DrawStats {
            triangles,
            chunks,
            shadow_triangles,
        }) = self.renderer.render(
            &self.session.view(map),
            self.session.state(),
            self.session.seconds(),
        )?
        else {
            return Ok(false);
        };
        if let Some(times) = self.frame_times.record(elapsed) {
            let line = format!(
                "{:.0} FPS, {:.2} ms (p95 {:.2}, p99 {:.2}, max {:.2}), {triangles} triangles, \
                 {chunks} chunks, {shadow_triangles} in shadow maps",
                times.fps, times.mean_ms, times.p95_ms, times.p99_ms, times.max_ms,
            );
            let state = self.session.state();
            let position = state.player.position;
            let line = format!(
                "{line}, player at {:.1} {:.1} {:.1}, day {} {:?} {:.0}%",
                position.x,
                position.y,
                position.z,
                state.day_night.day,
                state.day_night.phase,
                state.day_night.progress() * 100.0,
            );
            self.window.set_title(&format!("Survivor - {line}"));
            log::info!("{line}");
        }
        Ok(true)
    }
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
                running.session.release_keys();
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
                        repeat,
                        ..
                    },
                is_synthetic,
                ..
            } => {
                let pressed = state.is_pressed();
                // Synthetic presses report keys that were down before the window got focus.
                let fresh = !repeat && !is_synthetic;
                match key {
                    KeyCode::Escape => running.set_mouse_look(false),
                    KeyCode::F1 if pressed && fresh => running.session.toggle_fly(&self.map),
                    _ => running.session.key(key, pressed, fresh),
                }
            }
            WindowEvent::RedrawRequested => match running.frame(&self.map) {
                Ok(shown) => {
                    if shown && let Some(started) = self.loading_since.take() {
                        log::info!("first frame after {} ms", started.elapsed().as_millis());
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
            running.session.look(delta);
        }
    }
}
