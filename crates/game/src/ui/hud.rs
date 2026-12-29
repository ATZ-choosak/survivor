//! What the player sees while playing.

use egui::{Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};
use glam::Vec3;
use sim::{
    Ailment, Boss, BossState, BuildingKind, DayNightState, DayPhase, GameEvent, GameState, Gear,
    Goal, Loot, NodeKind, RunState, ShipPart, ShipWork, Target, Weather, Zone,
    config::{self, Cost},
};

use super::{
    ACCENT, BAD, FAINT, GOOD, GameView, Lang, TEXT,
    icons::{self, Icon},
    skin::{self, Skin},
    story,
};
use crate::{
    aim::{Action, Interaction},
    hotbar::{Content, Slot},
    session::Ghost,
};

/// Seconds that a message stays.
const MESSAGE_SECONDS: f32 = 4.0;
const MESSAGES: usize = 6;
const ALERT_SECONDS: f32 = 5.0;
/// Half the width of the compass in radians.
const COMPASS_REACH: f32 = 1.4;
/// How far away an old place or a cave is noticed, in metres.
const PLACE_SIGHT: f32 = 130.0;
/// A zone is named within this distance of its middle.
const ZONE_RADIUS: f32 = 70.0;

const INK: Color32 = Color32::from_rgb(70, 46, 28);
const PARCHMENT: Color32 = Color32::from_rgb(210, 186, 142);
const BRASS: Color32 = Color32::from_rgb(158, 112, 58);
const DARK_BRASS: Color32 = Color32::from_rgb(84, 56, 30);
const ALARM: Color32 = Color32::from_rgb(255, 92, 78);
const WOOD: Color32 = Color32::from_rgb(74, 50, 32);
const DARK_WOOD: Color32 = Color32::from_rgb(38, 26, 18);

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
    matches!(event, GameEvent::ShipPartInstalled(_)) || story::alert(Lang::English, event).is_some()
}

/// Angle in radians from the middle of the view to a place, positive to the right.
fn bearing(yaw: f32, from: Vec3, to: Vec3) -> f32 {
    let offset = to - from;
    let heading = offset.x.atan2(-offset.z);
    let angle = heading - yaw;
    angle.sin().atan2(angle.cos())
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

struct Pen<'a> {
    painter: &'a egui::Painter,
    screen: Rect,
    lang: Lang,
}

impl Pen<'_> {
    /// Text with a dark edge, readable on snow and at night.
    fn text(&self, at: Pos2, align: Align2, text: &str, size: f32, color: Color32) -> Rect {
        let font = FontId::proportional(size);
        let shade = Color32::from_black_alpha((u32::from(color.a()) * 200 / 255) as u8);
        for offset in [vec2(1.2, 1.2), vec2(-1.0, 1.0)] {
            self.painter
                .text(at + offset, align, text, font.clone(), shade);
        }
        self.painter.text(at, align, text, font, color)
    }

    /// Text as if written on paper.
    fn ink(&self, at: Pos2, text: &str, size: f32, color: Color32) {
        let font = FontId::proportional(size);
        self.painter
            .text(at, Align2::CENTER_CENTER, text, font, color);
    }

    /// The width that a text would have.
    fn width(&self, text: &str, size: f32) -> f32 {
        let font = FontId::proportional(size);
        let layout = self.painter.layout_no_wrap(text.to_owned(), font, TEXT);
        layout.size().x
    }

    fn bar(&self, rect: Rect, share: f32, color: Color32) {
        let back = Color32::from_rgba_unmultiplied(40, 28, 20, 215);
        self.painter.rect_filled(rect, 4.0, back);
        let mut filled = rect.shrink(2.5);
        filled.set_width(filled.width() * share.clamp(0.0, 1.0));
        self.painter.rect_filled(filled, 3.0, color);
        // Light from above.
        let mut upper = filled;
        upper.set_height(filled.height() * 0.42);
        self.painter
            .rect_filled(upper, 3.0, Color32::from_white_alpha(34));
        let edge = Stroke::new(2.0, DARK_BRASS);
        self.painter
            .rect_stroke(rect, 4.0, edge, StrokeKind::Outside);
    }

    /// A dark board with a frame.
    fn board(&self, rect: Rect, edge: Color32) {
        skin::board(self.painter, rect, edge);
    }

    fn icon(&self, center: Pos2, size: f32, icon: Icon, fade: f32) {
        let rect = Rect::from_center_size(center, vec2(size, size));
        icons::draw(self.painter, rect, icon, fade);
    }
}

