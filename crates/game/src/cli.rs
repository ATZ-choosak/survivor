//! Command-line options.

use std::path::PathBuf;

use glam::Vec3;

use crate::camera::Camera;

const USAGE: &str = "\
options:
  --seed N              island to generate (default 1)
  --pose X,Y,Z,YAW,PITCH  start with the fly camera there, in metres and degrees;
                          yaw 0 looks along -Z, positive turns right
  --time HOUR           start at this time of day from 0 to 24 (default 6, sunrise);
                          the sun sets at 18
  --no-vsync            present frames as fast as possible
  --fullscreen          borderless window covering the screen
  --capture FILE.bmp    save one 1920x1080 frame and exit";

#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub seed: u32,
    pub pose: Option<Camera>,
    /// Hour on a 24-hour clock.
    pub time: Option<f32>,
    pub vsync: bool,
    pub fullscreen: bool,
    pub capture: Option<PathBuf>,
}

impl Options {
    pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut options = Self {
            seed: 1,
            pose: None,
            time: None,
            vsync: true,
            fullscreen: false,
            capture: None,
        };
        while let Some(arg) = args.next() {
            let mut value = || args.next().ok_or(format!("{arg} needs a value\n{USAGE}"));
            match arg.as_str() {
                "--seed" => {
                    let text = value()?;
                    options.seed = text
                        .parse()
                        .map_err(|_| format!("bad seed '{text}'\n{USAGE}"))?;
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
                "--no-vsync" => options.vsync = false,
                "--fullscreen" => options.fullscreen = true,
                "--capture" => options.capture = Some(value()?.into()),
                _ => return Err(format!("unknown option '{arg}'\n{USAGE}")),
            }
        }
        Ok(options)
    }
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
        assert_eq!((defaults.seed, defaults.vsync), (1, true));
        assert_eq!(defaults.time, None);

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
        ])
        .unwrap();
        assert_eq!((options.seed, options.vsync), (7, false));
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
        ] {
            assert!(parse(args).is_err(), "{args:?}");
        }
    }
}
