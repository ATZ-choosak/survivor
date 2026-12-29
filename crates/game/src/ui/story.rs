//! The story: what a new game begins with, the pages of earlier sailors, and the end.

use egui::{Color32, RichText, pos2, vec2};
use sim::{DayPhase, GameEvent, GameState, NoteId, Puzzle, Zone};

use super::{Command, FAINT, Lang, skin};

/// The pages before a new game, each a heading and its text.
pub fn intro(lang: Lang) -> [(&'static str, &'static str); 3] {
    [
        (
            lang.pick("หมอก", "THE FOG"),
            lang.pick(
                "เข็มทิศหมุนติ้วไม่หยุดตั้งแต่ตะวันตกดิน แล้วหมอกก็กลืนทุกอย่าง\n\
                 คลื่นลูกสุดท้ายยกเรือทั้งลำขึ้นไปวางบนแนวหิน ก่อนที่ทุกอย่างจะเงียบ",
                "The compass had been spinning since sundown. Then the fog took everything.\n\
                 The last wave lifted the whole ship onto the rocks, and it went quiet.",
            ),
        ),
        (
            lang.pick("เกาะที่ไม่มีในแผนที่", "NOT ON ANY CHART"),
            lang.pick(
                "คุณตื่นมาบนหาดทราย เรือยังอยู่ แต่มีบางอย่างมาก่อนคุณ\n\
                 หางเสือ ใบเรือ และเครื่องยนต์ถูกงัดออกไป รอยลากหายเข้าไปในป่า ในถ้ำ และในวิหาร",
                "You wake on the sand. The ship is still there, but something got to it first.\n\
                 Rudder, sail and engine were torn out. The drag marks lead to the forest, the cave and the ruins.",
            ),
        ),
        (
            lang.pick("ก่อนฟ้ามืด", "BEFORE DARK"),
            lang.pick(
                "กลางวันเกาะนี้เงียบสงบ กลางคืนมันออกหากิน และมันตามแสงกับเสียง\n\
                 คนที่ติดเกาะก่อนหน้าคุณทิ้งบันทึกไว้ อ่านมันให้หมด แล้วซ่อมเรือให้ทัน",
                "By day the island is calm. At night it hunts, and it follows light and sound.\n\
                 Those who were stranded before you left pages behind. Read them, and mend the ship.",
            ),
        ),
    ]
}

pub fn ending(lang: Lang) -> &'static str {
    lang.pick(
        "เครื่องยนต์คำรามกลบเสียงกรีดร้องบนหาด ลำเรือขูดผ่านแนวปะการังเป็นครั้งสุดท้าย\n\
         หมอกเปิดออก และดาวก็กลับมาอยู่ในที่ของมัน\n\
         ข้างหลังไม่มีเกาะ มีแต่น้ำ กับบันทึกหกแผ่นในกระเป๋าของคุณ",
        "The engine drowns out the screaming on the beach. The hull scrapes over the reef one last time.\n\
         The fog opens, and the stars are back where they belong.\n\
         Behind you there is no island. Only water, and the pages in your pocket.",
    )
}

pub fn epitaph(lang: Lang) -> &'static str {
    lang.pick(
        "หมอกปิดลงอีกครั้ง สักวันจะมีคนเจอบันทึกของคุณ",
        "The fog closes again. One day somebody will find your page.",
    )
}

/// Who wrote it, and on which day of theirs.
pub fn note_title(lang: Lang, note: NoteId) -> &'static str {
    match note {
        NoteId::LastWatch => lang.pick("ยามคนสุดท้าย · คืนที่ 9", "The last watch · night 9"),
        NoteId::Carpenter => lang.pick("ช่างไม้ประจำเรือ · วันที่ 4", "The ship's carpenter · day 4"),
        NoteId::Purser => lang.pick("สมุห์บัญชี · วันที่ 12", "The purser · day 12"),
        NoteId::Diver => lang.pick("นักประดาน้ำ · วันที่ 15", "The diver · day 15"),
        NoteId::Surgeon => lang.pick("หมอประจำเรือ · วันที่ 17", "The surgeon · day 17"),
        NoteId::Scholar => lang.pick("นักโบราณคดี · วันที่ 21", "The scholar · day 21"),
    }
}

