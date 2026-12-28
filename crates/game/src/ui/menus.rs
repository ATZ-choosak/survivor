//! Full-screen menus.

use egui::{Color32, RichText};

use super::{
    ACCENT, BAD, Command, FAINT, Lang, Model, centered, panel, problem_list, title, wide_button,
};
use crate::screens::Action;

/// A column of buttons on the left, with the island on the right.
fn column(ui: &mut egui::Ui, name: &str, contents: impl FnOnce(&mut egui::Ui)) {
    let mut side = ui.max_rect();
    side.set_width(560.0);
    ui.painter()
        .rect_filled(side, 0.0, Color32::from_black_alpha(150));
    egui::Area::new(egui::Id::unique(name))
        .anchor(egui::Align2::LEFT_CENTER, egui::vec2(90.0, 0.0))
        .show(ui.ctx(), |ui| {
            ui.set_width(380.0);
            ui.label(RichText::new("SURVIVOR").size(68.0).strong().color(ACCENT));
            contents(ui);
        });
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
        "WASD เดิน · Shift วิ่ง · Space กระโดด · C/Alt หลบ · คลิกซ้าย โจมตี/ตัด · E ใช้/เก็บ · 1-6 หยิบของ · B สร้าง · H ซ่อม · I คราฟต์",
        "WASD move · Shift sprint · Space jump · C/Alt dodge · Left click attack/chop · E use · 1-6 hotbar · B build · H repair · I craft",
    );
    egui::Area::new(egui::Id::unique("keys"))
        // Above the health and stamina bars, which it would cover in a narrow window.
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -110.0))
        .show(ui.ctx(), |ui| {
            panel().inner_margin(12.0).show(ui, |ui| {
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
    centered(ui, "escaped", 420.0, |ui| {
        ui.vertical_centered(|ui| {
            title(
                ui,
                lang.pick("หนีออกจากเกาะได้แล้ว!", "You escaped the island!"),
            );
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
