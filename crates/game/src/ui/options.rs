//! The settings screen. Changes apply at once.

use egui::{RichText, Slider};

use super::{Command, FAINT, Model, centered, skin, text, title, wide_button};
use crate::{
    screens::Action,
    settings::{
        EffectQuality, Level, PlantQuality, Preset, Quality, Settings, ShadowQuality,
        SurfaceQuality, TerrainDetail, WaterQuality,
    },
};

fn level(level: Level) -> &'static str {
    match level {
        Level::Low => "Low",
        Level::Medium => "Medium",
        Level::High => "High",
        Level::Ultra => "Ultra",
    }
}

fn preset(preset: Preset) -> &'static str {
    match preset {
        Preset::Auto => "Auto",
        Preset::Fixed(level) => self::level(level),
        Preset::Custom => "Custom",
    }
}

fn shadows(shadows: ShadowQuality) -> &'static str {
    match shadows {
        ShadowQuality::Off => "Off",
        ShadowQuality::Low => level(Level::Low),
        ShadowQuality::Medium => level(Level::Medium),
        ShadowQuality::High => level(Level::High),
        ShadowQuality::Ultra => level(Level::Ultra),
    }
}

fn terrain(detail: TerrainDetail) -> &'static str {
    match detail {
        TerrainDetail::Near => "Near",
        TerrainDetail::Medium => "Medium",
        TerrainDetail::Far => "Far",
        TerrainDetail::VeryFar => "Very far",
    }
}

fn water(water: WaterQuality) -> &'static str {
    match water {
        WaterQuality::Simple => "Simple",
        WaterQuality::Full => "Full",
    }
}

pub fn show(ui: &mut egui::Ui, model: &mut Model) {
    let Model {
        settings,
        auto,
        commands,
        ..
    } = model;
    centered(ui, "settings", 860.0, |ui| {
        title(ui, "Settings");
        rows(ui, settings, *auto);
        ui.add_space(8.0);
        if wide_button(ui, "Done") {
            commands.push(Command::Screen(Action::Back));
        }
    });
}

/// One setting: its name, and what changes it.
fn row(ui: &mut egui::Ui, name: &str, contents: impl FnOnce(&mut egui::Ui)) {
    const HEIGHT: f32 = 44.0;
    let middle = egui::Layout::left_to_right(egui::Align::Center);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.allocate_ui_with_layout(egui::vec2(230.0, HEIGHT), middle, |ui| {
            ui.set_min_size(egui::vec2(230.0, HEIGHT));
            ui.label(RichText::new(name).color(FAINT));
        });
        let size = egui::vec2(ui.available_width(), HEIGHT);
        ui.allocate_ui_with_layout(size, middle, |ui| {
            // Sliders and their values are equally high only if both know the height.
            ui.spacing_mut().interact_size.y = 36.0;
            ui.spacing_mut().button_padding.y = 5.0;
            contents(ui);
        });
    });
}

fn rows(ui: &mut egui::Ui, settings: &mut Settings, auto: Level) {
    ui.spacing_mut().item_spacing.y = 4.0;
    let mut preset = settings.preset;
    row(ui, "Quality", |ui| {
        choices(ui, &mut preset, Preset::ALL, self::preset);
    });
    // `Custom` brings back the values that were set by hand before.
    settings.preset = preset;
    // Always there, so that nothing moves under the pointer when the preset changes.
    row(ui, "", |ui| {
        let text = match settings.preset {
            Preset::Auto => {
                format!("Now {}, to suit this machine", level(auto))
            }
            Preset::Fixed(_) | Preset::Custom => {
                "Choose Auto to let the game suit this machine".to_string()
            }
        };
        ui.label(RichText::new(text).small().color(FAINT));
    });

    let shown = settings.quality(auto);
    let mut quality = shown;
    let Quality {
        render_scale,
        shadows,
        terrain,
        water,
        plants,
        surfaces,
        effects,
    } = &mut quality;
    row(ui, "Render scale", |ui| {
        ui.add(
            Slider::new(render_scale, Quality::RENDER_SCALE)
                .step_by(5.0)
                .suffix(" %"),
        );
    });
    row(ui, "Shadows", |ui| {
        choices(ui, shadows, ShadowQuality::ALL, self::shadows);
    });
    let name = "Terrain detail distance";
    row(ui, name, |ui| {
        choices(ui, terrain, TerrainDetail::ALL, self::terrain);
    });
    row(ui, "Water", |ui| {
        choices(ui, water, WaterQuality::ALL, self::water);
    });
    row(ui, "Plants and trees", |ui| {
        choices(ui, plants, PlantQuality::ALL, text::plants);
    });
    row(ui, "Surfaces", |ui| {
        choices(ui, surfaces, SurfaceQuality::ALL, text::surfaces);
    });
    row(ui, "Glow and lens", |ui| {
        choices(ui, effects, EffectQuality::ALL, text::effects);
    });
    if quality != shown {
        settings.customize(quality);
    }

    row(ui, "VSync", |ui| {
        skin::checkbox(ui, "VSync", &mut settings.vsync);
    });
    row(ui, "FPS limit", |ui| {
        let mut limited = settings.fps_limit.is_some();
        skin::checkbox(ui, "FPS limit", &mut limited);
        let mut limit = settings.fps_limit.unwrap_or(60);
        ui.add_enabled(limited, Slider::new(&mut limit, Settings::FPS_LIMIT));
        settings.fps_limit = limited.then_some(limit);
    });
    row(ui, "Fullscreen", |ui| {
        skin::checkbox(ui, "Fullscreen", &mut settings.fullscreen);
    });
    let name = "Vertical field of view";
    row(ui, name, |ui| {
        ui.add(
            Slider::new(&mut settings.field_of_view, Settings::FIELD_OF_VIEW)
                .step_by(1.0)
                .fixed_decimals(0)
                .suffix("°"),
        );
    });
    row(ui, "Mouse sensitivity", |ui| {
        let sensitivity = &mut settings.mouse_sensitivity;
        ui.add(
            Slider::new(sensitivity, Settings::MOUSE_SENSITIVITY)
                .logarithmic(true)
                .step_by(0.05)
                .suffix(" ×"),
        );
    });
    row(ui, "Sound volume", |ui| {
        ui.add(
            Slider::new(&mut settings.volume, 0..=Settings::VOLUME)
                .step_by(5.0)
                .suffix(" %"),
        );
    });
    row(ui, "Show FPS", |ui| {
        skin::checkbox(ui, "Show FPS", &mut settings.show_fps);
    });
}

/// One button per value, side by side.
fn choices<T: Copy + PartialEq, const N: usize>(
    ui: &mut egui::Ui,
    current: &mut T,
    all: [T; N],
    name: impl Fn(T) -> &'static str,
) {
    ui.spacing_mut().item_spacing.x = 4.0;
    for value in all {
        let least = egui::vec2(0.0, 36.0);
        if skin::choice(ui, name(value), 20.0, least, *current == value) {
            *current = value;
        }
    }
}
