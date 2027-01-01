//! Menus and HUD. Reads the game and answers with [`Command`]s; changes nothing itself.

mod book;
mod hud;
mod icons;
mod marks;
mod menus;
mod options;
mod pen;
mod pictures;
mod skin;
pub mod story;
mod text;

use std::sync::LazyLock;

use egui::{Color32, FontFamily, FontId, RichText, TextStyle};
use winit::{event::WindowEvent, window::Window};

use crate::{
    aim,
    book::{Chapter, Entry},
    camera::Camera,
    cutscene::Shot,
    language,
    render::UiFrame,
    screens::{Action, Origin, Screen},
    session::{Ghost, Session},
    settings::{Level, Settings},
    stats::Summary,
    storage::Broken,
    world::Sites,
};
pub use hud::Feed;

/// The layout is made for a window this many points high and scaled to others.
const DESIGN_HEIGHT: f32 = 1080.0;

/// Gold, for what is chosen or wanted.
const ACCENT: Color32 = Color32::from_rgb(236, 190, 98);
const GOOD: Color32 = Color32::from_rgb(112, 200, 124);
const BAD: Color32 = Color32::from_rgb(238, 82, 72);
const TEXT: Color32 = Color32::from_rgb(230, 233, 234);
const FAINT: Color32 = Color32::from_rgb(158, 172, 184);
/// Thin lines, and boards that stand for nothing special.
const EDGE: Color32 = Color32::from_rgb(78, 96, 114);

/// What the player asked for in a menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Screen(Action),
    Continue,
    StartNew(u32),
    /// Pick another seed by chance.
    RandomSeed,
    SaveAndLeave,
    Quit,
    Craft(sim::Recipe),
    Mend(sim::ToolKind),
    /// Turns the book to this part.
    Turn(Chapter),
    /// Shows the page of this entry.
    Choose(Entry),
    /// Takes a building out of the book, to be marked out.
    Place(sim::BuildingKind),
    ClosePanels,
    /// Opens a page of the journal.
    Read(sim::NoteId),
}

/// Something that the player should know about the files.
#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    SaveUnreadable(Broken),
    SettingsUnreadable(Broken),
    SaveFailed(String),
    IslandFailed(String),
    NoFolder,
}

/// What the menus say about the saved game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaveInfo {
    pub day: u32,
    pub seed: u32,
}

/// Everything the UI shows in one frame.
pub struct Model<'a> {
    pub screen: Screen,
    /// Changed directly by the settings screen.
    pub settings: &'a mut Settings,
    /// What automatic quality stands for right now.
    pub auto: Level,
    pub save: Option<SaveInfo>,
    /// The text in the seed field.
    pub seed: &'a mut String,
    pub problems: &'a [Problem],
    pub game: Option<GameView<'a>>,
    /// What the cutscene shows, while there is one.
    pub shot: Option<Shot>,
    pub frame_times: Option<Summary>,
    pub commands: &'a mut Vec<Command>,
}

/// The running game as the HUD sees it.
#[derive(Clone, Copy)]
pub struct GameView<'a> {
    pub session: &'a Session,
    pub camera: &'a Camera,
    pub sites: &'a Sites,
    pub ghost: Option<&'a Ghost>,
    /// The building or blueprint under the crosshair.
    pub aimed: Option<aim::Aimed<'a>>,
    /// What the use key would do.
    pub action: Option<aim::Action>,
    pub feed: &'a Feed,
    pub map: &'a worldgen::Heightmap,
}

pub struct Ui {
    context: egui::Context,
    /// `None` in captures, which have no input.
    input: Option<egui_winit::State>,
}

impl Ui {
    /// For a window, or for captures without one.
    pub fn new(window: Option<&Window>, max_texture_side: usize) -> Self {
        let context = egui::Context::default();
        style(&context);
        text::install_fonts(&context);
        skin::install(&context);
        let input = window.map(|window| {
            egui_winit::State::new(
                context.clone(),
                egui::ViewportId::ROOT,
                window,
                Some(window.scale_factor() as f32),
                None,
                Some(max_texture_side),
            )
        });
        Self { context, input }
    }

    /// Passes on an event. Returns whether the UI used it.
    pub fn on_event(&mut self, window: &Window, event: &WindowEvent) -> bool {
        (self.input.as_mut()).is_some_and(|input| input.on_window_event(window, event).consumed)
    }

