//! The story: what a new game begins with, the pages of earlier sailors, and the end.

use egui::{Color32, RichText, vec2};
use sim::{DayPhase, GameEvent, GameState, NoteId, Puzzle, Zone};

use super::{Command, FAINT, skin};
use crate::language::{say, tr};

/// What is said while a new game begins, see `cutscene`.
pub fn intro() -> [&'static str; 6] {
    [
        tr("The compass had been spinning since sundown.\nThen the storm found us."),
        tr("We held on for hours. And then something stood in the fog, higher than the mast."),
        tr("The last wave lifted the whole ship onto the rocks."),
        tr(
            "Something got to the ship before I did.\nThey tore out the rudder, the sail and the engine.",
        ),
        tr("This island is not on any chart."),
        tr(
            "The tracks lead to the forest, the cave and the ruins.\nI have to find it all, and be ready before dark.",
        ),
    ]
}

/// What is said while the ship gets away.
pub fn outro() -> [&'static str; 5] {
    [
        tr("The lines are off. The whole beach comes running."),
        tr("The hull scrapes over the reef one last time.\nAfter that there is only deep water."),
        tr("It stands there and watches me go. It does not follow."),
        tr("At sunrise the compass stops spinning."),
        tr("I look back once. There is no island.\nOnly water, and the pages in my pocket."),
    ]
}

pub fn epitaph() -> &'static str {
    tr("The fog closes again. One day somebody will find your page.")
}

/// Who wrote it, and on which day of theirs.
pub fn note_title(note: NoteId) -> &'static str {
    match note {
        NoteId::LastWatch => tr("The last watch · night 9"),
        NoteId::Carpenter => tr("The ship's carpenter · day 4"),
        NoteId::Purser => tr("The purser · day 12"),
        NoteId::Diver => tr("The diver · day 15"),
        NoteId::Surgeon => tr("The surgeon · day 17"),
        NoteId::Scholar => tr("The scholar · day 21"),
    }
}

/// The text of a page, with the secrets of this island in it.
pub fn note_text(note: NoteId, state: &GameState) -> String {
    match note {
        NoteId::LastWatch => tr("They come after sunset. The small ones run for us, the big ones break the fence.\n\
                 They hear everything and see a torch from far away, but they cannot bear a bright light.\n\n\
                 Resin and scrap wrapped in cloth, lit at the campfire, makes a flare.\n\
                 Throw it in its face and run. Do not stay to watch.\n\n\
                 [Recipe: flare]")
            .into(),
        NoteId::Carpenter => tr("It dragged the rudder into the wreck in the forest. The hatch is bent, it takes a crowbar.\n\
                 Beams block the cave by the water as well, and only low tide lets you in.\n\
                 The temple lies under a deep shaft. Nobody gets down without a climbing rope.\n\n\
                 The rudder is too heavy to lift. Bring a rope and a pulley.\n\n\
                 [Recipes: crowbar and climbing rope]")
            .into(),
        NoteId::Purser => {
            let [a, b, c] = state.code();
            say!("The hold is locked. I write the numbers down, my memory is going.\n\nleft {}   middle {}   right {}\n\nThe hoist is loud. It hears it through the whole ship. When it came I put out my light\nand stood in a gap, and held my breath while it passed. It looked right at me and saw nothing.", a, b, c)
        }
        NoteId::Diver => {
            let name = |index: usize| match index {
                0 => tr("the north room"),
                1 => tr("the south room"),
                _ => tr("the middle hall"),
            };
            let [a, b, c] = state.valve_order().map(name);
            say!("The mast lies in the eastern basin. The water has to go first.\nTurn the valves in the wrong order and they all spring back, and the noise calls the coral thing.\n\nfirst {}\nsecond {}\nthird {}\n\nIn the water nothing hurts it. Once it is dry, its shell turns brittle.", a, b, c)
        }
        NoteId::Surgeon => tr("Whoever stays in the dark too long sees people who are not there. Up close they vanish.\n\
                 A fire helps. Any light helps.\n\n\
                 Herbs boiled in coconut water calm the mind.\n\
                 Bandage what will not stop bleeding, use herbs on what turns black.\n\n\
                 [Recipe: calming tonic]")
            .into(),
        NoteId::Scholar => tr("Three levers around the temple open the seal, west, east and south, in any order.\n\
                 But every one of them wakes the master of this place.\n\n\
                 The engine props up the ceiling of the vault. Take it and everything falls within a minute or so.\n\
                 Nobody can run while carrying it. Know your way out before you touch it.")
            .into(),
    }
}

/// The name of the place below a zone.
pub fn lair(zone: Zone) -> &'static str {
    match zone {
        Zone::Beach => tr("The beach"),
        Zone::Forest => tr("INSIDE THE WRECK"),
        Zone::TidalCave => tr("THE TIDAL CAVE"),
        Zone::Ruins => tr("THE BURIED TEMPLE"),
        Zone::Caverns => tr("ORE CAVE"),
    }
}

