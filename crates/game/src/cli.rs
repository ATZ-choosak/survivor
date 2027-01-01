//! Command-line options.

use std::path::PathBuf;

use glam::Vec3;

use crate::{
    camera::Camera,
    language::Language,
    scenes::Scene,
    settings::{Level, Preset},
};

const USAGE: &str = "\
options:
  --no-vsync            present frames as fast as possible
  --fullscreen          borderless window covering the screen

for testing; any of these skips the menu, uses default settings, and neither reads nor writes
files:
  --seed N              island to generate (default 1)
  --pose X,Y,Z,YAW,PITCH  start with the fly camera there, in metres and degrees;
                          yaw 0 looks along -Z, positive turns right
  --time HOUR           start at this time of day from 0 to 24 (default 6, sunrise);
                          the sun sets at 18
  --quality NAME        auto, low, medium, high (default) or ultra
  --scene NAME          set up a situation: beach, workshop, enemies, build, build-blocked, pickups, swipe,
                          charge, slam, stagger, departure, drowning, wreck, dials, cave, temple,
                          collapse, wreck-door, cave-door, temple-door, dread, chop, fell, felled, mine, iron-ore,
                          coal-ore, forest, river, waterfall, peak, cavern, cavern-door,
                          shrine, tower, old-camp, stone-circle, animals, shower, snowfall,
                          village, ambush, beacon, beacon-lit, reef, sunken-ship, shark, markers, house, blueprints, swim, wade,
                          fishing, prowlers, pounce, book-pack, book-house or book-food
  --demo SPEED          the game plays itself, this many times as fast, from 1 to 16; begins with
                          the intro unless there is a scene, pose or time
  --capture FILE.bmp    save one 1920x1080 frame and exit
  --screen NAME         draw this screen over the capture: loading, menu, new, credits, settings, hud,
                          craft, pause, dead, escaped, intro, outro or note. Without a capture only
                          intro and outro, which are played
  --moment SECONDS      how far the intro or outro is in the capture, from 0 to 60
  --thai                in Thai";

/// The UI to draw over a capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StillScreen {
    Loading,
    Menu,
    New,
    Credits,
    Settings,
    Hud,
    Craft,
    Pause,
    Dead,
    Escaped,
    Intro,
    Outro,
    /// A page of the journal.
    Note,
}

impl StillScreen {
    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "loading" => Self::Loading,
            "menu" => Self::Menu,
            "new" => Self::New,
            "credits" => Self::Credits,
            "settings" => Self::Settings,
            "hud" => Self::Hud,
            "craft" => Self::Craft,
            "pause" => Self::Pause,
            "dead" => Self::Dead,
            "escaped" => Self::Escaped,
            "intro" => Self::Intro,
            "outro" => Self::Outro,
            "note" => Self::Note,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub seed: Option<u32>,
    pub pose: Option<Camera>,
    /// Hour on a 24-hour clock.
    pub time: Option<f32>,
    pub quality: Option<Preset>,
    pub scene: Option<Scene>,
    /// How fast the game plays itself, if it does.
    pub demo: Option<f32>,
    pub vsync: bool,
    pub fullscreen: bool,
    pub capture: Option<PathBuf>,
    pub screen: Option<StillScreen>,
    /// Seconds into the cutscene for a picture of it.
    pub moment: f32,
    pub language: Language,
}

