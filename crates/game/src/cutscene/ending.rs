//! How a won game ends: the ship gets away from the beach, over the reef and past what guards the
//! island, and sails into the sunrise. It goes on behind the last screen.

use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use sim::{DayPhase, GameState, RunState, Shower, Weather, config};
use worldgen::{Heightmap, SEA_LEVEL};

use super::{Actor, CAST, Hands, Sailing, Shot, Staging, hump, lean_of, smooth, swell};
use crate::{
    audio::{Cue, Sound},
    camera::Camera,
    figures::Model,
    session::Session,
    ui::story,
};

/// When each part begins, in seconds.
const AT_THE_HELM: f32 = 8.0;
const REEF: f32 = 13.0;
const LOOKING_BACK: f32 = 17.0;
const SUNRISE: f32 = 29.5;
pub const LENGTH: f32 = 45.0;
const CAPTIONS: [(f32, f32); 5] = [
    (1.0, 7.4),
    (9.0, 15.8),
    (18.6, 26.5),
    (31.5, 37.0),
    (38.0, 44.0),
];
/// Whoever runs after the ship: who it is, how far to the side of the camera and behind it, how
/// far it goes into the water, and how fast.
const PACK: [(Model, f32, f32, f32, f32); CAST] = [
    (Model::Crawler, -2.2, -1.0, 2.6, 5.4),
    (Model::Crawler, 2.4, -3.5, 3.0, 5.6),
    (Model::Brute, -4.6, -2.0, 3.4, 4.0),
    (Model::Crawler, -7.0, 1.5, 1.8, 5.2),
    (Model::Crawler, 5.2, -7.0, 2.2, 5.8),
    (Model::Brute, 7.6, -5.0, 2.9, 4.2),
    (Model::Crawler, -3.4, -9.0, 1.4, 5.9),
];
/// How much deeper the ship lies than in the opening, where the waves would wash over the deck.
const LADEN: f32 = 0.24;
/// The sun rises here, and nothing is in the way.
const EAST: Vec2 = Vec2::X;

pub struct Ending {
    seconds: f32,
    /// The beach behind the ship.
    night: Session,
    /// Far out, on the next morning.
    dawn: Session,
    /// Where the water begins, and where the ship floats at first.
    shore: Vec2,
    start: Vec2,
    out: Vec2,
    /// Seconds since the last wave behind the ship.
    wake: f32,
}

impl Ending {
    /// Copies the game, so make it when a game ends and not during one.
    pub fn new(game: &Session, map: &Heightmap) -> Self {
        let state = game.state();
        let ship = state.shipyard.position.xz();
        let out = ship.normalize_or(Vec2::X);
        let until = |depth: f32| {
            let mut at = ship;
            while map.height_at(at.x, at.y) > SEA_LEVEL - depth && at.distance(ship) < 400.0 {
                at += out * 0.5;
            }
            at
        };
        let (shore, start) = (until(0.05), until(1.5));
        let mut night = state.clone();
        clear(&mut night);
        // Whatever was built stays, except where the camera is.
        let eye = shore - out * 9.0;
        (night.buildings).retain(|building| building.distance(eye) > 7.0);
        night.start_at(DayPhase::Night, config::NIGHT_TICKS * 4 / 5);
        let mut dawn = state.clone();
        clear(&mut dawn);
        let mut dawn = Session::resume(dawn);
        dawn.start_at_hour(6.35);
        Self {
            seconds: 0.0,
            night: Session::resume(night),
            dawn,
            shore,
            start,
            out,
            wake: 0.0,
        }
    }

    /// For still pictures.
    pub fn skip_to(&mut self, seconds: f32) {
        self.seconds = seconds;
    }

