//! Plays what `ears` hears. Without a device for sound the game simply stays silent.

mod ambience;
mod ears;
mod sound;

use std::{io::Cursor, sync::mpsc, thread, time::Duration};

use glam::Vec3;
use kira::{
    AudioManager, AudioManagerSettings, Decibels, DefaultBackend, ResourceLimitReached, Tween,
    effect::filter::{FilterBuilder, FilterHandle},
    sound::static_sound::{StaticSoundData, StaticSoundHandle},
    track::{TrackBuilder, TrackHandle},
};
use sim::GameState;
use worldgen::Heightmap;

use crate::{book::Chapter, camera::Camera, session::Session};
use ambience::{Ambience, Level, Loop};
use ears::Ears;

pub use ears::Cue;
pub use sound::Sound;

include!(concat!(env!("OUT_DIR"), "/sounds.rs"));

/// More sounds than this at once are only noise.
const VOICES: usize = 48;
/// What the filter lets through in the air, and with the ears under water.
const OPEN: f64 = 20_000.0;
const MUFFLED: f64 = 520.0;
/// The surroundings are silent below this.
const SILENT: f32 = 0.004;

/// All takes of each sound, in the order of [`Sound::ALL`].
type Bank = Vec<Vec<StaticSoundData>>;

/// A sound of the surroundings, and what its device was last told.
struct Playing {
    data: StaticSoundData,
    handle: Option<StaticSoundHandle>,
    told: Level,
}

pub struct Audio {
    loading: Option<mpsc::Receiver<Player>>,
    player: Option<Player>,
    ears: Ears,
    ambience: Ambience,
    /// The part of the book that was open a frame ago.
    book: Option<Chapter>,
    /// Reused between frames.
    cues: Vec<Cue>,
    planned: Vec<Cue>,
    volume: f32,
    chance: Chance,
    paused: bool,
    /// Whether the last game has been left and none has begun since.
    away: bool,
}

/// What is there once the device is open and all files are read.
struct Player {
    /// Closes the device when dropped.
    manager: AudioManager<DefaultBackend>,
    effects: TrackHandle,
    filter: FilterHandle,
    bank: Bank,
    /// In the order of [`Loop::ALL`].
    surroundings: Vec<Playing>,
    /// For the menus, which are also heard while the game is paused.
    interface: TrackHandle,
    muffled: bool,
}

impl Audio {
    /// Opens the device in the background, because that takes a while.
    pub fn start() -> Self {
        let (sender, receiver) = mpsc::channel();
        let work = move || match Player::open() {
            // Nobody waits any more if the game has been closed meanwhile.
            Ok(player) => drop(sender.send(player)),
            Err(error) => log::warn!("no sound: {error}"),
        };
        let thread = thread::Builder::new().name("sound loader".into());
        if let Err(error) = thread.spawn(work) {
            log::warn!("no sound: {error}");
        }
        Self {
            loading: Some(receiver),
            ..Self::silent()
        }
    }

    fn silent() -> Self {
        Self {
            loading: None,
            player: None,
            ears: Ears::default(),
            ambience: Ambience::default(),
            book: None,
            cues: Vec::with_capacity(VOICES),
            planned: Vec::new(),
            volume: 1.0,
            chance: Chance(0x9e37_79b9),
            paused: false,
            away: false,
        }
    }

    pub fn set_volume(&mut self, percent: u32) {
        // Ears are not linear: this makes half the slider sound about half as loud.
        self.volume = (percent as f32 / 100.0).powf(1.6);
        if let Some(player) = &mut self.player {
            player
                .effects
                .set_volume(decibels(self.volume), glide(0.05));
            player
                .interface
                .set_volume(decibels(self.volume), glide(0.05));
        }
    }

    /// Stops all sounds where they are while the game is paused. Called in every frame.
    pub fn pause(&mut self, paused: bool) {
        self.finish_loading();
        if self.paused == paused {
            return;
        }
        self.paused = paused;
        if let Some(player) = &mut self.player {
            if paused {
                player.effects.pause(glide(0.08));
            } else {
                player.effects.resume(glide(0.08));
            }
        }
    }

