//! What the player sees while playing.

use egui::{Align2, Color32, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};
use sim::{
    Ailment, Blueprint, Boss, BossState, DayNightState, DayPhase, GameEvent, GameState, Gear,
    NodeKind, Rejection, RunState, ShipPart, Target, ToolTier, Weather, Zone,
    config::{self, Cost},
};

use super::{
    ACCENT, BAD, EDGE, FAINT, GOOD, GameView, TEXT, icons::Icon, marks, pen::Pen, skin, story, text,
};
use crate::{
    aim::{self, Action, Aimed, Interaction},
    collision::Terrain,
    hotbar::{Content, Slot},
    language::{say, tr},
    session::Ghost,
};

/// Seconds that a message stays.
const MESSAGE_SECONDS: f32 = 4.0;
const MESSAGES: usize = 6;
const ALERT_SECONDS: f32 = 5.0;
/// A zone is named within this distance of its middle.
const ZONE_RADIUS: f32 = 70.0;

/// Between the boards and the edges of the screen.
const MARGIN: f32 = 24.0;

/// Recent events, as far as the HUD shows them. Lives as long as one game.
#[derive(Debug, Default)]
pub struct Feed {
    /// Oldest first, with their age in seconds.
    messages: Vec<(GameEvent, f32)>,
    /// 1 right after the player was hurt, then fading to 0.
    hurt: f32,
    /// The same for hitting something.
    hit: f32,
    /// The last change that everybody has to know about, and its age in seconds.
    alert: Option<(GameEvent, f32)>,
}

impl Feed {
    /// Adds what happened in a frame that took `seconds`.
    pub fn update(&mut self, events: &[GameEvent], seconds: f32) {
        self.hurt = (self.hurt - seconds * 2.0).max(0.0);
        self.hit = (self.hit - seconds * 5.0).max(0.0);
        for (_, age) in &mut self.messages {
            *age += seconds;
        }
        self.messages.retain(|(_, age)| *age < MESSAGE_SECONDS);
        if let Some((_, age)) = &mut self.alert {
            *age += seconds;
        }
        self.alert = self.alert.filter(|(_, age)| *age < ALERT_SECONDS);
        for event in events {
            if is_big(event) {
                self.alert = Some((*event, 0.0));
            }
            if let GameEvent::Damaged { target, .. } = event {
                match target {
                    Target::Player => self.hurt = 1.0,
                    Target::Enemy(_) | Target::Boss(_) | Target::Animal(_) => self.hit = 1.0,
                    Target::Building(_) | Target::Ship => {}
                }
                continue;
            }
            // Pressing a key again only renews the message.
            self.messages
                .retain(|(old, _)| !matches!(event, GameEvent::CommandRejected(_)) || old != event);
            if self.messages.len() == MESSAGES {
                self.messages.remove(0);
            }
            self.messages.push((*event, 0.0));
        }
    }
}

fn is_big(event: &GameEvent) -> bool {
    matches!(event, GameEvent::ShipPartInstalled(_)) || story::alert(event).is_some()
}

/// Hours and minutes on a 24-hour clock. The sun rises at six.
fn clock(time: &DayNightState) -> (u32, u32) {
    let start = match time.phase {
        DayPhase::Day => 6.0,
        DayPhase::Night => 18.0,
    };
    let minutes = ((start + 12.0 * time.progress()) * 60.0) as u32 % (24 * 60);
    (minutes / 60, minutes % 60)
}

