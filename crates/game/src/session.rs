//! A running game without its window: the simulation, its clock and the view into it.

use std::time::Duration;

use glam::Vec3;
use sim::{
    BuildingKind, EntityId, GameEvent, GameState, GridCell, NoteId, PlayerAction, PlayerCommand,
    PlayerInput, Recipe, Rejection, Station, config, config::TICK_SECONDS,
};
use winit::keyboard::KeyCode;
use worldgen::Heightmap;

use crate::{
    aim::{self, Action},
    camera::Camera,
    clock::{MAX_FRAME, TickClock},
    collision::{self, Terrain},
    felling::Felling,
    gestures::Gestures,
    hotbar::Slot,
    input::{Click, Controls, Hotkey},
    lighting::start_at_hour,
    pilot::Pilot,
    world::Sites,
};

/// Height of the eyes above the feet.
const EYE_HEIGHT: f32 = 1.65;
/// The eyes stay at least this far above the ground, which keeps the near plane out of it.
const MIN_EYE_CLEARANCE: f32 = 0.3;

pub struct Session {
    state: GameState,
    clock: TickClock,
    controls: Controls,
    previous: Previous,
    /// Where the player looks; its position is unused. Follows the mouse every frame, while the
    /// simulation gets the heading once per tick.
    look: Camera,
    /// Debug camera. While it is set, the player stands still.
    fly: Option<Camera>,
    seconds: f64,
    /// What happened in the last [`Session::advance`]; reused between frames.
    events: Vec<GameEvent>,
    felling: Felling,
    gestures: Gestures,
    build: Option<BuildMode>,
    /// The station whose recipes the open crafting panel shows.
    crafting: Option<Station>,
    /// The recipe picked in the panel. It stays for the next time.
    chosen: Option<Recipe>,
    /// The page on the screen. The game stands still behind it.
    reading: Option<NoteId>,
    /// Plays instead of the user in a demonstration.
    pilot: Option<Pilot>,
    /// Waits for the next tick.
    command: Option<PlayerCommand>,
}

/// The building that a click places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuildMode {
    pub kind: BuildingKind,
    /// Quarter turns.
    pub rotation: u8,
}

impl BuildMode {
    /// Its place in the build menu.
    pub fn index(self) -> usize {
        (BuildingKind::ALL.iter())
            .position(|kind| *kind == self.kind)
            .unwrap_or(0)
    }
}

/// Where a click would place a building right now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ghost {
    pub kind: BuildingKind,
    pub rotation: u8,
    pub cell: GridCell,
    pub allowed: Result<(), Rejection>,
}

/// Positions one tick before the current state. Reuses its memory.
struct Previous {
    player: Vec3,
    enemies: Vec<(EntityId, Vec3)>,
    animals: Vec<(EntityId, Vec3)>,
    /// In the order of `GameState::bosses`.
    bosses: Vec<Vec3>,
}

impl Previous {
    fn new(state: &GameState) -> Self {
        let mut previous = Self {
            player: Vec3::ZERO,
            enemies: Vec::with_capacity(sim::config::WAVE_MAX as usize),
            animals: Vec::with_capacity(sim::config::ANIMALS),
            bosses: Vec::with_capacity(state.bosses.len()),
        };
        previous.update(state);
        previous
    }

    fn update(&mut self, state: &GameState) {
        self.player = state.player.position;
        self.enemies.clear();
        self.enemies
            .extend(state.enemies.iter().map(|enemy| (enemy.id, enemy.position)));
        self.animals.clear();
        self.animals
            .extend((state.animals.iter()).map(|animal| (animal.id, animal.position)));
        self.bosses.clear();
        self.bosses
            .extend(state.bosses.iter().map(|boss| boss.position));
    }
}

impl Session {
    /// Starts a new game, facing the middle of the island. With `fly` the view starts
    /// at that debug camera instead.
    pub fn new(map: &Heightmap, sites: &Sites, fly: Option<Camera>) -> Self {
        let mut state = GameState::new(map.config().seed, sites.spawn, sites.ship, |kind| {
            sites.boss(kind)
        });
        state.settle(&sites.places);
        state.scatter_resources(&Terrain(map));
        state.open_lairs();
        Self {
            look: Camera::facing(sites.spawn, Vec3::ZERO),
            fly,
            ..Self::resume(state)
        }
    }

    /// Goes on with a saved game. Its terrain must be the island of `world_seed`.
    pub fn resume(state: GameState) -> Self {
        Self {
            previous: Previous::new(&state),
            seconds: seconds_played(&state),
            // `sim` measures the heading to the left, the camera to the right.
            look: Camera::new(Vec3::ZERO, -state.player.yaw, 0.0),
            state,
            clock: TickClock::default(),
            controls: Controls::default(),
            fly: None,
            events: Vec::new(),
            felling: Felling::default(),
            gestures: Gestures::default(),
            build: None,
            crafting: None,
            chosen: None,
            reading: None,
            pilot: None,
            command: None,
        }
    }