    pub fn advance(&mut self, seconds: f32, cues: &mut Vec<Cue>) -> bool {
        let before = self.seconds;
        self.seconds += seconds;
        let now = self.seconds;
        let flat = |at: Vec2| at.extend(SEA_LEVEL + 1.5).xzy();
        let ship = flat(self.ship_at(now).0);
        let beach = flat(self.shore);
        for (at, sound, place, volume) in [
            (0.3, Sound::CrawlerGrowl, Some(beach), 1.0),
            (1.2, Sound::BruteGrowl, Some(beach), 1.0),
            (2.0, Sound::Splash, Some(beach), 1.0),
            (2.5, Sound::Splash, Some(beach), 0.9),
            (3.1, Sound::CrawlerGrowl, Some(beach), 1.1),
            (3.6, Sound::Splash, Some(beach), 1.0),
            (4.4, Sound::BruteAttack, Some(beach), 1.1),
            (5.6, Sound::ShipBell, Some(ship), 0.9),
            (6.4, Sound::BruteGrowl, Some(beach), 1.0),
            (8.8, Sound::Pant, None, 0.7),
            (10.4, Sound::Splash, None, 0.7),
            (REEF, Sound::WoodBreak, None, 1.1),
            (REEF + 0.1, Sound::HitWood, None, 1.1),
            (REEF + 0.7, Sound::HitWood, None, 0.8),
            (REEF + 1.0, Sound::Splash, None, 1.2),
            (22.2, Sound::LordRoar, Some(beach + Vec3::Y * 20.0), 1.2),
            (SUNRISE + 1.0, Sound::Dawn, None, 0.9),
            (SUNRISE + 3.5, Sound::Gull, Some(ship + Vec3::Y * 9.0), 1.0),
            (SUNRISE + 9.0, Sound::Gull, Some(ship + Vec3::Y * 12.0), 0.8),
            (SUNRISE + 12.5, Sound::ShipBell, Some(ship), 0.6),
        ] {
            if (before..now).contains(&at) {
                let cue = place.map_or_else(|| Cue::inside(sound), |place| Cue::at(sound, place));
                cues.push(Cue { volume, ..cue });
            }
        }
        self.wake += seconds;
        let due = self.wake > 0.28;
        if due {
            self.wake = 0.0;
        }
        let (at, facing) = self.ship_at(now);
        let stern = due.then_some((at - facing * 3.6, 0.9));
        let stage = if now < SUNRISE {
            &mut self.night
        } else {
            &mut self.dawn
        };
        stage.stir(seconds, stern);
        now >= LENGTH
    }

    pub fn stage(&self) -> &Session {
        if self.seconds < SUNRISE {
            &self.night
        } else {
            &self.dawn
        }
    }

    /// Where the ship is and where it heads for.
    fn ship_at(&self, t: f32) -> (Vec2, Vec2) {
        if t < SUNRISE {
            (self.start + self.out * (1.3 * t + 0.10 * t * t), self.out)
        } else {
            (EAST * (1500.0 + 2.4 * (t - SUNRISE)), EAST)
        }
    }

    fn pack(&self, number: usize, t: f32) -> Actor {
        let (model, side, behind, far, speed) = PACK[number];
        let gone = -9.0 + behind + speed * t;
        let runs = gone < far;
        let at = self.shore + self.out * gone.min(far) + self.out.perp() * side;
        Actor {
            model,
            at: at.extend(0.0).xzy(),
            facing: self.out,
            loot: None,
            height: 0.0,
            speed: if runs { speed } else { 0.0 },
        }
    }

