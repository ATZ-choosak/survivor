//! Full-screen menus.

use egui::{Color32, RichText};

use super::{
    ACCENT, BAD, Command, FAINT, Lang, Model, centered, panel, problem_list, skin, story, title,
    wide_button,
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

/// The name of the game, spaced out like letters cut into a board.
fn wordmark(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(380.0, 92.0), egui::Sense::hover());
    let painter = ui.painter();
    let letters = "SURVIVOR";
    let step = rect.width() / letters.len() as f32;
    for (i, letter) in letters.chars().enumerate() {
        let at = rect.left_center() + egui::vec2(step * (i as f32 + 0.5), -6.0);
        let font = egui::FontId::proportional(66.0);
        let put = |shift: f32, color: Color32| {
            let at = at + egui::vec2(0.0, shift);
            painter.text(at, egui::Align2::CENTER_CENTER, letter, font.clone(), color);
        };
        put(4.0, Color32::from_black_alpha(200));
        put(1.5, Color32::from_rgb(110, 62, 22));
        put(0.0, Color32::from_rgb(238, 196, 120));
    }
    let y = rect.bottom() - 6.0;
    let line = [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)];
    painter.line_segment(line, (2.0, Color32::from_rgb(140, 96, 48)));
}

pub fn main(ui: &mut egui::Ui, lang: Lang, model: &mut Model) {
    let Model {
        save,
        problems,
        commands,
        ..
    } = model;
    column(ui, "main menu", |ui| {
        ui.label(
            RichText::new(lang.pick(
                "ซ่อมเรือ เอาชีวิตรอด แล้วหนีออกจากเกาะ",
                "Repair the ship, survive, and escape the island",
            ))
            .color(FAINT),
        );
        ui.add_space(26.0);
        if let Some(save) = save {
            if wide_button(ui, lang.pick("เล่นต่อ", "Continue")) {
                commands.push(Command::Continue);
            }
            let detail = match lang {
                Lang::Thai => format!("วันที่ {} · เกาะ {}", save.day, save.seed),
                Lang::English => format!("Day {} · Island {}", save.day, save.seed),
            };
            ui.label(RichText::new(detail).small().color(FAINT));
        }
        if wide_button(ui, lang.pick("เริ่มเกมใหม่", "New game")) {
            commands.push(Command::Screen(Action::ChooseNewGame));
        }
        if wide_button(ui, lang.pick("ตั้งค่า", "Settings")) {
            commands.push(Command::Screen(Action::OpenSettings));
        }
        if wide_button(ui, lang.pick("ออกจากเกม", "Quit")) {
            commands.push(Command::Quit);
        }
        problem_list(ui, lang, problems);
    });
}

pub fn new_game(ui: &mut egui::Ui, lang: Lang, model: &mut Model) {
    let Model {
        save,
        seed,
        commands,
        ..
    } = model;
    column(ui, "new game", |ui| {
        ui.add_space(20.0);
        title(ui, lang.pick("เริ่มเกมใหม่", "New game"));
        ui.label(lang.pick(
            "หมายเลขเกาะ (เลขเดิมได้เกาะเดิม)",
            "Island number (the same number gives the same island)",
        ));
        let mut entered = false;
        ui.horizontal(|ui| {
            let field = egui::TextEdit::singleline(*seed)
                .desired_width(170.0)
                .char_limit(10);
            let response = ui.add(field);
            entered = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.button(lang.pick("สุ่ม", "Random")).clicked() {
                commands.push(Command::RandomSeed);
            }
        });
        let number = parse_seed(seed);
        if number.is_none() {
            let hint = lang.pick(
                "ใส่ตัวเลข 0 ถึง 4294967295",
                "Enter a number from 0 to 4294967295",
            );
            ui.label(RichText::new(hint).small().color(BAD));
        }
        if save.is_some() {
            let warning = lang.pick(
                "เซฟเดิมจะถูกเก็บไว้ในชื่อ save.previous-N.json และเล่นต่อจากเมนูไม่ได้",
                "The current save will be kept as save.previous-N.json and leave this menu",
            );
            ui.label(RichText::new(warning).small().color(ACCENT));
        }
        ui.add_space(10.0);
        ui.add_enabled_ui(number.is_some(), |ui| {
            if (wide_button(ui, lang.pick("เริ่ม", "Start")) || entered)
                && let Some(number) = number
            {
                commands.push(Command::StartNew(number));
            }
        });
        if wide_button(ui, lang.pick("กลับ", "Back")) {
            commands.push(Command::Screen(Action::Back));
        }
    });
}

fn parse_seed(text: &str) -> Option<u32> {
    text.trim().parse().ok()
}

pub fn loading(ui: &mut egui::Ui, lang: Lang) {
    egui::Area::new(egui::Id::unique("loading"))
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ui.ctx(), |ui| {
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("SURVIVOR").size(56.0).strong().color(ACCENT));
                ui.label(lang.pick("กำลังสร้างเกาะ…", "Making the island…"));
                ui.add(egui::Spinner::new().size(36.0).color(ACCENT));
            });
        });
}