/// The text of a page, with the secrets of this island in it.
pub fn note_text(lang: Lang, note: NoteId, state: &GameState) -> String {
    match note {
        NoteId::LastWatch => lang
            .pick(
                "พวกมันมาหลังตะวันตก ตัวเล็กวิ่งหาเรา ตัวใหญ่พังรั้ว\n\
                 พวกมันได้ยินทุกอย่างและเห็นคบไฟแต่ไกล แต่ทนแสงจ้าไม่ได้\n\n\
                 ยางไม้กับเศษเหล็กห่อผ้า จุดที่กองไฟ ได้พลุไฟหนึ่งอัน\n\
                 ขว้างใส่หน้ามันแล้ววิ่ง อย่ายืนดู\n\n\
                 [ได้สูตร: พลุไฟ]",
                "They come after sunset. The small ones run for us, the big ones break the fence.\n\
                 They hear everything and see a torch from far away, but they cannot bear a bright light.\n\n\
                 Resin and scrap wrapped in cloth, lit at the campfire, makes a flare.\n\
                 Throw it in its face and run. Do not stay to watch.\n\n\
                 [Recipe: flare]",
            )
            .into(),
        NoteId::Carpenter => lang
            .pick(
                "มันลากหางเสือเข้าไปในซากเรือกลางป่า ประตูห้องเครื่องบิดงอ ต้องใช้ชะแลงงัด\n\
                 ปากถ้ำริมน้ำก็มีไม้ขวางเหมือนกัน และเข้าได้เฉพาะตอนน้ำลง\n\
                 วิหารอยู่ใต้หลุมลึก ไม่มีเชือกปีนก็ลงไปไม่ได้\n\n\
                 หางเสือหนักเกินแรงคน เตรียมเชือกกับรอกไปด้วย\n\n\
                 [ได้สูตร: ชะแลง และเชือกปีน]",
                "It dragged the rudder into the wreck in the forest. The hatch is bent, it takes a crowbar.\n\
                 Beams block the cave by the water as well, and only low tide lets you in.\n\
                 The temple lies under a deep shaft. Nobody gets down without a climbing rope.\n\n\
                 The rudder is too heavy to lift. Bring a rope and a pulley.\n\n\
                 [Recipes: crowbar and climbing rope]",
            )
            .into(),
        NoteId::Purser => {
            let [a, b, c] = state.code();
            match lang {
                Lang::Thai => format!(
                    "ห้องเก็บของล็อกอยู่ ผมจดเลขไว้เพราะความจำเริ่มไม่ดี\n\n\
                     ซ้าย {a}   กลาง {b}   ขวา {c}\n\n\
                     กว้านดังมาก มันได้ยินทั้งลำ ตอนมันเดินมา ผมดับไฟแล้วยืนในซอก\n\
                     กลั้นหายใจตอนที่มันผ่าน มันมองตรงมาที่ผม แต่มันไม่เห็น"
                ),
                Lang::English => format!(
                    "The hold is locked. I write the numbers down, my memory is going.\n\n\
                     left {a}   middle {b}   right {c}\n\n\
                     The hoist is loud. It hears it through the whole ship. When it came I put out my light\n\
                     and stood in a gap, and held my breath while it passed. It looked right at me and saw nothing."
                ),
            }
        }
        NoteId::Diver => {
            let name = |index: usize| match index {
                0 => lang.pick("ห้องเหนือ", "the north room"),
                1 => lang.pick("ห้องใต้", "the south room"),
                _ => lang.pick("โถงกลาง", "the middle hall"),
            };
            let [a, b, c] = state.valve_order().map(name);
            match lang {
                Lang::Thai => format!(
                    "เสากระโดงจมอยู่ในแอ่งด้านตะวันออก ต้องระบายน้ำออกก่อน\n\
                     หมุนวาล์วผิดลำดับ มันจะดีดกลับหมด และเสียงจะเรียกตัวปะการังมา\n\n\
                     หนึ่ง {a}\nสอง {b}\nสาม {c}\n\n\
                     อยู่ในน้ำแทงมันไม่เข้า น้ำแห้งเมื่อไหร่เปลือกมันจะเปราะ"
                ),
                Lang::English => format!(
                    "The mast lies in the eastern basin. The water has to go first.\n\
                     Turn the valves in the wrong order and they all spring back, and the noise calls the coral thing.\n\n\
                     first {a}\nsecond {b}\nthird {c}\n\n\
                     In the water nothing hurts it. Once it is dry, its shell turns brittle."
                ),
            }
        }
        NoteId::Surgeon => lang
            .pick(
                "คนที่อยู่ในความมืดนานเกินไปเริ่มเห็นคนที่ไม่มีอยู่จริง เข้าไปใกล้แล้วก็หาย\n\
                 กองไฟช่วยได้ แสงอะไรก็ช่วยได้\n\n\
                 ใบสมุนไพรต้มกับน้ำมะพร้าวทำให้ใจสงบ\n\
                 แผลที่เลือดไม่หยุดให้พันผ้า แผลที่ดำคล้ำให้ใช้ยาสมุนไพร\n\n\
                 [ได้สูตร: ยาสงบใจ]",
                "Whoever stays in the dark too long sees people who are not there. Up close they vanish.\n\
                 A fire helps. Any light helps.\n\n\
                 Herbs boiled in coconut water calm the mind.\n\
                 Bandage what will not stop bleeding, use herbs on what turns black.\n\n\
                 [Recipe: calming tonic]",
            )
            .into(),
        NoteId::Scholar => lang
            .pick(
                "คันโยกสามอันรอบวิหารเปิดผนึก ตะวันตก ตะวันออก และใต้ ลำดับไม่สำคัญ\n\
                 แต่เสียงแต่ละครั้งปลุกเจ้าของที่นี่\n\n\
                 เครื่องยนต์ค้ำเพดานห้องผนึกไว้ พอยกออกทุกอย่างจะถล่มในราวหนึ่งนาที\n\
                 ใครแบกมันอยู่จะวิ่งไม่ได้ จำทางออกให้ได้ก่อนแตะต้องมัน",
                "Three levers around the temple open the seal, west, east and south, in any order.\n\
                 But every one of them wakes the master of this place.\n\n\
                 The engine props up the ceiling of the vault. Take it and everything falls within a minute or so.\n\
                 Nobody can run while carrying it. Know your way out before you touch it.",
            )
            .into(),
    }
}

