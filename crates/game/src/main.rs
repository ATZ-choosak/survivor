//! Window, input, rendering and collision queries. Game rules live in the `sim` crate.

mod app;
mod camera;
mod cli;
mod clock;
mod collision;
mod input;
mod lighting;
mod render;
mod session;
mod stats;

use std::{env, error::Error, time::Instant};

use winit::event_loop::EventLoop;
use worldgen::{Heightmap, WorldConfig};

fn main() -> Result<(), Box<dyn Error>> {
    let started = Instant::now();
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("warn,survivor=info"),
    )
    .init();

    let options = cli::Options::parse(env::args().skip(1))?;
    let map = Heightmap::generate(&WorldConfig {
        high_tide: sim::config::TIDE_AMPLITUDE,
        ..WorldConfig::with_seed(options.seed)
    })?;
    log::info!(
        "island {} generated in {} ms",
        options.seed,
        started.elapsed().as_millis()
    );

    let event_loop = EventLoop::new()?;
    let mut app = app::App::new(options, map, started);
    event_loop.run_app(&mut app)?;
    app.into_result()
}