/// The big words when something changes, with a line below and whether it is a threat.
pub fn alert(event: &GameEvent) -> Option<(&'static str, &'static str, bool)> {
    Some(match event {
        GameEvent::PhaseChanged {
            phase: DayPhase::Night,
            ..
        } => (
            tr("NIGHTFALL"),
            tr("They follow light and sound. Stay near the fire"),
            true,
        ),
        GameEvent::PhaseChanged {
            phase: DayPhase::Day,
            ..
        } => (tr("DAYBREAK"), tr("The island is quiet again"), false),
        GameEvent::StormStarted => (tr("ACID RAIN"), tr("Find shelter"), true),
        GameEvent::LairEntered(zone) => (
            lair(*zone),
            match zone {
                Zone::Beach | Zone::Forest => tr("Something is walking in here"),
                Zone::TidalCave => tr("Water is still seeping in"),
                Zone::Ruins => tr("The air is heavy and cold"),
                Zone::Caverns => tr("Ore shows in the walls. Bring a pickaxe"),
            },
            false,
        ),
        GameEvent::BossStalks(_) => (
            tr("IT HEARD YOU"),
            tr("Lights out. Hide in a gap and hold Ctrl to hold your breath"),
            true,
        ),
        GameEvent::BossHunts(_) => (tr("IT SEES YOU"), tr("Throw a flare with G, or run"), true),
        GameEvent::PuzzleAdvanced(zone, puzzle) => match puzzle {
            Puzzle::Hoist => (
                tr("THE HOLD IS OPEN"),
                tr("The rudder needs the hoist"),
                false,
            ),
            Puzzle::Hoisting { .. } => (
                tr("THE HOIST IS RUNNING"),
                tr("The whole ship can hear it. Hide"),
                true,
            ),
            Puzzle::Draining { .. } => (
                tr("THE WATER IS FALLING"),
                tr("The mast is coming up"),
                false,
            ),
            Puzzle::Unsealed => (
                tr("THE SEAL IS OPEN"),
                tr("Know your way out before you lift it"),
                false,
            ),
            Puzzle::Collapsing { .. } => (tr("THE TEMPLE IS FALLING"), tr("Get out!"), true),
            Puzzle::Solved if *zone != Zone::Ruins => (
                tr("THE PART IS FREE"),
                tr("Take it back to the ship"),
                false,
            ),
            Puzzle::Dials { .. }
            | Puzzle::Valves { .. }
            | Puzzle::Switches { .. }
            | Puzzle::Solved => return None,
        },
        GameEvent::DepartureStarted => (
            tr("THE WHOLE ISLAND HEARS THE ENGINE"),
            tr("Hold the ship until it clears the reef"),
            true,
        ),
        _ => return None,
    })
}

/// The last part is in.
pub fn complete() -> (&'static str, &'static str) {
    (
        tr("THE SHIP IS WHOLE"),
        tr("The engine will call everything on the island. Prepare before you start it"),
    )
}

/// A page on the screen, with the others beside it.
pub fn page(ui: &mut egui::Ui, state: &GameState, note: NoteId, commands: &mut Vec<Command>) {
    const INK: Color32 = Color32::from_rgb(52, 36, 24);
    ui.painter()
        .rect_filled(ui.max_rect(), 0.0, Color32::from_black_alpha(165));
    egui::Area::new(egui::Id::unique("page"))
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ui.ctx(), |ui| {
            let rect = egui::Rect::from_min_size(ui.next_widget_position(), vec2(700.0, 640.0));
            let (rect, _) = ui.allocate_exact_size(rect.size(), egui::Sense::hover());
            skin::paper(ui.painter(), rect, note as usize);
            let inside = rect.shrink2(vec2(54.0, 44.0));
            let mut paper = ui.new_child(egui::UiBuilder::new().max_rect(inside));
            let title = RichText::new(note_title(note));
            paper.label(title.size(27.0).color(INK));
            paper.add_space(12.0);
            let text = RichText::new(note_text(note, state));
            paper.label(text.size(20.0).line_height(Some(33.0)).color(INK));
            ui.vertical_centered(|ui| {
                ui.set_width(rect.width());
                ui.horizontal(|ui| {
                    for other in NoteId::ALL {
                        let known = state.notes.contains(&other);
                        let name = if known {
                            note_title(other).split(" · ").next().unwrap_or("?")
                        } else {
                            "?"
                        };
                        ui.add_enabled_ui(known, |ui| {
                            let least = vec2(56.0, 34.0);
                            if skin::choice(ui, name, 15.0, least, other == note) {
                                commands.push(Command::Read(other));
                            }
                        });
                    }
                });
                let keys = tr("[J] Close  •  Read again any time");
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
            let code = note_text(NoteId::Purser, &state);
            let [a, b, c] = state.code();
            assert!(code.contains(&format!("left {a}   middle {b}   right {c}")));
            let page = note_text(NoteId::Diver, &state);
            let names = ["the north room", "the south room", "the middle hall"];
            let places = state.valve_order().map(|i| page.find(names[i]).unwrap());
            assert!(places.is_sorted(), "{page}");
        }
    }

    #[test]
    fn every_page_has_text() {
        let state = GameState::new(1, Vec3::ZERO, Vec3::X * 50.0, |_| Vec3::Z * 900.0);
        for note in NoteId::ALL {
            assert!(note_text(note, &state).len() > 100);
            assert!(!note_title(note).is_empty());
        }
    }
}
