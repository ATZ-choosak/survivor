//! A running game without its window: the simulation, its clock and the view into it.

use std::time::Duration;

use glam::Vec3;
use sim::{BossKind, GameEvent, GameState, PlayerInput, config::TICK_SECONDS};
use winit::keyboard::KeyCode;
use worldgen::{Heightmap, SEA_LEVEL};

use crate::{
    camera::Camera,
    clock::{MAX_FRAME, TickClock},
    collision::Terrain,
    input::Controls,
    lighting::start_at_hour,
};

/// Height of the eyes above the feet.
const EYE_HEIGHT: f32 = 1.65;
/// The eyes stay at least this far above the ground, which keeps the near plane out of it.
const MIN_EYE_CLEARANCE: f32 = 0.3;

pub struct Session {
    state: GameState,
    clock: TickClock,
    controls: Controls,
    /// Player position one tick before the current state.
    previous_position: Vec3,
    /// Where the player looks; its position is unused. Follows the mouse every frame, while the
    /// simulation gets the heading once per tick.
    look: Camera,
    /// Debug camera. While it is set, the player stands still.
    fly: Option<Camera>,
    seconds: f64,
    /// Reused between frames.
    events: Vec<GameEvent>,
}

impl Session {
    /// Starts at `spawn`, facing the middle of the island. With `fly` the view starts
    /// at that debug camera instead.
    pub fn new(map: &Heightmap, spawn: Vec3, fly: Option<Camera>) -> Self {
        let state = GameState::new(
            map.config().seed,
            spawn,
            placeholder_ship_position(map, spawn),
            |kind| placeholder_boss_position(map, spawn, kind),
        );
        Self {
            previous_position: state.player.position,
            state,
            clock: TickClock::default(),
            controls: Controls::default(),
            look: Camera::facing(spawn, Vec3::ZERO),
            fly,
            seconds: 0.0,
            events: Vec::new(),
        }
    }

    pub fn state(&self) -> &GameState {
        &self.state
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
        self.seconds += frame.min(MAX_FRAME).as_secs_f64();
        for _ in 0..self.clock.advance(frame) {
            // `sim` measures the heading to the left, the camera to the right.
            let yaw = -self.look.yaw;
            let input = if self.fly.is_some() {
                PlayerInput {
                    yaw,
                    ..Default::default()
                }
            } else {
                self.controls.take_input(yaw)
            };
            self.previous_position = self.state.player.position;
            self.state.step(&input, &Terrain(map), &mut self.events);
        }
        for event in self.events.drain(..) {
            log::info!("{event:?}");
        }
    }

    /// The camera to draw from now: the fly camera, or the player's eyes between two ticks.
    pub fn view(&self, map: &Heightmap) -> Camera {
        if let Some(camera) = self.fly {
            return camera;
        }
        let feet = self
            .previous_position
            .lerp(self.state.player.position, self.clock.fraction());
        let lowest = map.height_at(feet.x, feet.z) + MIN_EYE_CLEARANCE;
        Camera {
            position: feet.with_y((feet.y + EYE_HEIGHT).max(lowest)),
            ..self.look
        }
    }
}

fn seconds_played(state: &GameState) -> f64 {
    state.tick as f64 * f64::from(TICK_SECONDS)
}

/// Where a new game starts. Scans the whole map, so call it at load time only.
pub fn spawn_point(map: &Heightmap) -> Vec3 {
    map.find_spawn_point()
        .unwrap_or_else(|| {
            log::warn!("this island has no spawn point, starting at its centre");
            [0.0, map.height_at(0.0, 0.0), 0.0]
        })
        .into()
}

/// Placeholder until ships have a real place: a few metres from the player.
fn placeholder_ship_position(map: &Heightmap, spawn: Vec3) -> Vec3 {
    on_ground(map, spawn + Vec3::new(8.0, 0.0, 0.0))
}

/// Placeholder until zones exist: on the way from the spawn point to the middle of the island.
fn placeholder_boss_position(map: &Heightmap, spawn: Vec3, kind: BossKind) -> Vec3 {
    let way = match kind {
        BossKind::WreckWarden => 0.4,
        BossKind::CoralGolem => 0.7,
        BossKind::IslandLord => 1.0,
    };
    on_ground(map, spawn.lerp(Vec3::ZERO, way))
}

fn on_ground(map: &Heightmap, at: Vec3) -> Vec3 {
    at.with_y(map.height_at(at.x, at.z).max(SEA_LEVEL))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::LazyLock;

    use glam::Vec2;
    use sim::config::{SPRINT_SPEED, WALK_SPEED};
    use worldgen::WorldConfig;

    const SECONDS: u64 = 8;

    /// Seeds 1, 2 and 3. Shared, because generating them takes longer than the tests.
    static ISLANDS: LazyLock<[Heightmap; 3]> = LazyLock::new(|| {
        [1, 2, 3].map(|seed| Heightmap::generate(&WorldConfig::with_seed(seed)).unwrap())
    });

    static SPAWNS: LazyLock<[Vec3; 3]> =
        LazyLock::new(|| [0, 1, 2].map(|i| spawn_point(&ISLANDS[i])));

    fn start(map: &Heightmap, yaw: f32) -> Session {
        let mut session = Session::new(map, SPAWNS[map.config().seed as usize - 1], None);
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

    /// Whether a straight walk crosses only dry ground that is neither too steep to climb nor to
    /// stay on. Read from the terrain alone, so that a wrong result cannot hide a bad walk.
    fn is_open(map: &Heightmap, camera: &Camera, distance: f32) -> bool {
        let direction = camera.forward().with_y(0.0).normalize();
        (0..=(distance * 4.0) as u32).all(|i| {
            let at = camera.position + direction * (i as f32 / 4.0);
            let normal = map.normal_at(at.x, at.z);
            let slope = Vec2::new(normal[0], normal[2]).length() / normal[1];
            slope < 0.8 && map.height_at(at.x, at.z) > 0.0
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
                            (distance - speed * SECONDS as f32).abs() < 0.01,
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
    fn placeholders_stand_on_dry_land() {
        for map in ISLANDS.iter() {
            let seed = map.config().seed;
            let state = start(map, 0.0).state;
            let bosses = state.bosses.iter().map(|boss| boss.position);
            for at in bosses.chain([state.shipyard.position]) {
                assert_eq!(at.y, map.height_at(at.x, at.z), "seed {seed}: {at}");
            }
        }
    }
}
