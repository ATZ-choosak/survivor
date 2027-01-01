//! Window lifecycle, input, and the frame loop that ties the game to its menus.

use std::{
    error::Error,
    hash::{BuildHasher, RandomState},
    mem,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

use glam::Vec3;
use sim::{DayPhase, GameEvent, GameState, PlayerCommand};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalPosition},
    event::{
        DeviceEvent, DeviceId, KeyEvent, MouseButton, MouseScrollDelta, StartCause, WindowEvent,
    },
    event_loop::{ActiveEventLoop, ControlFlow},
    keyboard::{KeyCode, PhysicalKey},
    window::{CursorGrabMode, Fullscreen, Window, WindowId},
};

use crate::{
    aim,
    audio::{Audio, Cue},
    auto_quality::{AutoQuality, FrameCost},
    book::Chapter,
    camera::Camera,
    cli::{Options, StillScreen},
    collision::Terrain,
    cutscene::{Cutscene, Shot},
    input::Click,
    pacing::{Pacer, effective_limit},
    render::{CAPTURE_SIZE, Renderer, Scene, Shown},
    scenes,
    screens::{Action, Origin, Purpose, Screen},
    session::Session,
    settings::{Level, Preset, Settings},
    shapes::{Actors, Shapes},
    stats::{FrameTimes, Summary},
    storage::{Loaded, Storage},
    ui::{Command, Feed, GameView, Model, Problem, SaveInfo, Ui},
    world::{Generated, Loader, World},
};

/// The island behind the menu when there is no saved game, and of test runs.
const DEFAULT_SEED: u32 = 1;
/// Time of day behind the menu.
const BACKDROP_HOUR: f32 = 6.35;
/// When a new game begins. At sunrise itself it is too dark to find anything.
const FIRST_HOUR: f32 = 7.0;

/// How long the screens after a game ignore their buttons.
const END_SCREEN_DELAY: Duration = Duration::from_millis(600);

pub struct App {
    options: Options,
    /// When the program started, until the first frame has been shown.
    loading_since: Option<Instant>,
    running: Option<Running>,
    error: Option<Box<dyn Error>>,
}

/// Which game begins once the island is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Start {
    /// None, only a view of the island behind the menu.
    Backdrop,
    New,
    Saved,
    /// As the command line says.
    Test,
}

struct Running {
    window: Arc<Window>,
    renderer: Renderer,
    ui: Ui,
    audio: Audio,
    options: Options,

    settings: Settings,
    /// The settings that are in effect; compared with `settings` after every frame.
    applied: Settings,
    /// Vsync and fullscreen as stored, in case the command line overrides them for this run.
    stored_window: (bool, bool),
    auto: AutoQuality,
    /// `None` in test runs, and without a user folder.
    storage: Option<Storage>,
    /// The game that `Continue` goes back to.
    saved: Option<GameState>,
    problems: Vec<Problem>,

    screen: Screen,
    screen_since: Instant,
    start: Start,
    loader: Option<Loader>,
    world: Option<World>,
    session: Option<Session>,
    /// How the game in `session` begins, until it does.
    cutscene: Option<Cutscene>,
    feed: Feed,

    // Reused between frames.
    shapes: Shapes,
    commands: Vec<Command>,
    cues: Vec<Cue>,
    /// The text in the seed field.
    seed: String,

    mouse_look: bool,
    last_frame: Instant,
    /// Seconds that menus were shown over a moving world.
    idle_seconds: f64,
    frame_times: FrameTimes,
    summary: Option<Summary>,
    pacer: Pacer,
    /// How long the display shows one frame, in milliseconds.
    refresh_ms: f32,
    /// Since when the frame limit is holding back the next frame.
    waiting_since: Option<Instant>,
}

