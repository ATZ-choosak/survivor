//! Window, input, rendering and collision queries. Game rules live in the `sim` crate.

mod aim;
mod app;
mod auto_quality;
mod camera;
mod cli;
mod clock;
mod collision;
mod input;
mod lighting;
mod pacing;
mod render;
mod scenes;
mod screens;
mod session;
mod settings;
mod shapes;
mod stats;
mod storage;
mod ui;
mod world;

use std::{env, error::Error, time::Instant};

use winit::event_loop::EventLoop;

fn main() -> Result<(), Box<dyn Error>> {
    let started = Instant::now();
    // egui warns about sRGB windows, which it handles and which the world needs.
    let filter = "warn,egui_wgpu::renderer=error,survivor=info";
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or(filter)).init();

    let options = cli::Options::parse(env::args().skip(1))?;
    let event_loop = EventLoop::new()?;
    let mut app = app::App::new(options, started);
    event_loop.run_app(&mut app)?;
    app.into_result()
}