/// The name of the place below a zone.
pub fn lair(lang: Lang, zone: Zone) -> &'static str {
    match zone {
        Zone::Beach => lang.pick("ชายหาด", "The beach"),
        Zone::Forest => lang.pick("ในซากเรือกลางป่า", "INSIDE THE WRECK"),
        Zone::TidalCave => lang.pick("ถ้ำน้ำขึ้นน้ำลง", "THE TIDAL CAVE"),
        Zone::Ruins => lang.pick("วิหารใต้ดิน", "THE BURIED TEMPLE"),
        Zone::Caverns => lang.pick("ถ้ำแร่", "ORE CAVE"),
    }
}

/// The big words when something changes, with a line below and whether it is a threat.
pub fn alert(lang: Lang, event: &GameEvent) -> Option<(&'static str, &'static str, bool)> {
    Some(match event {
        GameEvent::PhaseChanged {
            phase: DayPhase::Night,
            ..
        } => (
            lang.pick("พลบค่ำ", "NIGHTFALL"),
            lang.pick(
                "มันตามแสงและเสียง อย่าอยู่ไกลกองไฟ",
                "They follow light and sound. Stay near the fire",
            ),
            true,
        ),
        GameEvent::PhaseChanged {
            phase: DayPhase::Day,
            ..
        } => (
            lang.pick("รุ่งสาง", "DAYBREAK"),
            lang.pick("เกาะเงียบอีกครั้ง", "The island is quiet again"),
            false,
        ),
        GameEvent::StormStarted => (
            lang.pick("ฝนกรด", "ACID RAIN"),
            lang.pick("หาที่กำบัง", "Find shelter"),
            true,
        ),
        GameEvent::LairEntered(zone) => (
            lair(lang, *zone),
            match zone {
                Zone::Beach | Zone::Forest => {
                    lang.pick("มีบางอย่างเดินอยู่ข้างใน", "Something is walking in here")
                }
                Zone::TidalCave => lang.pick("น้ำยังไหลซึมเข้ามา", "Water is still seeping in"),
                Zone::Ruins => lang.pick("อากาศหนักและเย็น", "The air is heavy and cold"),
                Zone::Caverns => lang.pick(
                    "สายแร่โผล่ออกมาจากผนัง ใช้อีเต้อขุด",
                    "Ore shows in the walls. Bring a pickaxe",
                ),
            },
            false,
        ),
        GameEvent::BossStalks(_) => (
            lang.pick("มันได้ยินคุณ", "IT HEARD YOU"),
            lang.pick(
                "ดับไฟ ซ่อนในซอก กด Ctrl กลั้นหายใจ",
                "Lights out. Hide in a gap and hold Ctrl to hold your breath",
            ),
            true,
        ),
        GameEvent::BossHunts(_) => (
            lang.pick("มันเห็นคุณแล้ว", "IT SEES YOU"),
            lang.pick("ขว้างพลุไฟด้วย G หรือวิ่ง", "Throw a flare with G, or run"),
            true,
        ),
        GameEvent::PuzzleAdvanced(zone, puzzle) => match puzzle {
            Puzzle::Hoist => (
                lang.pick("ห้องเก็บของเปิดแล้ว", "THE HOLD IS OPEN"),
                lang.pick("หางเสืออยู่ใต้ซาก ต้องใช้กว้าน", "The rudder needs the hoist"),
                false,
            ),
            Puzzle::Hoisting { .. } => (
                lang.pick("กว้านกำลังทำงาน", "THE HOIST IS RUNNING"),
                lang.pick("มันได้ยินทั้งลำ หาที่ซ่อน", "The whole ship can hear it. Hide"),
                true,
            ),
            Puzzle::Draining { .. } => (
                lang.pick("น้ำกำลังลด", "THE WATER IS FALLING"),
                lang.pick("เสากระโดงกำลังโผล่ขึ้นมา", "The mast is coming up"),
                false,
            ),
            Puzzle::Unsealed => (
                lang.pick("ผนึกเปิดแล้ว", "THE SEAL IS OPEN"),
                lang.pick("จำทางออกให้ได้ก่อนยก", "Know your way out before you lift it"),
                false,
            ),
            Puzzle::Collapsing { .. } => (
                lang.pick("วิหารกำลังถล่ม", "THE TEMPLE IS FALLING"),
                lang.pick("ออกไปให้ได้!", "Get out!"),
                true,
            ),
            Puzzle::Solved if *zone != Zone::Ruins => (
                lang.pick("เก็บชิ้นส่วนได้แล้ว", "THE PART IS FREE"),
                lang.pick("หยิบแล้วกลับไปที่เรือ", "Take it back to the ship"),
                false,
            ),
            Puzzle::Dials { .. }
            | Puzzle::Valves { .. }
            | Puzzle::Switches { .. }
            | Puzzle::Solved => return None,
        },
        GameEvent::DepartureStarted => (
            lang.pick(
                "ทั้งเกาะได้ยินเสียงเครื่องยนต์",
                "THE WHOLE ISLAND HEARS THE ENGINE",
            ),
            lang.pick(
                "ป้องกันเรือจนพ้นแนวหิน",
                "Hold the ship until it clears the reef",
            ),
            true,
        ),
        _ => return None,
    })
}

