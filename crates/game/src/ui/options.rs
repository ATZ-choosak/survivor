//! The settings screen. Changes apply at once.

use egui::{RichText, Slider};

use super::{Command, FAINT, Lang, Model, centered, title, wide_button};
use crate::{
    screens::Action,
    settings::{
        EffectQuality, Level, PlantQuality, Preset, Quality, Settings, ShadowQuality,
        SurfaceQuality, TerrainDetail, WaterQuality,
    },
};

impl Lang {
    fn level(self, level: Level) -> &'static str {
        match level {
            Level::Low => self.pick("ต่ำ", "Low"),
            Level::Medium => self.pick("กลาง", "Medium"),
            Level::High => self.pick("สูง", "High"),
            Level::Ultra => self.pick("สูงสุด", "Ultra"),
        }
    }

    fn preset(self, preset: Preset) -> &'static str {
        match preset {
            Preset::Auto => self.pick("อัตโนมัติ", "Auto"),
            Preset::Fixed(level) => self.level(level),
            Preset::Custom => self.pick("กำหนดเอง", "Custom"),
        }
    }

    fn shadows(self, shadows: ShadowQuality) -> &'static str {
        match shadows {
            ShadowQuality::Off => self.pick("ปิด", "Off"),
            ShadowQuality::Low => self.level(Level::Low),
            ShadowQuality::Medium => self.level(Level::Medium),
            ShadowQuality::High => self.level(Level::High),
            ShadowQuality::Ultra => self.level(Level::Ultra),
        }
    }

    fn terrain(self, detail: TerrainDetail) -> &'static str {
        match detail {
            TerrainDetail::Near => self.pick("ใกล้", "Near"),
            TerrainDetail::Medium => self.pick("ปานกลาง", "Medium"),
            TerrainDetail::Far => self.pick("ไกล", "Far"),
            TerrainDetail::VeryFar => self.pick("ไกลมาก", "Very far"),
        }
    }

    fn water(self, water: WaterQuality) -> &'static str {
        match water {
            WaterQuality::Simple => self.pick("เรียบง่าย", "Simple"),
            WaterQuality::Full => self.pick("เต็มรูปแบบ", "Full"),
        }
    }
}

pub fn show(ui: &mut egui::Ui, lang: Lang, model: &mut Model) {
    let Model {
        settings,
        auto,
        commands,
        ..
    } = model;
    centered(ui, "settings", 860.0, |ui| {
        title(ui, lang.pick("ตั้งค่า", "Settings"));
        rows(ui, lang, settings, *auto);
        ui.add_space(8.0);
        if wide_button(ui, lang.pick("เสร็จ", "Done")) {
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

fn rows(ui: &mut egui::Ui, lang: Lang, settings: &mut Settings, auto: Level) {
    ui.spacing_mut().item_spacing.y = 4.0;
    let mut preset = settings.preset;
    row(
        ui,
        lang.pick("คุณภาพภาพ", "Quality"),
        |ui| {
            choices(ui, &mut preset, Preset::ALL, |p| lang.preset(p));
        },
    );
    // `Custom` brings back the values that were set by hand before.
    settings.preset = preset;
    // Always there, so that nothing moves under the pointer when the preset changes.
    row(ui, "", |ui| {
        let text = match (settings.preset, lang) {
            (Preset::Auto, Lang::Thai) => {
                format!("ตอนนี้ใช้ระดับ “{}” ตามความเร็วเครื่อง", lang.level(auto))
            }
            (Preset::Auto, Lang::English) => {
                format!("Now {}, to suit this machine", lang.level(auto))
            }
            (Preset::Fixed(_) | Preset::Custom, _) => lang
                .pick(
                    "เลือก “อัตโนมัติ” เพื่อให้เกมปรับตามเครื่อง",
                    "Choose Auto to let the game suit this machine",
                )
                .to_string(),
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
    row(
        ui,
        lang.pick("ความละเอียดการวาด", "Render scale"),
        |ui| {
            ui.add(
                Slider::new(render_scale, Quality::RENDER_SCALE)
                    .step_by(5.0)
                    .suffix(" %"),
            );
        },
    );
    row(ui, lang.pick("เงา", "Shadows"), |ui| {
        choices(ui, shadows, ShadowQuality::ALL, |s| lang.shadows(s));
    });
    let name = lang.pick("ระยะรายละเอียดพื้น", "Terrain detail distance");
    row(ui, name, |ui| {
        choices(ui, terrain, TerrainDetail::ALL, |t| lang.terrain(t));
    });
    row(ui, lang.pick("น้ำทะเล", "Water"), |ui| {
        choices(ui, water, WaterQuality::ALL, |w| lang.water(w));
    });
    row(
        ui,
        lang.pick("พืชและต้นไม้", "Plants and trees"),
        |ui| {
            choices(ui, plants, PlantQuality::ALL, |p| lang.plants(p));
        },
    );
    row(
        ui,
        lang.pick("ลายพื้นผิว", "Surfaces"),
        |ui| {
            choices(ui, surfaces, SurfaceQuality::ALL, |s| lang.surfaces(s));
        },
    );
    row(
        ui,
        lang.pick("แสงฟุ้งและเลนส์", "Glow and lens"),
        |ui| {
            choices(ui, effects, EffectQuality::ALL, |e| lang.effects(e));
        },
    );
    if quality != shown {
        settings.customize(quality);
    }

    row(ui, "VSync", |ui| {
        ui.checkbox(&mut settings.vsync, "");
    });
    row(ui, lang.pick("จำกัด FPS", "FPS limit"), |ui| {
        let mut limited = settings.fps_limit.is_some();
        ui.checkbox(&mut limited, "");
        let mut limit = settings.fps_limit.unwrap_or(60);
        ui.add_enabled(limited, Slider::new(&mut limit, Settings::FPS_LIMIT));
        settings.fps_limit = limited.then_some(limit);
    });
    row(ui, lang.pick("เต็มจอ", "Fullscreen"), |ui| {
        ui.checkbox(&mut settings.fullscreen, "");
    });
    let name = lang.pick("มุมมองแนวตั้ง", "Vertical field of view");
    row(ui, name, |ui| {
        ui.add(
            Slider::new(&mut settings.field_of_view, Settings::FIELD_OF_VIEW)
                .step_by(1.0)
                .fixed_decimals(0)
                .suffix("°"),
        );
    });
    row(
        ui,
        lang.pick("ความไวเมาส์", "Mouse sensitivity"),
        |ui| {
            let sensitivity = &mut settings.mouse_sensitivity;
            ui.add(
                Slider::new(sensitivity, Settings::MOUSE_SENSITIVITY)
                    .logarithmic(true)
                    .step_by(0.05)
                    .suffix(" ×"),
            );
        },
    );
    row(ui, lang.pick("แสดง FPS", "Show FPS"), |ui| {
        ui.checkbox(&mut settings.show_fps, "");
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
        let button = egui::Button::selectable(*current == value, name(value));
        if ui.add(button.frame_when_inactive(true)).clicked() {
            *current = value;
        }
    }
}