fn minutes_and_seconds(ticks: u32) -> String {
    let seconds = ticks.div_ceil(config::TICK_HZ);
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// The boss that the player is fighting: the nearest one that has noticed them.
fn engaged(state: &GameState) -> Option<&Boss> {
    let player = state.player.position;
    state
        .bosses
        .iter()
        .filter(|boss| match boss.state {
            BossState::Patrol { .. }
            | BossState::Stalk { .. }
            | BossState::Search { .. }
            | BossState::Flee { .. }
            | BossState::Defeated => false,
            BossState::Chase
            | BossState::Telegraph { .. }
            | BossState::Attack { .. }
            | BossState::Stagger { .. } => true,
        })
        .min_by(|a, b| {
            let distance = |boss: &Boss| boss.position.distance(player);
            distance(a).total_cmp(&distance(b))
        })
}

pub fn show(ui: &mut egui::Ui, game: &GameView) {
    let pen = Pen {
        painter: ui.painter(),
        screen: ui.max_rect(),
    };
    let state = game.session.state();
    if state.is_raining() {
        // Everything has a sick tint in the acid rain.
        let tint = Color32::from_rgba_unmultiplied(70, 90, 20, 34);
        pen.painter.rect_filled(pen.screen, 0.0, tint);
    }
    if game.feed.hurt > 0.0 {
        let color = Color32::from_rgba_unmultiplied(190, 20, 10, (game.feed.hurt * 130.0) as u8);
        let stroke = Stroke::new(46.0, color);
        pen.painter
            .rect_stroke(pen.screen, 0.0, stroke, StrokeKind::Inside);
    }
    let time = ui.input(|input| input.time) as f32;
    dread(&pen, state, time);
    let fighting = engaged(state).is_some();
    marks::navigator(&pen, game, !fighting);
    if game.ghost.is_none() {
        marks::shipyard(&pen, game);
    }
    crosshair(&pen, game);
    vitals(&pen, state);
    ship_panel(&pen, game);
    dial(&pen, state, game.camera.yaw);
    top_center(&pen, state);
    let hunted = marks::dread(&pen, state, time);
    match game.ghost {
        Some(ghost) => placing(&pen, game, ghost),
        None => {
            hotbar(&pen, state);
            warnings(&pen, state, hunted);
            if !marks::mechanism(&pen, game) {
                prompt(&pen, game);
            }
        }
    }
    messages(&pen, game.feed);
    alert(&pen, state, game.feed);
}

fn crosshair(pen: &Pen, game: &GameView) {
    let center = pen.screen.center();
    let color = match game.ghost {
        Some(ghost) if ghost.allowed.is_err() => BAD,
        Some(_) => GOOD,
        None => Color32::from_white_alpha(210),
    };
    pen.picture(center, 16.0, "crosshair", color);
    if game.feed.hit > 0.0 {
        pen.picture(center, 32.0, "hit", skin::faded(game.feed.hit));
    }
}

/// Thin bars for the body, a round gauge for the mind, and what ails the player above them.
fn vitals(pen: &Pen, state: &GameState) {
    let player = &state.player;
    let vitals = &player.vitals;
    let full = config::VITAL_MAX;
    let rows = [
        (
            Icon::Heart,
            player.hp / config::PLAYER_MAX_HP,
            Color32::from_rgb(214, 48, 46),
        ),
        (
            Icon::Stamina,
            player.stamina / config::PLAYER_MAX_STAMINA,
            Color32::from_rgb(92, 190, 84),
        ),
        (
            Icon::Thirst,
            vitals.thirst / full,
            Color32::from_rgb(76, 172, 226),
        ),
        (
            Icon::Hunger,
            vitals.hunger / full,
            Color32::from_rgb(234, 182, 66),
        ),
        (
            Icon::Warmth,
            vitals.warmth / full,
            Color32::from_rgb(232, 124, 48),
        ),
    ];
    let size = vec2(388.0, 172.0);
    let corner = pen.screen.left_bottom() + vec2(MARGIN, -MARGIN - size.y);
    let rect = Rect::from_min_size(corner, size);
    pen.board(rect, EDGE);
    for (i, (icon, share, color)) in rows.into_iter().enumerate() {
        let y = rect.top() + 26.0 + 30.0 * i as f32;
        let low = share < 0.25;
        pen.icon(pos2(rect.left() + 26.0, y), 25.0, icon, 1.0);
        let bar = Rect::from_min_size(pos2(rect.left() + 48.0, y - 7.0), vec2(210.0, 14.0));
        pen.bar(bar, share, color);
        if low {
            let edge = Stroke::new(1.5, BAD);
            (pen.painter).rect_stroke(bar.expand(3.0), 3.0, edge, StrokeKind::Outside);
        }
    }
    let sanity = vitals.sanity / full;
    let color = if sanity < 0.45 {
        BAD
    } else {
        Color32::from_rgb(214, 96, 104)
    };
    let at = pos2(rect.right() - 62.0, rect.top() + 66.0);
    pen.gauge(at, 38.0, sanity, color);
    pen.icon(at, 44.0, Icon::Mind, 1.0);
    let below = at + vec2(0.0, 61.0);
    pen.heading(below, Align2::CENTER_CENTER, tr("SANITY"), 16.0, color);
    let text = format!("{:.0}%", sanity * 100.0);
    let below = below + vec2(0.0, 20.0);
    pen.heading(below, Align2::CENTER_CENTER, &text, 18.0, color);

    // Small signs in a row above.
    let mut at = rect.left_top() + vec2(20.0, -26.0);
    let mut sign = |icon: Icon, name: &str, bad: bool| {
        let wide = pen.heading_width(name, 16.0) + 52.0;
        let rect = Rect::from_min_size(at - vec2(20.0, 16.0), vec2(wide, 32.0));
        if bad {
            pen.alarm(rect);
        } else {
            pen.board(rect, EDGE);
        }
        pen.icon(at, 24.0, icon, 1.0);
        let beside = at + vec2(18.0, 0.0);
        pen.heading(beside, Align2::LEFT_CENTER, name, 16.0, TEXT);
        at.x += wide + 8.0;
    };
    for ailment in vitals.ailments.keys() {
        match ailment {
            Ailment::Bleeding => sign(Icon::Bleeding, tr("BLEEDING"), true),
            Ailment::Poisoned => sign(Icon::Poison, tr("POISONED"), true),
        }
    }
    // Warm at a fire, cold at night without one.
    if state.is_by_fire() {
        sign(Icon::Warmth, tr("WARM"), false);
    } else if state.is_cold() {
        sign(Icon::Cold, tr("COLD"), false);
    }
    if !state.notes.is_empty() {
        let text = say!("[J] {}/{}", state.notes.len(), sim::NoteId::ALL.len());
        sign(Icon::Note, &text, false);
    }

    let breath = player.breath_ticks as f32 / config::BREATH_TICKS as f32;
    if breath < 1.0 {
        let blue = Color32::from_rgb(74, 186, 240);
        let color = if breath < 0.3 { BAD } else { blue };
        let at = pen.screen.center() + vec2(-190.0, 130.0);
        pen.gauge(at, 44.0, breath, color);
        pen.icon(at, 48.0, Icon::Breath, 1.0);
        let text = say!("OXYGEN: {}%", format_args!("{:.0}", breath * 100.0));
        let below = at + vec2(0.0, 68.0);
        pen.heading(below, Align2::CENTER_CENTER, &text, 19.0, color);
    }
}

/// Red words above the hotbar.
fn warnings(pen: &Pen, state: &GameState, hunted: bool) {
    let mut at = pos2(pen.screen.center().x, pen.screen.bottom() - 206.0);
    if state.below().is_some() && hunted {
        let keys = [(tr("CTRL"), tr("HOLD BREATH (Stamina drain)"))];
        pen.legend(at, &keys, 17.0);
        at.y -= 44.0;
    }
    let sanity = state.player.vitals.sanity / config::VITAL_MAX;
    if state.is_dark() && sanity < 0.75 {
        let text = tr("SANITY DROPPING - SEEK LIGHT");
        let wide = pen.heading_width(text, 18.0) + 64.0;
        let rect = Rect::from_center_size(at, vec2(wide, 36.0));
        pen.alarm(rect);
        pen.icon(rect.left_center() + vec2(24.0, 0.0), 26.0, Icon::Mind, 1.0);
        let at = rect.left_center() + vec2(46.0, 0.0);
        pen.heading(at, Align2::LEFT_CENTER, text, 18.0, TEXT);
    }
}

/// The edges close in when the mind gives way, when hidden, and in the cold.
fn dread(pen: &Pen, state: &GameState, time: f32) {
    let vitals = &state.player.vitals;
    let lost = 1.0 - (vitals.sanity / 45.0).clamp(0.0, 1.0);
    let beat = 0.75 + 0.25 * (time * (2.0 + 3.0 * lost)).sin();
    vignette(pen, Color32::BLACK, 0.85 * lost * beat);
    if state.is_hidden() {
        vignette(pen, Color32::BLACK, 0.7);
    }
    let cold = 1.0 - (vitals.warmth / 35.0).clamp(0.0, 1.0);
    vignette(pen, Color32::from_rgb(170, 205, 230), 0.45 * cold);
}

/// Shades the screen from its edges inwards.
fn vignette(pen: &Pen, color: Color32, strength: f32) {
    if strength < 0.01 {
        return;
    }
    let mut mesh = egui::Mesh::default();
    let (center, half) = (pen.screen.center(), pen.screen.size() * 0.5);
    const SIDES: u32 = 48;
    for i in 0..SIDES {
        let way = egui::Vec2::angled(i as f32 * std::f32::consts::TAU / SIDES as f32);
        let edge = color.gamma_multiply(strength.min(1.0));
        mesh.colored_vertex(center + way * half * 0.62, Color32::TRANSPARENT);
        mesh.colored_vertex(center + way * half * 1.5, edge);
        let (a, b) = (2 * i, 2 * ((i + 1) % SIDES));
        mesh.add_triangle(a, a + 1, b);
        mesh.add_triangle(b, a + 1, b + 1);
    }
    pen.painter.add(Shape::mesh(mesh));
}

/// Big words that fade in and out above the middle.
fn alert(pen: &Pen, state: &GameState, feed: &Feed) {
    let Some((event, age)) = &feed.alert else {
        return;
    };
    let (title, text, threat) = match event {
        GameEvent::ShipPartInstalled(_) => {
            if !state.shipyard.is_complete() {
                return;
            }
            let (title, text) = story::complete();
            (title, text, false)
        }
        event => match story::alert(event) {
            Some(alert) => alert,
            None => return,
        },
    };
    let fade = (age / 0.35)
        .min((ALERT_SECONDS - age) / 1.2)
        .clamp(0.0, 1.0);
    let color = if threat {
        BAD
    } else {
        Color32::from_rgb(240, 228, 198)
    };
    let at = pos2(
        pen.screen.center().x,
        pen.screen.top() + pen.screen.height() * 0.33,
    );
    let wide = pen.heading_width(title, 50.0).max(pen.width(text, 21.0)) * 0.5 + 60.0;
    // A soft dark band behind, so that it reads on sand and snow.
    let mut mesh = egui::Mesh::default();
    let dark = Color32::from_black_alpha((150.0 * fade) as u8);
    for (x, shade) in [
        (-wide - 90.0, Color32::TRANSPARENT),
        (-wide * 0.6, dark),
        (wide * 0.6, dark),
        (wide + 90.0, Color32::TRANSPARENT),
    ] {
        mesh.colored_vertex(at + vec2(x, -40.0), shade);
        mesh.colored_vertex(at + vec2(x, 62.0), shade);
    }
    for i in 0..3 {
        mesh.add_triangle(2 * i, 2 * i + 1, 2 * i + 2);
        mesh.add_triangle(2 * i + 2, 2 * i + 1, 2 * i + 3);
    }
    pen.painter.add(Shape::mesh(mesh));
    pen.heading(
        at,
        Align2::CENTER_CENTER,
        title,
        50.0,
        color.gamma_multiply(fade),
    );
    let below = at + vec2(0.0, 40.0);
    pen.text(
        below,
        Align2::CENTER_CENTER,
        text,
        21.0,
        TEXT.gamma_multiply(fade),
    );
}

/// The zone that the player is in, if any.
fn zone_at(game: &GameView) -> Option<Zone> {
    let at = game.session.state().player.position;
    let far = |zone: &Zone| (game.sites.zone(*zone) - at).with_y(0.0).length();
    (Zone::ALL.into_iter())
        .filter(|zone| far(zone) < ZONE_RADIUS)
        .min_by(|a, b| far(a).total_cmp(&far(b)))
}

/// Where the player is, and which parts of the ship have been found.
fn ship_panel(pen: &Pen, game: &GameView) {
    let state = game.session.state();
    let ship = &state.shipyard;
    let place = match zone_at(game) {
        _ if state.below().is_some() => state.below().map_or("", story::lair).to_uppercase(),
        Some(Zone::Beach) => tr("BEACH HUB").into(),
        Some(zone) => text::zone(zone).to_uppercase(),
        None => tr("THE WILDS").into(),
    };
    let has = |part: &ShipPart| ship.installed.contains(part);
    let carries = |part: &ShipPart| state.player.inventory.ship_parts.contains(part);
    let all = ShipPart::ALL.len();
    let found = (ShipPart::ALL.iter())
        .filter(|part| has(part) || carries(part))
        .count();
    let corner = pen.screen.min + vec2(MARGIN, MARGIN);
    let rect = Rect::from_min_size(corner, vec2(312.0, 176.0));
    pen.board(rect, EDGE);
    let left = rect.left() + 18.0;
    let at = pos2(left, rect.top() + 25.0);
    pen.heading(at, Align2::LEFT_CENTER, &place, 23.0, ACCENT);
    let at = pos2(rect.right() - 32.0, rect.top() + 28.0);
    pen.icon(at, 38.0, Icon::Ship, 1.0);
    let at = pos2(left, rect.top() + 54.0);
    let text = say!("{}/{} PARTS FOUND", found, all);
    pen.heading(at, Align2::LEFT_CENTER, &text, 18.0, TEXT);
    for (i, part) in ShipPart::ALL.into_iter().enumerate() {
        let at = pos2(
            rect.center().x + (i as f32 - 1.0) * 96.0,
            rect.top() + 104.0,
        );
        let (fade, color) = match (has(&part), carries(&part)) {
            (true, _) => (1.0, GOOD),
            // On its way to the ship.
            (false, true) => (1.0, ACCENT),
            (false, false) => (0.35, EDGE),
        };
        pen.picture(at, 68.0, "socket", Color32::WHITE);
        if fade == 1.0 {
            pen.picture(at, 68.0, "socket_ring", color);
        }
        pen.icon(at, 42.0, Icon::Part(part), fade);
        let color = if fade == 1.0 { TEXT } else { FAINT };
        let below = at + vec2(0.0, 47.0);
        pen.heading(below, Align2::CENTER_CENTER, text::part(part), 16.0, color);
    }
}

/// Direction of the needle: up at noon, right at dusk, down at midnight.
fn needle(time: &DayNightState) -> f32 {
    let half_turns = match time.phase {
        DayPhase::Day => time.progress() - 0.5,
        DayPhase::Night => time.progress() + 0.5,
    };
    half_turns * std::f32::consts::PI
}

/// A brass dial, sky above and night below, and what it says in words.
fn dial(pen: &Pen, state: &GameState, yaw: f32) {
    const RADIUS: f32 = 74.0;
    let time = &state.day_night;
    let night = time.phase == DayPhase::Night;
    let center = pos2(pen.screen.right() - 124.0, pen.screen.top() + 128.0);
    let (face, hand) = if night {
        ("dial_night", "needle_night")
    } else {
        ("dial_day", "needle_day")
    };
    // The ring that it hangs from moves its middle down.
    let picture = center - vec2(0.0, 7.0);
    pen.picture(picture, 224.0, face, Color32::WHITE);
    let rect = Rect::from_center_size(center, vec2(148.0, 148.0));
    skin::turned(pen.painter, hand, rect, needle(time), Color32::WHITE);

    let mut below = center + vec2(0.0, RADIUS + 38.0);
    let (hours, minutes) = clock(time);
    let name = if night { tr("NIGHT") } else { tr("DAY") };
    let half = if (12..24).contains(&hours) {
        tr("PM")
    } else {
        tr("AM")
    };
    let hour = (hours + 11) % 12 + 1;
    let text = format!("{name} {} - {hour}:{minutes:02} {half}", time.day);
    pen.heading(below, Align2::CENTER_CENTER, &text, 22.0, TEXT);
    if state.player.inventory.gear.contains(&Gear::Compass) && state.below().is_none() {
        below.y += 24.0;
        let text = say!("FACING {}", heading(yaw));
        pen.heading(below, Align2::CENTER_CENTER, &text, 17.0, ACCENT);
    }

    let mut y = below.y + 34.0;
    let mut chip = |text: &str, urgent: bool| {
        let wide = pen.heading_width(text, 17.0) + if urgent { 56.0 } else { 28.0 };
        let right = pen.screen.right() - MARGIN;
        let rect = Rect::from_min_size(pos2(right - wide, y - 16.0), vec2(wide, 32.0));
        if urgent {
            pen.alarm(rect);
            pen.icon(
                rect.left_center() + vec2(22.0, 0.0),
                22.0,
                Icon::Warning,
                1.0,
            );
        } else {
            pen.board(rect, EDGE);
        }
        let at = rect.right_center() - vec2(14.0, 0.0);
        pen.heading(at, Align2::RIGHT_CENTER, text, 17.0, TEXT);
        y += 38.0;
    };
    let left = time.phase.duration_ticks() - time.elapsed_ticks;
    let seconds = left.div_ceil(config::TICK_HZ);
    let (m, s) = (seconds / 60, seconds % 60);
    match time.phase {
        DayPhase::Day => chip(
            &say!("DUSK - {}m {}s until night", m, format_args!("{:02}", s)),
            time.progress() > 0.6,
        ),
        DayPhase::Night => chip(
            &say!("NIGHT - {}m {}s until dawn", m, format_args!("{:02}", s)),
            true,
        ),
    }
    match state.weather {
        Weather::AcidRain { ticks_left } => {
            let time = minutes_and_seconds(ticks_left);
            let text = say!("ACID RAIN - {} left", time);
            chip(&text, !state.is_sheltered());
        }
        Weather::Clear { ticks_left } if state.player.inventory.gear.contains(&Gear::Chart) => {
            chip(
                &say!("Acid rain in {}", minutes_and_seconds(ticks_left)),
                false,
            );
        }
        Weather::Clear { .. } => {}
    }
    if state.below().is_none() {
        if state.frost() > 0.0 {
            chip(tr("FREEZING - find a fire or go down"), true);
        } else if state.is_showering() && !state.is_sheltered() {
            chip(tr("Rain - you are wet and cold"), false);
        }
    }
}

/// The point of the compass that the camera looks at. Its yaw grows to the right.
fn heading(yaw: f32) -> &'static str {
    let points = [
        tr("NORTH"),
        tr("NORTH-EAST"),
        tr("EAST"),
        tr("SOUTH-EAST"),
        tr("SOUTH"),
        tr("SOUTH-WEST"),
        tr("WEST"),
        tr("NORTH-WEST"),
    ];
    let point = (yaw / std::f32::consts::FRAC_PI_4).round().rem_euclid(8.0);
    points[point as usize % 8]
}

