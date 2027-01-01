//! What the island sounds like around the player: sounds without an end, each as loud as the
//! place, the hour and the weather make it. Knows nothing about devices.

use glam::{Vec2, Vec3, Vec3Swizzles};
use sim::{BuildingKind, Condition, DayPhase, GameState, Shower, Weather, Zone, config};
use worldgen::{Heightmap, RiverPoint, SEA_LEVEL};

use super::{Chance, ears::Cue, heard, is_under_water, sound::Sound};
use crate::{camera::Camera, meadow::forest_at};

/// The file `assets/ambience/<name>.ogg` of each is made by tools/blender/ambience.py.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loop {
    /// Wind in the trees.
    Forest,
    /// By day.
    Birds,
    /// By night.
    Crickets,
    /// Waves on the beach.
    Surf,
    /// High up, and in a storm.
    Wind,
    Rain,
    /// The rain that burns, with thunder.
    Storm,
    /// The nearest campfire.
    Fire,
    /// The air of large caves.
    Cavern,
    /// Water from the ceiling.
    Drips,
    Underwater,
    /// The nearest river.
    Stream,
    /// The nearest waterfall.
    Falls,
    /// What a troubled mind hears.
    Madness,
}

impl Loop {
    pub const ALL: [Self; 14] = [
        Self::Forest,
        Self::Birds,
        Self::Crickets,
        Self::Surf,
        Self::Wind,
        Self::Rain,
        Self::Storm,
        Self::Fire,
        Self::Cavern,
        Self::Drips,
        Self::Underwater,
        Self::Stream,
        Self::Falls,
        Self::Madness,
    ];

    /// The name of its file, and how loud it is at most, from 0 to 1.
    pub const fn manner(self) -> (&'static str, f32) {
        match self {
            Self::Forest => ("forest", 0.80),
            Self::Birds => ("birds", 0.60),
            Self::Crickets => ("crickets", 0.60),
            Self::Surf => ("surf", 0.80),
            Self::Wind => ("wind", 0.70),
            Self::Rain => ("rain", 0.75),
            Self::Storm => ("storm", 0.90),
            Self::Fire => ("fire", 0.90),
            Self::Cavern => ("cavern", 0.85),
            Self::Drips => ("drips", 0.90),
            Self::Underwater => ("underwater", 0.90),
            Self::Stream => ("stream", 0.75),
            Self::Falls => ("falls", 0.95),
            Self::Madness => ("madness", 0.90),
        }
    }
}

/// How loud a sound is, from 0 to 1, and on which side, from -1 to 1.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Level {
    pub volume: f32,
    pub side: f32,
}

pub type Levels = [Level; Loop::ALL.len()];

/// Around the ears, the sea is looked for at these distances in metres.
const SHORE: [f32; 4] = [6.0, 16.0, 32.0, 56.0];
/// How much the sea at each of them adds.
const SHORE_SHARE: [f32; 4] = [0.40, 0.30, 0.20, 0.10];
const FIRE_REACH: f32 = 16.0;
const STREAM_REACH: f32 = 32.0;
const FALLS_REACH: f32 = 85.0;
/// Rivers stay where they are, so they are looked for again only after this many metres.
const MOVED: f32 = 1.0;
/// Below this the mind begins to hear things.
const TROUBLED: f32 = 45.0;
/// Seconds between two cries of gulls: at least, and at most that much more.
const GULLS: (f32, f32) = (9.0, 22.0);

#[derive(Debug, Default)]
pub struct Ambience {
    levels: Levels,
    /// Where the rivers were last looked for, and what was there.
    searched: Option<Vec3>,
    stream: Option<Vec3>,
    falls: Option<Vec3>,
    /// Seconds until the next gull.
    gull: f32,
    started: bool,
}

impl Ambience {
    /// How loud everything is now. Goes there smoothly.
    pub fn levels(&self) -> &Levels {
        &self.levels
    }