    /// Another game begins, so nothing in it has been heard before.
    pub fn forget(&mut self) {
        self.ears = Ears::default();
        self.ambience = Ambience::default();
        self.book = None;
        self.away = false;
        self.cut_off();
    }

    /// Ends every sound of the game at once.
    fn cut_off(&mut self) {
        self.paused = false;
        if let Some(player) = &mut self.player
            && let Err(error) = player.renew(self.volume)
        {
            log::warn!("no sound any more: {error}");
            self.player = None;
        }
    }

    /// Nobody is on the island any more, so its sounds end. Only the first call does something.
    pub fn leave(&mut self) {
        if self.away {
            return;
        }
        self.away = true;
        self.ambience = Ambience::default();
        if self.paused {
            // They are silent already, and must not go on in the menu.
            self.cut_off();
        } else if let Some(player) = &mut self.player {
            player.surround(self.ambience.levels());
        }
    }

    /// A button of the menus was pressed.
    pub fn click(&mut self) {
        if let Some(player) = &mut self.player {
            let sound = &player.bank[Sound::Click as usize][0];
            let volume = decibels(Sound::Click.manner().loudness);
            // One click less is no loss.
            let _ = player.interface.play(sound.volume(volume));
        }
    }

    /// Plays what belongs to no game, in the frame after this.
    pub fn plan(&mut self, cues: &mut Vec<Cue>) {
        self.planned.append(cues);
    }

    /// Plays what has happened in the last frame.
    pub fn hear(&mut self, session: &Session, camera: &Camera, map: &Heightmap, elapsed: Duration) {
        self.cues.clear();
        self.cues.append(&mut self.planned);
        let state = session.state();
        let seconds = elapsed.as_secs_f32().min(0.25);
        self.ears.listen(
            state,
            session.events(),
            map,
            seconds,
            &mut self.chance,
            &mut self.cues,
        );
        self.ambience.listen(
            state,
            map,
            camera,
            seconds,
            &mut self.chance,
            &mut self.cues,
        );
        let book = session.book();
        // Closing it is silent.
        if book != self.book && book.is_some() {
            self.cues.push(Cue::inside(Sound::Page));
        }
        self.book = book;
        let Some(player) = &mut self.player else {
            return;
        };
        player.surround(self.ambience.levels());
        player.muffle(is_under_water(state, camera));
        for cue in &self.cues {
            player.play(cue, camera, &mut self.chance);
        }
    }

    fn finish_loading(&mut self) {
        let Some(loading) = &self.loading else {
            return;
        };
        match loading.try_recv() {
            Ok(mut player) => {
                player.effects.set_volume(decibels(self.volume), glide(0.0));
                player
                    .interface
                    .set_volume(decibels(self.volume), glide(0.0));
                if self.paused {
                    player.effects.pause(glide(0.0));
                }
                self.player = Some(player);
                self.loading = None;
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => self.loading = None,
        }
    }
}

impl Player {
    fn open() -> Result<Self, Box<dyn std::error::Error>> {
        let bank = read_bank()?;
        let surroundings = read_loops()?;
        let mut manager = AudioManager::<DefaultBackend>::new(AudioManagerSettings::default())?;
        let (effects, filter) = track(&mut manager)?;
        let interface = manager.add_sub_track(TrackBuilder::new().sound_capacity(8))?;
        log::info!("sound ready, {} files", FILES.len() + LOOPS.len());
        Ok(Self {
            manager,
            effects,
            filter,
            bank,
            surroundings,
            interface,
            muffled: false,
        })
    }

    /// Cuts off whatever is still sounding.
    fn renew(&mut self, volume: f32) -> Result<(), ResourceLimitReached> {
        (self.effects, self.filter) = track(&mut self.manager)?;
        self.effects.set_volume(decibels(volume), glide(0.0));
        for playing in &mut self.surroundings {
            playing.handle = None;
        }
        self.muffled = false;
        Ok(())
    }

    fn muffle(&mut self, muffled: bool) {
        if self.muffled != muffled {
            self.muffled = muffled;
            let cutoff = if muffled { MUFFLED } else { OPEN };
            self.filter.set_cutoff(cutoff, glide(0.12));
        }
    }