/// The boss, the night or the countdown, whatever matters most, and below it what to do next.
fn top_center(pen: &Pen, state: &GameState) {
    let top = pen.screen.center_top() + vec2(0.0, MARGIN);
    let mut height = 0.0;
    if let RunState::Departing { ticks_left } = state.run {
        let away = state.player.position.distance(state.shipyard.position) > config::BOARDING_RANGE;
        let text = if ticks_left == 0 && away {
            tr("THE SHIP IS READY. GET BACK TO IT!").to_string()
        } else {
            let left = minutes_and_seconds(ticks_left);
            say!("DEFEND THE SHIP! LEAVING IN {}", left)
        };
        let share = state.shipyard.hp / config::SHIP_MAX_HP;
        height = banner(pen, top, &text, share, ACCENT, None);
    } else if let Some(boss) = engaged(state) {
        let shielded = boss.is_shielded(state.tide_level());
        let color = if shielded {
            Color32::from_rgb(70, 140, 170)
        } else {
            Color32::from_rgb(214, 52, 40)
        };
        let shield = tr("The sea protects it. Wait for low tide");
        let note = match boss.state {
            BossState::Stagger { .. } => Some(tr("Staggered. Strike now!")),
            _ if shielded => Some(shield),
            _ if boss.is_raging() => Some(tr("Raging")),
            _ => None,
        };
        let share = boss.hp / boss.kind.spec().max_hp;
        let name = text::boss(boss.kind).to_uppercase();
        height = banner(pen, top, &name, share, color, note);
    } else if state.day_night.phase == DayPhase::Night && state.below().is_none() {
        let text = tr("NIGHT INVASION: DEFEND THE CAMP");
        let share = 1.0 - state.day_night.progress();
        let red = Color32::from_rgb(222, 48, 42);
        height = banner(pen, top, text, share, red, None);
    }
    objective(pen, state, top + vec2(0.0, height));
}