    pub fn listen(
        &mut self,
        state: &GameState,
        map: &Heightmap,
        camera: &Camera,
        seconds: f32,
        chance: &mut Chance,
        cues: &mut Vec<Cue>,
    ) {
        let below = state.below();
        if below.is_none()
            && (self.searched).is_none_or(|at| at.distance_squared(camera.position) > MOVED * MOVED)
        {
            self.searched = Some(camera.position);
            self.stream = nearest(map, camera.position, |_| true);
            self.falls = nearest(map, camera.position, |point| point.falls);
        }
        let goal = match below {
            Some(zone) => underground(state, zone, camera),
            None => self.outside(state, map, camera),
        };
        // About a second from silence to the full sound; at once when a game begins.
        let pace = if self.started {
            1.0 - (-2.5 * seconds).exp()
        } else {
            1.0
        };
        self.started = true;
        for (level, goal) in self.levels.iter_mut().zip(&goal) {
            level.volume += (goal.volume - level.volume) * pace;
            level.side += (goal.side - level.side) * pace;
        }
        self.gulls(state, map, camera, seconds, chance, cues);
    }

    fn outside(&self, state: &GameState, map: &Heightmap, camera: &Camera) -> Levels {
        let ears = camera.position;
        let mut levels = Levels::default();
        let mut set = |which: Loop, volume: f32, side: f32| {
            let volume = volume.clamp(0.0, 1.0) * which.manner().1;
            levels[which as usize] = Level { volume, side };
        };
        let under = is_under_water(state, camera);
        // Through the water only the sea itself is heard well. The filter dulls the rest.
        let air = if under { 0.45 } else { 1.0 };
        let shower = showering(state);
        let storm = storming(state);
        let dry = (1.0 - shower.max(storm)).clamp(0.0, 1.0);
        let day = daylight(state);
        let forest = forest_at(ears);
        let living = 1.0 - smoothstep(config::TREE_LINE - 20.0, config::SNOW_LINE, ears.y);

        let Shore { surf, way, open } = shore(map, ears);
        // Nothing lives on the open sea but gulls.
        let living = living * (1.0 - open);

        set(Loop::Forest, air * forest * (0.55 + 0.45 * dry), 0.0);
        let birds = day * (0.25 + 0.20 * dry) * living + 0.55 * day * dry * forest;
        set(Loop::Birds, air * birds, 0.0);
        set(Loop::Crickets, air * (1.0 - day) * dry * living, 0.0);

        let low = 1.0 - smoothstep(18.0, 75.0, ears.y);
        set(Loop::Surf, air * surf * low, side_of(camera, way));

        let high = smoothstep(55.0, config::SNOW_LINE, ears.y);
        set(Loop::Wind, air * (high + 0.55 * storm + 0.06), 0.0);
        // Snow falls without a sound, and a roof keeps most of the rain out of the ears.
        let wet = 1.0 - smoothstep(config::SNOW_LINE - 8.0, config::SNOW_LINE + 4.0, ears.y);
        let roof = if state.is_sheltered() { 0.5 } else { 1.0 };
        set(Loop::Rain, air * shower * wet * roof, 0.0);
        set(Loop::Storm, air * storm * roof, 0.0);

        let mut from = |which: Loop, place: Option<Vec3>, reach: f32| {
            let (near, side) = place.map_or((0.0, 0.0), |at| heard(camera, at, reach));
            set(which, air * near, side);
        };
        from(Loop::Fire, campfire(state, map, ears), FIRE_REACH);
        from(Loop::Stream, self.stream, STREAM_REACH);
        from(Loop::Falls, self.falls, FALLS_REACH);

        set(Loop::Underwater, if under { 1.0 } else { 0.0 }, 0.0);
        set(Loop::Madness, madness(state), 0.0);
        levels
    }