impl Options {
    pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut options = Self {
            seed: None,
            pose: None,
            time: None,
            quality: None,
            scene: None,
            demo: None,
            vsync: true,
            fullscreen: false,
            capture: None,
            screen: None,
            moment: 12.0,
            language: Language::default(),
        };
        while let Some(arg) = args.next() {
            let mut value = || args.next().ok_or(format!("{arg} needs a value\n{USAGE}"));
            match arg.as_str() {
                "--seed" => {
                    let text = value()?;
                    let seed = text.parse();
                    options.seed = Some(seed.map_err(|_| format!("bad seed '{text}'\n{USAGE}"))?);
                }
                "--pose" => {
                    let text = value()?;
                    options.pose =
                        Some(parse_pose(&text).ok_or(format!("bad pose '{text}'\n{USAGE}"))?);
                }
                "--time" => {
                    let text = value()?;
                    let hour = text.parse().ok().filter(|h| (0.0..=24.0).contains(h));
                    options.time = Some(hour.ok_or(format!("bad time '{text}'\n{USAGE}"))?);
                }
                "--demo" => {
                    let text = value()?;
                    let speed = text.parse().ok().filter(|s| (1.0..=16.0).contains(s));
                    options.demo = Some(speed.ok_or(format!("bad speed '{text}'\n{USAGE}"))?);
                }
                "--quality" => {
                    let text = value()?;
                    let preset = parse_preset(&text);
                    options.quality =
                        Some(preset.ok_or(format!("unknown quality '{text}'\n{USAGE}"))?);
                }
                "--scene" => {
                    let text = value()?;
                    let scene = Scene::ALL.into_iter().find(|scene| scene.name() == text);
                    options.scene = Some(scene.ok_or(format!("unknown scene '{text}'\n{USAGE}"))?);
                }
                "--screen" => {
                    let text = value()?;
                    let screen = StillScreen::parse(&text);
                    options.screen =
                        Some(screen.ok_or(format!("unknown screen '{text}'\n{USAGE}"))?);
                }
                "--moment" => {
                    let text = value()?;
                    let moment = text.parse().ok().filter(|s| (0.0..=60.0).contains(s));
                    options.moment = moment.ok_or(format!("bad moment '{text}'\n{USAGE}"))?;
                }
                "--thai" => options.language = Language::Thai,
                "--no-vsync" => options.vsync = false,
                "--fullscreen" => options.fullscreen = true,
                "--capture" => options.capture = Some(value()?.into()),
                _ => return Err(format!("unknown option '{arg}'\n{USAGE}")),
            }
        }
        let film = matches!(
            options.screen,
            None | Some(StillScreen::Intro | StillScreen::Outro)
        );
        if !film && options.capture.is_none() {
            return Err(format!("this --screen only works with --capture\n{USAGE}"));
        }
        Ok(options)
    }

    /// The film that a test run begins with.
    pub fn film(&self) -> Option<StillScreen> {
        let plain = self.scene.is_none() && self.pose.is_none() && self.time.is_none();
        (self.screen).or((self.demo.is_some() && plain).then_some(StillScreen::Intro))
    }

    /// Whether this run is a test, which must not touch the files of the player.
    pub fn is_test(&self) -> bool {
        self.seed.is_some()
            || self.pose.is_some()
            || self.time.is_some()
            || self.quality.is_some()
            || self.scene.is_some()
            || self.demo.is_some()
            || self.screen.is_some()
            || self.capture.is_some()
    }
}

fn parse_preset(name: &str) -> Option<Preset> {
    Some(match name {
        "auto" => Preset::Auto,
        "low" => Preset::Fixed(Level::Low),
        "medium" => Preset::Fixed(Level::Medium),
        "high" => Preset::Fixed(Level::High),
        "ultra" => Preset::Fixed(Level::Ultra),
        _ => return None,
    })
}

fn parse_pose(text: &str) -> Option<Camera> {
    let mut numbers = [0.0f32; 5];
    let mut parts = text.split(',');
    for number in &mut numbers {
        *number = parts.next()?.trim().parse().ok()?;
    }
    let [x, y, z, yaw, pitch] = numbers;
    (parts.next().is_none() && numbers.iter().all(|n| n.is_finite()))
        .then(|| Camera::new(Vec3::new(x, y, z), yaw.to_radians(), pitch.to_radians()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Options, String> {
        Options::parse(args.iter().map(|arg| arg.to_string()))
    }

    #[test]
    fn options_are_read() {
        let defaults = parse(&[]).unwrap();
        assert_eq!((defaults.seed, defaults.vsync), (None, true));
        assert_eq!(defaults.time, None);
        assert!(!defaults.is_test());
        assert!(!parse(&["--no-vsync", "--fullscreen"]).unwrap().is_test());

        let options = parse(&[
            "--seed",
            "7",
            "--pose",
            "1,-2.5,3,90,-45",
            "--time",
            "18.5",
            "--no-vsync",
            "--capture",
            "a.bmp",
            "--screen",
            "hud",
            "--scene",
            "slam",
            "--quality",
            "low",
        ])
        .unwrap();
        assert!(options.is_test());
        assert_eq!((options.seed, options.vsync), (Some(7), false));
        assert_eq!(options.screen, Some(StillScreen::Hud));
        assert_eq!(options.scene, Some(Scene::Slam));
        assert_eq!(options.quality, Some(Preset::Fixed(Level::Low)));
        assert_eq!(options.capture, Some("a.bmp".into()));
        assert_eq!(options.time, Some(18.5));
        let camera = options.pose.unwrap();
        assert_eq!(camera.position, Vec3::new(1.0, -2.5, 3.0));
        assert_eq!(camera.yaw, 90f32.to_radians());
    }

    #[test]
    fn mistakes_are_reported() {
        for args in [
            &["--sede", "7"][..],
            &["--seed"],
            &["--seed", "-1"],
            &["--pose", "1,2,3,4"],
            &["--pose", "1,2,3,4,5,6"],
            &["--pose", "1,2,NaN,4,5"],
            &["--time", "24.5"],
            &["--time", "NaN"],
            &["--quality", "best"],
            &["--scene", "party"],
            &["--screen", "hud"],
            &["--screen", "tv", "--capture", "a.bmp"],
        ] {
            assert!(parse(args).is_err(), "{args:?}");
        }
    }
}