    /// From now on the game plays itself.
    pub fn play_itself(&mut self) {
        self.pilot = Some(Pilot::default());
    }

    pub fn state(&self) -> &GameState {
        &self.state
    }

    /// Changes the game past its rules, to set up a situation for a capture or a test.
    pub fn arrange(&mut self, change: impl FnOnce(&mut GameState, &mut Camera)) {
        change(&mut self.state, &mut self.look);
        self.previous.update(&self.state);
    }

    /// Lets the player do the same thing for some ticks, for a capture.
    pub fn rehearse(&mut self, input: &PlayerInput, ticks: u32, map: &Heightmap) {
        for _ in 0..ticks {
            self.events.clear();
            self.state.step(input, &Terrain(map), &mut self.events);
            self.seconds += f64::from(TICK_SECONDS);
            self.felling.advance(self.seconds, map);
            self.gestures
                .advance(f64::from(TICK_SECONDS), self.state.player.action);
            for event in &self.events {
                self.felling.notice(event, &self.state, map);
                self.gestures.notice(event, self.state.player.action);
            }
        }
        self.previous.update(&self.state);
    }

    /// Lets the hands react to something that did not really happen, for a capture.
    pub fn report(&mut self, event: GameEvent) {
        self.gestures.notice(&event, self.state.player.action);
    }

    /// Notches, falling trees and chips.
    pub fn felling(&self) -> &Felling {
        &self.felling
    }

    /// What the hands do besides holding something.
    pub fn gestures(&self) -> &Gestures {
        &self.gestures
    }

    /// What happened in the last [`Self::advance`].
    pub fn events(&self) -> &[GameEvent] {
        &self.events
    }

    /// See [`start_at_hour`].
    pub fn start_at_hour(&mut self, hour: f32) {
        start_at_hour(&mut self.state, hour);
        self.seconds = seconds_played(&self.state);
    }

    /// Time played, running smoothly between ticks and on after the run has ended. Drives
    /// animation.
    pub fn seconds(&self) -> f64 {
        self.seconds
    }

    /// See [`Controls::set`].
    pub fn key(&mut self, key: KeyCode, pressed: bool, fresh: bool) {
        self.controls.set(key, pressed, fresh);
        if pressed
            && fresh
            && self.fly.is_none()
            && let Some(hotkey) = Hotkey::of(key)
        {
            self.hotkey(hotkey);
        }
    }

    fn hotkey(&mut self, hotkey: Hotkey) {
        match hotkey {
            Hotkey::BuildMode => {
                self.build = match self.build {
                    Some(_) => None,
                    None => Some(BuildMode {
                        // What is needed next, if it is a building.
                        kind: match self.state.goal() {
                            sim::Goal::Build(kind) => kind,
                            _ => BuildingKind::Fence,
                        },
                        rotation: 0,
                    }),
                }
            }
            Hotkey::Number(number) => match &mut self.build {
                Some(build) => {
                    // Within the row of the menu that shows the current building.
                    let row = build.index() / Slot::ALL.len();
                    if let Some(kind) = BuildingKind::ALL.get(row * Slot::ALL.len() + number) {
                        build.kind = *kind;
                    }
                }
                None => {
                    let slot = Slot::ALL.get(number);
                    if let Some(command) = slot.and_then(|slot| slot.press(&self.state)) {
                        self.command = Some(command);
                    }
                }
            },
            Hotkey::Step(step) => self.scroll(step),
            Hotkey::Rotate => {
                if let Some(build) = &mut self.build {
                    build.rotation = (build.rotation + 1) % 4;
                }
            }
            Hotkey::Flare => self.command = Some(PlayerCommand::Throw),
            Hotkey::Marker => {
                self.command = Some(match aim::marker(&self.state) {
                    Some(marker) => PlayerCommand::TakeMarker(marker.number),
                    None => PlayerCommand::PlantMarker,
                });
            }
            Hotkey::Journal => match self.reading {
                Some(_) => self.reading = None,
                // The last page found, which is the one that matters most.
                None => self.reading = self.state.notes.last().copied(),
            },
            Hotkey::Crafting => match self.crafting {
                Some(_) => self.close_panels(),
                None => self.open_crafting(self.nearest_station()),
            },
        }
    }

    /// See [`Controls::click`]. The click attacks, or builds in build mode.
    pub fn click(&mut self, cursor_captured: bool) -> Click {
        self.controls.click(cursor_captured)
    }

