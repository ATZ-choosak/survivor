# Keelhaven

**Start with `docs/STATUS.md`: current state, decisions already made, commands and next steps. Update it when a milestone closes or a decision changes.**

The game was called Survivor until December 2026; the repository folder still is.

First-person 3D survival / base defense / boss raid in Rust, on wgpu 30 and winit 0.30 without a game engine. World, rendering, budgets and M milestones are in `docs/PLAN.md`; game rules and S milestones are in `docs/DESIGN.md`. Read the relevant section before starting work. Reply to the user in Thai; write code, comments and every text of the game in English, and add the Thai for each text to `crates/game/src/language/thai.rs`. The user manages the git repository: do not commit, push or re-initialise it unless they ask.

## Architecture

- `crates/worldgen` generates the island. Same seed and config must give bit-identical output at any thread count.
- `crates/sim` holds all game rules and saved state. Timers are whole ticks. Use enums with exhaustive `match`, without `_` arms, for kinds and states.
- `crates/game` holds the window, input, rendering and collision queries. It reads sim state and events, and changes the game only by passing `sim::PlayerInput` to a tick.
- Dependencies point `game -> sim` and `game -> worldgen` only. `sim` and `worldgen` never depend on each other or on wgpu, winit or egui.
- The heightmap is the only source of terrain height for meshes, collision and water.
- `art/` holds the FBX and PNG files that people edit; `tools/blender/cook.py` turns them into `crates/game/assets`. UI pieces and icons are PNG files read directly. Never regenerate a file that was edited by hand: see `art/README.md`.
- The simulation runs at a fixed 64 Hz. Rendering interpolates between ticks; look rotation updates every frame.

## Performance rules

- Create pipelines, buffers, textures and bind groups at load or resize, never per frame. Update existing buffers with `Queue::write_buffer`.
- No heap allocation in per-tick or per-frame hot loops; reuse buffers.
- Work over about 1 ms goes to load time or a worker thread, never a frame.
- Performance claims need a before/after measurement in a release build with the GTX 1050 selected.

## Pinned APIs

wgpu breaks its API every few months and remembered code is often wrong. Before using a call not already in this repo, check it in the pinned source under `~/.cargo/registry/src/*/wgpu-30.*/` and `wgpu-types-30.*/`. Stay on wgpu 30 until egui-wgpu supports a newer one.

## Conventions

- Pin dependency versions in the workspace `Cargo.toml`. Do not add a dependency without stating why.
- Do not build features outside the current milestone.
- Before reporting done, run `scripts/check.ps1` and report its real result.