/// What to do next, and how far it is with what that takes.
fn objective(pen: &Pen, state: &GameState, top: Pos2) {
    let goal = state.goal();
    let text = text::goal(goal).to_uppercase();
    let prefix = tr("OBJECTIVE:");
    let (first, second) = (
        pen.heading_width(prefix, 19.0),
        pen.heading_width(&text, 19.0),
    );
    let line = first + 9.0 + second;
    let costs: Vec<_> = (goal.cost().iter())
        .map(|(kind, amount)| {
            let owned = state.player.inventory.count(*kind).min(*amount);
            let text = format!("{} {owned}/{amount}", text::resource(*kind));
            let width = pen.width(&text, 16.0) + 46.0;
            (Icon::Resource(*kind), text, width, owned == *amount)
        })
        .collect();
    let below: f32 = costs.iter().map(|cost| cost.2).sum();
    let size = vec2(
        line.max(below) + 44.0,
        if costs.is_empty() { 38.0 } else { 68.0 },
    );
    let rect = Rect::from_min_size(top - vec2(size.x / 2.0, 0.0), size);
    pen.board(rect, EDGE);
    let at = pos2(rect.center().x - line / 2.0, rect.top() + 19.0);
    pen.heading(at, Align2::LEFT_CENTER, prefix, 19.0, ACCENT);
    let at = at + vec2(first + 9.0, 0.0);
    pen.heading(at, Align2::LEFT_CENTER, &text, 19.0, TEXT);
    let mut x = rect.center().x - below / 2.0;
    for (icon, text, width, enough) in costs {
        let y = rect.top() + 48.0;
        pen.icon(pos2(x + 17.0, y), 24.0, icon, 1.0);
        let color = if enough { GOOD } else { FAINT };
        pen.text(pos2(x + 33.0, y), Align2::LEFT_CENTER, &text, 16.0, color);
        x += width;
    }
}

