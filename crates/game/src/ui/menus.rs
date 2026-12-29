//! Full-screen menus.

use egui::{Color32, RichText};

use super::{
    ACCENT, BAD, Command, EDGE, FAINT, Model, centered, heading_font, panel, problem_list, skin,
    story, title, wide_button,
};
use crate::screens::Action;

/// A column of buttons on the left, with the island on the right.
fn column(ui: &mut egui::Ui, name: &str, contents: impl FnOnce(&mut egui::Ui)) {
    // Dark at the edge of the screen, and clear towards the island.
    let screen = ui.max_rect();
    let mut shade = egui::Mesh::default();
    for (i, (x, alpha)) in [(0.0, 235), (420.0, 190), (900.0, 0)]
        .into_iter()
        .enumerate()
    {
        let color = Color32::from_black_alpha(alpha);
        let x = screen.left() + x;
        shade.colored_vertex(egui::pos2(x, screen.top()), color);
        shade.colored_vertex(egui::pos2(x, screen.bottom()), color);
        if i > 0 {
            let at = 2 * i as u32;
            shade.add_triangle(at - 2, at - 1, at);
            shade.add_triangle(at - 1, at, at + 1);
        }
    }
    ui.painter().add(shade);
    egui::Area::new(egui::Id::unique(name))
        .anchor(egui::Align2::LEFT_CENTER, egui::vec2(90.0, 0.0))
        .show(ui.ctx(), |ui| {
            ui.set_width(380.0);
            wordmark(ui);
            contents(ui);
        });
}

/// The name of the game over a thin line.
fn wordmark(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(380.0, 92.0), egui::Sense::hover());
    let painter = ui.painter();
    let picture = egui::Rect::from_center_size(rect.center(), egui::vec2(380.0, 88.0));
    skin::picture(painter, "logo", picture, Color32::WHITE);
    let y = rect.bottom() - 6.0;
    painter.hline(rect.x_range(), y, (1.5, EDGE));
    painter.hline(rect.left()..=rect.left() + 70.0, y, (3.0, ACCENT));
}

pub fn main(ui: &mut egui::Ui, model: &mut Model) {
    let Model {
        save,
        problems,
        commands,
        ..
    } = model;
    column(ui, "main menu", |ui| {
        ui.label(RichText::new("Repair the ship, survive, and escape the island").color(FAINT));
        ui.add_space(26.0);
        if let Some(save) = save {
            if wide_button(ui, "Continue") {
                commands.push(Command::Continue);
            }
            let detail = format!("Day {} · Island {}", save.day, save.seed);
            ui.label(RichText::new(detail).small().color(FAINT));
        }
        if wide_button(ui, "New game") {
            commands.push(Command::Screen(Action::ChooseNewGame));
        }
        if wide_button(ui, "Settings") {
            commands.push(Command::Screen(Action::OpenSettings));
        }
        if wide_button(ui, "Quit") {
            commands.push(Command::Quit);
        }
        problem_list(ui, problems);
    });
}

pub fn new_game(ui: &mut egui::Ui, model: &mut Model) {
    let Model {
        save,
        seed,
        commands,
        ..
    } = model;
    column(ui, "new game", |ui| {
        ui.add_space(20.0);
        title(ui, "New game");
        ui.label("Island number (the same number gives the same island)");
        let mut entered = false;
        ui.horizontal(|ui| {
            let field = egui::TextEdit::singleline(*seed)
                .desired_width(170.0)
                .char_limit(10);
            let response = ui.add(field);
            entered = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.button("Random").clicked() {
                commands.push(Command::RandomSeed);
            }
        });
        let number = parse_seed(seed);
        if number.is_none() {
            let hint = "Enter a number from 0 to 4294967295";
            ui.label(RichText::new(hint).small().color(BAD));
        }
        if save.is_some() {
            let warning =
                "The current save will be kept as save.previous-N.json and leave this menu";
            ui.label(RichText::new(warning).small().color(ACCENT));
        }
        ui.add_space(10.0);
        ui.add_enabled_ui(number.is_some(), |ui| {
            if (wide_button(ui, "Start") || entered)
                && let Some(number) = number
            {
                commands.push(Command::StartNew(number));
            }
        });
        if wide_button(ui, "Back") {
            commands.push(Command::Screen(Action::Back));
        }
    });
}

fn parse_seed(text: &str) -> Option<u32> {
    text.trim().parse().ok()
}

