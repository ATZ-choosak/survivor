//! What the player sees while playing.

use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, StrokeKind, Vec2, pos2, vec2};
use glam::Vec3;
use sim::{
    Boss, BossState, BuildingKind, DayNightState, DayPhase, GameEvent, GameState, ResourceKind,
    RunState, Target, Zone, config,
};

use super::{ACCENT, BAD, FAINT, GOOD, GameView, Lang, TEXT};
use crate::aim::{self, Interaction};

/// Seconds that a message stays.
const MESSAGE_SECONDS: f32 = 4.0;
const MESSAGES: usize = 6;
/// Half the width of the compass in radians.
const COMPASS_REACH: f32 = 1.4;

/// Recent events, as far as the HUD shows them. Lives as long as one game.
#[derive(Debug, Default)]
pub struct Feed {
    /// Oldest first, with their age in seconds.
    messages: Vec<(GameEvent, f32)>,
    /// 1 right after the player was hurt, then fading to 0.
    hurt: f32,
    /// The same for hitting something.
    hit: f32,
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
        for event in events {
            if let GameEvent::Damaged { target, .. } = event {
                match target {
                    Target::Player => self.hurt = 1.0,
                    Target::Enemy(_) | Target::Boss(_) => self.hit = 1.0,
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
            BossState::Patrol { .. } | BossState::Defeated => false,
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

    fn bar(&self, rect: Rect, share: f32, color: Color32) {
        let back = Color32::from_black_alpha(150);
        self.painter.rect_filled(rect, 3.0, back);
        let mut filled = rect.shrink(2.0);
        filled.set_width(filled.width() * share.clamp(0.0, 1.0));
        self.painter.rect_filled(filled, 2.0, color);
    }
}

pub fn show(ui: &mut egui::Ui, lang: Lang, game: &GameView) {
    let pen = Pen {
        painter: ui.painter(),
        screen: ui.max_rect(),
        lang,
    };
    let state = game.session.state();
    if game.feed.hurt > 0.0 {
        let color = Color32::from_rgba_unmultiplied(190, 20, 10, (game.feed.hurt * 130.0) as u8);
        let stroke = Stroke::new(46.0, color);
        pen.painter
            .rect_stroke(pen.screen, 0.0, stroke, StrokeKind::Inside);
    }
    crosshair(&pen, game);
    vitals(&pen, state);
    time_and_compass(&pen, game);
    boss_bar(&pen, state);
    possessions(&pen, state);
    prompt(&pen, game);
    messages(&pen, game.feed);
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
            pen.lang.pick("พลังชีวิต", "Health"),
            player.hp / config::PLAYER_MAX_HP,
            format!("{:.0}", player.hp.ceil()),
            Color32::from_rgb(200, 60, 50),
        ),
        (
            pen.lang.pick("ความอึด", "Stamina"),
            player.stamina / config::PLAYER_MAX_STAMINA,
            format!("{:.0}", player.stamina),
            Color32::from_rgb(215, 175, 55),
        ),
        (
            pen.lang.pick("อากาศ", "Breath"),
            breath,
            format!(
                "{:.0} {}",
                player.breath_ticks as f32 / config::TICK_HZ as f32,
                pen.lang.pick("วิ", "s")
            ),
            Color32::from_rgb(80, 170, 220),
        ),
    ];
    // Breath only matters under water.
    let count = if breath < 1.0 { 3 } else { 2 };
    let left = pen.screen.left() + 30.0;
    for (i, (name, share, value, color)) in rows.into_iter().take(count).enumerate() {
        let y = pen.screen.bottom() - 40.0 - (count - 1 - i) as f32 * 34.0;
        pen.text(pos2(left, y), Align2::LEFT_CENTER, name, 17.0, TEXT);
        let bar = Rect::from_min_size(pos2(left + 88.0, y - 9.0), vec2(260.0, 18.0));
        pen.bar(bar, share, color);
        let value_at = bar.right_center() + vec2(10.0, 0.0);
        pen.text(value_at, Align2::LEFT_CENTER, &value, 17.0, TEXT);
    }
}

fn time_and_compass(pen: &Pen, game: &GameView) {
    let state = game.session.state();
    let center = pen.screen.center_top() + vec2(0.0, 30.0);
    let half = 300.0;
    let strip = Rect::from_center_size(center, vec2(2.0 * half, 30.0));
    let back = Color32::from_black_alpha(110);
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
    for zone in Zone::ALL {
        let site = game.sites.zone(zone);
        let defeated = zone.boss().is_some_and(|kind| {
            let boss = state.bosses.iter().find(|boss| boss.kind == kind);
            boss.is_some_and(|boss| boss.state == BossState::Defeated)
        });
        let color = match zone {
            _ if defeated => FAINT,
            Zone::Beach => GOOD,
            Zone::Forest | Zone::TidalCave | Zone::Ruins => ACCENT,
        };
        let x = place(bearing(camera.yaw, camera.position, site));
        let top = strip.bottom() + 2.0;
        pen.painter.line_segment(
            [pos2(x, strip.top()), pos2(x, strip.bottom())],
            (3.0, color),
        );
        // In a fight only the way to the ship matters, and the boss needs the space.
        if engaged(state).is_some() && zone != Zone::Beach {
            continue;
        }
        let distance = (site - camera.position).with_y(0.0).length();
        // Each has a line of its own, because markers often meet at an edge.
        let line = match zone {
            Zone::Beach => 0.0,
            Zone::Forest => 1.0,
            Zone::TidalCave => 2.0,
            Zone::Ruins => 3.0,
        };
        let text = format!(
            "{} {distance:.0} {}",
            pen.lang.zone(zone),
            pen.lang.pick("ม.", "m")
        );
        let at = pos2(x, top + line * 17.0);
        pen.text(at, Align2::CENTER_TOP, &text, 15.0, color);
    }

    let time = &state.day_night;
    let (hours, minutes) = clock(time);
    let text = match pen.lang {
        Lang::Thai => format!(
            "วันที่ {} · {} {hours:02}:{minutes:02}",
            time.day,
            pen.lang.phase(time.phase)
        ),
        Lang::English => format!(
            "Day {} · {} {hours:02}:{minutes:02}",
            time.day,
            pen.lang.phase(time.phase)
        ),
    };
    let color = match time.phase {
        DayPhase::Day => TEXT,
        DayPhase::Night => Color32::from_rgb(150, 175, 235),
    };
    let left = pos2(pen.screen.left() + 30.0, pen.screen.top() + 44.0);
    pen.text(left, Align2::LEFT_CENTER, &text, 21.0, color);
    let bar = Rect::from_min_size(left + vec2(0.0, 16.0), vec2(230.0, 7.0));
    pen.bar(bar, time.progress(), color);

    if let RunState::Departing { ticks_left } = state.run {
        let away = state.player.position.distance(state.shipyard.position) > config::BOARDING_RANGE;
        let text = if ticks_left == 0 && away {
            pen.lang
                .pick(
                    "เรือพร้อมแล้ว กลับไปที่เรือ!",
                    "The ship is ready. Get back to it!",
                )
                .to_string()
        } else {
            let left = minutes_and_seconds(ticks_left);
            match pen.lang {
                Lang::Thai => format!("ออกเรือใน {left}"),
                Lang::English => format!("Leaving in {left}"),
            }
        };
        let at = pos2(center.x, pen.screen.top() + 170.0);
        pen.text(at, Align2::CENTER_CENTER, &text, 32.0, ACCENT);
    }
}

fn boss_bar(pen: &Pen, state: &GameState) {
    let Some(boss) = engaged(state) else {
        return;
    };
    let center = pos2(pen.screen.center().x, pen.screen.top() + 142.0);
    pen.text(
        center,
        Align2::CENTER_CENTER,
        pen.lang.boss(boss.kind),
        22.0,
        ACCENT,
    );
    let shielded = boss.is_shielded(state.tide_level());
    let color = if shielded {
        Color32::from_rgb(70, 140, 170)
    } else {
        Color32::from_rgb(190, 50, 40)
    };
    let bar = Rect::from_center_size(center + vec2(0.0, 26.0), vec2(520.0, 18.0));
    pen.bar(bar, boss.hp / boss.kind.spec().max_hp, color);
    let note = match boss.state {
        BossState::Stagger { .. } => Some(pen.lang.pick("มึนอยู่ โจมตีเลย!", "Staggered. Strike now!")),
        _ if shielded => Some(pen.lang.pick(
            "น้ำทะเลปกป้องมันอยู่ รอน้ำลง",
            "The sea protects it. Wait for low tide",
        )),
        _ if boss.is_raging() => Some(pen.lang.pick("คลุ้มคลั่ง", "Raging")),
        _ => None,
    };
    if let Some(note) = note {
        let at = center + vec2(0.0, 50.0);
        pen.text(at, Align2::CENTER_CENTER, note, 17.0, TEXT);
    }
}

fn possessions(pen: &Pen, state: &GameState) {
    let right = pen.screen.right() - 30.0;
    let mut y = pen.screen.top() + 44.0;
    let mut line = |text: &str, color| {
        pen.text(pos2(right, y), Align2::RIGHT_CENTER, text, 18.0, color);
        y += 27.0;
    };
    let ship = &state.shipyard;
    let (installed, all) = ship.progress();
    line(
        &format!(
            "{} {installed}/{all}",
            pen.lang.pick("ชิ้นส่วนเรือ", "Ship parts")
        ),
        if ship.is_complete() { GOOD } else { TEXT },
    );
    // The ship can only be hurt, and repaired, once it is complete.
    if ship.is_complete() {
        let share = ship.hp / config::SHIP_MAX_HP;
        line(
            &format!("{} {:.0}%", pen.lang.pick("สภาพเรือ", "Ship"), share * 100.0),
            if share < 0.35 { BAD } else { TEXT },
        );
    }
    let inventory = &state.player.inventory;
    for part in &inventory.ship_parts {
        let carried = pen.lang.pick("ถืออยู่", "Carrying");
        line(&format!("{carried}: {}", pen.lang.part(*part)), ACCENT);
    }
    for kind in [
        ResourceKind::Wood,
        ResourceKind::Stone,
        ResourceKind::Fiber,
        ResourceKind::Scrap,
    ] {
        let amount = inventory.resources.get(&kind).copied().unwrap_or(0);
        line(&format!("{} {amount}", pen.lang.resource(kind)), TEXT);
    }
    for (tool, tier) in &inventory.tools {
        let name = match pen.lang {
            Lang::Thai => format!("{}{}", pen.lang.tool(*tool), pen.lang.tier(*tier)),
            Lang::English => format!("{} {}", pen.lang.tier(*tier), pen.lang.tool(*tool)),
        };
        line(&name, FAINT);
    }
}

fn prompt(pen: &Pen, game: &GameView) {
    let state = game.session.state();
    let center = pen.screen.center();
    let lang = pen.lang;
    if let Some(ghost) = game.ghost {
        let at = pos2(center.x, pen.screen.bottom() - 120.0);
        let back = Rect::from_center_size(at + vec2(0.0, 14.0), vec2(620.0, 74.0));
        let shade = Color32::from_black_alpha(150);
        pen.painter.rect_filled(back, 6.0, shade);
        for (key, kind, side) in [
            (1, BuildingKind::Fence, -1.0),
            (2, BuildingKind::SpikeTrap, 0.0),
            (3, BuildingKind::Torch, 1.0),
        ] {
            let text = format!("[{key}] {}", lang.building(kind));
            let color = if kind == ghost.kind { ACCENT } else { TEXT };
            let place = at + vec2(side * 170.0, 0.0);
            pen.text(place, Align2::CENTER_CENTER, &text, 20.0, color);
        }
        let mut costs = String::new();
        for (kind, amount) in ghost.kind.spec().cost {
            costs += &format!("{} {amount}   ", lang.resource(*kind));
        }
        costs += lang.pick(
            "คลิกซ้าย วาง · R หมุน · B ออก",
            "Left click places · R turns · B leaves",
        );
        let below = at + vec2(0.0, 28.0);
        pen.text(below, Align2::CENTER_CENTER, &costs, 17.0, FAINT);
        if let Err(reason) = ghost.allowed {
            let above = at - vec2(0.0, 48.0);
            let back = Rect::from_center_size(above, vec2(380.0, 34.0));
            pen.painter.rect_filled(back, 6.0, shade);
            // The refused building behind it is red as well.
            pen.painter.rect_filled(back, 6.0, shade);
            let reason = lang.rejection(reason);
            pen.text(above, Align2::CENTER_CENTER, reason, 19.0, BAD);
        }
        return;
    }

    let at = center + vec2(0.0, 76.0);
    if let Some(action) = aim::interaction(state) {
        let what = match action {
            Interaction::PickUp(loot) => {
                format!("[E] {} {}", lang.pick("เก็บ", "Pick up"), lang.loot(loot))
            }
            Interaction::InstallParts => {
                format!("[E] {}", lang.pick("ติดตั้งชิ้นส่วนเรือ", "Install the ship part"))
            }
            Interaction::RepairShip => format!(
                "[E] {} ({} {})",
                lang.pick("ซ่อมเรือ", "Repair the ship"),
                lang.resource(ResourceKind::Wood),
                config::SHIP_REPAIR_COST[0].1,
            ),
            Interaction::Depart => format!("[E] {}", lang.pick("ออกเรือ", "Set off")),
            Interaction::PartsMissing => lang
                .pick(
                    "เรือยังขาดชิ้นส่วน เอาชนะบอสเพื่อหามา",
                    "Parts are missing. Defeat the bosses to get them",
                )
                .to_string(),
        };
        pen.text(at, Align2::CENTER_CENTER, &what, 20.0, TEXT);
    }
    if let Some(building) = game.aimed_building {
        let max_hp = building.kind.spec().max_hp;
        let name = lang.building(building.kind);
        let mut text = format!("{name} {:.0}/{max_hp:.0}", building.hp);
        if building.hp < max_hp {
            text += lang.pick("  [H] ซ่อม", "  [H] Repair");
        }
        let above = at + Vec2::new(0.0, -28.0);
        pen.text(above, Align2::CENTER_CENTER, &text, 18.0, FAINT);
    }
}

fn messages(pen: &Pen, feed: &Feed) {
    let left = pen.screen.left() + 30.0;
    let mut y = pen.screen.center().y - 60.0;
    for (event, age) in &feed.messages {
        let Some(text) = pen.lang.event(event) else {
            continue;
        };
        let fade = ((MESSAGE_SECONDS - age) / 0.8).clamp(0.0, 1.0);
        let color = match event {
            GameEvent::CommandRejected(_)
            | GameEvent::BuildingDestroyed { .. }
            | GameEvent::DepartureFailed
            | GameEvent::WaveStarted { .. } => BAD,
            GameEvent::BossDefeated(_)
            | GameEvent::ShipPartInstalled(_)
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
