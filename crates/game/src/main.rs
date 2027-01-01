//! Window, input, rendering and collision queries. Game rules live in the `sim` crate.

// Without this, starting the game from the desktop opens a console window beside it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod aim;
mod app;
mod audio;
mod auto_quality;
mod book;
mod burrows;
mod camera;
mod cli;
mod clock;
mod collision;
mod cutscene;
mod felling;
mod figures;
mod flora;
mod gestures;
mod hotbar;
mod input;
mod language;
mod lighting;
mod meadow;
mod models;
mod pacing;
mod pilot;
mod props;
mod render;
mod ripples;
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

/// Makes messages appear in the terminal that a release build was started from, if any.
#[cfg(all(windows, not(debug_assertions)))]
#[allow(unsafe_code)]
fn attach_console() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(process: u32) -> i32;
    }
    const PARENT: u32 = u32::MAX;
    // SAFETY: the signature is that of the Windows API, and the call has no preconditions. It
    // only fails if there is no console, which is fine. Redirected output stays redirected.
    unsafe { AttachConsole(PARENT) };
}

/// The name of the game.
const TITLE: &str = "Keelhaven";

fn main() -> Result<(), Box<dyn Error>> {
    let started = Instant::now();
    #[cfg(all(windows, not(debug_assertions)))]
    attach_console();
    // egui warns about sRGB windows, which it handles and which the world needs.
    let filter = "warn,egui_wgpu::renderer=error,keelhaven=info";
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or(filter)).init();

    let options = cli::Options::parse(env::args().skip(1))?;
    let event_loop = EventLoop::new()?;
    let mut app = app::App::new(options, started);
    event_loop.run_app(&mut app)?;
    app.into_result()
}