pub fn loading(ui: &mut egui::Ui) {
    egui::Area::new(egui::Id::unique("loading"))
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ui.ctx(), |ui| {
            ui.vertical_centered(|ui| {
                let size = egui::vec2(380.0, 88.0);
                let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                skin::picture(ui.painter(), "logo", rect, Color32::WHITE);
                ui.label("Making the island…");
                ui.add(egui::Spinner::new().size(36.0).color(ACCENT));
            });
        });
}

/// The story, over black. Any key goes on.
pub fn intro(ui: &mut egui::Ui, model: &mut Model) {
    ui.painter()
        .rect_filled(ui.max_rect(), 0.0, Color32::from_black_alpha(215));
    egui::Area::new(egui::Id::unique("intro"))
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ui.ctx(), |ui| {
            ui.set_width(860.0);
            ui.vertical_centered(|ui| {
                for (heading, text) in story::intro() {
                    ui.label(
                        RichText::new(heading)
                            .font(heading_font(30.0))
                            .color(ACCENT),
                    );
                    ui.label(RichText::new(text).size(21.0).line_height(Some(34.0)));
                    ui.add_space(26.0);
                }
                let name = "Open your eyes";
                if skin::button(ui, name, egui::vec2(260.0, 48.0)) {
                    model.commands.push(Command::Screen(Action::Back));
                }
            });
        });
}

pub fn paused(ui: &mut egui::Ui, model: &mut Model) {
    let Model {
        problems, commands, ..
    } = model;
    centered(ui, "pause", 360.0, |ui| {
        ui.vertical_centered(|ui| title(ui, "Paused"));
        if wide_button(ui, "Resume") {
            commands.push(Command::Screen(Action::Back));
        }
        if wide_button(ui, "Settings") {
            commands.push(Command::Screen(Action::OpenSettings));
        }
        if wide_button(ui, "Save and quit to menu") {
            commands.push(Command::SaveAndLeave);
        }
        problem_list(ui, problems);
    });
    let keys = "WASD move · Shift sprint · Space jump · C/Alt dodge · Ctrl hold breath · Left click attack/chop\n\
         E use · 1-8 hotbar · G throw a flare · M plant or take a marker · J journal · I craft · B build · H repair\n\
         In water: swim where you look · Space up · Ctrl down";
    egui::Area::new(egui::Id::unique("keys"))
        // Above the health and stamina bars, which it would cover in a narrow window.
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -195.0))
        .show(ui.ctx(), |ui| {
            panel(ui, 14.0, |ui| {
                let text = RichText::new(keys).small().color(FAINT);
                ui.add(egui::Label::new(text).wrap_mode(egui::TextWrapMode::Extend));
            });
        });
}

pub fn dead(ui: &mut egui::Ui, model: &mut Model) {
    let day = model
        .game
        .map(|game| game.session.state().day_night.day)
        .unwrap_or(1);
    let Model { save, commands, .. } = model;
    centered(ui, "dead", 420.0, |ui| {
        ui.vertical_centered(|ui| {
            let heading = "You died";
            ui.label(
                RichText::new(heading.to_uppercase())
                    .font(heading_font(40.0))
                    .color(BAD),
            );
            ui.label(RichText::new(story::epitaph()).small().color(FAINT));
            ui.label(format!("You made it to day {day}"));
        });
        ui.add_space(8.0);
        if let Some(save) = save {
            let text = format!("Load the last save (day {})", save.day);
            if wide_button(ui, &text) {
                commands.push(Command::Continue);
            }
        }
        if wide_button(ui, "Main menu") {
            commands.push(Command::Screen(Action::ToMainMenu));
        }
    });
}

pub fn escaped(ui: &mut egui::Ui, model: &mut Model) {
    let day = model
        .game
        .map(|game| game.session.state().day_night.day)
        .unwrap_or(1);
    let commands = &mut model.commands;
    centered(ui, "escaped", 760.0, |ui| {
        ui.vertical_centered(|ui| {
            title(ui, "You escaped the island!");
            ui.label(RichText::new(story::ending()).line_height(Some(34.0)));
            ui.add_space(8.0);
            ui.label(format!("It took you {day} days"));
        });
        ui.add_space(8.0);
        if wide_button(ui, "Main menu") {
            commands.push(Command::Screen(Action::ToMainMenu));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_are_plain_numbers() {
        assert_eq!(parse_seed(" 42 "), Some(42));
        assert_eq!(parse_seed("4294967295"), Some(u32::MAX));
        for text in ["", "-1", "4294967296", "1.5", "island"] {
            assert_eq!(parse_seed(text), None, "{text}");
        }
    }
}