    /// Starts, moves and stops the sounds of the surroundings. Only what is heard is played.
    fn surround(&mut self, levels: &ambience::Levels) {
        for ((playing, level), which) in self.surroundings.iter_mut().zip(levels).zip(Loop::ALL) {
            let Some(handle) = &mut playing.handle else {
                if level.volume > 2.0 * SILENT {
                    let sound = (playing.data)
                        .loop_region(..)
                        .volume(decibels(level.volume))
                        .panning(level.side)
                        .fade_in_tween(glide(0.5));
                    // With no room for it, the next frame tries again.
                    playing.handle = self.effects.play(sound).ok();
                    playing.told = *level;
                    log::debug!("{which:?} begins");
                }
                continue;
            };
            if level.volume < SILENT {
                handle.stop(glide(0.3));
                log::debug!("{which:?} ends");
                playing.handle = None;
                continue;
            }
            // Smaller changes are not heard.
            let told = &mut playing.told;
            if (level.volume - told.volume).abs() > 0.02 * told.volume.max(0.05) {
                handle.set_volume(decibels(level.volume), glide(0.08));
                told.volume = level.volume;
            }
            if (level.side - told.side).abs() > 0.01 {
                handle.set_panning(level.side, glide(0.08));
                told.side = level.side;
            }
        }
    }

    fn play(&mut self, cue: &Cue, camera: &Camera, chance: &mut Chance) {
        let manner = cue.sound.manner();
        let (near, side) = match cue.place {
            Some(place) => heard(camera, place, manner.reach),
            None => (1.0, 0.0),
        };
        let volume = near * manner.loudness * cue.volume;
        // Below -46 dB nobody hears it among the others.
        if volume < 0.005 {
            return;
        }
        let takes = &self.bank[cue.sound as usize];
        let take = &takes[(chance.roll() * takes.len() as f32) as usize % takes.len()];
        let pitch = f64::from(cue.pitch * (0.95 + 0.10 * chance.roll()));
        let sound = take
            .volume(decibels(volume))
            .panning(side)
            .playback_rate(pitch);
        // With all voices taken, one more would not be missed.
        let _ = self.effects.play(sound);
    }
}

type Track = (TrackHandle, FilterHandle);

fn track(manager: &mut AudioManager) -> Result<Track, ResourceLimitReached> {
    let mut track = TrackBuilder::new().sound_capacity(VOICES + 2 * Loop::ALL.len());
    let filter = track.add_effect(FilterBuilder::new().cutoff(OPEN));
    Ok((manager.add_sub_track(track)?, filter))
}

/// How loud something is from 0 to 1, and on which side from -1 to 1.
fn heard(camera: &Camera, place: Vec3, reach: f32) -> (f32, f32) {
    let offset = place - camera.position;
    let distance = offset.length();
    let near = (1.0 - distance / reach.max(0.1)).max(0.0);
    let way = offset / distance.max(0.01);
    let (sin, cos) = camera.yaw.sin_cos();
    let right = Vec3::new(cos, 0.0, sin);
    // At the own feet there is no side.
    let apart = (distance / 2.5).min(1.0);
    let behind = 1.0 - 0.18 * apart * (-way.dot(camera.forward())).max(0.0);
    (near * near * behind, 0.75 * apart * way.dot(right))
}

fn is_under_water(state: &GameState, camera: &Camera) -> bool {
    let eyes = camera.position.y - state.player.position.y;
    state.player.depth > eyes.max(0.0)
}

fn decibels(amplitude: f32) -> Decibels {
    if amplitude <= 0.001 {
        Decibels::SILENCE
    } else {
        Decibels(20.0 * amplitude.log10())
    }
}

fn glide(seconds: f32) -> Tween {
    Tween {
        duration: Duration::from_secs_f32(seconds),
        ..Default::default()
    }
}

/// Reads all files. An error names the file, because people put their own there.
fn read_bank() -> Result<Bank, String> {
    let mut bank: Bank = vec![Vec::new(); Sound::ALL.len()];
    for (file, bytes) in FILES {
        let sound = file
            .rsplit_once('_')
            .and_then(|(name, _)| Sound::ALL.iter().find(|s| s.manner().name == name))
            .ok_or(format!("no sound is called like the file {file}"))?;
        let data = StaticSoundData::from_cursor(Cursor::new(*bytes))
            .map_err(|error| format!("cannot read the file {file}: {error}"))?;
        bank[*sound as usize].push(data);
    }
    match bank.iter().position(Vec::is_empty) {
        Some(missing) => Err(format!(
            "there is no file {}_1.ogg",
            Sound::ALL[missing].manner().name
        )),
        None => Ok(bank),
    }
}

fn read_loops() -> Result<Vec<Playing>, String> {
    (Loop::ALL.iter())
        .map(|which| {
            let name = which.manner().0;
            let (_, bytes) = (LOOPS.iter().find(|(file, _)| *file == name))
                .ok_or(format!("there is no file {name}.ogg"))?;
            let data = StaticSoundData::from_cursor(Cursor::new(*bytes))
                .map_err(|error| format!("cannot read the file {name}: {error}"))?;
            Ok(Playing {
                data,
                handle: None,
                told: Level::default(),
            })
        })
        .collect()
}

/// Small numbers by chance, only for what is heard. Never touches the chance of the rules.
#[derive(Debug)]
pub struct Chance(u32);

impl Chance {
    /// From 0 up to 1.
    fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_has_files_that_can_be_played() {
        let bank = read_bank().unwrap();
        for (sound, takes) in Sound::ALL.iter().zip(&bank) {
            assert_eq!(Sound::ALL[*sound as usize], *sound);
            for take in takes {
                let seconds = take.duration().as_secs_f32();
                assert!((0.03..12.0).contains(&seconds), "{sound:?} {seconds}");
                let peak = (take.frames.iter())
                    .map(|f| f.left.abs().max(f.right.abs()))
                    .fold(0.0, f32::max);
                assert!((0.1..=1.05).contains(&peak), "{sound:?} {peak}");
            }
        }
    }