impl App {
    pub fn new(options: Options, started: Instant) -> Self {
        Self {
            options,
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
        // The game may still be worth saving.
        if let Some(running) = &mut self.running {
            running.close();
        }
        self.error = Some(error);
        event_loop.exit();
    }

    fn start(&mut self, event_loop: &ActiveEventLoop) -> Result<(), Box<dyn Error>> {
        if let Some(path) = self.options.capture.clone() {
            capture(event_loop, &self.options, &path)?;
            event_loop.exit();
        } else {
            let running = Running::new(event_loop, &self.options)?;
            running.window.request_redraw();
            self.running = Some(running);
        }
        Ok(())
    }
}

/// The settings of a test run.
fn test_settings(options: &Options) -> Settings {
    Settings {
        // Fixed, so that measurements and captures can be compared.
        preset: options.quality.unwrap_or(Preset::Fixed(Level::High)),
        language: options.language,
        ..Default::default()
    }
}

/// Where automatic quality starts before anything has been measured.
fn first_level(device: wgpu::DeviceType) -> Level {
    match device {
        wgpu::DeviceType::DiscreteGpu => Level::High,
        wgpu::DeviceType::VirtualGpu | wgpu::DeviceType::Other => Level::Medium,
        wgpu::DeviceType::IntegratedGpu | wgpu::DeviceType::Cpu => Level::Low,
    }
}

fn create_window(
    event_loop: &ActiveEventLoop,
    fullscreen: bool,
    visible: bool,
) -> Result<Arc<Window>, winit::error::OsError> {
    let attributes = Window::default_attributes()
        .with_title(crate::TITLE)
        .with_inner_size(LogicalSize::new(1280, 720))
        .with_fullscreen(fullscreen.then_some(Fullscreen::Borderless(None)))
        .with_visible(visible);
    event_loop.create_window(attributes).map(Arc::new)
}

/// A new game as the test options describe it.
fn test_session(world: &World, options: &Options) -> Session {
    let mut session = Session::new(&world.map, &world.sites, options.pose);
    if let Some(hour) = options.time {
        session.start_at_hour(hour);
    }
    if options.demo.is_some() {
        session.play_itself();
    }
    if let Some(scene) = options.scene {
        scenes::arrange(&mut session, &world.map, scene);
    }
    session
}

/// The camera behind the main menu, which hardly moves.
fn backdrop_camera(world: &World, seconds: f64) -> Camera {
    // The ship on the beach against the rising sun, as if somebody sat in the sand and looked.
    let ship = world.sites.ship;
    let inland = (-ship).with_y(0.0).normalize_or(Vec3::X);
    let turn = 1.0 + 0.05 * (seconds * 0.05).sin() as f32;
    let (sin, cos) = turn.sin_cos();
    let way = Vec3::new(
        inland.x * cos - inland.z * sin,
        0.0,
        inland.x * sin + inland.z * cos,
    );
    let mut position = ship + way * 14.0;
    position.y = world.map.height_at(position.x, position.z).max(0.5) + 1.5;
    let mut camera = Camera::facing(position, ship);
    // Aside and up a little, because the menu covers the left.
    camera.yaw -= 0.24;
    camera.pitch = 0.05 + 0.006 * (seconds * 0.31).sin() as f32;
    camera
}

/// Draws the one frame that the options describe into a file.
fn capture(
    event_loop: &ActiveEventLoop,
    options: &Options,
    path: &Path,
) -> Result<(), Box<dyn Error>> {
    let mut settings = test_settings(options);
    let window = create_window(event_loop, false, false)?;
    let mut renderer = pollster::block_on(Renderer::new(
        window,
        event_loop.owned_display_handle(),
        settings.vsync,
        settings.quality(Level::High),
    ))?;
    let auto = first_level(renderer.device_type());
    renderer.set_quality(settings.quality(auto));

    let seed = options.seed.unwrap_or(DEFAULT_SEED);
    let Generated {
        world,
        mesh,
        meadow,
    } = Generated::new(seed)?;
    renderer.set_island(&world.map, mesh, meadow)?;
    let mut session = test_session(&world, options);

    let screen = match options.screen {
        None => None,
        Some(StillScreen::Loading) => Some(Screen::Loading(Purpose::Play)),
        Some(StillScreen::Menu) => Some(Screen::MainMenu),
        Some(StillScreen::New) => Some(Screen::NewGame),
        Some(StillScreen::Credits) => Some(Screen::Credits),
        Some(StillScreen::Settings) => Some(Screen::Settings(Origin::MainMenu)),
        Some(StillScreen::Hud) => Some(Screen::Playing),
        Some(StillScreen::Craft) => {
            if session.book().is_none() {
                session.open_book(Chapter::Tools);
            }
            Some(Screen::Playing)
        }
        Some(StillScreen::Pause) => Some(Screen::Paused),
        Some(StillScreen::Dead) => Some(Screen::Dead),
        Some(StillScreen::Escaped) => Some(Screen::Escaped),
        Some(StillScreen::Intro) => Some(Screen::Intro),
        Some(StillScreen::Outro) => Some(Screen::Outro),
        Some(StillScreen::Note) => {
            session.arrange(|state, _| state.notes.extend(sim::NoteId::ALL.into_iter().take(4)));
            session.key(KeyCode::KeyJ, true, true);
            Some(Screen::Playing)
        }
    };
    let behind_menu = matches!(
        screen,
        Some(
            Screen::MainMenu
                | Screen::NewGame
                | Screen::Credits
                | Screen::Settings(Origin::MainMenu)
        )
    );
    if behind_menu && options.time.is_none() {
        session.start_at_hour(BACKDROP_HOUR);
    }
    let camera = if behind_menu && options.pose.is_none() {
        backdrop_camera(&world, 0.0)
    } else {
        session.view(&world.map)
    };

    let ghost = session.ghost(&world.map);
    let seconds = session.seconds();
    let mut shapes = Shapes::default();
    let hands = screen.is_none_or(Screen::has_unfinished_game);
    let map = &world.map;
    let mut cutscene = match screen {
        Some(Screen::Intro) => Some(Cutscene::opening(&session, map)),
        Some(Screen::Outro | Screen::Escaped) => Some(Cutscene::ending(&session, map)),
        _ => None,
    };
    if let Some(cutscene) = &mut cutscene {
        cutscene.skip_to(options.moment);
    }
    let shot = cutscene.as_ref().map(|cutscene| cutscene.shot(map));
    let (stage, camera, seconds) = match (&cutscene, &shot) {
        (Some(cutscene), Some(shot)) => {
            let stage = cutscene.stage(&session);
            let seconds = stage.seconds() + f64::from(options.moment);
            (stage, shot.camera, seconds)
        }
        _ => (&session, camera, seconds),
    };
    let actors = Actors::new(shot.as_ref().map(|shot| &shot.staging), hands);
    shapes.collect(stage, &camera, ghost.as_ref(), map, seconds, actors);
    let mut ui = Ui::new(None, renderer.max_texture_side());
    let mut feed = Feed::default();
    feed.update(&example_events(session.state()), 0.0);
    let overlay = match screen {
        None => Default::default(),
        Some(screen) => ui.still(
            CAPTURE_SIZE,
            Model {
                screen,
                settings: &mut settings,
                auto,
                save: Some(SaveInfo { day: 3, seed }),
                seed: &mut seed.to_string(),
                problems: &[],
                game: Some(GameView {
                    session: &session,
                    camera: &camera,
                    sites: &world.sites,
                    ghost: ghost.as_ref(),
                    aimed: aim::aimed(&camera, session.state(), &world.map),
                    action: aim::action(&camera, session.state(), &world.map),
                    feed: &feed,
                    map,
                }),
                shot,
                frame_times: None,
                commands: &mut Vec::new(),
            },
        ),
    };
    let scene = Scene {
        camera: &camera,
        state: stage.state(),
        seconds,
        shapes: &shapes,
        ground: map.height_at(camera.position.x, camera.position.z),
        felling: session.felling(),
        ripples: session.ripples(),
    };
    let loading = matches!(screen, Some(Screen::Loading(_)));
    let stats = renderer.capture((!loading).then_some(scene), overlay, path)?;
    let [x, y, z] = camera.position.to_array();
    log::info!(
        "saved {}: {stats:?}, camera {:.1} m above ground",
        path.display(),
        y - world.map.height_at(x, z)
    );
    Ok(())
}

/// Messages for captures of the HUD.
fn example_events(state: &GameState) -> [GameEvent; 3] {
    use sim::{Loot, Rejection, ResourceKind};
    let day = state.day_night.day;
    [
        match state.day_night.phase {
            DayPhase::Day => GameEvent::PhaseChanged {
                day,
                phase: DayPhase::Day,
            },
            DayPhase::Night => GameEvent::WaveStarted { day },
        },
        GameEvent::LootPickedUp(Loot::Resource {
            kind: ResourceKind::Wood,
            amount: 2,
        }),
        GameEvent::CommandRejected(Rejection::NotEnoughResources),
    ]
}

impl Running {
    fn new(event_loop: &ActiveEventLoop, options: &Options) -> Result<Self, Box<dyn Error>> {
        let mut problems = Vec::new();
        let mut storage = None;
        let mut saved = None;
        let mut settings = test_settings(options);
        if !options.is_test() {
            settings = Settings::default();
            storage = Storage::for_user();
            match &mut storage {
                None => problems.push(Problem::NoFolder),
                Some(storage) => {
                    match storage.load_settings() {
                        Loaded::Missing => {}
                        Loaded::Ready(loaded) => settings = loaded,
                        Loaded::Broken(broken) => {
                            problems.push(Problem::SettingsUnreadable(broken));
                        }
                    }
                    match storage.load_game() {
                        Loaded::Missing => {}
                        Loaded::Ready(state) => saved = Some(state),
                        Loaded::Broken(broken) => problems.push(Problem::SaveUnreadable(broken)),
                    }
                }
            }
        }
        let stored_window = (settings.vsync, settings.fullscreen);
        settings.vsync &= options.vsync;
        settings.fullscreen |= options.fullscreen;

        let window = create_window(event_loop, settings.fullscreen, true)?;
        let mut renderer = pollster::block_on(Renderer::new(
            window.clone(),
            event_loop.owned_display_handle(),
            settings.vsync,
            settings.quality(Level::Low),
        ))?;
        let auto = AutoQuality::new(first_level(renderer.device_type()));
        renderer.set_quality(settings.quality(auto.level()));
        let ui = Ui::new(Some(&window), renderer.max_texture_side());

        let (start, purpose) = if options.is_test() {
            let story = options.film() == Some(StillScreen::Intro);
            let purpose = if story { Purpose::Story } else { Purpose::Play };
            (Start::Test, purpose)
        } else {
            (Start::Backdrop, Purpose::Backdrop)
        };
        let mut audio = Audio::start();
        audio.set_volume(settings.volume);
        let seed = match &saved {
            Some(state) => state.world_seed,
            None => options.seed.unwrap_or(DEFAULT_SEED),
        };
        Ok(Self {
            refresh_ms: refresh_ms(&window),
            window,
            renderer,
            ui,
            audio,
            options: options.clone(),
            applied: settings.clone(),
            stored_window,
            settings,
            auto,
            storage,
            saved,
            problems,
            screen: Screen::Loading(purpose),
            screen_since: Instant::now(),
            start,
            loader: Some(Loader::start(seed)),
            world: None,
            session: None,
            cutscene: None,
            feed: Feed::default(),
            shapes: Shapes::default(),
            commands: Vec::new(),
            cues: Vec::new(),
            seed: random_seed().to_string(),
            mouse_look: false,
            last_frame: Instant::now(),
            idle_seconds: 0.0,
            frame_times: FrameTimes::default(),
            summary: None,
            pacer: Pacer::default(),
            waiting_since: None,
        })
    }

