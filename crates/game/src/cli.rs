//! Command-line options.

use std::path::PathBuf;

use glam::Vec3;

use crate::camera::Camera;

const USAGE: &str = "\
options:
  --seed N              island to generate (default 1)
  --pose X,Y,Z,YAW,PITCH  start with the fly camera there, in metres and degrees;
                          yaw 0 looks along -Z, positive turns right
  --no-vsync            present frames as fast as possible
  --fullscreen          borderless window covering the screen
  --capture FILE.bmp    save one 1920x1080 frame and exit";

#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub seed: u32,
    pub pose: Option<Camera>,
    pub vsync: bool,
    pub fullscreen: bool,
    pub capture: Option<PathBuf>,
}

impl Options {
    pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut options = Self {
            seed: 1,
            pose: None,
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

        let options = parse(&[
            "--seed",
            "7",
            "--pose",
            "1,-2.5,3,90,-45",
            "--no-vsync",
            "--capture",
            "a.bmp",
        ])
        .unwrap();
        assert_eq!((options.seed, options.vsync), (7, false));
        assert_eq!(options.capture, Some("a.bmp".into()));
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
        ] {
            assert!(parse(args).is_err(), "{args:?}");
        }
    }
}