/// Returns how much room it takes.
fn banner(pen: &Pen, top: Pos2, text: &str, share: f32, color: Color32, note: Option<&str>) -> f32 {
    let wide = (pen.heading_width(text, 24.0) + 60.0).max(460.0);
    let tall = if note.is_some() { 82.0 } else { 60.0 };
    let rect = Rect::from_min_size(top - vec2(wide / 2.0, 0.0), vec2(wide, tall));
    pen.board(rect, color.gamma_multiply(0.8));
    let bright = color.lerp_to_gamma(Color32::WHITE, 0.45);
    let title = rect.center_top() + vec2(0.0, 22.0);
    pen.heading(title, Align2::CENTER_CENTER, text, 24.0, bright);
    let middle = rect.center_top() + vec2(0.0, 45.0);
    let bar = Rect::from_center_size(middle, vec2(wide - 40.0, 10.0));
    pen.bar(bar, share, color);
    if let Some(note) = note {
        let below = rect.center_bottom() - vec2(0.0, 16.0);
        pen.text(below, Align2::CENTER_CENTER, note, 17.0, TEXT);
    }
    tall + 8.0
}

const SLOT: f32 = 66.0;
const GAP: f32 = 7.0;
const ROW: usize = Slot::ALL.len();

/// The middle of every slot in a row at the bottom, and the board behind them.
fn frame(pen: &Pen, slot: egui::Vec2, below: f32) -> ([Pos2; ROW], Rect) {
    let width = ROW as f32 * (slot.x + GAP) - GAP;
    let size = vec2(width + 22.0, slot.y + 18.0 + below);
    let corner = pen.screen.center_bottom() - vec2(size.x / 2.0, size.y + MARGIN);
    let rect = Rect::from_min_size(corner, size);
    pen.board(rect, EDGE);
    let first = rect.min + vec2(11.0, 9.0) + slot / 2.0;
    let centers = std::array::from_fn(|i| first + vec2((slot.x + GAP) * i as f32, 0.0));
    (centers, rect)
}