    /// Gulls cry over the sea by day, as long as the weather is good.
    fn gulls(
        &mut self,
        state: &GameState,
        map: &Heightmap,
        camera: &Camera,
        seconds: f32,
        chance: &mut Chance,
        cues: &mut Vec<Cue>,
    ) {
        self.gull -= seconds;
        if self.gull > 0.0 {
            return;
        }
        self.gull = GULLS.0 + GULLS.1 * chance.roll();
        let fair = state.below().is_none() && daylight(state) > 0.5;
        if !fair || storming(state).max(showering(state)) > 0.1 {
            return;
        }
        let Shore { surf, way, .. } = shore(map, camera.position);
        if surf < 0.15 {
            return;
        }
        let turn = Vec2::from_angle(2.0 * (chance.roll() - 0.5));
        let over = turn.rotate(way.normalize_or(Vec2::X)) * (18.0 + 30.0 * chance.roll());
        cues.push(Cue {
            sound: Sound::Gull,
            place: Some(camera.position + Vec3::new(over.x, 14.0, over.y)),
            volume: 0.6 + 0.4 * chance.roll(),
            pitch: 0.94 + 0.12 * chance.roll(),
        });
    }
}

fn underground(state: &GameState, zone: Zone, camera: &Camera) -> Levels {
    let mut levels = Levels::default();
    let mut set = |which: Loop, volume: f32| {
        levels[which as usize].volume = volume * which.manner().1;
    };
    let (air, drips) = match zone {
        // The hold of the wreck is small, and made of wet wood.
        Zone::Forest => (0.45, 0.45),
        Zone::TidalCave => (0.80, 1.0),
        Zone::Ruins => (1.0, 0.25),
        Zone::Caverns => (0.90, 0.80),
        // Nobody is below the beach.
        Zone::Beach => (0.0, 0.0),
    };
    let under = is_under_water(state, camera);
    set(Loop::Cavern, air);
    set(Loop::Drips, if under { 0.0 } else { drips });
    set(Loop::Underwater, if under { 1.0 } else { 0.0 });
    set(Loop::Madness, madness(state));
    levels
}

/// 1 by day and 0 by night, with a slow change around sunrise and sunset.
fn daylight(state: &GameState) -> f32 {
    let progress = state.day_night.progress();
    let height = (progress * std::f32::consts::PI).sin();
    match state.day_night.phase {
        DayPhase::Day => 0.5 + 0.5 * smoothstep(0.0, 0.20, height),
        DayPhase::Night => 0.5 - 0.5 * smoothstep(0.0, 0.20, height),
    }
}

/// How hard the harmless rain falls. It begins and ends within seconds.
fn showering(state: &GameState) -> f32 {
    match state.shower {
        Shower::Dry { .. } => 0.0,
        Shower::Falling { ticks_left } => (ticks_left as f32 / config::seconds(8) as f32).min(1.0),
    }
}

fn storming(state: &GameState) -> f32 {
    match state.weather {
        Weather::Clear { .. } => 0.0,
        Weather::AcidRain { .. } => 1.0,
    }
}

fn madness(state: &GameState) -> f32 {
    smoothstep(0.0, TROUBLED, TROUBLED - state.player.vitals.sanity)
}

/// The sea around the ears.
struct Shore {
    /// How much of its waves is heard.
    surf: f32,
    /// The direction it comes from, with a length up to 1.
    way: Vec2,
    /// 1 where there is nothing but water.
    open: f32,
}

fn shore(map: &Heightmap, ears: Vec3) -> Shore {
    const WAYS: usize = 16;
    let (mut near, mut way) = (0.0, Vec2::ZERO);
    for i in 0..WAYS {
        let direction = Vec2::from_angle(i as f32 * std::f32::consts::TAU / WAYS as f32);
        for (distance, share) in SHORE.iter().zip(SHORE_SHARE) {
            let at = ears.xz() + direction * *distance;
            // Rivers run above the sea, so whatever lies this low is the sea.
            let sea = 1.0 - smoothstep(-0.8, 0.8, map.height_at(at.x, at.y) - SEA_LEVEL);
            near += sea * share / WAYS as f32;
            way += direction * (sea * share / WAYS as f32);
        }
    }
    // Waves break on the beach, not out on the open sea.
    let open = smoothstep(0.65, 1.0, near);
    Shore {
        surf: smoothstep(0.0, 0.45, near) * (1.0 - 0.65 * open),
        way,
        open,
    }
}

