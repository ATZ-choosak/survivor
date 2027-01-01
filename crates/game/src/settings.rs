//! What the player can adjust. Plain data; `storage` reads and writes it.

use serde::{Deserialize, Serialize};

use crate::language::Language;

/// Bump when a change makes older files mean something else.
const VERSION: u32 = 1;

/// One rung of the quality ladder, cheapest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Low,
    Medium,
    High,
    Ultra,
}

impl Level {
    pub const ALL: [Self; 4] = [Self::Low, Self::Medium, Self::High, Self::Ultra];

    pub fn lower(self) -> Option<Self> {
        match self {
            Self::Low => None,
            Self::Medium => Some(Self::Low),
            Self::High => Some(Self::Medium),
            Self::Ultra => Some(Self::High),
        }
    }

    pub fn higher(self) -> Option<Self> {
        match self {
            Self::Low => Some(Self::Medium),
            Self::Medium => Some(Self::High),
            Self::High => Some(Self::Ultra),
            Self::Ultra => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    /// Follows how fast the machine turns out to be.
    Auto,
    Fixed(Level),
    /// Uses [`Settings::custom`].
    Custom,
}

impl Preset {
    pub const ALL: [Self; 6] = [
        Self::Auto,
        Self::Fixed(Level::Low),
        Self::Fixed(Level::Medium),
        Self::Fixed(Level::High),
        Self::Fixed(Level::Ultra),
        Self::Custom,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShadowQuality {
    Off,
    Low,
    Medium,
    High,
    Ultra,
}

impl ShadowQuality {
    pub const ALL: [Self; 5] = [Self::Off, Self::Low, Self::Medium, Self::High, Self::Ultra];
}

/// How far away the ground keeps its detail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TerrainDetail {
    Near,
    Medium,
    Far,
    VeryFar,
}

impl TerrainDetail {
    pub const ALL: [Self; 4] = [Self::Near, Self::Medium, Self::Far, Self::VeryFar];

    /// Multiplies the distances at which the terrain drops to a coarser mesh. Must be at least
    /// 0.5, see `LOD_REACH` in render/terrain.rs.
    pub const fn lod_scale(self) -> f32 {
        match self {
            Self::Near => 0.5,
            Self::Medium => 0.75,
            Self::Far => 1.0,
            Self::VeryFar => 1.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WaterQuality {
    Simple,
    Full,
}

impl WaterQuality {
    pub const ALL: [Self; 2] = [Self::Simple, Self::Full];
}

/// How many small plants there are, and how far away trees keep their detail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlantQuality {
    Few,
    Some,
    Many,
    Lush,
}

impl PlantQuality {
    pub const ALL: [Self; 4] = [Self::Few, Self::Some, Self::Many, Self::Lush];
}

/// Whether wood, stone, sand and the like have a texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SurfaceQuality {
    Plain,
    Detailed,
}

impl SurfaceQuality {
    pub const ALL: [Self; 2] = [Self::Plain, Self::Detailed];
}

/// What a camera adds to the picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EffectQuality {
    Off,
    /// A glow around bright things.
    Bloom,
    /// Also shafts of light and reflections in the lens.
    Lens,
}

impl EffectQuality {
    pub const ALL: [Self; 3] = [Self::Off, Self::Bloom, Self::Lens];
}

/// Everything that trades looks for speed.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quality {
    /// Size of the drawn world relative to the window, in percent per side.
    pub render_scale: u32,
    pub shadows: ShadowQuality,
    pub terrain: TerrainDetail,
    pub water: WaterQuality,
    pub plants: PlantQuality,
    pub surfaces: SurfaceQuality,
    pub effects: EffectQuality,
}

impl Quality {
    pub const RENDER_SCALE: std::ops::RangeInclusive<u32> = 50..=150;

    pub const fn preset(level: Level) -> Self {
        match level {
            Level::Low => Self {
                render_scale: 60,
                shadows: ShadowQuality::Off,
                terrain: TerrainDetail::Near,
                water: WaterQuality::Simple,
                plants: PlantQuality::Few,
                surfaces: SurfaceQuality::Plain,
                effects: EffectQuality::Off,
            },
            Level::Medium => Self {
                render_scale: 85,
                shadows: ShadowQuality::Medium,
                terrain: TerrainDetail::Medium,
                water: WaterQuality::Simple,
                plants: PlantQuality::Some,
                surfaces: SurfaceQuality::Detailed,
                effects: EffectQuality::Bloom,
            },
            Level::High => Self {
                render_scale: 100,
                shadows: ShadowQuality::High,
                terrain: TerrainDetail::Far,
                water: WaterQuality::Full,
                plants: PlantQuality::Many,
                surfaces: SurfaceQuality::Detailed,
                effects: EffectQuality::Lens,
            },
            Level::Ultra => Self {
                // More pixels than the window has smooth the edges.
                render_scale: 150,
                shadows: ShadowQuality::Ultra,
                terrain: TerrainDetail::VeryFar,
                water: WaterQuality::Full,
                plants: PlantQuality::Lush,
                surfaces: SurfaceQuality::Detailed,
                effects: EffectQuality::Lens,
            },
        }
    }
}

impl Default for Quality {
    fn default() -> Self {
        Self::preset(Level::High)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Of the file format; always the current one in memory.
    pub version: u32,
    pub preset: Preset,
    /// Kept while a preset is chosen, so that switching back restores it.
    pub custom: Quality,
    pub vsync: bool,
    /// Frames per second; `None` is unlimited.
    pub fps_limit: Option<u32>,
    pub fullscreen: bool,
    /// Vertical field of view in degrees.
    pub field_of_view: f32,
    /// 1 is the default speed.
    pub mouse_sensitivity: f32,
    /// Of all sounds, in percent.
    pub volume: u32,
    pub show_fps: bool,
    pub language: Language,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: VERSION,
            preset: Preset::Auto,
            custom: Quality::default(),
            vsync: true,
            fps_limit: None,
            fullscreen: false,
            field_of_view: 60.0,
            mouse_sensitivity: 1.0,
            volume: 80,
            show_fps: false,
            language: Language::default(),
        }
    }
}

impl Settings {
    pub const FPS_LIMIT: std::ops::RangeInclusive<u32> = 30..=360;
    /// The loudest, in percent.
    pub const VOLUME: u32 = 100;
    pub const FIELD_OF_VIEW: std::ops::RangeInclusive<f32> = 45.0..=90.0;
    pub const MOUSE_SENSITIVITY: std::ops::RangeInclusive<f32> = 0.1..=5.0;