fn slot(pen: &Pen, rect: Rect, lit: bool) {
    let piece = if lit { skin::SLOT_LIT } else { skin::SLOT };
    skin::put(pen.painter, piece, rect, Color32::WHITE);
}

fn hotbar(pen: &Pen, state: &GameState) {
    let inventory = &state.player.inventory;
    let (centers, rect) = frame(pen, vec2(SLOT, SLOT), 20.0);
    for (i, (kind, center)) in Slot::ALL.into_iter().zip(centers).enumerate() {
        let square = Rect::from_center_size(center, vec2(SLOT, SLOT));
        slot(pen, square, kind.is_in_use(state));
        let number = (i + 1).to_string();
        let at = square.center_bottom() + vec2(0.0, 13.0);
        pen.heading(at, Align2::CENTER_CENTER, &number, 16.0, FAINT);
        match kind.content(state) {
            Content::Tool(tool) => {
                let condition = inventory.condition(tool);
                let fade = if condition.is_some() { 1.0 } else { 0.30 };
                let tier = (inventory.tools.get(&tool)).map_or(ToolTier::Wood, |tier| *tier);
                pen.icon(center, SLOT * 0.80, Icon::Tool(tool, tier), fade);
                if let Some(condition) = condition {
                    // How much of it is left before it is blunt or burnt out.
                    let line = Rect::from_min_size(
                        square.left_bottom() + vec2(7.0, -9.0),
                        vec2((SLOT - 14.0) * condition, 3.5),
                    );
                    let color = match condition {
                        c if c > 0.5 => GOOD,
                        c if c > 0.2 => ACCENT,
                        _ => BAD,
                    };
                    pen.painter.rect_filled(line, 1.0, color);
                }
            }
            Content::Supply(kind) => {
                let amount = inventory.supply(kind);
                let fade = if amount > 0 { 1.0 } else { 0.30 };
                pen.icon(center, SLOT * 0.76, Icon::Supply(kind), fade);
                if amount > 0 {
                    let at = square.right_bottom() - vec2(6.0, 11.0);
                    pen.heading(at, Align2::RIGHT_CENTER, &amount.to_string(), 18.0, TEXT);
                }
            }
        }
    }
    let markers = inventory.supply(sim::SupplyKind::Marker);
    let marker = say!("Marker ({})", markers);
    let keys = [
        ("B", tr("Book")),
        ("E", tr("Interact")),
        ("M", marker.as_str()),
    ];
    let at = rect.center_top() - vec2(0.0, 25.0);
    pen.legend(at, &keys, 17.0);
    // What the crossbow or the bow has left.
    if let Some(weapon) = state.player.weapon() {
        for (i, &kind) in weapon.ammunition().iter().enumerate() {
            let size = vec2(92.0, 42.0);
            let middle = rect.right_center() + vec2(58.0, -24.0 + 48.0 * i as f32);
            let plate = Rect::from_center_size(middle, size);
            pen.board(plate, EDGE);
            let at = plate.left_center() + vec2(25.0, 0.0);
            pen.icon(at, 34.0, Icon::Supply(kind), 1.0);
            let text = format!("×{}", inventory.supply(kind));
            let at = plate.right_center() - vec2(10.0, 0.0);
            pen.heading(at, Align2::RIGHT_CENTER, &text, 20.0, TEXT);
        }
    }
}

/// What the keys do while something is held up to be placed.
fn placing(pen: &Pen, game: &GameView, ghost: &Ghost) {
    let keys = [
        (tr("L-CLICK"), tr("Mark out")),
        (tr("WHEEL"), tr("Turn")),
        ("R", tr("Quarter turn")),
        (tr("R-CLICK"), tr("Put away")),
    ];
    let at = pen.screen.center_bottom() - vec2(0.0, MARGIN + 130.0);
    pen.legend(at, &keys, 17.0);
    marks::ghost(pen, game, ghost);
}