pub fn show(ui: &mut egui::Ui, lang: Lang, game: &GameView) {
    let pen = Pen {
        painter: ui.painter(),
        screen: ui.max_rect(),
        lang,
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
    dread(&pen, state, ui.input(|input| input.time) as f32);
    crosshair(&pen, game);
    vitals(&pen, state);
    ship_panel(&pen, game);
    dial(&pen, state);
    objective(&pen, game);
    top_center(&pen, game);
    match game.ghost {
        Some(ghost) => build_menu(&pen, game, ghost),
        None => {
            hotbar(&pen, state);
            prompt(&pen, game);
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
    let shade = Color32::from_black_alpha(140);
    pen.painter.circle_filled(center, 3.4, shade);
    pen.painter.circle_filled(center, 2.2, color);
    if game.feed.hit > 0.0 {
        let stroke = Stroke::new(
            2.0,
            Color32::from_white_alpha((game.feed.hit * 230.0) as u8),
        );
        for (x, y) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
            let way = vec2(x, y);
            pen.painter
                .line_segment([center + way * 7.0, center + way * 14.0], stroke);
        }
    }
}

fn vitals(pen: &Pen, state: &GameState) {
    let player = &state.player;
    let breath = player.breath_ticks as f32 / config::BREATH_TICKS as f32;
    let rows = [
        (
            Icon::Heart,
            pen.lang.pick("พลังชีวิต", "HP"),
            player.hp / config::PLAYER_MAX_HP,
            Color32::from_rgb(196, 44, 40),
        ),
        (
            Icon::Stamina,
            pen.lang.pick("ความอึด", "STAMINA"),
            player.stamina / config::PLAYER_MAX_STAMINA,
            Color32::from_rgb(86, 158, 62),
        ),
        (
            Icon::Breath,
            pen.lang.pick("อากาศ", "BREATH"),
            breath,
            Color32::from_rgb(70, 150, 205),
        ),
    ];
    // Breath only matters under water.
    let count = if breath < 1.0 { 3 } else { 2 };
    let left = pen.screen.left() + 48.0;
    let bottom = pen.screen.bottom() - 62.0;
    for (i, (icon, name, share, color)) in rows.into_iter().take(count).enumerate() {
        let y = bottom - (count - 1 - i) as f32 * 43.0;
        pen.icon(pos2(left + 16.0, y), 34.0, icon, 1.0);
        let bar = Rect::from_min_size(pos2(left + 42.0, y - 15.0), vec2(278.0, 30.0));
        pen.bar(bar, share, color);
        let at = bar.left_center() + vec2(12.0, 0.0);
        pen.text(at, Align2::LEFT_CENTER, name, 17.0, TEXT);
        let value = format!("{:.0}%", (share * 100.0).ceil());
        let at = bar.right_center() - vec2(10.0, 0.0);
        pen.text(at, Align2::RIGHT_CENTER, &value, 16.0, TEXT);
    }
    needs_row(pen, state, pos2(left, bottom - count as f32 * 43.0 - 12.0));
    // Warm at a fire, cold at night without one.
    let at = pos2(left + 356.0, bottom - 21.0);
    let (icon, note) = if state.is_by_fire() {
        (Some(Icon::Warmth), pen.lang.pick("อุ่น", "Warm"))
    } else if state.is_cold() {
        (Some(Icon::Cold), pen.lang.pick("หนาว", "Cold"))
    } else {
        (None, "")
    };
    if let Some(icon) = icon {
        let rect = Rect::from_center_size(at, vec2(58.0, 58.0));
        pen.board(rect, DARK_BRASS);
        pen.icon(at, 40.0, icon, 1.0);
        let below = rect.center_top() - vec2(0.0, 12.0);
        pen.text(below, Align2::CENTER_CENTER, note, 15.0, FAINT);
    }
}

/// Round gauges for what the body and the mind need, and what ails them.
fn needs_row(pen: &Pen, state: &GameState, corner: Pos2) {
    const RADIUS: f32 = 25.0;
    let vitals = &state.player.vitals;
    let gauges = [
        (Icon::Hunger, vitals.hunger, Color32::from_rgb(206, 132, 58)),
        (Icon::Thirst, vitals.thirst, Color32::from_rgb(78, 150, 206)),
        (Icon::Warmth, vitals.warmth, Color32::from_rgb(226, 104, 48)),
        (Icon::Mind, vitals.sanity, Color32::from_rgb(142, 122, 206)),
    ];
    let mut at = corner + vec2(RADIUS + 2.0, -RADIUS);
    for (icon, value, color) in gauges {
        let share = (value / config::VITAL_MAX).clamp(0.0, 1.0);
        let low = share < 0.25;
        let back = Color32::from_rgba_unmultiplied(20, 17, 15, 215);
        pen.painter.circle_filled(at, RADIUS + 3.0, back);
        pen.painter
            .circle_stroke(at, RADIUS, Stroke::new(5.0, Color32::from_gray(48)));
        // From the top, clockwise.
        let steps = (share * 40.0).ceil() as usize;
        let arc: Vec<_> = (0..=steps)
            .map(|i| {
                let turn = std::f32::consts::TAU * share * i as f32 / steps.max(1) as f32;
                at + vec2(turn.sin(), -turn.cos()) * RADIUS
            })
            .collect();
        let color = if low { BAD } else { color };
        pen.painter.add(Shape::line(arc, Stroke::new(5.0, color)));
        pen.icon(at, 28.0, icon, if low { 1.0 } else { 0.85 });
        at.x += 2.0 * RADIUS + 16.0;
    }
    for ailment in vitals.ailments.keys() {
        let icon = match ailment {
            Ailment::Bleeding => Icon::Bleeding,
            Ailment::Poisoned => Icon::Poison,
        };
        let rect = Rect::from_center_size(at, vec2(50.0, 50.0));
        pen.board(rect, BAD);
        pen.icon(at, 36.0, icon, 1.0);
        at.x += 2.0 * RADIUS + 16.0;
    }
    if !state.notes.is_empty() {
        let text = format!("[J] {}/{}", state.notes.len(), sim::NoteId::ALL.len());
        pen.icon(at, 32.0, Icon::Note, 0.9);
        let beside = at + vec2(22.0, 0.0);
        pen.text(beside, Align2::LEFT_CENTER, &text, 16.0, FAINT);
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
            let (title, text) = story::complete(pen.lang);
            (title, text, false)
        }
        event => match story::alert(pen.lang, event) {
            Some(alert) => alert,
            None => return,
        },
    };
    let fade = (age / 0.35)
        .min((ALERT_SECONDS - age) / 1.2)
        .clamp(0.0, 1.0);
    let color = if threat { ALARM } else { PARCHMENT };
    let at = pos2(
        pen.screen.center().x,
        pen.screen.top() + pen.screen.height() * 0.33,
    );
    let wide = pen.width(title, 46.0).max(pen.width(text, 21.0)) * 0.5 + 60.0;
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
    pen.text(
        at,
        Align2::CENTER_CENTER,
        title,
        46.0,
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

/// Parchment by day and a dark board by night: which parts the ship has, and its hull.
fn ship_panel(pen: &Pen, game: &GameView) {
    let lang = pen.lang;
    let state = game.session.state();
    let ship = &state.shipyard;
    let (installed, all) = ship.progress();
    let place = match zone_at(game) {
        _ if state.below().is_some() => state.below().map_or("", |zone| story::lair(lang, zone)),
        Some(Zone::Beach) => lang.pick("ฐานชายหาด", "BEACH HUB"),
        Some(zone) => lang.zone(zone),
        None => lang.pick("กลางเกาะ", "THE WILDS"),
    };
    let hull = ship.hp / config::SHIP_MAX_HP;
    let corner = pen.screen.left_top() + vec2(48.0, 46.0);
    // Paper cannot be read in the dark.
    let night = state.day_night.phase == DayPhase::Night || state.below().is_some();
    let fade = |part: ShipPart| {
        let carried = state.player.inventory.ship_parts.contains(&part);
        match (ship.installed.contains(&part), carried) {
            (true, _) => (1.0, ACCENT),
            // On its way to the ship.
            (false, true) => (0.85, GOOD),
            (false, false) => (0.30, Color32::from_gray(120)),
        }
    };
    if night {
        let rect = Rect::from_min_size(corner, vec2(430.0, 212.0));
        pen.board(rect, Color32::from_rgb(76, 70, 64));
        pen.icon(rect.min + vec2(74.0, 78.0), 118.0, Icon::Ship, 1.0);
        let heading = lang.pick("ซ่อมเรือ", "SHIP REPAIRS");
        let text = format!("{heading}: {installed} / {all}");
        let at = rect.min + vec2(160.0, 28.0);
        pen.text(at, Align2::LEFT_CENTER, &text, 22.0, TEXT);
        for (i, part) in ShipPart::ALL.into_iter().enumerate() {
            let at = rect.min + vec2(196.0 + 86.0 * i as f32, 84.0);
            let (fade, edge) = fade(part);
            let slot = Rect::from_center_size(at, vec2(70.0, 70.0));
            pen.board(slot, edge);
            pen.icon(at, 50.0, Icon::Part(part), fade);
            let below = at + vec2(0.0, 48.0);
            pen.text(below, Align2::CENTER_CENTER, lang.part(part), 15.0, edge);
        }
        let line = [rect.min + vec2(14.0, 158.0), rect.min + vec2(416.0, 158.0)];
        pen.painter
            .line_segment(line, Stroke::new(1.0, Color32::from_gray(90)));
        let zone = format!("{}: {place}", lang.pick("พื้นที่", "ZONE"));
        let at = rect.min + vec2(16.0, 184.0);
        pen.text(at, Align2::LEFT_CENTER, &zone, 18.0, TEXT);
        let color = if hull < 0.35 { BAD } else { FAINT };
        let text = format!("{} {:.0}%", lang.pick("ลำเรือ", "Hull"), hull * 100.0);
        let at = rect.min + vec2(414.0, 184.0);
        pen.text(at, Align2::RIGHT_CENTER, &text, 18.0, color);
        return;
    }

    let rect = Rect::from_min_size(corner + vec2(0.0, 58.0), vec2(344.0, 290.0));
    let bump = pos2(rect.center().x, rect.top() + 8.0);
    // Darker towards the edge, like old paper.
    let round = Rect::from_center_size(bump, vec2(132.0, 132.0));
    skin::paper(pen.painter, round, 66.0, PARCHMENT);
    skin::paper(pen.painter, rect, 8.0, PARCHMENT);
    let joint = Rect::from_center_size(rect.center_top() + vec2(0.0, 8.0), vec2(108.0, 16.0));
    skin::fill(pen.painter, joint, 0.0, Skin::Paper, skin::toned(PARCHMENT));
    for (x, y, size) in [
        (0.08, 0.93, 26.0),
        (0.94, 0.12, 20.0),
        (0.88, 0.88, 34.0),
        (0.1, 0.2, 14.0),
    ] {
        let at = rect.min + rect.size() * vec2(x, y);
        let stain = Color32::from_rgba_unmultiplied(150, 105, 55, 26);
        pen.painter
            .with_clip_rect(rect)
            .circle_filled(at, size, stain);
    }
    // Torn corners.
    for (corner, x, y) in [
        (rect.left_top(), 1.0, 1.0),
        (rect.right_bottom(), -1.0, -1.0),
        (rect.left_bottom(), 1.0, -1.0),
    ] {
        let edge = Stroke::new(2.0, Color32::from_rgb(176, 138, 86));
        let from = corner + vec2(20.0 * x, 4.0 * y);
        let to = corner + vec2(5.0 * x, 26.0 * y);
        pen.painter.line_segment([from, to], edge);
    }
    pen.icon(bump + vec2(0.0, 2.0), 88.0, Icon::Ship, 1.0);
    let center = rect.center().x;
    pen.ink(pos2(center, rect.top() + 74.0), place, 29.0, INK);
    let rule = [
        pos2(rect.left() + 34.0, rect.top() + 98.0),
        pos2(rect.right() - 34.0, rect.top() + 98.0),
    ];
    pen.painter
        .line_segment(rule, Stroke::new(1.5, INK.gamma_multiply(0.5)));
    for (i, part) in ShipPart::ALL.into_iter().enumerate() {
        let at = pos2(center + (i as f32 - 1.0) * 102.0, rect.top() + 146.0);
        let (fade, color) = fade(part);
        let ring = if fade > 0.5 {
            INK
        } else {
            INK.gamma_multiply(0.45)
        };
        if fade > 0.5 {
            pen.painter
                .circle_filled(at, 38.0, color.gamma_multiply(0.45));
        }
        pen.painter.circle_stroke(at, 38.0, Stroke::new(3.0, ring));
        pen.icon(at, 52.0, Icon::Part(part), fade.max(0.42));
        let name = format!("[ {} ]", lang.part(part));
        pen.ink(at + vec2(0.0, 54.0), &name, 15.0, INK);
    }
    let parts = match lang {
        Lang::Thai => format!("ติดตั้งแล้ว {installed} / {all} ชิ้น"),
        Lang::English => format!("{installed} / {all} Parts Installed"),
    };
    pen.ink(pos2(center, rect.top() + 232.0), &parts, 20.0, INK);
    let hull_text = format!("{} {:.0}%", lang.pick("สภาพลำเรือ", "Hull"), hull * 100.0);
    let color = if hull < 0.99 {
        Color32::from_rgb(150, 44, 26)
    } else {
        INK
    };
    pen.ink(pos2(center, rect.top() + 262.0), &hull_text, 17.0, color);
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
fn dial(pen: &Pen, state: &GameState) {
    const RADIUS: f32 = 92.0;
    let lang = pen.lang;
    let time = &state.day_night;
    let night = time.phase == DayPhase::Night;
    let center = pos2(pen.screen.right() - 170.0, pen.screen.top() + 160.0);
    let painter = pen.painter;
    if night {
        for i in 0..5 {
            let glow = Color32::from_rgba_unmultiplied(255, 40, 30, 16);
            painter.circle_filled(center, RADIUS + 30.0 - 5.0 * i as f32, glow);
        }
    }
    // The ring to hang it from, and points around the rim.
    let loop_at = center - vec2(0.0, RADIUS + 26.0);
    painter.circle_stroke(loop_at, 11.0, Stroke::new(5.0, DARK_BRASS));
    painter.circle_stroke(loop_at, 11.0, Stroke::new(2.5, BRASS));
    for i in 0..8 {
        let way = egui::Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4);
        let across = way.rot90() * 8.0;
        let long = if i % 2 == 0 { 24.0 } else { 17.0 };
        let points = vec![
            center + way * (RADIUS + 6.0) - across,
            center + way * (RADIUS + 6.0) + across,
            center + way * (RADIUS + long),
        ];
        let edge = Stroke::new(1.5, DARK_BRASS);
        painter.add(Shape::convex_polygon(points, BRASS, edge));
    }
    painter.circle_filled(center, RADIUS + 13.0, DARK_BRASS);
    painter.circle_filled(center, RADIUS + 10.0, BRASS);
    painter.circle_filled(center, RADIUS + 2.0, DARK_BRASS);
    // Half discs, in bands from the horizon to the zenith.
    let half = |up: f32, bands: [Color32; 3]| {
        for (i, color) in bands.into_iter().enumerate() {
            let radius = RADIUS;
            let from = RADIUS * 0.33 * i as f32;
            let points = (0..=24)
                .map(|j| {
                    let angle = std::f32::consts::PI * j as f32 / 24.0;
                    let y = (radius * angle.sin()).max(from);
                    let x = (radius * angle.cos()).clamp(
                        -(radius * radius - from * from).sqrt(),
                        (radius * radius - from * from).sqrt(),
                    );
                    center + vec2(x, -up * y)
                })
                .collect();
            painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
        }
    };
    half(
        1.0,
        [
            Color32::from_rgb(238, 200, 140),
            Color32::from_rgb(150, 200, 232),
            Color32::from_rgb(92, 158, 214),
        ],
    );
    let lower = if night {
        Color32::from_rgb(150, 36, 40)
    } else {
        Color32::from_rgb(178, 104, 62)
    };
    half(
        -1.0,
        [
            lower,
            Color32::from_rgb(62, 50, 98),
            Color32::from_rgb(34, 32, 70),
        ],
    );
    let sun = center - vec2(0.0, 52.0);
    for i in 0..12 {
        let way = egui::Vec2::angled(i as f32 * std::f32::consts::TAU / 12.0);
        let ray = Stroke::new(2.5, Color32::from_rgb(255, 196, 40));
        painter.line_segment([sun + way * 17.0, sun + way * 24.0], ray);
    }
    painter.circle_filled(sun, 14.0, Color32::from_rgb(255, 204, 50));
    for (x, y, r) in [
        (-46.0, -26.0, 10.0),
        (-34.0, -30.0, 13.0),
        (-22.0, -25.0, 9.0),
        (40.0, -24.0, 9.0),
        (50.0, -26.0, 7.0),
    ] {
        painter.circle_filled(center + vec2(x, y), r, Color32::from_rgb(236, 242, 248));
    }
    let moon = center + vec2(0.0, 50.0);
    painter.circle_filled(moon, 17.0, Color32::from_rgb(250, 238, 200));
    painter.circle_filled(moon + vec2(8.0, -5.0), 15.0, Color32::from_rgb(38, 35, 76));
    for (x, y) in [(-44.0, 34.0), (-30.0, 62.0), (42.0, 40.0), (34.0, 66.0)] {
        painter.circle_filled(center + vec2(x, y), 1.8, Color32::WHITE);
    }
    for i in 0..24 {
        let way = egui::Vec2::angled(i as f32 * std::f32::consts::TAU / 24.0);
        let long = if i % 6 == 0 { 13.0 } else { 7.0 };
        let tick = Stroke::new(2.0, Color32::from_black_alpha(120));
        painter.line_segment(
            [center + way * (RADIUS - long), center + way * RADIUS],
            tick,
        );
    }
    let angle = needle(time) - std::f32::consts::FRAC_PI_2;
    let way = egui::Vec2::angled(angle);
    let hand = |length: f32, color| {
        let across = way.rot90() * 6.5;
        let points = vec![center - across, center + way * length, center + across];
        let edge = Stroke::new(1.5, Color32::from_black_alpha(170));
        painter.add(Shape::convex_polygon(points, color, edge));
    };
    let point = if night {
        ALARM
    } else {
        Color32::from_rgb(66, 40, 24)
    };
    hand(RADIUS * 0.80, point);
    hand(-RADIUS * 0.45, Color32::from_rgb(196, 160, 110));
    painter.circle_filled(center, 8.0, DARK_BRASS);
    painter.circle_filled(center, 5.0, BRASS);

    let below = center + vec2(0.0, RADIUS + 42.0);
    let (hours, minutes) = clock(time);
    let day = time.day;
    if night {
        let text = match lang {
            Lang::Thai => format!("คืนที่ {day} · อสูรบุก"),
            Lang::English => format!("WAVE ACTIVE - NIGHT {day}"),
        };
        pen.text(below, Align2::CENTER_CENTER, &text, 22.0, ALARM);
        pen.icon(center + vec2(96.0, 92.0), 40.0, Icon::Warning, 1.0);
    } else {
        let text = match lang {
            Lang::Thai => format!("วันที่ {day} - {hours:02}:{minutes:02} น."),
            Lang::English => {
                let half = if hours < 12 { "AM" } else { "PM" };
                format!("DAY {day} - {}:{minutes:02} {half}", (hours + 11) % 12 + 1)
            }
        };
        pen.text(below, Align2::CENTER_CENTER, &text, 24.0, TEXT);
    }
    let left = time.phase.duration_ticks() - time.elapsed_ticks;
    let seconds = left.div_ceil(config::TICK_HZ);
    let (m, s) = (seconds / 60, seconds % 60);
    let text = match (time.phase, lang) {
        (DayPhase::Day, Lang::Thai) => format!("อีก {m} นาที {s:02} วิ จะค่ำ"),
        (DayPhase::Day, Lang::English) => format!("Dusk in {m}m {s:02}s"),
        (DayPhase::Night, Lang::Thai) => format!("อีก {m} นาที {s:02} วิ จะเช้า"),
        (DayPhase::Night, Lang::English) => format!("Dawn in {m}m {s:02}s"),
    };
    let at = below + vec2(0.0, 28.0);
    pen.text(at, Align2::CENTER_CENTER, &text, 19.0, FAINT);
}

/// What to do next with what it takes, and the weather for those who can tell.
fn objective(pen: &Pen, game: &GameView) {
    let lang = pen.lang;
    let state = game.session.state();
    let inventory = &state.player.inventory;
    let right = pen.screen.right() - 40.0;
    let left = right - 262.0;
    let mut y = pen.screen.top() + 374.0;
    let mut lines: Vec<(String, Color32)> = Vec::new();
    let goal = state.goal();
    if state.day_night.phase == DayPhase::Night && goal != Goal::HoldOut {
        lines.push((lang.pick("ป้องกันแนวรั้วไว้", "Hold the perimeter").into(), TEXT));
        let fire = lang.pick("อย่าให้กองไฟดับ", "Keep the fire burning");
        lines.push((fire.into(), TEXT));
    }
    lines.push((lang.goal(goal), ACCENT));
    match state.weather {
        Weather::AcidRain { ticks_left } => {
            let time = minutes_and_seconds(ticks_left);
            let text = match lang {
                Lang::Thai => format!("ฝนกรด! อีก {time}"),
                Lang::English => format!("Acid rain! {time} left"),
            };
            let color = if state.is_sheltered() { GOOD } else { BAD };
            lines.push((text, color));
        }
        Weather::Clear { ticks_left } if inventory.gear.contains(&Gear::Chart) => {
            let time = minutes_and_seconds(ticks_left);
            let text = match lang {
                Lang::Thai => format!("ฝนกรดจะมาในอีก {time}"),
                Lang::English => format!("Acid rain in {time}"),
            };
            lines.push((text, FAINT));
        }
        Weather::Clear { .. } => {}
    }
    if state.below().is_none() {
        if state.frost() > 0.0 {
            let text = lang.pick(
                "หนาวจัด อยู่ใกล้ไฟหรือลงจากเขา",
                "Freezing. Find a fire or go down",
            );
            lines.push((text.into(), BAD));
        } else if state.is_showering() && !state.is_sheltered() {
            let text = lang.pick("ฝนตก ตัวเปียกและหนาว", "Rain. You are wet and cold");
            lines.push((text.into(), FAINT));
        }
    }
    let costs = goal.cost();
    let height = 20.0 + 27.0 * lines.len() as f32 + 27.0 * costs.len() as f32;
    let back = Rect::from_min_max(
        pos2(left - 14.0, y - 20.0),
        pos2(right + 10.0, y - 20.0 + height),
    );
    pen.painter
        .rect_filled(back, 6.0, Color32::from_black_alpha(150));
    for (text, color) in lines {
        pen.painter.circle_filled(pos2(left, y), 4.0, color);
        // Long ones shrink instead of leaving the board.
        let size = (17.0 * 236.0 / pen.width(&text, 17.0).max(1.0)).min(17.0);
        pen.text(
            pos2(left + 14.0, y),
            Align2::LEFT_CENTER,
            &text,
            size,
            color,
        );
        y += 27.0;
    }
    for (kind, amount) in costs {
        let owned = inventory.count(*kind);
        let color = if owned >= *amount { GOOD } else { FAINT };
        pen.icon(pos2(left + 26.0, y), 24.0, Icon::Resource(*kind), 1.0);
        let text = format!("{} {}/{amount}", lang.resource(*kind), owned.min(*amount));
        pen.text(
            pos2(left + 46.0, y),
            Align2::LEFT_CENTER,
            &text,
            16.0,
            color,
        );
        y += 27.0;
    }
}

/// The boss, the night or the countdown, whatever matters most, with the compass below.
fn top_center(pen: &Pen, game: &GameView) {
    let state = game.session.state();
    let lang = pen.lang;
    let top = pen.screen.center_top() + vec2(0.0, 48.0);
    if let RunState::Departing { ticks_left } = state.run {
        let away = state.player.position.distance(state.shipyard.position) > config::BOARDING_RANGE;
        let text = if ticks_left == 0 && away {
            let ready = "The ship is ready. Get back to it!";
            lang.pick("เรือพร้อมแล้ว กลับไปที่เรือ!", ready).to_string()
        } else {
            let left = minutes_and_seconds(ticks_left);
            match lang {
                Lang::Thai => format!("ป้องกันเรือ! ออกเรือใน {left}"),
                Lang::English => format!("DEFEND THE SHIP! LEAVING IN {left}"),
            }
        };
        let share = state.shipyard.hp / config::SHIP_MAX_HP;
        banner(pen, top, &text, share, ACCENT, None);
    } else if let Some(boss) = engaged(state) {
        let shielded = boss.is_shielded(state.tide_level());
        let color = if shielded {
            Color32::from_rgb(70, 140, 170)
        } else {
            Color32::from_rgb(214, 52, 40)
        };
        let shield = "The sea protects it. Wait for low tide";
        let note = match boss.state {
            BossState::Stagger { .. } => Some(lang.pick("มึนอยู่ โจมตีเลย!", "Staggered. Strike now!")),
            _ if shielded => Some(lang.pick("น้ำทะเลปกป้องมันอยู่ รอน้ำลง", shield)),
            _ if boss.is_raging() => Some(lang.pick("คลุ้มคลั่ง", "Raging")),
            _ => None,
        };
        let share = boss.hp / boss.kind.spec().max_hp;
        banner(pen, top, lang.boss(boss.kind), share, color, note);
    } else if state.day_night.phase == DayPhase::Night {
        let text = lang.pick("คืนอสูรบุก: ป้องกันค่าย", "NIGHT INVASION: DEFEND THE CAMP");
        let share = 1.0 - state.day_night.progress();
        let red = Color32::from_rgb(222, 48, 42);
        banner(pen, top, text, share, red, None);
    } else {
        compass(pen, game, top - vec2(0.0, 6.0));
        return;
    }
    compass(pen, game, top + vec2(0.0, 106.0));
}

fn banner(pen: &Pen, at: Pos2, text: &str, share: f32, color: Color32, note: Option<&str>) {
    let rect = Rect::from_center_size(at + vec2(0.0, 26.0), vec2(520.0, 88.0));
    for i in 0..4 {
        let glow = color.gamma_multiply(0.05);
        pen.painter
            .rect_filled(rect.expand(4.0 + 4.0 * i as f32), 14.0, glow);
    }
    pen.board(rect, color.gamma_multiply(0.75));
    let bright = color.lerp_to_gamma(Color32::WHITE, 0.35);
    let title = rect.center_top() + vec2(0.0, 30.0);
    pen.text(title, Align2::CENTER_CENTER, text, 25.0, bright);
    let bar = Rect::from_center_size(rect.center_bottom() - vec2(0.0, 23.0), vec2(480.0, 18.0));
    pen.bar(bar, share, color);
    if let Some(note) = note {
        let below = rect.center_bottom() + vec2(0.0, 16.0);
        pen.text(below, Align2::CENTER_CENTER, note, 18.0, TEXT);
    }
}

fn compass(pen: &Pen, game: &GameView, center: Pos2) {
    let state = game.session.state();
    if state.below().is_some() {
        // The needle only spins down there.
        return;
    }
    let half = 280.0;
    let strip = Rect::from_center_size(center, vec2(2.0 * half, 26.0));
    let back = Color32::from_black_alpha(95);
    pen.painter.rect_filled(strip, 4.0, back);
    let place = |angle: f32| {
        // Things to the side stay at the edge, so that every marker shows where to turn.
        let share = (angle / COMPASS_REACH).clamp(-1.0, 1.0);
        center.x + share * (half - 30.0)
    };
    let camera = game.camera;
    for (name, x, z) in [
        (pen.lang.pick("น", "N"), 0.0, -1.0),
        (pen.lang.pick("ตอ", "E"), 1.0, 0.0),
        (pen.lang.pick("ต", "S"), 0.0, 1.0),
        (pen.lang.pick("ตต", "W"), -1.0, 0.0),
    ] {
        let angle = bearing(camera.yaw, Vec3::ZERO, Vec3::new(x, 0.0, z));
        if angle.abs() < COMPASS_REACH {
            let at = pos2(place(angle), center.y);
            pen.text(at, Align2::CENTER_CENTER, name, 15.0, FAINT);
        }
    }
    let fighting = engaged(state).is_some();
    // Only a real compass tells how far it is.
    let precise = state.player.inventory.gear.contains(&Gear::Compass);
    for zone in Zone::ALL {
        let site = game.sites.zone(zone);
        let defeated = zone.boss().is_some_and(|kind| {
            let boss = state.bosses.iter().find(|boss| boss.kind == kind);
            boss.is_some_and(|boss| boss.state == BossState::Defeated)
        });
        let color = match zone {
            _ if defeated => FAINT,
            Zone::Beach => GOOD,
            Zone::Forest | Zone::TidalCave | Zone::Ruins | Zone::Caverns => ACCENT,
        };
        let x = place(bearing(camera.yaw, camera.position, site));
        pen.painter.line_segment(
            [pos2(x, strip.top()), pos2(x, strip.bottom())],
            (3.0, color),
        );
        // In a fight only the way to the ship matters.
        if fighting && zone != Zone::Beach {
            continue;
        }
        // Each has a line of its own, because markers often meet at an edge.
        let line = match zone {
            Zone::Beach => 0.0,
            Zone::Forest => 1.0,
            Zone::TidalCave => 2.0,
            Zone::Ruins | Zone::Caverns => 3.0,
        };
        let distance = (site - camera.position).with_y(0.0).length();
        let mut text = pen.lang.zone(zone).to_string();
        if precise {
            text += &format!(" {distance:.0} {}", pen.lang.pick("ม.", "m"));
        }
        let at = pos2(x, strip.bottom() + 2.0 + line * 17.0);
        pen.text(at, Align2::CENTER_TOP, &text, 14.0, color);
    }
    // Old places and caves show up once they are close.
    let caves = (state.caverns.iter()).map(|at| (*at, pen.lang.zone(Zone::Caverns)));
    let old = (state.landmarks.iter())
        .filter(|landmark| !landmark.searched)
        .map(|landmark| (landmark.position, pen.lang.landmark(landmark.kind)));
    let away = |at: Vec3| (at - camera.position).with_y(0.0).length();
    let nearest = (caves.chain(old))
        .filter(|(at, _)| (12.0..PLACE_SIGHT).contains(&away(*at)))
        .min_by(|a, b| away(a.0).total_cmp(&away(b.0)));
    if let Some((at, name)) = nearest.filter(|_| !fighting) {
        let x = place(bearing(camera.yaw, camera.position, at));
        pen.painter
            .circle_filled(pos2(x, center.y), 4.0, TEXT.gamma_multiply(0.8));
        let above = pos2(x, strip.top() - 3.0);
        pen.text(above, Align2::CENTER_BOTTOM, name, 14.0, TEXT);
    }
    // The chart knows where to look for what is missing.
    if state.player.inventory.gear.contains(&Gear::Chart)
        && let Some((icon, at)) = nearest_find(state)
    {
        let x = place(bearing(camera.yaw, camera.position, at));
        pen.icon(pos2(x, center.y), 26.0, icon, 1.0);
    }
}

/// The nearest thing that has something of what the next goal still needs.
fn nearest_find(state: &GameState) -> Option<(Icon, Vec3)> {
    let shortage = state.shortage(state.goal());
    let at = state.player.position;
    let lying = state.pickups.iter().filter_map(|pickup| match pickup.loot {
        Loot::Resource { kind, .. } => Some((kind, pickup.position)),
        Loot::ShipPart(_) => None,
    });
    let growing = (state.nodes.iter())
        .filter(|node| node.stands())
        .flat_map(|node| (node.kind.yields().iter()).map(|(kind, _)| (*kind, node.position)));
    lying
        .chain(growing)
        .filter(|(kind, _)| shortage.contains_key(kind))
        .min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at)))
        .map(|(kind, place)| (Icon::Resource(kind), place))
}