    #[test]
    fn the_surroundings_repeat_without_a_gap() {
        let loops = read_loops().unwrap();
        assert_eq!(loops.len(), LOOPS.len(), "a file that nobody plays");
        let mut bytes = 0;
        for (which, playing) in Loop::ALL.iter().zip(&loops) {
            assert_eq!(Loop::ALL[*which as usize], *which);
            let frames = &playing.data.frames;
            bytes += std::mem::size_of_val(&**frames);
            let value = |i: usize| (frames[i].left + frames[i].right) / 2.0;
            let steps = (1..frames.len()).map(|i| (value(i) - value(i - 1)).powi(2));
            let usual = (steps.sum::<f32>() / frames.len() as f32).sqrt();
            let joint = (value(0) - value(frames.len() - 1)).abs();
            assert!(
                joint < 6.0 * usual,
                "{which:?} jumps by {joint}, usually {usual}"
            );
            // Nor may there be silence at the joint, which the coding sometimes leaves.
            let loud = |range: std::ops::Range<usize>| {
                let n = range.len() as f32;
                (range.map(|i| value(i).powi(2)).sum::<f32>() / n).sqrt()
            };
            let all = loud(0..frames.len());
            if *which != Loop::Birds {
                assert!(loud(0..400) > 0.03 * all, "{which:?} begins in silence");
                let end = frames.len() - 400..frames.len();
                assert!(loud(end) > 0.03 * all, "{which:?} ends in silence");
            }
        }
        assert!(bytes < 70_000_000, "{bytes} bytes");
    }

    #[test]
    fn sounds_fade_with_distance_and_come_from_their_side() {
        // Looks along -z, so +x is on the right.
        let camera = Camera::new(Vec3::ZERO, 0.0, 0.0);
        let at = |x, z| heard(&camera, Vec3::new(x, 0.0, z), 40.0);
        assert!(at(10.0, 0.0).1 > 0.5 && at(-10.0, 0.0).1 < -0.5);
        assert!(at(0.0, -10.0).1.abs() < 0.01);
        assert!(at(0.0, -5.0).0 > at(0.0, -20.0).0);
        assert!(at(0.0, -10.0).0 > at(0.0, 10.0).0);
        assert_eq!(at(0.0, -41.0).0, 0.0);
    }

    #[test]
    fn chance_stays_in_its_range() {
        let mut chance = Chance(1);
        let mean = (0..1000).map(|_| chance.roll()).sum::<f32>() / 1000.0;
        assert!((0.4..0.6).contains(&mean), "{mean}");
    }
}