/// The nearest point of a river that `counts`.
fn nearest(map: &Heightmap, from: Vec3, counts: impl Fn(&RiverPoint) -> bool) -> Option<Vec3> {
    (map.rivers().iter())
        .flat_map(|river| &river.points)
        .filter(|point| counts(point))
        .map(|point| Vec3::new(point.at[0], point.level, point.at[1]))
        .min_by(|a, b| (a.distance_squared(from)).total_cmp(&b.distance_squared(from)))
}

/// The nearest one that burns.
fn campfire(state: &GameState, map: &Heightmap, from: Vec3) -> Option<Vec3> {
    (state.buildings.iter())
        .filter(|building| {
            building.kind == BuildingKind::Campfire
                && matches!(building.condition, Condition::Active { .. })
        })
        .map(|building| {
            let at = building.centre();
            let ground = building
                .spot
                .base
                .unwrap_or_else(|| map.height_at(at.x, at.y));
            Vec3::new(at.x, ground + 0.3, at.y)
        })
        .min_by(|a, b| (a.distance_squared(from)).total_cmp(&b.distance_squared(from)))
}

/// On which side something lies. It gets weaker the more it comes from all around.
fn side_of(camera: &Camera, way: Vec2) -> f32 {
    let (sin, cos) = camera.yaw.sin_cos();
    (1.6 * way.dot(Vec2::new(cos, sin))).clamp(-0.6, 0.6)
}

fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{lighting::start_at_hour, world::Generated, world::World};
    use std::sync::LazyLock;

    static WORLD: LazyLock<World> = LazyLock::new(|| Generated::new(1).unwrap().world);

    fn game(hour: f32) -> GameState {
        let sites = &WORLD.sites;
        let mut state = GameState::new(1, sites.spawn, sites.ship, |kind| sites.boss(kind));
        start_at_hour(&mut state, hour);
        state
    }

    fn at(state: &GameState, place: Vec3) -> Levels {
        let camera = Camera::new(place, 0.0, 0.0);
        let mut ambience = Ambience::default();
        ambience.listen(
            state,
            &WORLD.map,
            &camera,
            1.0 / 60.0,
            &mut Chance(1),
            &mut Vec::new(),
        );
        *ambience.levels()
    }

    fn volume(levels: &Levels, which: Loop) -> f32 {
        levels[which as usize].volume
    }

    #[test]
    fn the_beach_has_waves_and_the_forest_has_birds_by_day_and_crickets_by_night() {
        let beach = WORLD.sites.ship + Vec3::Y * 1.6;
        let (day, night) = (game(12.0), game(0.0));
        let heard = at(&day, beach);
        assert!(volume(&heard, Loop::Surf) > 0.3, "{heard:?}");
        assert_eq!(volume(&heard, Loop::Crickets), 0.0);
        assert_eq!(volume(&heard, Loop::Underwater), 0.0);

        let map = &WORLD.map;
        let side = map.samples_per_side();
        let inland = (0..side * side)
            .map(|i| (map.world_coord(i % side), map.world_coord(i / side)))
            .map(|(x, z)| Vec3::new(x, map.height_at(x, z) + 1.6, z))
            .find(|&place| forest_at(place) > 0.95 && shore(map, place).surf == 0.0)
            .unwrap();
        let heard = at(&day, inland);
        assert!(volume(&heard, Loop::Birds) > 0.4, "{heard:?}");
        assert!(volume(&heard, Loop::Forest) > 0.4, "{heard:?}");
        assert_eq!(volume(&heard, Loop::Surf), 0.0);
        let heard = at(&night, inland);
        assert_eq!(volume(&heard, Loop::Birds), 0.0);
        assert!(volume(&heard, Loop::Crickets) > 0.4, "{heard:?}");
    }

    #[test]
    #[ignore = "a measurement, not a check"]
    fn time_per_frame() {
        let state = game(12.0);
        let (mut ambience, mut cues) = (Ambience::default(), Vec::new());
        let start = std::time::Instant::now();
        for i in 0..1000 {
            // Always far enough to look for the rivers again.
            let place = WORLD.sites.ship + Vec3::new(2.0 * (i % 2) as f32, 1.6, 0.0);
            let camera = Camera::new(place, 0.0, 0.0);
            ambience.listen(&state, &WORLD.map, &camera, 0.01, &mut Chance(1), &mut cues);
        }
        println!("per frame: {:?}", start.elapsed() / 1000);
    }

    #[test]
    fn nothing_sings_on_the_open_sea() {
        let edge = WORLD.map.world_coord(0) + 80.0;
        let place = Vec3::new(edge, 1.0, edge);
        for hour in [0.0, 12.0] {
            let heard = at(&game(hour), place);
            assert_eq!(volume(&heard, Loop::Crickets), 0.0);
            assert_eq!(volume(&heard, Loop::Birds), 0.0);
            assert!(volume(&heard, Loop::Surf) > 0.1);
        }
    }

    #[test]
    fn waves_come_from_the_side_of_the_sea() {
        let place = WORLD.sites.ship + Vec3::Y * 1.6;
        let way = shore(&WORLD.map, place).way;
        // Looks along -z at yaw 0 and turns right with it.
        let yaw = way.x.atan2(-way.y);
        let right = Camera::new(place, yaw - std::f32::consts::FRAC_PI_2, 0.0);
        let ahead = Camera::new(place, yaw, 0.0);
        assert!(side_of(&right, way) > 0.2);
        assert!(side_of(&ahead, way).abs() < 0.01);
    }

    #[test]
    fn weather_water_and_a_troubled_mind_are_heard() {
        let beach = WORLD.sites.ship + Vec3::Y * 1.6;
        let mut state = game(12.0);
        state.shower = Shower::Falling { ticks_left: 9999 };
        state.player.vitals.sanity = 5.0;
        let heard = at(&state, beach);
        assert!(volume(&heard, Loop::Rain) > 0.5);
        assert!(volume(&heard, Loop::Madness) > 0.5);
        state.shower = Shower::default();
        state.weather = Weather::AcidRain { ticks_left: 9999 };
        assert!(volume(&at(&state, beach), Loop::Storm) > 0.5);

        let fall = (WORLD.map.rivers().iter())
            .flat_map(|river| &river.points)
            .find(|point| point.falls)
            .unwrap();
        let place = Vec3::new(fall.at[0] + 5.0, fall.level, fall.at[1]);
        let heard = at(&state, place);
        assert!(volume(&heard, Loop::Falls) > 0.6, "{heard:?}");
        assert!(volume(&heard, Loop::Stream) > 0.2, "{heard:?}");
    }

    #[test]
    fn caves_hide_the_weather() {
        let mut state = game(12.0);
        state.weather = Weather::AcidRain { ticks_left: 9999 };
        let plan = sim::plan(Zone::TidalCave).unwrap();
        let (_, door) = plan.marks().next().unwrap();
        state.player.position = door;
        let heard = at(&state, door + Vec3::Y * 1.6);
        assert!(volume(&heard, Loop::Cavern) > 0.5, "{heard:?}");
        assert_eq!(volume(&heard, Loop::Storm), 0.0);
        assert_eq!(volume(&heard, Loop::Surf), 0.0);
    }
}