/// The last part is in.
pub fn complete(lang: Lang) -> (&'static str, &'static str) {
    (
        lang.pick("เรือพร้อมแล้ว", "THE SHIP IS WHOLE"),
        lang.pick(
            "เสียงเครื่องยนต์จะเรียกทุกอย่างบนเกาะ เตรียมตัวก่อนออกเรือ",
            "The engine will call everything on the island. Prepare before you start it",
        ),
    )
}

/// A page on the screen, with the others beside it.
pub fn page(
    ui: &mut egui::Ui,
    lang: Lang,
    state: &GameState,
    note: NoteId,
    commands: &mut Vec<Command>,
) {
    const PAPER: Color32 = Color32::from_rgb(204, 180, 136);
    const INK: Color32 = Color32::from_rgb(52, 36, 24);
    ui.painter()
        .rect_filled(ui.max_rect(), 0.0, Color32::from_black_alpha(165));
    egui::Area::new(egui::Id::unique("page"))
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ui.ctx(), |ui| {
            let rect = egui::Rect::from_min_size(ui.next_widget_position(), vec2(700.0, 640.0));
            let (rect, _) = ui.allocate_exact_size(rect.size(), egui::Sense::hover());
            let painter = ui.painter();
            // Torn at the bottom and stained, always in the same way for the same page.
            let seed = note as u32 as f32 * 2.3;
            skin::paper(painter, rect, 3.0, PAPER);
            for i in 0..26 {
                let t = i as f32 + seed;
                let x = rect.left() + rect.width() * (t * 0.618).fract();
                let y = rect.top() + rect.height() * (t * 0.387).fract();
                let size = 12.0 + 44.0 * (t * 0.271).fract();
                let stain = Color32::from_rgba_unmultiplied(120, 80, 36, 9);
                painter
                    .with_clip_rect(rect)
                    .circle_filled(pos2(x, y), size, stain);
            }
            for i in 1..4 {
                // Where it was folded.
                let y = rect.top() + rect.height() * i as f32 / 4.0;
                let line = [pos2(rect.left(), y), pos2(rect.right(), y)];
                painter.line_segment(line, (1.5, Color32::from_black_alpha(22)));
                let line = line.map(|at| at + vec2(0.0, 1.5));
                painter.line_segment(line, (1.0, Color32::from_white_alpha(40)));
            }
            let inside = rect.shrink2(vec2(54.0, 44.0));
            let mut paper = ui.new_child(egui::UiBuilder::new().max_rect(inside));
            let title = RichText::new(note_title(lang, note));
            paper.label(title.size(27.0).color(INK));
            paper.add_space(12.0);
            let text = RichText::new(note_text(lang, note, state));
            paper.label(text.size(20.0).line_height(Some(33.0)).color(INK));
            ui.vertical_centered(|ui| {
                ui.set_width(rect.width());
                ui.horizontal(|ui| {
                    for other in NoteId::ALL {
                        let known = state.notes.contains(&other);
                        let name = if known {
                            note_title(lang, other).split(" · ").next().unwrap_or("?")
                        } else {
                            "?"
                        };
                        let button = egui::Button::new(RichText::new(name).size(15.0))
                            .selected(other == note)
                            .min_size(vec2(56.0, 34.0));
                        if ui.add_enabled(known, button).clicked() {
                            commands.push(Command::Read(other));
                        }
                    }
                });
                let keys = lang.pick(
                    "[J] ปิด  •  เปิดอ่านซ้ำได้ทุกเมื่อ",
                    "[J] Close  •  Read again any time",
                );
                ui.label(RichText::new(keys).size(17.0).color(FAINT));
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn the_pages_tell_the_secrets_of_their_own_island() {
        for seed in 0..40 {
            let state = GameState::new(seed, Vec3::ZERO, Vec3::X * 50.0, |_| Vec3::Z * 900.0);
            let code = note_text(Lang::English, NoteId::Purser, &state);
            let [a, b, c] = state.code();
            assert!(code.contains(&format!("left {a}   middle {b}   right {c}")));
            let page = note_text(Lang::English, NoteId::Diver, &state);
            let names = ["the north room", "the south room", "the middle hall"];
            let places = state.valve_order().map(|i| page.find(names[i]).unwrap());
            assert!(places.is_sorted(), "{page}");
        }
    }

    #[test]
    fn every_page_has_text_in_both_languages() {
        let state = GameState::new(1, Vec3::ZERO, Vec3::X * 50.0, |_| Vec3::Z * 900.0);
        for note in NoteId::ALL {
            for lang in [Lang::Thai, Lang::English] {
                assert!(note_text(lang, note, &state).len() > 100);
                assert!(!note_title(lang, note).is_empty());
            }
        }
    }
}
