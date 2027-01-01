//! How a new game begins: the storm, the beach, whoever takes the ship apart, and getting up. It
//! is played by copies of the game that is about to begin, which itself does not move on. How it
//! ends is in `ending`.

use glam::{EulerRot, Quat, Vec2, Vec3, Vec3Swizzles};
use sim::{DayPhase, GameState, ShipPart, Shower, Weather, config};
use worldgen::{Heightmap, SEA_LEVEL};

use ending::Ending;

use crate::{
    audio::{Cue, Sound},
    camera::Camera,
    figures::Model,
    session::{EYE_HEIGHT, Session},
    ui::story,
};

mod ending;

pub use ending::HELM;

/// When each part begins, in seconds.
const ON_DECK: f32 = 9.0;
const STRUCK: f32 = 17.2;
const ASHORE: f32 = 22.0;
const ASLEEP: f32 = 33.5;
const AWAKE: f32 = 35.5;
const LENGTH: f32 = 50.0;
/// Which words are shown, and from when to when.
const CAPTIONS: [(f32, f32); 6] = [
    (1.5, 8.5),
    (9.5, 16.8),
    (18.3, 21.8),
    (26.0, 33.0),
    (39.5, 44.0),
    (44.5, 49.6),
];

/// Most creatures at a time.
pub const CAST: usize = 7;

/// Where a creature is, and what it carries.
#[derive(Debug, Clone, Copy)]
pub struct Actor {
    pub model: Model,
    pub at: Vec3,
    pub facing: Vec2,
    /// A part of the ship, and how high it is carried.
    pub loot: Option<ShipPart>,
    pub height: f32,
    pub speed: f32,
}

/// What the arms of the player do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hands {
    /// Hold on to the rail.
    Brace,
    /// Push the body up from the sand, from 0 to 1. The ground is this far below the eyes.
    Push { share: f32, ground: f32 },
    /// Are looked at from both sides, from 0 to 1.
    Look { share: f32 },
    /// Hold the wheel, which is there before the eyes, tilted and turned this far.
    Helm { wheel: Vec3, tilt: f32, turn: f32 },
}

/// A ship in the waves.
#[derive(Debug, Clone, Copy)]
pub struct Sailing {
    /// On the surface of the sea.
    pub at: Vec3,
    pub facing: Vec2,
    pub lean: Quat,
}

/// What is different from a usual game in one frame.
#[derive(Debug, Clone, Copy, Default)]
pub struct Staging {
    /// Where the ship sails, or nothing if it lies on the beach.
    pub afloat: Option<Sailing>,
    /// Whether the sky is black with clouds.
    pub storm: bool,
    pub cast: [Option<Actor>; CAST],
    pub hands: Option<Hands>,
    /// What stands in the fog: where its feet are, and how far it has come out, from 0 to 1.
    pub giant: Option<(Vec3, Vec2, f32)>,
    /// From 0 to 1, and where it strikes.
    pub lightning: Option<(f32, Vec3)>,
}

/// One frame of it.
#[derive(Debug, Clone, Copy)]
pub struct Shot {
    pub camera: Camera,
    pub staging: Staging,
    /// How far the eyes are open, from 0 to 1.
    pub lids: f32,
    /// How black everything is, from 0 to 1.
    pub dark: f32,
    /// Which words are shown, and how clearly.
    pub caption: Option<(&'static str, f32)>,
}

/// A film that is played instead of the game.
pub enum Cutscene {
    Opening(Box<Opening>),
    Ending(Box<Ending>),
}

impl Cutscene {
    pub fn opening(game: &Session, map: &Heightmap) -> Self {
        Self::Opening(Box::new(Opening::new(game, map)))
    }

    pub fn ending(game: &Session, map: &Heightmap) -> Self {
        Self::Ending(Box::new(Ending::new(game, map)))
    }

    /// For still pictures.
    pub fn skip_to(&mut self, seconds: f32) {
        match self {
            Self::Opening(film) => film.skip_to(seconds),
            Self::Ending(film) => film.skip_to(seconds),
        }
    }

    /// Goes on, and adds what is to be heard since the last frame. Returns whether it is over.
    pub fn advance(&mut self, seconds: f32, cues: &mut Vec<Cue>) -> bool {
        match self {
            Self::Opening(film) => film.advance(seconds, cues),
            Self::Ending(film) => film.advance(seconds, cues),
        }
    }