const SLOT: f32 = 74.0;
const GAP: f32 = 7.0;
const ROW: usize = Slot::ALL.len();

/// A wooden frame with the slots. Returns the middle of each and the frame.
fn frame(pen: &Pen) -> ([Pos2; ROW], Rect) {
    let width = ROW as f32 * (SLOT + GAP) - GAP;
    let middle = pos2(pen.screen.center().x, pen.screen.bottom() - 112.0);
    let rect = Rect::from_center_size(middle, vec2(width + 34.0, SLOT + 34.0));
    let painter = pen.painter;
    painter.rect_filled(rect.expand(4.0), 7.0, Color32::from_black_alpha(130));
    skin::fill(painter, rect, 5.0, Skin::Wood, skin::toned(WOOD));
    skin::bevel(painter, rect, 1.0);
    skin::fill(
        painter,
        rect.shrink(8.0),
        3.0,
        Skin::Wood,
        skin::toned(DARK_WOOD),
    );
    // Lashings at its corners.
    let rope = Color32::from_rgb(150, 116, 74);
    for corner in [
        rect.left_top(),
        rect.right_top(),
        rect.left_bottom(),
        rect.right_bottom(),
    ] {
        painter.circle_filled(corner, 11.0, DARK_WOOD);
        for way in [vec2(1.0, 1.0), vec2(1.0, -1.0)] {
            let stroke = Stroke::new(4.0, rope);
            painter.line_segment([corner - way * 8.0, corner + way * 8.0], stroke);
        }
    }
    let first = rect.left() + 17.0 + SLOT / 2.0;
    let centers = std::array::from_fn(|i| pos2(first + (SLOT + GAP) * i as f32, middle.y));
    (centers, rect)
}