    /// Lays out one frame. `cursor_captured` keeps the cursor hidden.
    pub fn frame(&mut self, window: &Window, cursor_captured: bool, mut model: Model) -> UiFrame {
        let Some(input) = &mut self.input else {
            return UiFrame::default();
        };
        let size = window.inner_size();
        let height = size.height as f32 / window.scale_factor() as f32;
        self.context.set_zoom_factor(zoom(height));
        let raw = input.take_egui_input(window);
        let mut output = self.context.run_ui(raw, |ui| show(ui, &mut model));
        if cursor_captured {
            output.platform_output.cursor_icon = egui::CursorIcon::None;
        }
        input.handle_platform_output(window, output.platform_output);
        UiFrame {
            shapes: self
                .context
                .tessellate(output.shapes, output.pixels_per_point),
            textures: output.textures_delta,
            pixels_per_point: output.pixels_per_point,
        }
    }

    /// Lays out one frame for a picture of the given size.
    pub fn still(&mut self, [width, height]: [u32; 2], mut model: Model) -> UiFrame {
        let mut frame = UiFrame::default();
        // Windows measure themselves first and fade in.
        for i in 0..4 {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width as f32, height as f32),
                )),
                time: Some(f64::from(i)),
                ..Default::default()
            };
            let output = self.context.run_ui(raw, |ui| show(ui, &mut model));
            frame.textures.append(output.textures_delta);
            frame.pixels_per_point = output.pixels_per_point;
            frame.shapes = self
                .context
                .tessellate(output.shapes, output.pixels_per_point);
        }
        frame
    }
}

/// How much to scale the UI in a window of this height in logical pixels.
fn zoom(height: f32) -> f32 {
    /// Below this, small letters are hard to read.
    const READABLE: f32 = 0.85;
    /// The highest menu, the settings, needs this many points.
    const TALLEST_MENU: f32 = 850.0;
    let same_look = height / DESIGN_HEIGHT;
    let fits = height / TALLEST_MENU;
    same_look.max(fits.min(READABLE)).clamp(0.3, 4.0)
}

fn show(ui: &mut egui::Ui, model: &mut Model) {
    language::speak(model.settings.language);
    if let Some(game) = &model.game {
        match model.screen {
            Screen::Playing => {
                hud::show(ui, game);
                if !model.problems.is_empty() {
                    egui::Area::new(egui::Id::unique("problems"))
                        .anchor(egui::Align2::LEFT_CENTER, egui::vec2(24.0, 0.0))
                        .interactable(false)
                        .show(ui.ctx(), |ui| {
                            ui.set_max_width(420.0);
                            problem_list(ui, model.problems);
                        });
                }
                if let Some(note) = game.session.reading() {
                    story::page(ui, game.session.state(), note, model.commands);
                } else if let Some(chapter) = game.session.book() {
                    let chosen = game.session.chosen();
                    let state = game.session.state();
                    book::show(ui, state, chapter, chosen, model.commands);
                }
            }
            // The game stays visible behind these.
            Screen::Paused | Screen::Settings(Origin::Paused) => hud::show(ui, game),
            Screen::MainMenu
            | Screen::NewGame
            | Screen::Credits
            | Screen::Settings(Origin::MainMenu)
            | Screen::Loading(_)
            | Screen::Intro
            | Screen::Outro
            | Screen::Dead
            | Screen::Escaped => {}
        }
    }
    match model.screen {
        Screen::MainMenu => menus::main(ui, model),
        Screen::NewGame => menus::new_game(ui, model),
        Screen::Credits => menus::credits(ui, model),
        Screen::Settings(_) => options::show(ui, model),
        Screen::Loading(_) => menus::loading(ui),
        Screen::Intro | Screen::Outro => menus::film(ui, model),
        Screen::Playing => {}
        Screen::Paused => menus::paused(ui, model),
        Screen::Dead => menus::dead(ui, model),
        Screen::Escaped => menus::escaped(ui, model),
    }
    if model.settings.show_fps
        && let Some(times) = model.frame_times
    {
        let text = format!("{:.0} FPS  {:.1} ms", times.fps, times.p95_ms);
        ui.painter().text(
            ui.max_rect().right_bottom() - egui::vec2(12.0, 3.0),
            egui::Align2::RIGHT_BOTTOM,
            text,
            FontId::proportional(16.0),
            FAINT,
        );
    }
}