/// What has been brought to the blueprint under the crosshair, and what is still missing.
fn plan_panel(pen: &Pen, game: &GameView, blueprint: &Blueprint, reached: bool) {
    let state = game.session.state();
    let cost = blueprint.kind.spec().cost;
    let reason = (state.can_supply(blueprint, &Terrain(game.map))).err();
    let size = vec2(330.0, 92.0 + 30.0 * cost.len() as f32);
    let top = pen.screen.center() + vec2(0.0, 58.0);
    let rect = Rect::from_min_size(top - vec2(size.x / 2.0, 0.0), size);
    pen.board(rect, if reason.is_none() { ACCENT } else { EDGE });
    let name = text::building(blueprint.kind).to_uppercase();
    let at = rect.left_top() + vec2(18.0, 22.0);
    pen.heading(at, Align2::LEFT_CENTER, &name, 20.0, TEXT);
    let share = blueprint.progress();
    let at = rect.right_top() + vec2(-18.0, 22.0);
    let text = format!("{:.0}%", share * 100.0);
    pen.heading(at, Align2::RIGHT_CENTER, &text, 20.0, ACCENT);
    let bar = Rect::from_min_size(rect.left_top() + vec2(18.0, 38.0), vec2(size.x - 36.0, 9.0));
    pen.bar(bar, share, ACCENT);
    for (i, ((kind, wanted), have)) in cost.iter().zip(&blueprint.delivered).enumerate() {
        let y = rect.top() + 66.0 + 30.0 * i as f32;
        pen.icon(
            pos2(rect.left() + 32.0, y),
            25.0,
            Icon::Resource(*kind),
            1.0,
        );
        let name = format!("{} {have}/{wanted}", text::resource(*kind));
        let done = have >= wanted;
        let color = if done { GOOD } else { TEXT };
        let at = pos2(rect.left() + 52.0, y);
        pen.heading(at, Align2::LEFT_CENTER, &name, 18.0, color);
        if !done {
            let owned = state.player.inventory.count(*kind);
            let color = if owned > 0 { FAINT } else { BAD };
            let at = pos2(rect.right() - 18.0, y);
            let text = say!("you carry {}", owned);
            pen.text(at, Align2::RIGHT_CENTER, &text, 16.0, color);
        }
    }
    let at = rect.center_bottom() - vec2(0.0, 16.0);
    let words = match reason {
        _ if !reached => text::rejection(Rejection::OutOfReach),
        Some(reason) => text::rejection(reason),
        None => tr("Hold [E] to add material"),
    };
    let color = if reason.is_some() { BAD } else { GOOD };
    pen.text(at, Align2::CENTER_CENTER, words, 16.0, color);
    let below = pos2(rect.center().x, rect.bottom() + 24.0);
    pen.legend(below, &[("X", tr("Remove this plan"))], 16.0);
}

fn prompt(pen: &Pen, game: &GameView) {
    let state = game.session.state();
    marks::plans(pen, game);
    if let Some(aimed @ Aimed::Blueprint(blueprint)) = game.aimed {
        // Loot in front of it is picked up first.
        if !matches!(game.action, Some(Action::Interact(_))) {
            plan_panel(pen, game, blueprint, aimed.is_in_reach(state));
            return;
        }
    }
    let nothing: Cost = &[];
    let mut what = game.action.map(|action| match action {
        Action::Interact(Interaction::PickUp(loot)) => {
            let name = text::loot(loot);
            ("E", say!("Pick up {}", name), nothing)
        }
        Action::Interact(Interaction::Use(handle)) => ("E", text::handle(handle, state), nothing),
        // The board of the ship says what it costs.
        Action::Interact(Interaction::Ship(work)) => ("E", text::ship_work(work).into(), nothing),
        Action::Interact(Interaction::PartsMissing) => {
            let text = tr("Parts are missing. Something dragged them inland");
            ("!", text.into(), nothing)
        }
        Action::Repair(_, kind) => {
            let name = text::building(kind);
            ("E", say!("Repair {}", name), kind.spec().repair)
        }
        Action::Tend(_, kind, operation, cost) => ("E", text::operation(kind, operation), cost),
        Action::Supply(_, kind) => {
            let name = text::building(kind);
            ("E", say!("Add material to {}", name), nothing)
        }
        Action::Gather(_, kind) => ("E", say!("Gather {}", text::herb(kind)), nothing),
        Action::Open(station) => ("E", say!("Use {}", text::station(station)), nothing),
    });
    if what.is_none()
        && let Some(marker) = aim::marker(state)
    {
        what = Some(("M", say!("Take marker {}", marker.number), nothing));
    }
    if what.is_none() {
        // Something to strike with the right tool.
        let camera = game.camera;
        let facing = glam::Vec2::new(camera.yaw.sin(), -camera.yaw.cos());
        what = state.node_ahead(facing).map(|index| {
            let node = &state.nodes[index];
            let name = text::node(node.kind);
            let tool = match node.kind {
                NodeKind::Palm | NodeKind::Tree => tr("an axe"),
                NodeKind::Rock | NodeKind::IronVein | NodeKind::CoalSeam => tr("a pickaxe"),
                NodeKind::Wreck => tr("an axe or pickaxe"),
            };
            let left = node.hp / node.kind.max_hp() * 100.0;
            let text = match (state.player.weapon(), node.kind.yields_to_hands()) {
                (Some(_), _) => say!("{} {}% - use {}", name, format_args!("{:.0}", left), tool),
                (None, true) => say!(
                    "{} {}% - use {}, bare hands get hurt",
                    name,
                    format_args!("{:.0}", left),
                    tool
                ),
                (None, false) => say!("{} - needs {}", name, tool),
            };
            (tr("L-CLICK"), text, nothing)
        });
    }
    let mut at = pen.screen.center() + vec2(0.0, 84.0);
    if let Some((key, text, cost)) = &what {
        let text = text.to_uppercase();
        pen.legend(at, &[(key, text.as_str())], 19.0);
        at.y += 34.0;
        if !cost.is_empty() {
            let enough =
                (cost.iter()).all(|(kind, amount)| state.player.inventory.count(*kind) >= *amount);
            let color = if enough { TEXT } else { BAD };
            pen.text(at, Align2::CENTER_CENTER, &needs(cost), 17.0, color);
            at.y += 26.0;
        }
    }
    if let Some(aimed @ Aimed::Building(building)) = game.aimed {
        let max_hp = building.kind.spec().max_hp;
        let name = text::building(building.kind);
        let mut text = format!("{name} {:.0}/{max_hp:.0}", building.hp);
        if building.hp < max_hp && !matches!(game.action, Some(Action::Repair(..))) {
            text += tr("  [H] Repair");
        }
        if aimed.is_in_reach(state) {
            text += tr("  hold [X] Take down");
        }
        pen.text(at, Align2::CENTER_CENTER, &text, 17.0, FAINT);
        if let Some(share) = game.session.dismantling() {
            let size = vec2(180.0, 10.0);
            let bar = Rect::from_center_size(at + vec2(0.0, 22.0), size);
            pen.bar(bar, share, BAD);
        }
    }
}