fn slot(pen: &Pen, center: Pos2, number: usize, lit: bool, icon: Icon, fade: f32) -> Rect {
    let rect = Rect::from_center_size(center, vec2(SLOT, SLOT));
    let painter = pen.painter;
    if lit {
        for i in 0..4 {
            let glow = Color32::from_rgba_unmultiplied(255, 190, 60, 30);
            painter.rect_filled(rect.expand(2.0 + 2.0 * i as f32), 8.0, glow);
        }
    }
    let back = if lit {
        Color32::from_rgb(92, 68, 40)
    } else {
        Color32::from_rgb(54, 42, 32)
    };
    skin::fill(painter, rect, 5.0, Skin::Leather, skin::toned(back));
    let edge = if lit {
        Stroke::new(3.0, Color32::from_rgb(255, 208, 96))
    } else {
        Stroke::new(2.0, Color32::from_rgb(112, 90, 66))
    };
    painter.rect_stroke(rect, 6.0, edge, StrokeKind::Inside);
    pen.icon(center + vec2(2.0, 4.0), SLOT * 0.70, icon, fade);
    let at = rect.left_top() + vec2(9.0, 14.0);
    let number = (number + 1).to_string();
    pen.text(at, Align2::LEFT_CENTER, &number, 18.0, TEXT);
    rect
}