/// The story, over black. Any key goes on.
pub fn intro(ui: &mut egui::Ui, lang: Lang, model: &mut Model) {
    ui.painter()
        .rect_filled(ui.max_rect(), 0.0, Color32::from_black_alpha(215));
    egui::Area::new(egui::Id::unique("intro"))
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ui.ctx(), |ui| {
            ui.set_width(860.0);
            ui.vertical_centered(|ui| {
                for (heading, text) in story::intro(lang) {
                    ui.label(RichText::new(heading).size(28.0).color(ACCENT));
                    ui.label(RichText::new(text).size(21.0).line_height(Some(34.0)));
                    ui.add_space(26.0);
                }
                let name = lang.pick("ลืมตา", "Open your eyes");
                if skin::button(ui, name, egui::vec2(260.0, 48.0)) {
                    model.commands.push(Command::Screen(Action::Back));
                }
            });
        });
}

pub fn paused(ui: &mut egui::Ui, lang: Lang, model: &mut Model) {
    let Model {
        problems, commands, ..
    } = model;
    centered(ui, "pause", 360.0, |ui| {
        ui.vertical_centered(|ui| title(ui, lang.pick("หยุดชั่วคราว", "Paused")));
        if wide_button(ui, lang.pick("เล่นต่อ", "Resume")) {
            commands.push(Command::Screen(Action::Back));
        }
        if wide_button(ui, lang.pick("ตั้งค่า", "Settings")) {
            commands.push(Command::Screen(Action::OpenSettings));
        }
        if wide_button(ui, lang.pick("บันทึกและกลับเมนู", "Save and quit to menu"))
        {
            commands.push(Command::SaveAndLeave);
        }
        problem_list(ui, lang, problems);
    });
    let keys = lang.pick(
        "WASD เดิน · Shift วิ่ง · Space กระโดด · C/Alt หลบ · Ctrl กลั้นหายใจ · คลิกซ้าย โจมตี/ตัด\n\
         E ใช้/เก็บ · 1-8 หยิบของ · G ขว้างพลุไฟ · J บันทึก · I คราฟต์ · B สร้าง · H ซ่อม\n\
         ในน้ำ: ว่ายไปทางที่มอง · Space ขึ้น · Ctrl ดำลง",
        "WASD move · Shift sprint · Space jump · C/Alt dodge · Ctrl hold breath · Left click attack/chop\n\
         E use · 1-8 hotbar · G throw a flare · J journal · I craft · B build · H repair\n\
         In water: swim where you look · Space up · Ctrl down",
    );
    egui::Area::new(egui::Id::unique("keys"))
        // Above the health and stamina bars, which it would cover in a narrow window.
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -110.0))
        .show(ui.ctx(), |ui| {
            panel(ui, 14.0, |ui| {
                let text = RichText::new(keys).small().color(FAINT);
                ui.add(egui::Label::new(text).wrap_mode(egui::TextWrapMode::Extend));
            });
        });
}

pub fn dead(ui: &mut egui::Ui, lang: Lang, model: &mut Model) {
    let day = model
        .game
        .map(|game| game.session.state().day_night.day)
        .unwrap_or(1);
    let Model { save, commands, .. } = model;
    centered(ui, "dead", 420.0, |ui| {
        ui.vertical_centered(|ui| {
            let heading = lang.pick("คุณตายแล้ว", "You died");
            ui.label(RichText::new(heading).heading().color(BAD));
            ui.label(RichText::new(story::epitaph(lang)).small().color(FAINT));
            ui.label(match lang {
                Lang::Thai => format!("รอดมาถึงวันที่ {day}"),
                Lang::English => format!("You made it to day {day}"),
            });
        });
        ui.add_space(8.0);
        if let Some(save) = save {
            let text = match lang {
                Lang::Thai => format!("เล่นต่อจากเซฟล่าสุด (วันที่ {})", save.day),
                Lang::English => format!("Load the last save (day {})", save.day),
            };
            if wide_button(ui, &text) {
                commands.push(Command::Continue);
            }
        }
        if wide_button(ui, lang.pick("กลับเมนูหลัก", "Main menu")) {
            commands.push(Command::Screen(Action::ToMainMenu));
        }
    });
}

pub fn escaped(ui: &mut egui::Ui, lang: Lang, model: &mut Model) {
    let day = model
        .game
        .map(|game| game.session.state().day_night.day)
        .unwrap_or(1);
    let commands = &mut model.commands;
    centered(ui, "escaped", 760.0, |ui| {
        ui.vertical_centered(|ui| {
            title(
                ui,
                lang.pick("หนีออกจากเกาะได้แล้ว!", "You escaped the island!"),
            );
            ui.label(RichText::new(story::ending(lang)).line_height(Some(34.0)));
            ui.add_space(8.0);
            ui.label(match lang {
                Lang::Thai => format!("ใช้เวลาทั้งหมด {day} วัน"),
                Lang::English => format!("It took you {day} days"),
            });
        });
        ui.add_space(8.0);
        if wide_button(ui, lang.pick("กลับเมนูหลัก", "Main menu")) {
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
        for text in ["", "-1", "4294967296", "1.5", "เกาะ"] {
            assert_eq!(parse_seed(text), None, "{text}");
        }
    }
}