    /// Goes through the buildings in build mode.
    pub fn scroll(&mut self, step: i32) {
        if let Some(build) = &mut self.build {
            let count = BuildingKind::ALL.len() as i32;
            let next = (build.index() as i32 + step).rem_euclid(count);
            build.kind = BuildingKind::ALL[next as usize];
        }
    }

    /// The best station in reach, to begin with.
    fn nearest_station(&self) -> Station {
        let here = |station: &Station| self.state.has_station(*station, config::STATION_RANGE);
        (Station::ALL.into_iter())
            .filter(here)
            .max_by_key(|station| station.tier())
            .unwrap_or(Station::Campfire)
    }

    /// The station that the open crafting panel shows.
    pub fn crafting(&self) -> Option<Station> {
        self.crafting
    }

    #[cfg(test)]
    pub fn is_crafting(&self) -> bool {
        self.crafting.is_some()
    }

    /// The page that is open.
    pub fn reading(&self) -> Option<NoteId> {
        self.reading
    }

    pub fn read(&mut self, note: Option<NoteId>) {
        self.reading = note.filter(|note| self.state.notes.contains(note));
    }

    /// Opens the panel, or turns it to another station.
    pub fn open_crafting(&mut self, station: Station) {
        self.crafting = Some(station);
        let made_here = |recipe: &Recipe| recipe.spec().is_some_and(|s| s.station == station);
        if !self.chosen.as_ref().is_some_and(made_here) {
            self.chosen = Recipe::ALL.into_iter().find(made_here);
        }
    }

    /// Whether something is open that needs the cursor.
    pub fn has_panel(&self) -> bool {
        self.crafting.is_some() || self.reading.is_some()
    }

    pub fn close_panels(&mut self) {
        self.crafting = None;
        self.reading = None;
    }

    pub fn chosen(&self) -> Option<Recipe> {
        self.chosen
    }

    pub fn choose(&mut self, recipe: Recipe) {
        self.chosen = Some(recipe);
    }

    /// Carries this out at the next tick.
    pub fn order(&mut self, command: PlayerCommand) {
        self.command = Some(command);
    }

    /// Forgets held keys and unused presses, because their releases will not be seen.
    pub fn release_keys(&mut self) {
        self.controls = Controls::default();
    }

    /// Turns the active view by a raw mouse delta.
    pub fn look(&mut self, delta: (f64, f64)) {
        self.fly.as_mut().unwrap_or(&mut self.look).look(delta);
    }

    /// Switches between the player and a fly camera that starts from the player's view.
    pub fn toggle_fly(&mut self, map: &Heightmap) {
        self.fly = match self.fly {
            Some(_) => None,
            None => Some(self.view(map)),
        };
        // Space also flies up, which must not become a jump on return.
        self.controls.clear_presses();
    }

    /// Runs the ticks that are due after a frame of this length.
    pub fn advance(&mut self, frame: Duration, map: &Heightmap) {
        if let Some(camera) = &mut self.fly {
            camera.fly(
                self.controls.movement(),
                self.controls.vertical(),
                self.controls.fast(),
                frame.min(MAX_FRAME).as_secs_f32(),
            );
        }
        self.events.clear();
        if self.reading.is_some() {
            return;
        }
        self.seconds += frame.min(MAX_FRAME).as_secs_f64();
        for _ in 0..self.clock.advance(frame) {
            let input = self.input(map);
            self.previous.update(&self.state);
            self.state.step(&input, &Terrain(map), &mut self.events);
        }
        if self.pilot.is_some() {
            // The view turns smoothly to where the pilot already looks.
            let goal = Camera::new(Vec3::ZERO, -self.state.player.yaw, -0.12);
            let share = 1.0 - (-8.0 * frame.as_secs_f32()).exp();
            let turn = goal.yaw - self.look.yaw;
            self.look.yaw += turn.sin().atan2(turn.cos()) * share;
            self.look.pitch += (goal.pitch - self.look.pitch) * share;
        }
        self.felling.advance(self.seconds, map);
        self.gestures
            .advance(frame.min(MAX_FRAME).as_secs_f64(), self.state.player.action);
        for event in &self.events {
            self.felling.notice(event, &self.state, map);
            self.gestures.notice(event, self.state.player.action);
            if let GameEvent::NoteFound(note) = event
                && self.pilot.is_none()
            {
                self.reading = Some(*note);
            }
            match event {
                GameEvent::Damaged { .. } => log::debug!("{event:?}"),
                _ => log::info!("{event:?}"),
            }
        }
    }