    pub fn shot(&self, map: &Heightmap) -> Shot {
        let t = self.seconds;
        let ground = |at: Vec3| at.with_y(map.height_at(at.x, at.z));
        let caption = (CAPTIONS.iter().zip(story::outro())).find_map(|(&(from, to), words)| {
            let clear = hump(from, from + 0.8, to - 0.8, to, t);
            (clear > 0.0).then_some((words, clear))
        });
        let (at, facing) = self.ship_at(t);
        // Calmer with every minute away from the island.
        let calm = if t < SUNRISE { 0.35 } else { 0.28 };
        let (up, lean) = swell(t * 0.8, calm);
        let middle = at.extend(SEA_LEVEL + up - LADEN).xzy();
        let mut staging = Staging {
            afloat: Some(Sailing {
                at: middle,
                facing,
                lean,
            }),
            ..Staging::default()
        };
        let pose = lean_of(facing) * lean;
        let dark = [AT_THE_HELM, LOOKING_BACK]
            .into_iter()
            .map(|cut| hump(cut - 0.35, cut, cut, cut + 0.4, t))
            .fold(1.0 - smooth(0.0, 1.4, t), f32::max)
            .max(hump(SUNRISE - 1.6, SUNRISE, SUNRISE, SUNRISE + 2.2, t));
        let camera = if t < AT_THE_HELM {
            for (number, place) in staging.cast.iter_mut().enumerate() {
                let actor = self.pack(number, t);
                *place = Some(Actor {
                    at: ground(actor.at),
                    ..actor
                });
            }
            // Among them, as they run past.
            let eye = self.shore - self.out * (9.0 - 0.45 * t);
            let eye = ground(eye.extend(0.0).xzy()) + Vec3::Y * (1.7 + 0.03 * (t * 5.0).sin());
            let mut camera = Camera::facing(eye, middle);
            camera.pitch = 0.06;
            camera.roll = 0.02 * (t * 1.3).sin();
            camera
        } else if t < LOOKING_BACK {
            let hit = (-2.2 * (t - REEF).max(0.0)).exp() * smooth(REEF - 0.04, REEF, t);
            let (shake, other) = ((t * 43.0).sin(), (t * 37.0).cos());
            let down = 0.20 + 0.05 * hit * other;
            // The wheel stands at the same place before the eyes.
            staging.hands = Some(Hands::Helm {
                wheel: Quat::from_rotation_x(down) * (HELM - EYE_AT_HELM),
                tilt: down,
                turn: super::helm(t),
            });
            let bow = pose * Vec3::NEG_Z;
            let eye = middle + pose * EYE_AT_HELM;
            let jolt = Vec3::new(shake, other, -shake) * 0.035 * hit;
            let mut camera = Camera::new(
                eye + jolt,
                bow.x.atan2(-bow.z) + 0.03 * shake * hit,
                bow.y.asin() - down,
            );
            camera.roll = -(pose * Vec3::X).y.asin() + 0.08 * hit * other;
            camera
        } else if t < SUNRISE {
            let out = smooth(18.5, 22.0, t) * (1.0 - smooth(25.0, 28.8, t));
            let place = self.shore + self.out * 20.0 + self.out.perp() * 13.0;
            let feet = place.extend(SEA_LEVEL - 27.0 + 17.0 * out).xzy();
            staging.giant = (out > 0.0).then_some((feet, self.out, out.max(0.35)));
            let eye = middle + pose * Vec3::new(0.62, 2.55, 3.0);
            let back = Camera::facing(eye, (self.shore + self.out.perp() * 5.0).extend(0.0).xzy());
            let mut camera = Camera::new(eye, back.yaw + 0.03 * (t * 0.5).sin(), 0.10);
            camera.roll = (pose * Vec3::X).y.asin() * 0.6;
            camera
        } else {
            // Past the ship and up, until there is nothing but water around it.
            let gone = t - SUNRISE;
            let rise = smooth(0.0, 16.0, gone);
            let way = Vec2::from_angle(0.62 - 0.034 * gone.min(40.0)).rotate(-facing);
            let eye = middle.xz() + way * (13.5 + 6.0 * rise);
            let eye = eye.extend(SEA_LEVEL + 1.7 + 4.2 * rise).xzy();
            let mut camera = Camera::facing(eye, middle);
            camera.pitch = 0.13 - 0.16 * rise;
            camera
        };
        Shot {
            camera,
            staging,
            lids: 1.0,
            dark,
            caption,
        }
    }
}

/// Where the middle of the wheel is on the ship, and the eyes of whoever stands behind it.
pub const HELM: Vec3 = Vec3::new(0.0, 1.54, 2.85);
const EYE_AT_HELM: Vec3 = Vec3::new(0.0, 2.34, 3.72);

fn clear(state: &mut GameState) {
    state.run = RunState::Surviving;
    state.enemies.clear();
    state.animals.clear();
    state.spits.clear();
    state.phantom = None;
    state.player.held = None;
    state.player.light = None;
    state.weather = Weather::Clear {
        ticks_left: config::seconds(600),
    };
    state.shower = Shower::Dry {
        ticks_left: config::seconds(600),
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Generated;

    #[test]
    fn the_ship_gets_away_from_every_beach() {
        for seed in 1..=3 {
            let world = Generated::new(seed).expect("the island is fine").world;
            let map = &world.map;
            let game = Session::new(map, &world.sites, None);
            let mut scene = Ending::new(&game, map);
            let mut cues = Vec::new();
            let mut before: Option<Camera> = None;
            loop {
                let over = scene.advance(1.0 / 60.0, &mut cues);
                let shot = scene.shot(map);
                let at = shot.camera.position;
                assert!(at.is_finite() && shot.camera.yaw.is_finite());
                assert!(at.y > map.height_at(at.x, at.z) + 0.5);
                let ship = shot.staging.afloat.expect("it is at sea").at;
                assert!(
                    map.height_at(ship.x, ship.z) < SEA_LEVEL - 0.75,
                    "seed {seed}: aground after {} s",
                    scene.seconds
                );
                let seen = shot.dark < 0.9;
                if let Some(before) = before.filter(|_| seen) {
                    assert!(before.position.distance(at) < 0.3, "at {}", scene.seconds);
                }
                before = seen.then_some(shot.camera);
                if over {
                    break;
                }
            }
            assert!(cues.len() > 15);
        }
    }

    #[test]
    fn captions_follow_each_other() {
        for pair in CAPTIONS.windows(2) {
            assert!(pair[0].1 <= pair[1].0);
        }
        assert!(CAPTIONS[CAPTIONS.len() - 1].1 <= LENGTH);
    }
}