/// Below the slots: what the keys do.
fn keys(pen: &Pen, frame: Rect, text: &str) {
    let at = frame.center_bottom() + vec2(0.0, 24.0);
    let back = Rect::from_center_size(at, vec2(pen.width(text, 17.0) + 44.0, 32.0));
    let fill = Color32::from_rgba_unmultiplied(28, 21, 16, 215);
    pen.painter.rect_filled(back, 5.0, fill);
    pen.text(at, Align2::CENTER_CENTER, text, 17.0, TEXT);
}

fn hotbar(pen: &Pen, state: &GameState) {
    let inventory = &state.player.inventory;
    let (centers, rect) = frame(pen);
    for (i, (slot_kind, center)) in Slot::ALL.into_iter().zip(centers).enumerate() {
        let lit = slot_kind.is_in_use(state);
        match slot_kind.content(state) {
            Content::Tool(tool) => {
                let condition = inventory.condition(tool);
                let fade = if condition.is_some() { 1.0 } else { 0.22 };
                let rect = slot(pen, center, i, lit, Icon::Tool(tool), fade);
                if let Some(condition) = condition {
                    // How much of it is left before it is blunt or burnt out.
                    let line = Rect::from_min_size(
                        rect.left_bottom() + vec2(8.0, -11.0),
                        vec2((SLOT - 16.0) * condition, 4.0),
                    );
                    let color = match condition {
                        c if c > 0.5 => GOOD,
                        c if c > 0.2 => ACCENT,
                        _ => BAD,
                    };
                    pen.painter.rect_filled(line, 2.0, color);
                }
            }
            Content::Supply(kind) => {
                let amount = inventory.supply(kind);
                let fade = if amount > 0 { 1.0 } else { 0.22 };
                let rect = slot(pen, center, i, lit, Icon::Supply(kind), fade);
                if amount > 0 {
                    let at = rect.right_bottom() - vec2(9.0, 14.0);
                    let text = format!("×{amount}");
                    pen.text(at, Align2::RIGHT_CENTER, &text, 17.0, TEXT);
                }
            }
        }
    }
    let text = pen.lang.pick(
        "[B] สร้าง  •  [I] คราฟต์  •  [E] ใช้  •  [1-8] หยิบของ  •  [J] บันทึก",
        "[B] Build  •  [I] Inventory  •  [E] Interact  •  [1-8] Hotbar  •  [J] Journal",
    );
    keys(pen, rect, text);
    // Bolts for the crossbow.
    if state.player.weapon() == Some(sim::ToolKind::Crossbow) {
        let bolts = [sim::SupplyKind::VenomBolt, sim::SupplyKind::Bolt];
        for (i, kind) in bolts.into_iter().enumerate() {
            let at = rect.right_center() + vec2(42.0, -24.0 + 48.0 * i as f32);
            pen.icon(at, 34.0, Icon::Supply(kind), 1.0);
            let text = format!("×{}", inventory.supply(kind));
            let at = at + vec2(22.0, 0.0);
            pen.text(at, Align2::LEFT_CENTER, &text, 18.0, TEXT);
        }
    }
}