fn needs(cost: Cost) -> String {
    let mut text = tr("Requires ").to_string();
    for (i, (kind, amount)) in cost.iter().enumerate() {
        if i > 0 {
            text += ", ";
        }
        text += &format!("{amount} {}", text::resource(*kind));
    }
    text
}

fn messages(pen: &Pen, feed: &Feed) {
    let left = pen.screen.left() + MARGIN;
    let mut y = pen.screen.center().y - 40.0;
    for (event, age) in &feed.messages {
        let Some(text) = text::event(event) else {
            continue;
        };
        let fade = ((MESSAGE_SECONDS - age) / 0.8).clamp(0.0, 1.0);
        let color = match event {
            GameEvent::CommandRejected(_)
            | GameEvent::BuildingDestroyed { .. }
            | GameEvent::DepartureFailed
            | GameEvent::ToolBroke(_)
            | GameEvent::StormStarted
            | GameEvent::AlarmRaised { .. }
            | GameEvent::Ailing(_)
            | GameEvent::PuzzleFailed(_)
            | GameEvent::WaveStarted { .. } => BAD,
            GameEvent::BossDefeated(_)
            | GameEvent::ShipPartInstalled(_)
            | GameEvent::SlipwayBuilt
            | GameEvent::DepartureStarted => ACCENT,
            _ => TEXT,
        };
        let color = color.gamma_multiply(fade);
        let wide = pen.width(&text, 18.0) + 28.0;
        let rect = Rect::from_min_size(pos2(left, y - 15.0), vec2(wide, 30.0));
        skin::put(pen.painter, skin::LABEL, rect, skin::faded(fade));
        let mut strip = rect;
        strip.set_width(3.0);
        pen.painter.rect_filled(strip, 0.0, color);
        let at = rect.left_center() + vec2(14.0, 0.0);
        pen.text(at, Align2::LEFT_CENTER, &text, 18.0, color);
        y += 34.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::EntityId;
    use std::f32::consts::FRAC_PI_2;

    #[test]
    fn the_compass_names_the_direction_of_the_view() {
        assert_eq!(heading(0.0), "NORTH");
        assert_eq!(heading(FRAC_PI_2), "EAST");
        assert_eq!(heading(-FRAC_PI_2), "WEST");
        assert_eq!(heading(FRAC_PI_2 * 0.5), "NORTH-EAST");
        assert_eq!(heading(3.0 * std::f32::consts::TAU + 0.1), "NORTH");
        assert_eq!(heading(std::f32::consts::PI), "SOUTH");
    }

    #[test]
    fn the_clock_runs_from_sunrise_to_sunrise() {
        let at = |phase: DayPhase, share: f32| {
            clock(&DayNightState {
                day: 1,
                phase,
                elapsed_ticks: (phase.duration_ticks() as f32 * share) as u32,
            })
        };
        assert_eq!(at(DayPhase::Day, 0.0), (6, 0));
        assert_eq!(at(DayPhase::Day, 0.5), (12, 0));
        assert_eq!(at(DayPhase::Night, 0.0), (18, 0));
        assert_eq!(at(DayPhase::Night, 0.5), (0, 0));
        assert_eq!(at(DayPhase::Night, 0.75), (3, 0));
        assert_eq!(minutes_and_seconds(config::DEPARTURE_TICKS), "3:00");
        assert_eq!(minutes_and_seconds(1), "0:01");
    }

    #[test]
    fn the_needle_goes_round_once_a_day() {
        let at = |phase: DayPhase, share: f32| {
            needle(&DayNightState {
                day: 1,
                phase,
                elapsed_ticks: (phase.duration_ticks() as f32 * share) as u32,
            })
        };
        assert!(
            (at(DayPhase::Day, 0.0) + FRAC_PI_2).abs() < 1e-3,
            "left at dawn"
        );
        assert!(at(DayPhase::Day, 0.5).abs() < 1e-3, "up at noon");
        assert!(
            (at(DayPhase::Night, 0.0) - FRAC_PI_2).abs() < 1e-3,
            "right at dusk"
        );
        assert!((at(DayPhase::Night, 0.5) - 2.0 * FRAC_PI_2).abs() < 1e-3);
    }

    #[test]
    fn messages_age_and_repeated_refusals_do_not_pile_up() {
        let mut feed = Feed::default();
        let refused = GameEvent::CommandRejected(Rejection::Occupied);
        for _ in 0..20 {
            feed.update(&[refused], 0.1);
        }
        assert_eq!(feed.messages, [(refused, 0.0)]);
        for _ in 0..20 {
            feed.update(&[GameEvent::ShipRepaired], 0.0);
        }
        assert_eq!(feed.messages.len(), MESSAGES);
        feed.update(&[], MESSAGE_SECONDS);
        assert!(feed.messages.is_empty());

        let damage = |target| GameEvent::Damaged {
            target,
            amount: 1.0,
        };
        feed.update(&[damage(Target::Enemy(EntityId(1)))], 0.0);
        assert_eq!((feed.hit, feed.hurt), (1.0, 0.0));
        feed.update(&[damage(Target::Player)], 10.0);
        assert_eq!((feed.hit, feed.hurt), (0.0, 1.0));
        assert!(feed.messages.is_empty());
    }
}