    /// The input of the next tick.
    fn input(&mut self, map: &Heightmap) -> PlayerInput {
        // `sim` measures the heading to the left, the camera to the right.
        let yaw = -self.look.yaw;
        if self.fly.is_some() {
            return PlayerInput {
                yaw,
                ..Default::default()
            };
        }
        if let Some(pilot) = &mut self.pilot {
            return pilot.steer(&self.state, map);
        }
        let repair = self.controls.repair();
        let mut input = self.controls.take_input(yaw);
        input.pitch = self.look.pitch;
        let swinging = matches!(self.state.player.action, PlayerAction::Attack { .. });
        if swinging && matches!(self.command, Some(PlayerCommand::Hold(_))) {
            // The hands change over after this swing, and before another one.
            input.attack = false;
        } else {
            input.command = self.command.take();
        }
        if std::mem::take(&mut input.interact) {
            match aim::action(&self.view(map), &self.state, map) {
                Some(Action::Interact(_)) => input.interact = true,
                Some(Action::Repair(id, _)) => {
                    input.command.get_or_insert(PlayerCommand::Repair(id));
                }
                Some(Action::Tend(id, ..)) => {
                    input.command.get_or_insert(PlayerCommand::Tend(id));
                }
                Some(Action::Gather(patch, kind)) => {
                    (input.command).get_or_insert(PlayerCommand::Gather(patch, kind));
                }
                Some(Action::Open(station)) => self.open_crafting(station),
                None => {}
            }
        }
        if let Some(build) = self.build {
            let clicked = std::mem::take(&mut input.attack);
            if clicked && input.command.is_none() {
                input.command = Some(PlayerCommand::Build {
                    kind: build.kind,
                    cell: aim::cell(&self.view(map), map),
                    rotation: build.rotation,
                });
            }
        }
        if repair && input.command.is_none() {
            input.command = aim::building(&self.view(map), &self.state.buildings, map)
                .map(|building| PlayerCommand::Repair(building.id));
        }
        input
    }

    /// The building to preview, in build mode.
    pub fn ghost(&self, map: &Heightmap) -> Option<Ghost> {
        let BuildMode { kind, rotation } = self.build?;
        let cell = aim::cell(&self.view(map), map);
        Some(Ghost {
            kind,
            rotation,
            cell,
            allowed: self.state.can_build(kind, cell, &Terrain(map)),
        })
    }

    /// The camera to draw from now: the fly camera, or the player's eyes between two ticks.
    pub fn view(&self, map: &Heightmap) -> Camera {
        if let Some(camera) = self.fly {
            return camera;
        }
        let feet = between(
            self.previous.player,
            self.state.player.position,
            self.clock.fraction(),
        );
        let ground = collision::height(map, &self.state, feet.x, feet.z);
        let lowest = ground + MIN_EYE_CLEARANCE;
        Camera {
            position: feet.with_y((feet.y + EYE_HEIGHT).max(lowest)),
            ..self.look
        }
    }

    pub fn is_flying(&self) -> bool {
        self.fly.is_some()
    }

    /// Where an enemy is now, between two ticks.
    pub fn enemy_position(&self, enemy: &sim::Enemy) -> Vec3 {
        let previous = self.previous.enemies.iter().find(|(id, _)| *id == enemy.id);
        previous.map_or(enemy.position, |(_, before)| {
            between(*before, enemy.position, self.clock.fraction())
        })
    }

    pub fn animal_position(&self, animal: &sim::Animal) -> Vec3 {
        let previous = self
            .previous
            .animals
            .iter()
            .find(|(id, _)| *id == animal.id);
        previous.map_or(animal.position, |(_, before)| {
            between(*before, animal.position, self.clock.fraction())
        })
    }

    /// Where the boss at `index` in `GameState::bosses` is now, between two ticks.
    pub fn boss_position(&self, index: usize) -> Vec3 {
        let before = self.previous.bosses[index];
        between(
            before,
            self.state.bosses[index].position,
            self.clock.fraction(),
        )
    }
}

/// Nobody walks this far in a tick, so whoever did has gone through a door.
fn between(before: Vec3, now: Vec3, share: f32) -> Vec3 {
    if before.distance_squared(now) > 100.0 {
        now
    } else {
        before.lerp(now, share)
    }
}