    /// What is seen at the moment.
    pub fn stage<'a>(&'a self, game: &'a Session) -> &'a Session {
        match self {
            Self::Opening(film) => film.stage(game),
            Self::Ending(film) => film.stage(),
        }
    }

    pub fn shot(&self, map: &Heightmap) -> Shot {
        match self {
            Self::Opening(film) => film.shot(map),
            Self::Ending(film) => film.shot(map),
        }
    }
}

pub struct Opening {
    seconds: f32,
    /// The night of the storm, with the whole ship out at sea.
    storm: Session,
    /// The beach at the first light.
    shore: Session,
    /// Where the ship struggles, and where the land is from there.
    sea: Vec3,
    towards: Vec2,
    spawn: Vec3,
    ship: Vec3,
    /// Where the player looks at the end.
    last: Camera,
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: f32, b: f32, share: f32) -> f32 {
    a + (b - a) * share
}

/// Up from `a` to `b` and down again from `c` to `d`.
fn hump(a: f32, b: f32, c: f32, d: f32, x: f32) -> f32 {
    smooth(a, b, x) * (1.0 - smooth(c, d, x))
}

/// The shorter way around from one heading to another.
fn turn(from: f32, to: f32, share: f32) -> f32 {
    let way =
        (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    from + way * share
}

/// How a ship moves in waves of this strength: up and down, and the way it leans.
fn swell(t: f32, strength: f32) -> (f32, Quat) {
    let up = 0.30 * (t * 0.95).sin() + 0.12 * (t * 1.73 + 1.0).sin();
    let pitch = 0.17 * (t * 0.95 + 1.2).sin() + 0.05 * (t * 2.1).sin();
    let roll = 0.20 * (t * 0.71).sin() + 0.06 * (t * 1.9 + 0.5).sin();
    let lean = Quat::from_euler(EulerRot::XZY, pitch * strength, roll * strength, 0.0);
    (up * strength, lean)
}

/// How far the wheel is turned.
pub fn helm(t: f32) -> f32 {
    0.35 * (t * 0.8).sin()
}

fn heading(from: Vec3, to: Vec3) -> f32 {
    Camera::facing(from, to).yaw
}

impl Opening {
    /// Copies the game, so make it when a game begins and not during one.
    pub fn new(game: &Session, map: &Heightmap) -> Self {
        let state = game.state();
        let (spawn, ship) = (state.player.position, state.shipyard.position);
        let out = ship.xz().normalize_or(Vec2::X);
        // Far enough out for waves, near enough to see the island in a flash.
        let mut sea = ship.xz();
        while map.height_at(sea.x, sea.y) > SEA_LEVEL - 9.0 && sea.distance(ship.xz()) < 400.0 {
            sea += out * 4.0;
        }
        let sea = Vec3::new(sea.x, SEA_LEVEL, sea.y);
        let empty = |state: &mut GameState| {
            state.animals.clear();
            state.player.held = None;
            state.player.light = None;
        };
        let mut storm = state.clone();
        empty(&mut storm);
        storm.pickups.clear();
        storm.start_at(DayPhase::Night, config::NIGHT_TICKS / 6);
        storm.shipyard.position = sea;
        storm.shipyard.hp = config::SHIP_MAX_HP;
        storm.shipyard.installed.extend(ShipPart::ALL);
        storm.weather = Weather::Clear { ticks_left: 1 };
        storm.shower = Shower::Falling {
            ticks_left: config::seconds(60),
        };
        storm.player.position = sea + Vec3::Y * 2.0;
        let mut shore = state.clone();
        empty(&mut shore);
        let mut shore = Session::resume(shore);
        shore.start_at_hour(6.2);
        Self {
            seconds: 0.0,
            storm: Session::resume(storm),
            shore,
            sea,
            towards: -out,
            spawn,
            ship,
            last: game.view(map),
        }
    }

    /// For still pictures.
    pub fn skip_to(&mut self, seconds: f32) {
        self.seconds = seconds;
    }

    #[cfg(test)]
    fn seconds(&self) -> f32 {
        self.seconds
    }

    fn advance(&mut self, seconds: f32, cues: &mut Vec<Cue>) -> bool {
        let before = self.seconds;
        self.seconds += seconds;
        let now = self.seconds;
        let ship = self.ship + Vec3::Y * 1.5;
        let sea = self.sea + Vec3::Y * 2.0;
        let wave = |at: f32| (at, Sound::Splash, Some(sea), 1.0);
        for (at, sound, place, volume) in [
            (2.6, Sound::StormBegin, None, 0.9),
            wave(4.3),
            wave(7.9),
            (8.6, Sound::ShipBell, Some(sea), 0.8),
            (11.4, Sound::StormBegin, None, 1.1),
            wave(10.8),
            wave(13.9),
            (15.2, Sound::LordRoar, Some(sea + Vec3::Y * 30.0), 0.9),
            (STRUCK - 0.15, Sound::StormBegin, None, 1.2),
            (STRUCK, Sound::WoodBreak, None, 1.4),
            (STRUCK + 0.1, Sound::BossSlam, None, 1.2),
            (STRUCK + 0.35, Sound::TreeFall, None, 1.0),
            (STRUCK + 0.5, Sound::Splash, None, 1.3),
            (23.0, Sound::Pant, None, 0.7),
            (25.2, Sound::WoodBreak, Some(ship), 1.0),
            (26.4, Sound::CrawlerGrowl, Some(ship), 1.0),
            (27.6, Sound::HitWood, Some(ship), 1.0),
            (29.2, Sound::BruteGrowl, Some(self.thief(0, 29.2).at), 1.0),
            (30.6, Sound::BruteStep, Some(self.thief(0, 30.6).at), 1.0),
            (31.4, Sound::BruteStep, Some(self.thief(0, 31.4).at), 1.0),
            (AWAKE + 0.4, Sound::Gull, Some(ship + Vec3::Y * 12.0), 1.0),
            (36.6, Sound::Pant, None, 0.8),
            (37.6, Sound::StepSand, None, 0.8),
            (39.2, Sound::StepSand, None, 1.0),
            (41.2, Sound::StepSand, None, 1.1),
            (41.8, Sound::StepSand, None, 0.9),
            (45.5, Sound::Gull, Some(ship + Vec3::Y * 16.0), 0.9),
        ] {
            if (before..now).contains(&at) {
                let cue = place.map_or_else(|| Cue::inside(sound), |place| Cue::at(sound, place));
                cues.push(Cue { volume, ..cue });
            }
        }
        now >= LENGTH
    }

    /// What is seen at the moment. After the last waking up that is the `game` that begins.
    pub fn stage<'a>(&'a self, game: &'a Session) -> &'a Session {
        if self.seconds < ASHORE - 1.0 {
            &self.storm
        } else if self.seconds < (ASLEEP + AWAKE) / 2.0 {
            &self.shore
        } else {
            game
        }
    }

    /// How the ship moves in the waves: up and down, and the way it leans.
    fn waves(&self) -> (f32, Quat) {
        swell(self.seconds, 1.0)
    }

    /// Where the thief with this number is: from the ship to the forest, past the player.
    fn thief(&self, number: usize, seconds: f32) -> Actor {
        // Across the view of the player, towards the middle of the island.
        let view = (self.ship - self.spawn).xz().normalize_or(Vec2::X);
        let across = view.perp();
        let inland = across * (-self.ship.xz()).dot(across).signum();
        let (model, loot, height, begins, lane, speed) = match number {
            0 => (Model::Brute, ShipPart::Engine, 2.0, 26.6, 6.6, 1.7),
            1 => (Model::Crawler, ShipPart::Rudder, 1.15, 25.6, 5.0, 2.4),
            _ => (Model::Crawler, ShipPart::Sail, 1.15, 28.0, 7.6, 2.2),
        };
        let gone = (seconds - begins).max(0.0) * speed;
        // Starts beside the hull, on the side that is seen.
        let at = self.ship.xz() - view * (lane + gone * 0.12) + inland * (gone - 4.0);
        Actor {
            model,
            at: Vec3::new(at.x, 0.0, at.y),
            facing: inland,
            loot: Some(loot),
            height,
            speed: if gone > 0.0 { speed } else { 0.0 },
        }
    }

    pub fn shot(&self, map: &Heightmap) -> Shot {
        let t = self.seconds;
        let ground = |at: Vec3| at.with_y(map.height_at(at.x, at.z));
        let caption = (CAPTIONS.iter().zip(story::intro())).find_map(|(&(from, to), words)| {
            let clear = hump(from, from + 0.8, to - 0.8, to, t);
            (clear > 0.0).then_some((words, clear))
        });
        let mut staging = Staging::default();
        let mut lids = 1.0;
        let dark;
        let camera = if t < ASHORE - 1.0 {
            let (up, lean) = self.waves();
            staging.storm = true;
            // The flash, and the one that follows it.
            for at in [2.5, 5.9, 11.3, 14.6, STRUCK - 0.2] {
                let since = t - at;
                if (0.0..0.9).contains(&since) {
                    let again = if since > 0.22 { 0.55 } else { 1.0 };
                    let strength = again * (-7.0 * (since % 0.22)).exp();
                    // Behind what stands there, or anywhere else.
                    let way = bow_of(config::SHIP_FACING, 0.55 + 0.5 * (at * 3.0).sin());
                    let place = self.sea + Vec3::new(way.x, 0.0, way.y) * 95.0;
                    staging.lightning = Some((strength, place));
                }
            }
            dark = (1.0 - smooth(0.0, 1.8, t))
                .max(hump(ON_DECK - 0.5, ON_DECK, ON_DECK, ON_DECK + 0.6, t))
                .max(smooth(STRUCK + 0.35, STRUCK + 0.75, t));
            let middle = self.sea + Vec3::Y * up;
            staging.afloat = Some(Sailing {
                at: middle,
                facing: config::SHIP_FACING,
                lean,
            });
            if t < ON_DECK {
                // From the crest of another wave.
                let way = Vec2::from_angle(0.9 + t * 0.035).rotate(-self.towards);
                let at = self.sea + Vec3::new(way.x, 0.0, way.y) * (16.5 - 0.35 * t);
                let at = at + Vec3::Y * (2.9 + 0.5 * (t * 0.8).sin());
                let mut camera = Camera::facing(at, middle);
                camera.pitch = 0.05 - 0.02 * up;
                camera.roll = 0.035 * (t * 0.9).sin();
                camera
            } else {
                staging.hands = Some(Hands::Brace);
                let way = bow_of(config::SHIP_FACING, 0.86);
                let out = smooth(12.6, 16.5, t);
                let at = self.sea + Vec3::new(way.x, 0.0, way.y) * (78.0 - 12.0 * out);
                staging.giant =
                    (out > 0.0).then_some((at + Vec3::Y * (-26.0 + 14.5 * out), -way, out));
                let facing = config::SHIP_FACING;
                let pose = lean_of(facing) * lean;
                let eye = middle + pose * Vec3::new(0.88, 2.55, -0.85);
                let bow = pose * Vec3::NEG_Z;
                // Looks up at what is coming out of the fog.
                let seen = smooth(14.0, 15.6, t);
                let hit = (-3.0 * (t - STRUCK).max(0.0)).exp() * smooth(STRUCK - 0.05, STRUCK, t);
                let (shake, other) = ((t * 47.0).sin(), (t * 39.0).cos());
                let mut camera = Camera::new(
                    eye + Vec3::new(shake, other, -shake) * 0.10 * hit,
                    bow.x.atan2(-bow.z)
                        + 0.08 * (t * 0.6).sin()
                        + 0.15
                        + 0.60 * seen
                        + 0.05 * shake * hit,
                    bow.y.asin() * 0.75 - 0.08 + 0.20 * seen + 0.07 * other * hit,
                );
                let side = pose * Vec3::X;
                camera.roll = -side.y.asin() * 0.8 + 0.25 * hit;
                camera
            }
        } else {
            // Opens the eyes, and closes them again.
            lids = if t < ASLEEP + 1.0 {
                (0.35 * hump(ASHORE + 0.8, ASHORE + 1.9, ASHORE + 2.3, ASHORE + 2.9, t))
                    .max(0.80 * hump(ASHORE + 3.2, ASHORE + 4.6, ASLEEP - 1.6, ASLEEP, t))
            } else {
                (0.45 * hump(AWAKE, AWAKE + 0.5, AWAKE + 0.6, AWAKE + 0.9, t)).max(smooth(
                    AWAKE + 1.0,
                    AWAKE + 2.0,
                    t,
                )) * (1.0 - hump(38.6, 38.7, 38.72, 38.9, t))
                    * (1.0 - hump(43.0, 43.1, 43.12, 43.3, t))
            };
            dark = 1.0 - smooth(ASHORE + 0.2, ASHORE + 1.0, t);
            if t < ASLEEP {
                for (number, place) in staging.cast[..3].iter_mut().enumerate() {
                    let thief = self.thief(number, t);
                    *place = Some(Actor {
                        at: ground(thief.at),
                        ..thief
                    });
                }
            }
            self.rise(t, map, &mut staging)
        };
        Shot {
            camera,
            staging,
            lids,
            dark,
            caption,
        }
    }

    /// From lying on one side in the sand to standing and looking around.
    fn rise(&self, t: f32, map: &Heightmap, staging: &mut Staging) -> Camera {
        let breath = 0.006 * (t * 1.9).sin();
        // On the elbows, on the knees, and up.
        let steps = [
            smooth(37.0, 38.4, t),
            smooth(39.0, 40.2, t),
            smooth(40.9, 42.4, t),
        ];
        let height = 0.24
            + 0.24 * steps[0]
            + 0.47 * steps[1]
            + (EYE_HEIGHT - 0.95) * steps[2]
            + breath * (1.0 - steps[2] * 0.7);
        // Lies a little nearer to the sea than it will stand.
        let inland = (-self.ship.xz()).normalize_or(Vec2::X);
        let lying = self.spawn - Vec3::new(inland.x, 0.0, inland.y) * 0.5;
        let feet = lying.lerp(self.spawn, steps[2]);
        let feet = feet.with_y(map.height_at(feet.x, feet.z));
        let to_ship = heading(feet, self.ship);
        // Follows the one with the engine a little.
        let thief = self.thief(0, t);
        let follow = smooth(25.5, 27.5, t) * (1.0 - smooth(ASLEEP, AWAKE, t)) * 0.92;
        let mut yaw = turn(to_ship, heading(feet, thief.at), follow);
        let mut pitch = 0.05;
        let mut roll = 0.85 * (1.0 - steps[0]) + 0.10 * hump(38.2, 38.6, 38.9, 39.3, t);
        // Down at the hands, at the ship, and then to where the tracks lead.
        pitch -= 0.75 * hump(37.1, 38.2, 38.9, 39.8, t);
        pitch -= 0.40 * hump(40.0, 40.6, 41.6, 42.6, t);
        roll += 0.03 * (t * 1.1).sin() * (1.0 - steps[2]);
        yaw = turn(yaw, self.last.yaw, smooth(45.2, 47.6, t));
        pitch = mix(pitch, self.last.pitch, smooth(46.0, 48.5, t));
        staging.hands = if (36.9..40.8).contains(&t) {
            let share = hump(36.9, 37.6, 39.9, 40.8, t);
            Some(Hands::Push {
                share,
                ground: height,
            })
        } else if (40.8..45.0).contains(&t) {
            let share = (t - 40.8) / 4.2;
            Some(Hands::Look { share })
        } else {
            None
        };
        let mut camera = Camera::new(feet + Vec3::Y * height, yaw, pitch);
        camera.roll = roll;
        camera
    }
}

/// The direction this far to the right of a bow, as x and z.
fn bow_of(facing: Vec2, right: f32) -> Vec2 {
    Vec2::from_angle(right).rotate(facing)
}

/// The turn of something that looks along `facing`.
fn lean_of(facing: Vec2) -> Quat {
    Quat::from_rotation_y((-facing.x).atan2(-facing.y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Generated;

    #[test]
    fn it_ends_where_the_game_begins() {
        let world = Generated::new(2).expect("the island is fine").world;
        let game = Session::new(&world.map, &world.sites, None);
        let mut scene = Opening::new(&game, &world.map);
        let mut cues = Vec::new();
        let mut before: Option<Camera> = None;
        let mut frames = 0;
        while !scene.advance(1.0 / 60.0, &mut cues) {
            let shot = scene.shot(&world.map);
            let at = shot.camera.position;
            assert!(at.is_finite() && shot.camera.yaw.is_finite());
            assert!(at.y > world.map.height_at(at.x, at.z) + 0.1);
            // Nothing jumps where it can be seen.
            let seen = shot.dark < 0.99 && shot.lids > 0.01;
            if let Some(before) = before.filter(|_| seen) {
                assert!(before.position.distance(at) < 0.3, "at {}", scene.seconds());
            }
            before = seen.then_some(shot.camera);
            frames += 1;
        }
        assert!(frames > 1000 && cues.len() > 20);
        let (end, view) = (before.expect("the eyes are open"), game.view(&world.map));
        assert!(end.position.distance(view.position) < 0.05);
        assert!((end.yaw - view.yaw).sin().abs() < 0.01 && end.roll.abs() < 0.01);
        assert!((end.pitch - view.pitch).abs() < 0.01);
    }

    #[test]
    fn captions_follow_each_other() {
        for pair in CAPTIONS.windows(2) {
            assert!(pair[0].1 <= pair[1].0);
        }
        assert!(CAPTIONS[CAPTIONS.len() - 1].1 <= LENGTH);
        assert_eq!(CAPTIONS.len(), crate::ui::story::intro().len());
    }
}