fn style(context: &egui::Context) {
    context.set_theme(egui::Theme::Dark);
    context.options_mut(|options| options.zoom_with_keyboard = false);
    context.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Heading, 34.0),
            (TextStyle::Body, 20.0),
            (TextStyle::Button, 21.0),
            (TextStyle::Monospace, 18.0),
            (TextStyle::Small, 16.0),
        ]
        .map(|(name, size)| (name, FontId::new(size, FontFamily::Proportional)))
        .into();
        style.spacing.item_spacing = egui::vec2(10.0, 10.0);
        style.spacing.button_padding = egui::vec2(14.0, 7.0);
        style.spacing.slider_width = 260.0;
        style.spacing.icon_width = 24.0;
        style.spacing.icon_width_inner = 15.0;
        style.visuals.override_text_color = Some(TEXT);
        style.visuals.selection.bg_fill = Color32::from_rgb(112, 86, 34);
        // Sliders, fields to write in and hints, in the colors of the pictures.
        style.visuals.slider_trailing_fill = true;
        style.visuals.extreme_bg_color = Color32::from_rgb(12, 18, 26);
        style.visuals.window_fill = Color32::from_rgb(18, 26, 36);
        style.visuals.window_stroke = egui::Stroke::new(1.0, EDGE);
        let widgets = &mut style.visuals.widgets;
        for (widget, fill, edge) in [
            (&mut widgets.inactive, Color32::from_rgb(38, 50, 63), EDGE),
            (&mut widgets.hovered, Color32::from_rgb(70, 66, 54), ACCENT),
            (&mut widgets.active, Color32::from_rgb(96, 82, 48), ACCENT),
        ] {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.bg_stroke = egui::Stroke::new(1.0, edge);
            widget.corner_radius = egui::CornerRadius::same(3);
        }
        style.interaction.selectable_labels = false;
    });
}

/// A panel in the middle of the screen, with the world dimmed behind it.
fn centered(ui: &mut egui::Ui, name: &str, width: f32, contents: impl FnOnce(&mut egui::Ui)) {
    let dim = Color32::from_black_alpha(110);
    ui.painter().rect_filled(ui.max_rect(), 0.0, dim);
    egui::Area::new(egui::Id::unique(name))
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ui.ctx(), |ui| {
            panel(ui, 28.0, |ui| {
                ui.set_width(width);
                contents(ui);
            });
        });
}

/// A board as large as its contents.
fn panel(ui: &mut egui::Ui, margin: f32, contents: impl FnOnce(&mut egui::Ui)) {
    // Its size is known only afterwards, but it belongs behind them.
    let behind = ui.painter().add(egui::Shape::Noop);
    let frame = egui::Frame::new().inner_margin(margin).show(ui, contents);
    let board = skin::slate(ui.ctx(), frame.response.rect, EDGE);
    ui.painter().set(behind, board);
}

/// The narrow bold letters of headings, buttons and key caps.
fn heading_font(size: f32) -> FontId {
    static FAMILY: LazyLock<FontFamily> = LazyLock::new(|| FontFamily::Name("heading".into()));
    FontId::new(size, FAMILY.clone())
}

fn title(ui: &mut egui::Ui, text: &str) {
    let text = RichText::new(text.to_uppercase()).font(heading_font(34.0));
    ui.label(text.color(ACCENT));
    ui.add_space(6.0);
}

/// A button as wide as its column. Returns whether it was clicked.
fn wide_button(ui: &mut egui::Ui, text: &str) -> bool {
    skin::button(ui, text, egui::vec2(ui.available_width(), 48.0))
}

/// Tells about problems, readable in front of anything.
fn problem_list(ui: &mut egui::Ui, problems: &[Problem]) {
    for problem in problems {
        egui::Frame::new()
            .fill(Color32::from_black_alpha(170))
            .corner_radius(5.0)
            .inner_margin(10.0)
            .show(ui, |ui| {
                let color = Color32::from_rgb(255, 150, 130);
                ui.label(RichText::new(text::problem(problem)).small().color(color));
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ui_scales_with_the_window_and_always_fits() {
        assert_eq!(zoom(1080.0), 1.0);
        assert_eq!(zoom(2160.0), 2.0);
        assert!((zoom(720.0) - 0.847).abs() < 0.001);
        for height in 400..2200 {
            let height = height as f32;
            assert!(height / zoom(height) >= 849.0, "{height}");
            assert!(zoom(height + 1.0) >= zoom(height));
        }
    }
}