/// The same frame with the row of buildings that contains the chosen one.
fn build_menu(pen: &Pen, game: &GameView, ghost: &Ghost) {
    let lang = pen.lang;
    let state = game.session.state();
    let all = BuildingKind::ALL;
    let index = all.iter().position(|kind| *kind == ghost.kind).unwrap_or(0);
    let row = index / ROW;
    let (centers, rect) = frame(pen);
    for (i, center) in centers.into_iter().enumerate() {
        let Some(kind) = all.get(row * ROW + i).copied() else {
            break;
        };
        let spec = kind.spec();
        let unlocked = spec
            .part
            .is_none_or(|part| state.shipyard.installed.contains(&part));
        let fade = if unlocked { 1.0 } else { 0.25 };
        slot(
            pen,
            center,
            i,
            kind == ghost.kind,
            Icon::Building(kind),
            fade,
        );
    }
    let pages = all.len().div_ceil(ROW);
    for i in 0..pages {
        let x = rect.center().x + (i as f32 - (pages - 1) as f32 / 2.0) * 16.0;
        let color = if i == row {
            ACCENT
        } else {
            Color32::from_gray(110)
        };
        pen.painter
            .circle_filled(pos2(x, rect.top() - 10.0), 4.0, color);
    }
    let text = lang.pick(
        "[คลิก] วาง  •  [ล้อเมาส์ / Q F] เลือก  •  [R] หมุน  •  [B] ออก",
        "[Click] Place  •  [Wheel / Q F] Choose  •  [R] Turn  •  [B] Leave",
    );
    keys(pen, rect, text);
    let at = pos2(rect.center().x, rect.top() - 62.0);
    let cost = ghost.kind.spec().cost;
    plaque(
        pen,
        at,
        lang.building(ghost.kind),
        cost,
        state,
        ghost.allowed.err().map(|reason| lang.rejection(reason)),
    );
}

