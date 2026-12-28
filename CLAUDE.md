# Survivor

First-person 3D game in Rust: Bevy 0.20.1, Avian 0.8. Scope, budgets and milestones are in `docs/PLAN.md`; read the relevant section before starting work. Reply to the user in Thai; write code and comments in English. This project does not use git: do not run `git init` or commit.

## Architecture

- `crates/worldgen` is pure Rust. It must never depend on Bevy or Avian. Same seed and config must give bit-identical output at any thread count.
- `crates/game` holds one Bevy plugin per feature folder. `main.rs` only starts the app.
- Dependencies point `game -> worldgen` only. `player` and `world` share data through components and resources, never by calling each other's systems.
- The heightmap is the only source of terrain height for meshes, colliders and water.
- Simulation runs in `FixedUpdate`; look rotation and presentation run every frame. Gameplay reads `PlayerIntent`, never raw input.

## Performance rules

- No per-frame heap allocation, mesh generation or asset creation in gameplay systems. Reuse mesh and material handles.
- Work over about 1 ms goes to load time or a task pool, never a frame.
- Use change detection and query filters instead of scanning every entity.
- Performance claims need a before/after measurement in a release build with the GTX 1050 selected.

## Bevy API

Bevy changes every release and remembered APIs are often wrong. Before using an API you have not already seen in this repo, check it in the pinned source under `~/.cargo/registry/src/*/bevy_*-0.20.1/`. Known 0.20 changes: shaders with imports or conditionals are WESL (`.wesl`, `import a::b;`, `@if(X)`), and observers use `On<Add<T>>`.

## Conventions

- Pin dependency versions in the workspace `Cargo.toml`. Do not add a dependency without stating why.
- Do not build features outside the current milestone.
- Before reporting done, run `scripts/check.ps1` (created in M0) and report its real result.