    /// Reads a settings file. Missing values get their defaults and numbers out of range are
    /// moved into it; anything else that is wrong is an error.
    pub fn from_json(json: &str) -> Result<Self, String> {
        let mut settings: Self = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if settings.version != VERSION {
            return Err(format!("unknown settings version {}", settings.version));
        }
        let clamp = |value: f32, range: std::ops::RangeInclusive<f32>| {
            value.clamp(*range.start(), *range.end())
        };
        settings.field_of_view = clamp(settings.field_of_view, Self::FIELD_OF_VIEW);
        settings.mouse_sensitivity = clamp(settings.mouse_sensitivity, Self::MOUSE_SENSITIVITY);
        settings.volume = settings.volume.min(Self::VOLUME);
        settings.fps_limit =
            (settings.fps_limit).map(|l| l.clamp(*Self::FPS_LIMIT.start(), *Self::FPS_LIMIT.end()));
        let scale = Quality::RENDER_SCALE;
        settings.custom.render_scale =
            (settings.custom.render_scale).clamp(*scale.start(), *scale.end());
        Ok(settings)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("settings are plain data")
    }

    /// The quality to draw with, where `auto` is what [`Preset::Auto`] currently stands for.
    pub fn quality(&self, auto: Level) -> Quality {
        match self.preset {
            Preset::Auto => Quality::preset(auto),
            Preset::Fixed(level) => Quality::preset(level),
            Preset::Custom => self.custom,
        }
    }

    /// Changes single values: whatever was shown so far becomes the custom quality.
    pub fn customize(&mut self, quality: Quality) {
        self.custom = quality;
        self.preset = Preset::Custom;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_a_round_trip() {
        for preset in Preset::ALL {
            let mut settings = Settings {
                preset,
                fps_limit: Some(144),
                fullscreen: true,
                field_of_view: 75.0,
                ..Default::default()
            };
            settings.custom.shadows = ShadowQuality::Off;
            assert_eq!(Settings::from_json(&settings.to_json()), Ok(settings));
        }
    }

    #[test]
    fn missing_values_get_defaults() {
        assert_eq!(Settings::from_json("{}"), Ok(Settings::default()));
        let settings = Settings::from_json(r#"{"custom":{"render_scale":70}}"#).unwrap();
        assert_eq!(settings.custom.render_scale, 70);
        assert_eq!(settings.custom.shadows, Quality::default().shadows);
    }

    #[test]
    fn values_out_of_range_are_moved_into_it() {
        let json = r#"{"field_of_view":500,"mouse_sensitivity":-3,"fps_limit":1,"volume":900,
                       "custom":{"render_scale":4000}}"#;
        let settings = Settings::from_json(json).unwrap();
        assert_eq!(settings.field_of_view, 90.0);
        assert_eq!(settings.mouse_sensitivity, 0.1);
        assert_eq!(settings.fps_limit, Some(30));
        assert_eq!(settings.volume, 100);
        assert_eq!(settings.custom.render_scale, 150);
    }

    #[test]
    fn broken_files_are_errors() {
        for json in ["", "7", "{", r#"{"preset":"best"}"#, r#"{"version":99}"#] {
            assert!(Settings::from_json(json).is_err(), "{json}");
        }
    }

    #[test]
    fn changing_one_value_keeps_the_others_of_the_preset() {
        let mut settings = Settings::default();
        let quality = Quality {
            shadows: ShadowQuality::Off,
            ..settings.quality(Level::Medium)
        };
        settings.customize(quality);
        assert_eq!(settings.preset, Preset::Custom);
        assert_eq!(settings.quality(Level::Ultra), quality);
        assert_eq!(quality.render_scale, 85);
    }

    #[test]
    fn levels_form_a_ladder() {
        for pair in Level::ALL.windows(2) {
            assert_eq!(pair[0].higher(), Some(pair[1]));
            assert_eq!(pair[1].lower(), Some(pair[0]));
            let [a, b] = [pair[0], pair[1]].map(Quality::preset);
            assert!(a.render_scale < b.render_scale);
            assert!(a.terrain.lod_scale() < b.terrain.lod_scale());
        }
        assert_eq!((Level::Low.lower(), Level::Ultra.higher()), (None, None));
    }
}