/// A name with what it costs, and why it is not possible.
fn plaque(pen: &Pen, at: Pos2, name: &str, cost: Cost, state: &GameState, refused: Option<&str>) {
    let parts: Vec<_> = (cost.iter())
        .map(|(kind, amount)| {
            let owned = state.player.inventory.count(*kind);
            let text = format!("{} {owned}/{amount}", pen.lang.resource(*kind));
            let width = pen.width(&text, 17.0);
            (Icon::Resource(*kind), text, width, owned >= *amount)
        })
        .collect();
    let line: f32 = parts.iter().map(|part| part.2 + 46.0).sum();
    let width = line.max(pen.width(name, 22.0)).max(200.0) + 40.0;
    let rect = Rect::from_center_size(at, vec2(width, if cost.is_empty() { 44.0 } else { 74.0 }));
    pen.board(rect, DARK_BRASS);
    let title = rect.center_top() + vec2(0.0, 22.0);
    pen.text(title, Align2::CENTER_CENTER, name, 22.0, ACCENT);
    let mut x = rect.center().x - line / 2.0;
    for (icon, text, width, enough) in parts {
        let y = rect.top() + 52.0;
        pen.icon(pos2(x + 15.0, y), 26.0, icon, 1.0);
        let color = if enough { TEXT } else { BAD };
        pen.text(pos2(x + 32.0, y), Align2::LEFT_CENTER, &text, 17.0, color);
        x += width + 46.0;
    }
    if let Some(refused) = refused {
        let above = rect.center_top() - vec2(0.0, 22.0);
        let back = Rect::from_center_size(above, vec2(pen.width(refused, 19.0) + 30.0, 32.0));
        let shade = Color32::from_rgba_unmultiplied(20, 8, 6, 225);
        pen.painter.rect_filled(back, 5.0, shade);
        pen.text(above, Align2::CENTER_CENTER, refused, 19.0, BAD);
    }
}