fn seconds_played(state: &GameState) -> f64 {
    state.tick as f64 * f64::from(TICK_SECONDS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3Swizzles;
    use std::sync::LazyLock;

    use glam::Vec2;
    use sim::{
        DayPhase, ResourceKind, RunState, SupplyKind, ToolKind,
        config::{BODY_RADIUS, SHIP_HULL, SPRINT_SPEED, WALK_SPEED},
    };
    use worldgen::WorldConfig;

    const SECONDS: u64 = 8;

    /// Seeds 1, 2 and 3. Shared, because generating them takes longer than the tests.
    static ISLANDS: LazyLock<[Heightmap; 3]> = LazyLock::new(|| {
        [1, 2, 3].map(|seed| Heightmap::generate(&WorldConfig::with_seed(seed)).unwrap())
    });

    static SITES: LazyLock<[Sites; 3]> =
        LazyLock::new(|| [0, 1, 2].map(|i| Sites::find(&ISLANDS[i])));

    #[test]
    fn a_tool_chosen_during_a_swing_is_taken_after_it() {
        let map = &ISLANDS[0];
        let mut session = start(map, 0.0);
        session.arrange(|state, _| {
            let tools = &mut state.player.inventory.tools;
            tools.insert(ToolKind::Axe, sim::ToolTier::Wood);
            tools.insert(ToolKind::Spear, sim::ToolTier::Wood);
            state.player.held = Some(ToolKind::Spear);
            state.player.action = PlayerAction::Attack { ticks_left: 20 };
        });
        session.key(KeyCode::Digit1, true, true);
        let tick = Duration::from_secs(1) / 64;
        session.advance(tick, map);
        assert_eq!(session.state.player.held, Some(ToolKind::Spear));
        for _ in 0..30 {
            session.advance(tick, map);
        }
        assert_eq!(session.state.player.held, Some(ToolKind::Axe));
    }

    #[test]
    fn one_key_plants_a_marker_and_takes_it_back() {
        let tick = Duration::from_secs(1) / 64;
        for map in ISLANDS.iter() {
            let mut session = start(map, 0.0);
            session.arrange(|state, _| {
                let supplies = &mut state.player.inventory.supplies;
                supplies.insert(SupplyKind::Marker, 1);
            });
            for _ in 0..20 {
                session.advance(tick, map);
            }
            for (planted, left) in [(1, 0), (0, 1), (1, 0)] {
                session.key(KeyCode::KeyM, true, true);
                session.advance(tick, map);
                let state = &session.state;
                assert_eq!(state.markers.len(), planted);
                assert_eq!(state.player.inventory.supply(SupplyKind::Marker), left);
            }
        }
    }

    #[test]
    fn a_diver_reaches_a_sunken_ship_opens_its_chest_and_comes_up_alive() {
        let tick = Duration::from_secs(1) / 64;
        for map in ISLANDS.iter() {
            let mut session = start(map, 0.0);
            let kind = sim::LandmarkKind::SunkenShip;
            let mut chest = Vec3::ZERO;
            session.arrange(|state, _| {
                let ship = state.landmarks.iter().find(|l| l.kind == kind).unwrap();
                chest = ship.chest().extend(ship.position.y).xzy();
                // Behind the open stern, at the surface.
                let from = ship.place([0.0, 7.0]);
                state.player.position = Vec3::new(from.x, -1.5, from.y);
            });
            session.key(KeyCode::KeyW, true, false);
            for i in 0..64 * 20 {
                let eye = session.state.player.position + Vec3::Y * 1.6;
                let target = chest + Vec3::Y * 0.6;
                let way = (target - eye).normalize();
                session.look = Camera::new(eye, Camera::facing(eye, target).yaw, way.y.asin());
                if i % 16 == 0 {
                    session.key(KeyCode::KeyE, true, true);
                    session.key(KeyCode::KeyE, false, false);
                }
                session.advance(tick, map);
                if session.state.landmarks.iter().any(|l| l.searched) {
                    break;
                }
            }
            let seed = map.config().seed;
            let at = session.state.player.position;
            assert!(
                session.state.landmarks.iter().any(|l| l.searched),
                "{seed}: {at} {chest}"
            );
            session.key(KeyCode::KeyW, false, false);
            session.key(KeyCode::Space, true, true);
            for _ in 0..64 * 15 {
                session.advance(tick, map);
            }
            let player = &session.state.player;
            assert!(player.position.y > -2.6, "{seed}: {}", player.position);
            assert_eq!(player.hp, sim::config::PLAYER_MAX_HP, "{seed}");
        }
    }

    fn start(map: &Heightmap, yaw: f32) -> Session {
        let mut session = Session::new(map, &SITES[map.config().seed as usize - 1], None);
        session.look.yaw = yaw;
        session
    }

    /// Frame lengths that add up to exactly [`SECONDS`].
    fn frames(length: impl Fn(u64) -> Duration) -> Vec<Duration> {
        let mut left = Duration::from_secs(SECONDS);
        let mut frames = Vec::new();
        while !left.is_zero() {
            let frame = length(frames.len() as u64).min(left);
            left -= frame;
            frames.push(frame);
        }
        frames
    }

    /// 30, 64 and 144 FPS, and frames that jump around between 1 and 60 ms.
    fn frame_rates() -> [Vec<Duration>; 4] {
        let fps = |fps: u32| frames(move |_| Duration::from_secs(1) / fps);
        let irregular = frames(|i| Duration::from_micros(1_000 + i * 7_919 % 59_000));
        [fps(30), fps(64), fps(144), irregular]
    }

    fn headings() -> impl Iterator<Item = f32> {
        (0..16).map(|i| i as f32 * std::f32::consts::TAU / 16.0)
    }

    /// Whether a straight walk misses the ship and crosses only dry ground that is neither too steep to climb nor to
    /// stay on. Read from the terrain alone, so that a wrong result cannot hide a bad walk.
    fn is_open(map: &Heightmap, camera: &Camera, distance: f32) -> bool {
        let ship = SITES[map.config().seed as usize - 1].ship;
        let direction = camera.forward().with_y(0.0).normalize();
        (0..=(distance * 4.0) as u32).all(|i| {
            let at = camera.position + direction * (i as f32 / 4.0);
            let normal = map.normal_at(at.x, at.z);
            let slope = Vec2::new(normal[0], normal[2]).length() / normal[1];
            let keel = sim::keel(ship.xz(), at.xz());
            let clear_of_ship = at.xz().distance(keel) > SHIP_HULL + BODY_RADIUS + 0.1;
            slope < 0.8 && map.height_at(at.x, at.z) > 0.0 && clear_of_ship
        })
    }

    #[test]
    fn walking_is_equal_and_smooth_at_every_frame_rate() {
        for map in ISLANDS.iter() {
            let seed = map.config().seed;
            for (sprint, speed) in [(false, WALK_SPEED), (true, SPRINT_SPEED)] {
                // Stamina lasts for less than the whole test, so sprint for a shorter time.
                let measured = if sprint { 5.0 } else { SECONDS as f32 };
                let (mut open, mut climbed) = (0, 0.0f32);
                for yaw in headings() {
                    let camera = Camera::new(start(map, yaw).state.player.position, yaw, 0.0);
                    if !is_open(map, &camera, speed * SECONDS as f32) {
                        continue;
                    }
                    open += 1;
                    let ends = frame_rates().map(|frames| {
                        let mut session = start(map, yaw);
                        session.state.nodes.clear();
                        // Lets the player settle on the ground before moving.
                        session.advance(Duration::from_millis(125), map);
                        session.key(KeyCode::KeyW, true, true);
                        session.key(KeyCode::ShiftLeft, sprint, true);

                        let mut before = session.view(map).position;
                        let mut time = 0.0;
                        for frame in frames {
                            session.advance(frame, map);
                            let eye = session.view(map).position;
                            let step = eye - before;
                            before = eye;
                            time += frame.as_secs_f32();

                            let ground = map.height_at(eye.x, eye.z);
                            assert!((eye.y - ground - EYE_HEIGHT).abs() < 0.03, "bobbing");
                            // The view trails the ticks, so it starts to move one tick late.
                            if time - frame.as_secs_f32() > 0.02 && time < measured {
                                let expected = camera.forward() * speed * frame.as_secs_f32();
                                let error = (step - expected).with_y(0.0).length();
                                assert!(error < 5e-4, "uneven step: off by {error} m");
                                assert!(step.y.abs() <= step.with_y(0.0).length() + 1e-3);
                                climbed =
                                    climbed.max((eye.y - EYE_HEIGHT - camera.position.y).abs());
                            }
                        }
                        session.state.player.position
                    });
                    assert!(ends.iter().all(|&end| end == ends[0]), "{ends:?}");
                    if !sprint {
                        let distance = (ends[0] - camera.position).with_y(0.0).length();
                        assert!(
                            // Hundreds of metres from the middle of the map, each of the 512 steps is
                            // rounded to 0.06 mm.
                            (distance - speed * SECONDS as f32).abs() < 0.03,
                            "{distance}"
                        );
                    }
                }
                assert!(open >= 3, "seed {seed}: only {open} open walks");
                assert!(climbed > 2.0, "seed {seed}: the walks were flat");
            }
        }
    }

    #[test]
    fn nothing_puts_the_player_or_the_eyes_below_ground() {
        for map in ISLANDS.iter() {
            let seed = map.config().seed;
            let mut travelled = 0.0f32;
            for (run, yaw) in headings().enumerate() {
                let mut session = start(map, yaw);
                let begin = session.state.player.position;
                session.key(KeyCode::KeyW, true, true);
                session.key(KeyCode::ShiftLeft, run % 2 == 0, true);
                // A minute of running into cliffs, turning and jumping.
                for i in 0..3_000u64 {
                    if i % 40 == 0 {
                        session.key(KeyCode::Space, true, true);
                        session.look((((i * 31) % 500) as f64 - 250.0, 0.0));
                    }
                    session.advance(Duration::from_micros(1_000 + i * 7_919 % 38_000), map);
                    let feet = session.state.player.position;
                    assert!(feet.y >= map.height_at(feet.x, feet.z));
                    let eye = session.view(map).position;
                    assert!(eye.y >= map.height_at(eye.x, eye.z) + MIN_EYE_CLEARANCE);
                    travelled = travelled.max(feet.distance(begin));
                }
            }
            assert!(
                travelled > 100.0,
                "seed {seed}: only got {travelled} m away"
            );
        }
    }

    #[test]
    fn keys_move_relative_to_the_view() {
        let map = &ISLANDS[0];
        for yaw in [0.0, 1.0, -2.5] {
            let forward = Camera::new(Vec3::ZERO, yaw, 0.0).forward();
            let right = forward.cross(Vec3::Y);
            for (key, direction) in [
                (KeyCode::KeyW, forward),
                (KeyCode::KeyS, -forward),
                (KeyCode::KeyD, right),
                (KeyCode::KeyA, -right),
            ] {
                let mut session = start(map, yaw);
                let before = session.state.player.position;
                session.key(key, true, true);
                session.advance(Duration::from_millis(250), map);
                let moved = (session.state.player.position - before).with_y(0.0);
                assert!(moved.normalize().dot(direction) > 0.999, "{key:?} at {yaw}");
            }
        }
    }

    #[test]
    fn a_jump_waits_for_a_tick_and_happens_once() {
        let map = &ISLANDS[0];
        let mut session = start(map, 0.0);
        session.advance(Duration::from_millis(125), map);
        session.key(KeyCode::Space, true, true);
        session.key(KeyCode::Space, false, true);
        session.advance(Duration::from_millis(5), map);
        assert!(session.state.player.grounded, "no tick has run yet");

        let mut takeoffs = 0;
        for _ in 0..400 {
            let grounded = session.state.player.grounded;
            // Space stays down, and the system repeats it.
            session.key(KeyCode::Space, true, false);
            session.advance(Duration::from_millis(5), map);
            takeoffs += u32::from(grounded && !session.state.player.grounded);
        }
        assert_eq!(takeoffs, 1);
        assert!(session.state.player.grounded);
    }

    #[test]
    fn losing_focus_drops_held_keys_and_waiting_presses() {
        let map = &ISLANDS[0];
        let mut session = start(map, 0.0);
        session.advance(Duration::from_millis(125), map);
        let before = session.state.player.position;
        session.key(KeyCode::KeyW, true, true);
        session.key(KeyCode::Space, true, true);
        session.release_keys();
        session.advance(Duration::from_millis(250), map);
        assert_eq!(session.state.player.position, before);
    }

    #[test]
    fn flying_starts_at_the_eyes_and_leaves_the_player_alone() {
        let map = &ISLANDS[0];
        let mut session = start(map, 0.4);
        session.advance(Duration::from_millis(125), map);
        let eyes = session.view(map);
        session.toggle_fly(map);
        assert_eq!(session.view(map), eyes);

        session.key(KeyCode::Space, true, true);
        session.look((300.0, 50.0));
        session.advance(Duration::from_millis(250), map);
        assert!(session.view(map).position.y > eyes.position.y + 1.0);
        session.key(KeyCode::Space, false, true);

        session.toggle_fly(map);
        session.advance(Duration::from_millis(250), map);
        assert_eq!(session.view(map), eyes);
    }

    #[test]
    fn animation_time_never_runs_back_even_after_death() {
        let map = &ISLANDS[0];
        let mut session = start(map, 0.0);
        session.start_at_hour(18.0);
        let begin = session.seconds();
        // Nobody survives a night of standing still.
        for _ in 0..240 * 30 {
            let before = session.seconds();
            session.advance(Duration::from_millis(33), map);
            assert!((session.seconds() - before - 0.033).abs() < 1e-9);
        }
        assert_eq!(session.state.run, sim::RunState::Dead);
        assert!(session.seconds() > begin);
    }

    #[test]
    fn a_click_attacks_once_or_builds() {
        let map = &ISLANDS[0];
        let mut session = start(map, 0.0);
        session.advance(Duration::from_millis(125), map);
        assert_eq!(session.click(false), Click::CaptureCursor);
        session.advance(Duration::from_millis(50), map);
        assert_eq!(session.state.player.action, PlayerAction::Free);

        assert_eq!(session.click(true), Click::Used);
        session.advance(Duration::from_millis(50), map);
        assert!(matches!(
            session.state.player.action,
            PlayerAction::Attack { .. }
        ));
        session.advance(Duration::from_millis(250), map);
        session.advance(Duration::from_millis(250), map);
        session.advance(Duration::from_millis(250), map);
        assert_eq!(session.state.player.action, PlayerAction::Free);

        session.arrange(|state, look| {
            state
                .player
                .inventory
                .resources
                .extend([(ResourceKind::Wood, 9), (ResourceKind::Stone, 9)]);
            look.pitch = -0.5;
        });
        session.key(KeyCode::KeyB, true, true);
        // Another way, in case the ground is too steep.
        for _ in 0..16 {
            if session.ghost(map).unwrap().allowed.is_ok() {
                break;
            }
            session.look((200.0, 0.0));
        }
        let ghost = session.ghost(map).unwrap();
        session.click(true);
        session.advance(Duration::from_millis(50), map);
        assert_eq!(session.state.player.action, PlayerAction::Free);
        assert_eq!(session.state.buildings.len(), 1);
        assert_eq!(session.state.buildings[0].cell, ghost.cell);
        assert_eq!(
            session.ghost(map).unwrap().allowed,
            Err(Rejection::Occupied)
        );
    }

    #[test]
    fn hotkeys_work_without_a_tick_and_ignore_repeats() {
        let mut session = start(&ISLANDS[0], 0.0);
        session.key(KeyCode::Digit3, true, true);
        assert_eq!(session.build, None);
        session.key(KeyCode::KeyB, true, true);
        session.key(KeyCode::KeyB, true, false);
        // The first thing to build is a fire.
        assert_eq!(session.build.unwrap().kind, BuildingKind::Campfire);
        session.key(KeyCode::Digit3, true, true);
        assert_eq!(session.build.unwrap().kind, BuildingKind::ALL[2]);
        session.scroll(-3);
        assert_eq!(session.build.unwrap().index(), BuildingKind::ALL.len() - 1);
        session.key(KeyCode::KeyF, true, true);
        session.key(KeyCode::KeyR, true, true);
        let build = BuildMode {
            kind: BuildingKind::ALL[0],
            rotation: 1,
        };
        assert_eq!(session.build, Some(build));
        session.key(KeyCode::Tab, true, true);
        assert!(session.is_crafting());
        session.key(KeyCode::KeyB, true, true);
        assert_eq!(session.build, None);
    }

    #[test]
    fn a_resumed_game_looks_the_same_way() {
        let map = &ISLANDS[0];
        let mut session = start(map, 0.0);
        session.look((300.0, 0.0));
        session.advance(Duration::from_millis(125), map);
        let resumed = Session::resume(session.state.clone());
        let turned = resumed.view(map).forward().dot(session.view(map).forward());
        assert!(turned > 0.9999);
    }

    #[test]
    fn a_day_and_a_night_pass_without_a_window() {
        let map = &ISLANDS[1];
        let mut session = start(map, 0.0);
        assert!(!session.state.pickups.is_empty(), "nothing to find");
        let frame = Duration::from_micros(16_667);
        let (mut phases, mut waves, mut most) = (Vec::new(), 0, 0);
        let (mut found, mut built) = (0, 0);
        let mut i = 0u64;
        while session.state.day_night.day == 1 {
            i += 1;
            // Go from pickup to pickup, fight, dodge, build and craft with whatever there is.
            session.key(KeyCode::KeyW, i % 600 < 500, true);
            session.arrange(|state, look| {
                let feet = state.player.position;
                let distance = |at: Vec3| at.distance(feet);
                let nearest = state
                    .pickups
                    .iter()
                    .map(|pickup| pickup.position)
                    .min_by(|a, b| distance(*a).total_cmp(&distance(*b)));
                if let Some(at) = nearest {
                    look.yaw = Camera::facing(feet, at).yaw;
                }
                look.pitch = -0.5;
                state.player.hp = 100.0;
            });
            // A page may have been found, and the game waits while it is read.
            session.close_panels();
            if i.is_multiple_of(40) {
                session.key(KeyCode::KeyE, true, true);
                session.click(true);
            }
            if i.is_multiple_of(613) {
                session.key(KeyCode::KeyB, true, true);
                session.key(KeyCode::KeyC, true, true);
                session.key(KeyCode::KeyH, true, true);
                session.order(PlayerCommand::Craft(Recipe::Supply(SupplyKind::Bandage)));
            }
            session.advance(frame, map);
            for event in session.events() {
                match event {
                    GameEvent::PhaseChanged { phase, .. } => phases.push(*phase),
                    GameEvent::WaveStarted { .. } => waves += 1,
                    GameEvent::LootPickedUp(_) => found += 1,
                    GameEvent::BuildingPlaced { .. } => built += 1,
                    _ => {}
                }
            }
            most = most.max(session.state.enemies.len());
            for enemy in &session.state.enemies {
                let shown = session.enemy_position(enemy);
                assert!(shown.is_finite() && shown.distance(enemy.position) < 1.0);
            }
            if session.state.run == RunState::Dead {
                panic!("died although every wound was healed");
            }
        }
        assert_eq!(phases, [DayPhase::Night, DayPhase::Day]);
        assert_eq!(waves, 1);
        assert!(most > 0, "the night brought no enemies");
        assert!(found > 10 && built > 0, "found {found}, built {built}");
    }
}
