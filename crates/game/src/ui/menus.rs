//! Full-screen menus.

use egui::{Color32, RichText};

use super::{
    ACCENT, BAD, Command, EDGE, FAINT, Model, centered, heading_font, panel, pen::Pen,
    problem_list, skin, story, title, wide_button,
};
use crate::language::{Language, say, tr};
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
        settings,
        ..
    } = model;
    column(ui, "main menu", |ui| {
        ui.label(RichText::new(tr("Repair the ship, survive, and escape the island")).color(FAINT));
        ui.add_space(26.0);
        if let Some(save) = save {
            if wide_button(ui, tr("Continue")) {
                commands.push(Command::Continue);
            }
            let detail = say!("Day {} · Island {}", save.day, save.seed);
            ui.label(RichText::new(detail).small().color(FAINT));
        }
        if wide_button(ui, tr("New game")) {
            commands.push(Command::Screen(Action::ChooseNewGame));
        }
        if wide_button(ui, tr("Settings")) {
            commands.push(Command::Screen(Action::OpenSettings));
        }
        // Each in its own words, for whoever cannot read the others.
        for language in Language::ALL {
            if language != settings.language && wide_button(ui, language.name()) {
                settings.language = language;
                break;
            }
        }
        if wide_button(ui, tr("Credits")) {
            commands.push(Command::Screen(Action::OpenCredits));
        }
        if wide_button(ui, tr("Quit")) {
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
        title(ui, tr("New game"));
        ui.label(tr("Island number (the same number gives the same island)"));
        let mut entered = false;
        ui.horizontal(|ui| {
            let field = egui::TextEdit::singleline(*seed)
                .desired_width(170.0)
                .char_limit(10);
            let response = ui.add(field);
            entered = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.button(tr("Random")).clicked() {
                commands.push(Command::RandomSeed);
            }
        });
        let number = parse_seed(seed);
        if number.is_none() {
            let hint = tr("Enter a number from 0 to 4294967295");
            ui.label(RichText::new(hint).small().color(BAD));
        }
        if save.is_some() {
            let warning =
                tr("The current save will be kept as save.previous-N.json and leave this menu");
            ui.label(RichText::new(warning).small().color(ACCENT));
        }
        ui.add_space(10.0);
        ui.add_enabled_ui(number.is_some(), |ui| {
            if (wide_button(ui, tr("Start")) || entered)
                && let Some(number) = number
            {
                commands.push(Command::StartNew(number));
            }
        });
        if wide_button(ui, tr("Back")) {
            commands.push(Command::Screen(Action::Back));
        }
    });
}

/// Models by others: name, author and the number of the page on sketchfab.com. Names stay as their
/// authors wrote them. The same list is in art/README.md.
const MODELS_BY: [(&str, &str, &str); 6] = [
    (
        "Old Survival Knife",
        "Vishal_R",
        "42496f36f25841ecae7814713cfd4db6",
    ),
    (
        "Kukri knife",
        "maxij174",
        "1964c05fd5b9462791219c90fa2d24a0",
    ),
    (
        "Wooden club with spikes",
        "windu101",
        "8eef6a0780de4405a301dbdbb67844ca",
    ),
    (
        "Wooden Bow Free",
        "Red_Ilya",
        "a762abcffc27478caf19dfaac086485d",
    ),
    (
        "CC0 - Wooden Arrow",
        "plaggy",
        "cab3cc4e956e469db3b9e431110fbbcd",
    ),
    (
        "Old wooden chest",
        "Yury Misiyuk",
        "45f93c78e5174036801bfb535c139ac7",
    ),
];

/// What the licenses ask for, and thanks to those who ask for nothing.
pub fn credits(ui: &mut egui::Ui, model: &mut Model) {
    let commands = &mut model.commands;
    centered(ui, "credits", 860.0, |ui| {
        title(ui, tr("Credits"));
        ui.label(tr(
            "Models from sketchfab.com, changed in size, detail and color",
        ));
        ui.label(
            RichText::new("Creative Commons Attribution 4.0 · creativecommons.org/licenses/by/4.0")
                .small()
                .color(FAINT),
        );
        ui.add_space(6.0);
        for (name, author, page) in MODELS_BY {
            ui.label(format!("{name} · {author}"));
            let page = format!("sketchfab.com/3d-models/{page}");
            ui.label(RichText::new(page).small().color(FAINT));
        }
        ui.add_space(10.0);
        ui.label(tr("Public domain (CC0), with thanks"));
        let free = "Pirate Cutlass, Old Wooden Barrel · Stuffin3D.com\n\
                    ambientCG.com · OpenGameArt.org";
        ui.label(RichText::new(free).small().color(FAINT));
        ui.add_space(8.0);
        if wide_button(ui, tr("Back")) {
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
                ui.label(tr("Making the island…"));
                ui.add(egui::Spinner::new().size(36.0).color(ACCENT));
            });
        });
}