    /// Captures or releases the cursor.
    fn set_mouse_look(&mut self, on: bool) {
        if on == self.mouse_look {
            return;
        }
        if on {
            // The grab holds the cursor where it is, and clicks must not reach another window.
            let size = self.window.inner_size();
            let middle = PhysicalPosition::new(size.width / 2, size.height / 2);
            if let Err(error) = self.window.set_cursor_position(middle) {
                log::warn!("cannot move the cursor into the window: {error}");
            }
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

    /// Whether the mouse belongs to the game and not to a menu or panel.
    fn mouse_is_for_game(&self) -> bool {
        self.screen.is_playing() && !self.session.as_ref().is_some_and(Session::has_panel)
    }

    fn act(&mut self, action: Action) {
        let before = self.screen;
        self.screen = before.after(action);
        if self.screen == before {
            return;
        }
        log::debug!("{before:?} -> {:?}", self.screen);
        // Whatever was held or measured belongs to the last screen.
        self.auto.interrupt();
        if let Some(session) = &mut self.session {
            session.release_keys();
        }
        // A test run may start in the background, where grabbing the cursor would be rude.
        let grab = self.mouse_is_for_game() && self.start != Start::Test && self.window.has_focus();
        self.set_mouse_look(grab);
        self.screen_since = Instant::now();
        if before == Screen::Intro || before == Screen::Escaped {
            self.cutscene = None;
            // What happened in there is no news for the game.
            self.audio.forget();
        }
        // Whatever happens during the pause, this much is safe.
        if self.screen == Screen::Paused && before == Screen::Playing && self.start != Start::Test {
            self.save_game();
        }
        if matches!(before, Screen::Settings(_)) {
            self.store_settings();
        }
    }

    fn store_settings(&mut self) {
        let mut settings = self.settings.clone();
        // What the command line asked for is only meant for this run.
        if !self.options.vsync && !settings.vsync {
            settings.vsync = self.stored_window.0;
        }
        if self.options.fullscreen && settings.fullscreen {
            settings.fullscreen = self.stored_window.1;
        }
        if let Some(storage) = &mut self.storage
            && let Err(error) = storage.save_settings(&settings)
        {
            log::error!("cannot save the settings: {error}");
            self.report_failed_save(&error);
        }
    }

    fn report_failed_save(&mut self, error: &std::io::Error) {
        self.problems
            .retain(|problem| !matches!(problem, Problem::SaveFailed(_)));
        self.problems.push(Problem::SaveFailed(error.to_string()));
    }

    /// Makes the current game the one that `Continue` goes back to.
    fn save_game(&mut self) {
        let Some(session) = &self.session else {
            return;
        };
        let start = Instant::now();
        let state = session.state();
        self.saved = Some(state.clone());
        if let Some(storage) = &mut self.storage
            && let Err(error) = storage.save_game(state)
        {
            log::error!("cannot save the game: {error}");
            self.report_failed_save(&error);
        }
        log::info!("saving held up the frame for {:?}", start.elapsed());
    }

    /// Puts the saved game out of the way. `label` becomes part of its new name. Returns whether
    /// that worked; if not, the save is still where it was.
    fn retire_save(&mut self, label: &str) -> bool {
        if let Some(storage) = &mut self.storage
            && let Err(error) = storage.retire_game(label)
        {
            log::error!("cannot rename the save: {error}");
            self.report_failed_save(&error);
            return false;
        }
        self.saved = None;
        true
    }

    /// Saves what is worth saving before the program ends.
    fn close(&mut self) {
        if self.screen.has_unfinished_game() && self.start != Start::Test {
            self.save_game();
        }
        if !self.options.is_test() {
            self.store_settings();
        }
        if let Some(storage) = &mut self.storage
            && let Err(error) = storage.finish()
        {
            log::error!("cannot save the game: {error}");
        }
    }

    /// Leads to a game on the island of `seed`, which may have to be made first.
    fn begin(&mut self, start: Start, seed: u32) {
        self.problems.clear();
        self.start = start;
        self.act(match start {
            Start::New => Action::StartStory,
            Start::Backdrop | Start::Saved | Start::Test => Action::StartGame,
        });
        let ready = self
            .world
            .as_ref()
            .is_some_and(|world| world.map.config().seed == seed);
        if ready {
            self.enter_world();
        } else {
            self.session = None;
            self.loader = Some(Loader::start(seed));
        }
    }

    /// Starts the game that was waiting for its island.
    fn enter_world(&mut self) {
        // Only now is it certain that there will be a new game to replace the old one.
        let refused = self.start == Start::New && !self.retire_save("previous");
        if refused {
            self.start = Start::Backdrop;
        }
        let Some(world) = &self.world else {
            return;
        };
        let session = match (self.start, &self.saved) {
            (Start::Saved, Some(state)) => {
                let mut state = state.clone();
                // Saves from before there were trees get theirs now.
                state.settle(&world.sites.places);
                state.inhabit(world.sites.summit, &world.sites.villages);
                state.grow_nodes(&Terrain(&world.map));
                state.open_lairs();
                Session::resume(state)
            }
            (Start::Test, _) => test_session(world, &self.options),
            (Start::New | Start::Saved, _) => {
                let mut session = Session::new(&world.map, &world.sites, None);
                session.start_at_hour(FIRST_HOUR);
                session
            }
            (Start::Backdrop, _) => {
                let mut session = Session::new(&world.map, &world.sites, None);
                session.start_at_hour(BACKDROP_HOUR);
                session
            }
        };
        self.audio.forget();
        let film = match self.start {
            Start::New => Some(StillScreen::Intro),
            Start::Test => self.options.film(),
            Start::Saved | Start::Backdrop => None,
        };
        self.cutscene =
            (film == Some(StillScreen::Intro)).then(|| Cutscene::opening(&session, &world.map));
        let ends = film == Some(StillScreen::Outro);
        self.session = Some(session);
        self.feed = Feed::default();
        self.act(if refused {
            Action::WorldFailed
        } else {
            Action::WorldReady
        });
        if self.start == Start::New {
            self.save_game();
        }
        if ends {
            self.end_game();
        }
        // The player may have gone elsewhere while the island was made.
        if !self.window.has_focus() {
            self.lose_focus();
        }
        // The time spent loading is not a frame.
        self.last_frame = Instant::now();
    }

    fn check_loader(&mut self) -> Result<(), Box<dyn Error>> {
        if !self.loader.as_ref().is_some_and(Loader::is_finished) {
            return Ok(());
        }
        let Some(loader) = self.loader.take() else {
            return Ok(());
        };
        match loader.finish() {
            Ok(Generated {
                world,
                mesh,
                meadow,
            }) => {
                self.renderer.set_island(&world.map, mesh, meadow)?;
                self.world = Some(world);
                self.enter_world();
            }
            Err(reason) => {
                log::error!("cannot make the island: {reason}");
                self.problems.push(Problem::IslandFailed(reason));
                self.act(Action::WorldFailed);
            }
        }
        Ok(())
    }

    /// Runs the game for one frame and reacts to what happened in it.
    fn advance(&mut self, elapsed: Duration) {
        let (Some(session), Some(world)) = (&mut self.session, &self.world) else {
            return;
        };
        if !self.screen.is_playing() {
            let step = elapsed.min(Duration::from_millis(250));
            let mut over = false;
            let watched = self.window.has_focus() || self.options.demo.is_some();
            let plays = match self.screen {
                Screen::Intro | Screen::Outro | Screen::Escaped => watched,
                _ => false,
            };
            if plays && let Some(cutscene) = &mut self.cutscene {
                let before = std::ptr::from_ref(cutscene.stage(session));
                over = cutscene.advance(step.as_secs_f32(), &mut self.cues);
                if !std::ptr::eq(before, cutscene.stage(session)) {
                    self.audio.forget();
                }
                self.audio.plan(&mut self.cues);
            }
            // A paused game stands completely still, a backdrop moves.
            if plays || !self.screen.has_unfinished_game() {
                self.idle_seconds += step.as_secs_f64();
            }
            if over && matches!(self.screen, Screen::Intro | Screen::Outro) {
                self.act(Action::Back);
            }
            return;
        }
        let speed = self.options.demo.unwrap_or(1.0);
        let panel = session.has_panel();
        session.advance(elapsed.mul_f32(speed), &world.map);
        let opened = session.has_panel() != panel;
        self.feed.update(session.events(), elapsed.as_secs_f32());
        let (mut morning, mut died, mut escaped) = (false, false, false);
        for event in session.events() {
            match event {
                GameEvent::PhaseChanged { phase, .. } => morning |= *phase == DayPhase::Day,
                GameEvent::PlayerDied => died = true,
                GameEvent::Escaped => escaped = true,
                _ => {}
            }
        }
        if opened {
            self.set_mouse_look(self.mouse_is_for_game());
        }
        if died {
            self.act(Action::Died);
        } else if escaped {
            if self.start != Start::Test {
                self.retire_save("finished");
            }
            self.end_game();
        } else if morning && self.start != Start::Test {
            self.save_game();
        }
    }

    /// Shows how the ship gets away.
    fn end_game(&mut self) {
        if let (Some(session), Some(world)) = (&self.session, &self.world) {
            self.cutscene = Some(Cutscene::ending(session, &world.map));
            self.audio.forget();
        }
        self.act(Action::Escaped);
    }

    /// What the cutscene shows, while there is one.
    fn shot(&self) -> Option<Shot> {
        let (cutscene, world) = (self.cutscene.as_ref()?, self.world.as_ref()?);
        matches!(self.screen, Screen::Intro | Screen::Outro | Screen::Escaped)
            .then(|| cutscene.shot(&world.map))
    }

    fn camera(&self, shot: Option<&Shot>) -> Camera {
        let (Some(session), Some(world)) = (&self.session, &self.world) else {
            return Camera::new(Vec3::ZERO, 0.0, 0.0);
        };
        let camera = match self.screen {
            Screen::MainMenu
            | Screen::NewGame
            | Screen::Credits
            | Screen::Settings(Origin::MainMenu) => backdrop_camera(world, self.idle_seconds),
            Screen::Loading(_)
            | Screen::Intro
            | Screen::Outro
            | Screen::Playing
            | Screen::Paused
            | Screen::Settings(Origin::Paused)
            | Screen::Dead
            | Screen::Escaped => shot.map_or_else(|| session.view(&world.map), |shot| shot.camera),
        };
        Camera {
            fov: self.settings.field_of_view.to_radians(),
            ..camera
        }
    }

    /// Advances the game and draws. Returns whether a frame was shown.
    fn frame(&mut self) -> Result<bool, Box<dyn Error>> {
        let now = Instant::now();
        let elapsed = now - self.last_frame;
        self.last_frame = now;
        let held_back = self
            .waiting_since
            .take()
            .map_or(Duration::ZERO, |since| now - since);
        self.check_loader()?;
        match self.storage.as_mut().and_then(Storage::poll) {
            None => {}
            Some(Ok(())) => self
                .problems
                .retain(|problem| !matches!(problem, Problem::SaveFailed(_))),
            Some(Err(error)) => {
                log::error!("cannot save the game: {error}");
                self.report_failed_save(&error);
            }
        }
        let went_on = self.screen.is_playing();
        self.advance(elapsed);

        let shot = self.shot();
        let camera = self.camera(shot.as_ref());
        match self.screen {
            Screen::MainMenu
            | Screen::NewGame
            | Screen::Credits
            | Screen::Settings(Origin::MainMenu)
            | Screen::Loading(_) => self.audio.leave(),
            Screen::Settings(Origin::Paused)
            | Screen::Intro
            | Screen::Outro
            | Screen::Playing
            | Screen::Paused
            | Screen::Dead
            | Screen::Escaped => {}
        }
        let unseen =
            matches!(self.screen, Screen::Dead | Screen::Escaped) && !self.window.has_focus();
        let heard = match self.screen {
            Screen::Intro | Screen::Outro => self.window.has_focus() || self.options.demo.is_some(),
            screen => screen.is_playing() || !screen.has_unfinished_game(),
        };
        self.audio.pause(unseen || !heard);
        // The last thing to hear is how the player dies.
        if went_on && let (Some(session), Some(world)) = (&self.session, &self.world) {
            self.audio.hear(session, &camera, &world.map, elapsed);
        } else if shot.is_some()
            && let (Some(session), Some(world)) = (&self.session, &self.world)
            && let Some(cutscene) = &self.cutscene
        {
            let stage = cutscene.stage(session);
            self.audio.hear(stage, &camera, &world.map, elapsed);
        }
        let playing = self.screen.is_playing();
        let mut view = None;
        let mut scene = None;
        let ghost = match (&self.session, &self.world) {
            (Some(session), Some(world)) if playing => session.ghost(&world.map),
            _ => None,
        };
        if let (Some(session), Some(world)) = (&self.session, &self.world)
            && !matches!(self.screen, Screen::Loading(_))
        {
            let map = &world.map;
            let session = match &self.cutscene {
                Some(cutscene) if shot.is_some() => cutscene.stage(session),
                _ => session,
            };
            let seconds = session.seconds() + self.idle_seconds;
            let hands = self.screen.has_unfinished_game();
            let actors = Actors::new(shot.as_ref().map(|shot| &shot.staging), hands);
            self.shapes
                .collect(session, &camera, ghost.as_ref(), map, seconds, actors);
            let state = session.state();
            scene = Some(Scene {
                camera: &camera,
                state,
                seconds,
                shapes: &self.shapes,
                ground: map.height_at(camera.position.x, camera.position.z),
                felling: session.felling(),
                ripples: session.ripples(),
            });
            view = Some(GameView {
                session,
                camera: &camera,
                sites: &world.sites,
                ghost: ghost.as_ref(),
                aimed: if playing {
                    aim::aimed(&camera, state, map)
                } else {
                    None
                },
                action: if playing {
                    aim::action(&camera, state, map)
                } else {
                    None
                },
                feed: &self.feed,
                map,
            });
        }
        let ui = self.ui.frame(
            &self.window,
            self.mouse_look,
            Model {
                screen: self.screen,
                settings: &mut self.settings,
                auto: self.auto.level(),
                save: self.saved.as_ref().map(|state| SaveInfo {
                    day: state.day_night.day,
                    seed: state.world_seed,
                }),
                seed: &mut self.seed,
                problems: &self.problems,
                game: view,
                shot,
                frame_times: self.summary,
                commands: &mut self.commands,
            },
        );
        let shown = self.renderer.render(scene, ui)?;
        if let Some(Shown { stats, waited }) = shown {
            // What the CPU did, without waiting for the display.
            let cpu_ms = now.elapsed().saturating_sub(waited).as_secs_f32() * 1000.0;
            if playing {
                self.judge_speed(elapsed, held_back, cpu_ms);
            }
            if let Some(times) = self.frame_times.record(elapsed) {
                self.summary = Some(times);
                self.report(&times, &stats, cpu_ms);
            }
        }
        self.apply_settings();
        Ok(shown.is_some())
    }

    /// Lets automatic quality see how long this frame took.
    fn judge_speed(&mut self, elapsed: Duration, held_back: Duration, cpu_ms: f32) {
        if self.settings.preset != Preset::Auto {
            return;
        }
        let cost = match self.renderer.gpu_ms() {
            Some(gpu) => FrameCost::Work { cpu: cpu_ms, gpu },
            None => {
                let interval = elapsed.saturating_sub(held_back).as_secs_f32() * 1000.0;
                // Waiting for a display slower than 60 Hz is not the fault of the quality.
                let display = if self.settings.vsync {
                    (self.refresh_ms - 1000.0 / 60.0).max(0.0)
                } else {
                    0.0
                };
                FrameCost::Interval(interval - display)
            }
        };
        if let Some(level) = self.auto.record(elapsed.as_secs_f32(), cost) {
            self.renderer.set_quality(self.settings.quality(level));
        }
    }

    fn report(&self, times: &Summary, stats: &crate::render::DrawStats, cpu_ms: f32) {
        let gpu = match self.renderer.gpu_ms() {
            Some(ms) => format!("{ms:.2}"),
            None => "?".into(),
        };
        let mut line = format!(
            "{:.0} FPS, {:.2} ms (p95 {:.2}, p99 {:.2}, max {:.2}), CPU {cpu_ms:.2}, GPU {gpu}, \
             {:?}",
            times.fps,
            times.mean_ms,
            times.p95_ms,
            times.p99_ms,
            times.max_ms,
            self.settings.quality(self.auto.level()),
        );
        if self.screen.is_playing()
            && let Some(session) = &self.session
        {
            let state = session.state();
            let position = state.player.position;
            line += &format!(
                ", {} triangles, {} chunks, {} in shadow maps, player at {:.1} {:.1} {:.1}, \
                 day {} {:?} {:.0}%",
                stats.triangles,
                stats.chunks,
                stats.shadow_triangles,
                position.x,
                position.y,
                position.z,
                state.day_night.day,
                state.day_night.phase,
                state.day_night.progress() * 100.0,
            );
        }
        if self.options.is_test() {
            self.window.set_title(&format!("{} - {line}", crate::TITLE));
        }
        log::info!("{line}");
    }

    /// Puts changed settings into effect.
    fn apply_settings(&mut self) {
        if self.settings == self.applied {
            return;
        }
        let mut before = mem::replace(&mut self.applied, self.settings.clone());
        let now = &self.settings;
        self.audio.set_volume(now.volume);
        before.volume = now.volume;
        if before == *now {
            return;
        }
        self.renderer.set_quality(now.quality(self.auto.level()));
        if before.vsync != now.vsync {
            self.renderer.set_vsync(now.vsync);
        }
        if before.fullscreen != now.fullscreen {
            let mode = now.fullscreen.then_some(Fullscreen::Borderless(None));
            self.window.set_fullscreen(mode);
        }
        self.auto.interrupt();
    }

    /// Carries out what was chosen in the menus. Returns whether to go on.
    fn run_commands(&mut self) -> bool {
        // Taken out for the loop, because carrying out a command borrows the rest.
        let mut commands = mem::take(&mut self.commands);
        let mut go_on = true;
        // A click meant for an attack must not choose something on the screen that replaced it.
        let too_soon = matches!(self.screen, Screen::Dead | Screen::Escaped)
            && self.screen_since.elapsed() < END_SCREEN_DELAY;
        if too_soon {
            commands.clear();
        }
        for command in commands.drain(..) {
            match &command {
                // This one turns a page.
                Command::Turn(_) => {}
                Command::Screen(_)
                | Command::Continue
                | Command::StartNew(_)
                | Command::RandomSeed
                | Command::SaveAndLeave
                | Command::Quit
                | Command::Craft(_)
                | Command::Mend(_)
                | Command::ClosePanels
                | Command::Choose(_)
                | Command::Place(_)
                | Command::Read(_) => self.audio.click(),
            }
            match command {
                Command::Screen(action) => self.act(action),
                Command::Continue => {
                    if let Some(state) = &self.saved {
                        let seed = state.world_seed;
                        self.begin(Start::Saved, seed);
                    }
                }
                Command::StartNew(seed) => self.begin(Start::New, seed),
                Command::RandomSeed => self.seed = random_seed().to_string(),
                Command::SaveAndLeave => {
                    if self.start != Start::Test {
                        self.save_game();
                    }
                    self.act(Action::ToMainMenu);
                }
                Command::Quit => go_on = false,
                Command::Craft(recipe) => self.order(PlayerCommand::Craft(recipe)),
                Command::Mend(tool) => self.order(PlayerCommand::Mend(tool)),
                Command::ClosePanels => self.close_panels(),
                Command::Turn(chapter) => {
                    if let Some(session) = &mut self.session {
                        session.open_book(chapter);
                    }
                }
                Command::Choose(entry) => {
                    if let Some(session) = &mut self.session {
                        session.choose(entry);
                    }
                }
                Command::Place(kind) => {
                    if let Some(session) = &mut self.session {
                        session.hold_up(kind);
                    }
                    self.set_mouse_look(self.mouse_is_for_game());
                }
                Command::Read(note) => {
                    if let Some(session) = &mut self.session {
                        session.read(Some(note));
                    }
                }
            }
        }
        self.commands = commands;
        go_on
    }

    fn order(&mut self, command: PlayerCommand) {
        if let Some(session) = &mut self.session {
            session.order(command);
        }
    }

    /// Puts away what the player holds up to be placed. Returns whether there was something.
    fn stop_building(&mut self) -> bool {
        let playing = self.screen.is_playing();
        playing && self.session.as_mut().is_some_and(Session::stop_building)
    }

    fn close_panels(&mut self) {
        if let Some(session) = &mut self.session {
            session.close_panels();
        }
        self.set_mouse_look(self.mouse_is_for_game());
    }

    fn key(&mut self, key: KeyCode, pressed: bool, fresh: bool) {
        let panel = self.session.as_ref().is_some_and(Session::has_panel);
        if key == KeyCode::Escape {
            if pressed && fresh {
                if self.screen.is_playing() && panel {
                    self.close_panels();
                } else if !self.stop_building() {
                    self.act(Action::Back);
                }
            }
            return;
        }
        let (Some(session), Some(world), true) =
            (&mut self.session, &self.world, self.screen.is_playing())
        else {
            let skips = matches!(key, KeyCode::Space | KeyCode::Enter | KeyCode::NumpadEnter);
            if matches!(self.screen, Screen::Intro | Screen::Outro) && skips && pressed && fresh {
                self.act(Action::Back);
            }
            return;
        };
        if key == KeyCode::F1 && pressed && fresh {
            session.toggle_fly(&world.map);
        } else {
            session.key(key, pressed, fresh);
        }
        if session.has_panel() != panel {
            self.set_mouse_look(self.mouse_is_for_game());
        }
    }

    fn lose_focus(&mut self) {
        // Key releases go to another window from here on.
        if let Some(session) = &mut self.session {
            session.release_keys();
        }
        self.set_mouse_look(false);
        // Test runs go on in the background, so that they can be measured there.
        if self.start != Start::Test {
            self.act(Action::LostFocus);
        }
    }

    fn click(&mut self) {
        let captured = self.mouse_look;
        let clicked = self.session.as_mut().map(|session| session.click(captured));
        if clicked == Some(Click::CaptureCursor) {
            self.set_mouse_look(true);
        }
    }
}

/// How long the display of the window shows one frame, in milliseconds.
fn refresh_ms(window: &Window) -> f32 {
    let rate = window
        .current_monitor()
        .and_then(|monitor| monitor.refresh_rate_millihertz());
    1_000_000.0 / rate.unwrap_or(60_000).max(1) as f32
}

/// A seed from the random numbers that hash maps use.
fn random_seed() -> u32 {
    // Small enough to be typed from memory.
    (RandomState::new().hash_one(0) % 1_000_000) as u32
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.running.is_none()
            && let Err(error) = self.start(event_loop)
        {
            self.fail(event_loop, error);
        }
    }

    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        if let (StartCause::ResumeTimeReached { .. }, Some(running)) = (cause, &self.running) {
            event_loop.set_control_flow(ControlFlow::Wait);
            running.window.request_redraw();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(running) = &mut self.running else {
            return;
        };
        let for_game = match &event {
            WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. } => {
                running.mouse_is_for_game()
            }
            WindowEvent::KeyboardInput { .. } => running.screen.is_playing(),
            _ => false,
        };
        if !for_game {
            let window = running.window.clone();
            running.ui.on_event(&window, &event);
        }
        match event {
            WindowEvent::CloseRequested => {
                running.close();
                event_loop.exit();
            }
            WindowEvent::Resized(size) => {
                running.renderer.resize(size);
                running.refresh_ms = refresh_ms(&running.window);
                // Time spent minimized is not a frame.
                running.last_frame = Instant::now();
                running.window.request_redraw();
            }
            WindowEvent::Focused(false) => running.lose_focus(),
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } if state.is_pressed() && for_game => running.click(),
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Right,
                ..
            } if state.is_pressed() && for_game => {
                running.stop_building();
            }
            WindowEvent::MouseWheel { delta, .. } if for_game => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(at) => at.y as f32 / 40.0,
                };
                if let Some(session) = &mut running.session
                    && lines != 0.0
                {
                    session.scroll(if lines > 0.0 { -1 } else { 1 });
                }
            }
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
                // Synthetic presses report keys that were down before the window got focus.
                let fresh = !repeat && !is_synthetic;
                running.key(key, state.is_pressed(), fresh);
            }
            WindowEvent::RedrawRequested => match running.frame() {
                Ok(shown) => {
                    if shown && let Some(started) = self.loading_since.take() {
                        log::info!("first frame after {} ms", started.elapsed().as_millis());
                    }
                    if !running.run_commands() {
                        running.close();
                        event_loop.exit();
                        return;
                    }
                    // A minimized window has nothing to draw; `Resized` restarts the loop.
                    if running.renderer.is_minimized() {
                        return;
                    }
                    let now = Instant::now();
                    let playing = running.screen.is_playing();
                    let limit = effective_limit(running.settings.fps_limit, playing);
                    match running.pacer.after_frame(now, limit) {
                        Some(next) => {
                            running.waiting_since = Some(now);
                            event_loop.set_control_flow(ControlFlow::WaitUntil(next));
                        }
                        None => running.window.request_redraw(),
                    }
                }
                Err(error) => self.fail(event_loop, error),
            },
            _ => {}
        }
    }

    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        if let (Some(running), DeviceEvent::MouseMotion { delta: (x, y) }) =
            (&mut self.running, event)
            && running.mouse_look
            && let Some(session) = &mut running.session
        {
            let speed = f64::from(running.settings.mouse_sensitivity);
            session.look((x * speed, y * speed));
        }
    }
}