fn prompt(pen: &Pen, game: &GameView) {
    let state = game.session.state();
    let lang = pen.lang;
    let mut hammer: Cost = &[];
    let mut what = game.action.map(|action| match action {
        Action::Interact(Interaction::PickUp(loot)) => {
            let name = lang.loot(loot);
            (
                format!("[E] {} {name}", lang.pick("เก็บ", "PICK UP")),
                &[] as Cost,
            )
        }
        Action::Interact(Interaction::Use(handle)) => {
            let cost: Cost = match handle {
                sim::Handle::Hoist => config::HOIST_COST,
                _ => &[],
            };
            (format!("[E] {}", lang.handle(handle, state)), cost)
        }
        Action::Interact(Interaction::Ship(work)) => {
            let cost: Cost = match work {
                ShipWork::Repair => config::SHIP_REPAIR_COST,
                ShipWork::BuildSlipway => config::SLIPWAY_COST,
                ShipWork::InstallParts | ShipWork::Depart => &[],
            };
            (format!("[E] {}", lang.ship_work(work)), cost)
        }
        Action::Interact(Interaction::PartsMissing) => {
            let text =
                "Parts are missing. They were dragged off to the forest, the cave and the ruins";
            let text = lang.pick("เรือยังขาดชิ้นส่วน มันถูกลากไปซ่อนในป่า ถ้ำ และวิหาร", text);
            (text.to_string(), &[] as Cost)
        }
        Action::Repair(_, kind) => {
            let name = lang.building(kind);
            let text = format!("[E] {} {name}", lang.pick("ซ่อม", "REPAIR"));
            (text, kind.spec().repair)
        }
        Action::Tend(_, kind, operation, cost) => {
            (format!("[E] {}", lang.operation(kind, operation)), cost)
        }
        Action::Open(station) => {
            let name = lang.station(station);
            (
                format!("[E] {} {name}", lang.pick("ใช้", "USE")),
                &[] as Cost,
            )
        }
    });
    if what.is_none() {
        // Something to strike with the right tool.
        let camera = game.camera;
        let facing = glam::Vec2::new(camera.yaw.sin(), -camera.yaw.cos());
        what = state.node_ahead(facing).map(|index| {
            let node = &state.nodes[index];
            let name = lang.node(node.kind);
            let tool = match node.kind {
                NodeKind::Palm | NodeKind::Tree => lang.pick("ขวาน", "axe"),
                NodeKind::Rock | NodeKind::IronVein | NodeKind::CoalSeam => {
                    lang.pick("อีเต้อ", "pickaxe")
                }
                NodeKind::Wreck => lang.pick("ขวานหรืออีเต้อ", "axe or pickaxe"),
            };
            let left = node.hp / node.kind.max_hp() * 100.0;
            let text = match lang {
                Lang::Thai => format!("[คลิก] ใช้{tool}กับ{name}  {left:.0}%"),
                Lang::English => format!("[Click] {name}, use an {tool}  {left:.0}%"),
            };
            (text, &[] as Cost)
        });
    }
    let at = pen.screen.center() + vec2(0.0, 74.0);
    if let Some((text, cost)) = &what {
        hammer = cost;
        let need = needs(lang, cost);
        let wide = pen.width(text, 23.0).max(pen.width(&need, 17.0)) + 34.0;
        let tall = if cost.is_empty() { 42.0 } else { 66.0 };
        let rect = Rect::from_min_size(at - vec2(wide / 2.0, 20.0), vec2(wide, tall));
        let fill = Color32::from_rgba_unmultiplied(20, 18, 16, 165);
        pen.painter.rect_filled(rect, 6.0, fill);
        pen.text(at, Align2::CENTER_CENTER, text, 23.0, TEXT);
        if !cost.is_empty() {
            let enough =
                (cost.iter()).all(|(kind, amount)| state.player.inventory.count(*kind) >= *amount);
            let color = if enough { FAINT } else { BAD };
            let below = at + vec2(0.0, 27.0);
            pen.text(below, Align2::CENTER_CENTER, &need, 17.0, color);
        }
    }
    if let Some(building) = game.aimed_building {
        let max_hp = building.kind.spec().max_hp;
        let name = lang.building(building.kind);
        let mut text = format!("{name} {:.0}/{max_hp:.0}", building.hp);
        if building.hp < max_hp && !matches!(game.action, Some(Action::Repair(..))) {
            text += lang.pick("  [H] ซ่อม", "  [H] Repair");
        }
        let below = if hammer.is_empty() { 40.0 } else { 66.0 };
        let at = at + vec2(0.0, if what.is_some() { below } else { -24.0 });
        pen.text(at, Align2::CENTER_CENTER, &text, 17.0, FAINT);
    }
}

fn needs(lang: Lang, cost: Cost) -> String {
    let mut text = lang.pick("(ใช้ ", "(Requires: ").to_string();
    for (i, (kind, amount)) in cost.iter().enumerate() {
        if i > 0 {
            text += ", ";
        }
        text += &match lang {
            Lang::Thai => format!("{} {amount}", lang.resource(*kind)),
            Lang::English => format!("{amount} {}", lang.resource(*kind)),
        };
    }
    text + ")"
}

fn messages(pen: &Pen, feed: &Feed) {
    let left = pen.screen.left() + 48.0;
    let mut y = pen.screen.center().y + 30.0;
    for (event, age) in &feed.messages {
        let Some(text) = pen.lang.event(event) else {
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
        pen.text(pos2(left, y), Align2::LEFT_CENTER, &text, 19.0, color);
        y += 28.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::{EntityId, Rejection};
    use std::f32::consts::FRAC_PI_2;

    #[test]
    fn bearings_are_relative_to_the_view() {
        let from = Vec3::new(5.0, 3.0, 9.0);
        // Yaw 0 looks along -Z, and +X is to the right of it.
        assert!(bearing(0.0, from, from + Vec3::NEG_Z).abs() < 1e-6);
        assert!((bearing(0.0, from, from + Vec3::X) - FRAC_PI_2).abs() < 1e-3);
        assert!((bearing(FRAC_PI_2, from, from + Vec3::NEG_Z) + FRAC_PI_2).abs() < 1e-3);
        // Many turns later it is still the short way round.
        let turned = 0.1 + 20.0 * std::f32::consts::TAU;
        assert!((bearing(turned, from, from + Vec3::NEG_Z) + 0.1).abs() < 1e-3);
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