/// The story, over black. Any key goes on.
/// What lies over the cutscene of a new game: eyelids, words and how to skip it.
pub fn intro(ui: &mut egui::Ui, model: &mut Model) {
    let Some(shot) = model.shot else {
        return;
    };
    let screen = ui.max_rect();
    let painter = ui.painter();
    if let Some((strength, _)) = shot.staging.lightning {
        // The whole sky lights up.
        let pale = Color32::from_rgba_unmultiplied(190, 210, 255, (strength * 70.0) as u8);
        painter.rect_filled(screen, 0.0, pale);
    }
    let (center, half) = (screen.center(), screen.size() / 2.0);
    if shot.lids < 0.995 {
        // Two lids that curve, with a soft edge of lashes.
        for (layer, alpha) in [(0.16_f32, 70), (0.10, 90), (0.05, 130), (0.0, 255)] {
            let open = half.y * (shot.lids * 1.45 + layer * (shot.lids * 6.0).min(1.0));
            for side in [-1.0_f32, 1.0] {
                let edge = |t: f32| {
                    let x = center.x + half.x * 1.02 * t;
                    let y = open * (1.0 - 0.45 * t * t);
                    egui::pos2(x, center.y + side * y)
                };
                let far = center.y + side * half.y * 1.6;
                let color = Color32::from_black_alpha(alpha);
                let mut lid = egui::Mesh::default();
                for i in 0..=LID_PARTS {
                    let at = edge(i as f32 / LID_PARTS as f32 * 2.0 - 1.0);
                    lid.colored_vertex(at, color);
                    lid.colored_vertex(egui::pos2(at.x, far), color);
                    if i > 0 {
                        let n = i * 2;
                        lid.add_triangle(n - 2, n - 1, n);
                        lid.add_triangle(n - 1, n + 1, n);
                    }
                }
                painter.add(lid);
            }
        }
    }
    let dark = (shot.dark.clamp(0.0, 1.0) * 255.0) as u8;
    painter.rect_filled(screen, 0.0, Color32::from_black_alpha(dark));
    // The bars of a film.
    let bar = screen.height() * 0.085;
    for y in [screen.top(), screen.bottom() - bar] {
        let rect = egui::Rect::from_min_size(
            egui::pos2(screen.left(), y),
            egui::vec2(screen.width(), bar),
        );
        painter.rect_filled(rect, 0.0, Color32::BLACK);
    }
    let pen = Pen { painter, screen };
    if let Some((index, clear)) = shot.caption {
        let color = Color32::from_white_alpha((clear * 255.0) as u8);
        let bottom = screen.bottom() - bar - 30.0;
        let lines = story::intro()[index].lines();
        let count = lines.clone().count();
        for (i, line) in lines.enumerate() {
            let at = egui::pos2(center.x, bottom - 36.0 * (count - 1 - i) as f32);
            pen.text(at, egui::Align2::CENTER_BOTTOM, line, 25.0, color);
        }
    }
    let at = screen.right_bottom() - egui::vec2(26.0, bar / 2.0);
    let skip = tr("[Space] Skip");
    pen.text(at, egui::Align2::RIGHT_CENTER, skip, 17.0, FAINT);
}

/// How many parts the curve of an eyelid has.
const LID_PARTS: u32 = 24;

pub fn paused(ui: &mut egui::Ui, model: &mut Model) {
    let Model {
        problems, commands, ..
    } = model;
    centered(ui, "pause", 360.0, |ui| {
        ui.vertical_centered(|ui| title(ui, tr("Paused")));
        if wide_button(ui, tr("Resume")) {
            commands.push(Command::Screen(Action::Back));
        }
        if wide_button(ui, tr("Settings")) {
            commands.push(Command::Screen(Action::OpenSettings));
        }
        if wide_button(ui, tr("Save and quit to menu")) {
            commands.push(Command::SaveAndLeave);
        }
        problem_list(ui, problems);
    });
    let keys = tr(
        "WASD move · Shift sprint · Space jump · C/Alt dodge · Ctrl hold breath · Left click attack/chop\n\
         E use · 1-8 hotbar · G throw a flare · M plant or take a marker · J journal · I craft · B build · H repair\n\
         In water: swim where you look · Space up · Ctrl down",
    );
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
            let heading = tr("You died");
            ui.label(
                RichText::new(heading.to_uppercase())
                    .font(heading_font(40.0))
                    .color(BAD),
            );
            ui.label(RichText::new(story::epitaph()).small().color(FAINT));
            ui.label(say!("You made it to day {}", day));
        });
        ui.add_space(8.0);
        if let Some(save) = save {
            let text = say!("Load the last save (day {})", save.day);
            if wide_button(ui, &text) {
                commands.push(Command::Continue);
            }
        }
        if wide_button(ui, tr("Main menu")) {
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
            title(ui, tr("You escaped the island!"));
            ui.label(RichText::new(story::ending()).line_height(Some(34.0)));
            ui.add_space(8.0);
            ui.label(say!("It took you {} days", day));
        });
        ui.add_space(8.0);
        if wide_button(ui, tr("Main menu")) {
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
