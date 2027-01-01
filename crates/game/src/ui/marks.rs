//! What the HUD pins to places in the world: the way to planted markers, and boards with a line
//! to what they tell about.

use egui::{Align2, Color32, Pos2, Rect, Shape, Stroke, pos2, vec2};
use glam::{Vec3, Vec3Swizzles};
use sim::{
    BossState, DayPhase, GameState, Handle, Marker, Puzzle, RunState, ShipPart, ShipWork, Zone,
    config::{self, Cost},
};

use super::{ACCENT, BAD, EDGE, FAINT, GOOD, GameView, TEXT, icons::Icon, pen::Pen, skin, text};
use crate::{
    aim::{Action, Aimed, Interaction},
    camera::Camera,
    language::{say, tr},
    session::Ghost,
    shapes::buildings::foot,
};

/// Room at the edges of the screen for the rest of the HUD.
const SIDE: f32 = 70.0;
const TOP: f32 = 250.0;
const BOTTOM: f32 = 235.0;
/// A marker is named after what is this close to it.
const NAMED_WITHIN: f32 = 28.0;
/// Closer than this the stake itself is enough.
const HIDDEN_WITHIN: f32 = 5.0;
/// The ship tells about itself within this distance.
const SHIP_SIGHT: f32 = 15.0;

/// Where a place is on the screen, or `None` behind the player and beside the view.
fn on_screen(camera: &Camera, screen: Rect, at: Vec3) -> Option<Pos2> {
    let seen = camera.see(screen.aspect_ratio(), at);
    let half = screen.size() / 2.0;
    let place = screen.center() + vec2(seen.x, -seen.y) / seen.z * half;
    (seen.z > 0.1 && screen.shrink(20.0).contains(place)).then_some(place)
}

/// Where the sign of a place goes: over it, or at the edge to turn towards. The second value is
/// -1 for the left edge, 1 for the right edge and 0 between them.
fn signpost(camera: &Camera, screen: Rect, at: Vec3) -> (Pos2, f32) {
    let area = Rect::from_min_max(
        screen.min + vec2(SIDE, TOP),
        screen.max - vec2(SIDE, BOTTOM),
    );
    let seen = camera.see(screen.aspect_ratio(), at);
    let half = screen.size() / 2.0;
    let x = screen.center().x + seen.x / seen.z.max(0.01) * half.x;
    // Beside and behind the view the height says little, so it stays calm there.
    let depth = seen.x.hypot(seen.z).max(0.01);
    let depth = if seen.z > seen.x.abs() { seen.z } else { depth };
    let y = (screen.center().y - seen.y / depth * half.y).clamp(area.top(), area.bottom());
    if seen.z > 0.0 && area.x_range().contains(x) {
        (pos2(x, y), 0.0)
    } else if seen.x < 0.0 {
        (pos2(area.left(), y), -1.0)
    } else {
        (pos2(area.right(), y), 1.0)
    }
}

/// What a marker stands for, judged by what is beside it.
fn marker_name(state: &GameState, marker: &Marker) -> String {
    let away = |place: Vec3| place.xz().distance(marker.position.xz());
    let ship = (state.shipyard.position, tr("Ship"));
    let lairs = (state.lairs.iter()).map(|lair| {
        let name = match lair.zone {
            Zone::Beach | Zone::Forest => tr("Wreck"),
            Zone::TidalCave => tr("Tidal cave"),
            Zone::Ruins => tr("Temple"),
            Zone::Caverns => tr("Ore cave"),
        };
        (lair.entrance, name)
    });
    let caves = state.caverns.iter().map(|at| (*at, tr("Ore cave")));
    let old = (state.landmarks.iter()).map(|mark| (mark.position, text::landmark(mark.kind)));
    std::iter::once(ship)
        .chain(lairs)
        .chain(caves)
        .chain(old)
        .filter(|(place, _)| away(*place) <= NAMED_WITHIN)
        .min_by(|a, b| away(a.0).total_cmp(&away(b.0)))
        .map_or_else(|| tr("Marker").into(), |(_, name)| name.to_string())
}

/// The way to every marker that the player has planted.
pub fn navigator(pen: &Pen, game: &GameView, calm: bool) {
    let state = game.session.state();
    if state.below().is_some() || game.session.is_flying() {
        return;
    }
    let camera = game.camera;
    let mut taken = [Pos2::ZERO; config::MARKER_MAX];
    let mut count = 0;
    for marker in &state.markers {
        let away = marker.position.distance(state.player.position);
        if away < HIDDEN_WITHIN || count == taken.len() {
            continue;
        }
        let (mut at, edge) = signpost(camera, pen.screen, marker.position + Vec3::Y * 2.6);
        // Signs that would cover each other line up below one another.
        for _ in 0..count {
            for other in &taken[..count] {
                if (other.x - at.x).abs() < 60.0 && (other.y - at.y).abs() < 44.0 {
                    at.y = other.y + 46.0;
                }
            }
        }
        taken[count] = at;
        count += 1;
        let fade = if calm { 1.0 } else { 0.45 };
        sign(pen, at, edge, marker.number, fade);
        let name = marker_name(state, marker);
        let distance = say!("{} m", away.round());
        let name_color = TEXT.gamma_multiply(fade);
        let color = ACCENT.gamma_multiply(fade);
        if edge == 0.0 {
            let wide = pen.heading_width(&name, 17.0).max(40.0) + 14.0;
            let middle = at + vec2(0.0, 37.0);
            let back = Rect::from_center_size(middle, vec2(wide, 38.0));
            skin::put(pen.painter, skin::LABEL, back, skin::faded(fade));
            let below = at + vec2(0.0, 28.0);
            pen.heading(below, Align2::CENTER_CENTER, &name, 17.0, name_color);
            let below = below + vec2(0.0, 18.0);
            pen.text(below, Align2::CENTER_CENTER, &distance, 15.0, color);
        } else {
            let align = if edge < 0.0 {
                Align2::LEFT_CENTER
            } else {
                Align2::RIGHT_CENTER
            };
            let wide = pen.heading_width(&name, 17.0).max(40.0) + 14.0;
            let middle = at - vec2(edge * (19.0 + wide / 2.0), 0.0);
            let back = Rect::from_center_size(middle, vec2(wide, 38.0));
            skin::put(pen.painter, skin::LABEL, back, skin::faded(fade));
            let beside = at - vec2(edge * 26.0, 9.0);
            pen.heading(beside, align, &name, 17.0, name_color);
            let beside = beside + vec2(0.0, 18.0);
            pen.text(beside, align, &distance, 15.0, color);
        }
    }
}

/// A gold diamond with a number, and an arrow if the place is out of view.
fn sign(pen: &Pen, at: Pos2, edge: f32, number: u32, fade: f32) {
    pen.picture(at, 40.0, "sign", skin::faded(fade));
    let gold = ACCENT.gamma_multiply(fade);
    let text = number.to_string();
    pen.heading(at, Align2::CENTER_CENTER, &text, 16.0, gold);
    if edge != 0.0 {
        let tip = at + vec2(edge * 27.0, 0.0);
        let rect = Rect::from_center_size(tip, vec2(20.0, 20.0));
        let turn = if edge < 0.0 {
            std::f32::consts::PI
        } else {
            0.0
        };
        skin::turned(pen.painter, "sign_arrow", rect, turn, skin::faded(fade));
    }
}

/// The name of what is about to be built, beside its ghost.
pub fn ghost(pen: &Pen, game: &GameView, ghost: &Ghost) {
    let middle = foot(&ghost.spot, game.map) + Vec3::Y * (ghost.kind.tall() * 0.5);
    let from = on_screen(game.camera, pen.screen, middle).unwrap_or(pen.screen.center());
    let name = text::building(ghost.kind).to_uppercase();
    let refused = ghost.allowed.err().map(text::rejection);
    let wide = pen
        .heading_width(&name, 20.0)
        .max(refused.map_or(0.0, |text| pen.width(text, 16.0)));
    let tall = if refused.is_some() { 60.0 } else { 38.0 };
    let corner = pos2(
        (from.x + 130.0).min(pen.screen.right() - wide - 60.0),
        (from.y - 150.0).max(pen.screen.top() + TOP),
    );
    let rect = Rect::from_min_size(corner, vec2(wide + 32.0, tall));
    pen.leader(from, rect.left_center());
    pen.board(rect, if refused.is_some() { BAD } else { GOOD });
    let at = pos2(rect.left() + 16.0, rect.top() + 19.0);
    pen.heading(at, Align2::LEFT_CENTER, &name, 20.0, TEXT);
    if let Some(refused) = refused {
        let at = at + vec2(0.0, 23.0);
        pen.text(at, Align2::LEFT_CENTER, refused, 16.0, BAD);
    }
}

/// How far the blueprints around the player are, on a small label over each.
pub fn plans(pen: &Pen, game: &GameView) {
    /// Further away they would only be in the way of the view.
    const SIGHT: f32 = 14.0;
    let state = game.session.state();
    if state.below().is_some() || game.session.is_flying() {
        return;
    }
    let shown = match game.aimed {
        Some(Aimed::Blueprint(blueprint)) => Some(blueprint.id),
        Some(Aimed::Building(_)) | None => None,
    };
    let eye = game.camera.position;
    for blueprint in &state.blueprints {
        if blueprint.spot.middle.distance(eye.xz()) > SIGHT || shown == Some(blueprint.id) {
            continue;
        }
        let middle = foot(&blueprint.spot, game.map) + Vec3::Y * (blueprint.kind.tall() * 0.5);
        let Some(at) = on_screen(game.camera, pen.screen, middle) else {
            continue;
        };
        let away = middle.distance(eye);
        let fade = (1.2 - away / SIGHT).clamp(0.0, 0.9);
        let text = format!("{:.0}%", blueprint.progress() * 100.0);
        let wide = pen.heading_width(&text, 16.0) + 42.0;
        let back = Rect::from_center_size(at, vec2(wide, 26.0));
        skin::put(pen.painter, skin::LABEL, back, skin::faded(fade));
        let icon = Icon::Building(blueprint.kind);
        pen.icon(back.left_center() + vec2(17.0, 0.0), 22.0, icon, fade);
        let color = ACCENT.gamma_multiply(fade);
        let at = back.right_center() - vec2(9.0, 0.0);
        pen.heading(at, Align2::RIGHT_CENTER, &text, 16.0, color);
    }
}

/// The mechanism in front of the player. Returns whether there is one.
pub fn mechanism(pen: &Pen, game: &GameView) -> bool {
    let state = game.session.state();
    let Some(Action::Interact(Interaction::Use(handle))) = game.action else {
        return false;
    };
    let zone = match handle {
        Handle::Device(zone, _) => zone,
        Handle::Hoist => Zone::Forest,
        _ => return false,
    };
    let Some(lair) = state.lair(zone) else {
        return false;
    };
    let order = state.valve_order();
    // What each of the three shows, and whether it is as it should be.
    let (heading, name, parts, action) = match lair.puzzle {
        Puzzle::Dials { set } => (
            tr("WRECK MECHANISM:"),
            tr("HOLD LOCK"),
            set.map(|number| (number.to_string(), false)),
            tr("TURN DIAL").to_string(),
        ),
        Puzzle::Valves { turned } => {
            let done = &order[..usize::from(turned).min(3)];
            let part = |i| (String::new(), done.contains(&i));
            let action = say!("TURN VALVE ({}/3 ALIGNED)", turned);
            (
                tr("CAVE MECHANISM:"),
                tr("WATER GATE PUZZLE"),
                [part(0), part(1), part(2)],
                action,
            )
        }
        Puzzle::Switches { on } => {
            let count = on.iter().filter(|on| **on).count();
            let action = say!("THROW LEVER ({}/3 SET)", count);
            let parts = on.map(|on| (String::new(), on));
            (tr("TEMPLE MECHANISM:"), tr("THE SEAL"), parts, action)
        }
        Puzzle::Hoist => {
            let owned = config::HOIST_COST
                .iter()
                .all(|(kind, amount)| state.player.inventory.count(*kind) >= *amount);
            let rect = board(pen, vec2(330.0, 150.0));
            heading_of(pen, rect, tr("WRECK MECHANISM:"), tr("CARGO HOIST"));
            let from = pos2(rect.left() + 24.0, rect.top() + 82.0);
            costs(pen, state, config::HOIST_COST, from, 150.0);
            let key = if owned {
                tr("RIG THE HOIST (LOUD)")
            } else {
                tr("PARTS MISSING")
            };
            let at = pos2(rect.center().x, rect.bottom() - 26.0);
            pen.legend(at, &[("E", key)], 16.0);
            return true;
        }
        Puzzle::Hoisting { .. }
        | Puzzle::Draining { .. }
        | Puzzle::Unsealed
        | Puzzle::Collapsing { .. }
        | Puzzle::Solved => return false,
    };
    let rect = board(pen, vec2(330.0, 218.0));
    heading_of(pen, rect, heading, name);
    for (i, (label, done)) in parts.into_iter().enumerate() {
        let at = pos2(
            rect.center().x + (i as f32 - 1.0) * 96.0,
            rect.top() + 116.0,
        );
        let here = handle == Handle::Device(zone, i);
        wheel(pen, at, &label, done, here);
    }
    let at = pos2(rect.center().x, rect.bottom() - 26.0);
    pen.legend(at, &[("E", action.as_str())], 16.0);
    true
}

/// Beside the crosshair, with a line to it.
fn board(pen: &Pen, size: egui::Vec2) -> Rect {
    let center = pen.screen.center();
    let rect = Rect::from_min_size(center + vec2(150.0, -size.y * 0.5 - 40.0), size);
    pen.leader(center + vec2(14.0, 0.0), pos2(rect.left(), center.y - 20.0));
    pen.board(rect, EDGE);
    rect
}

fn heading_of(pen: &Pen, rect: Rect, heading: &str, name: &str) {
    let at = rect.min + vec2(20.0, 24.0);
    pen.heading(at, Align2::LEFT_CENTER, heading, 17.0, ACCENT);
    let at = at + vec2(0.0, 23.0);
    pen.heading(at, Align2::LEFT_CENTER, name, 21.0, TEXT);
}

/// A valve wheel, or a dial with a number.
fn wheel(pen: &Pen, at: Pos2, label: &str, done: bool, here: bool) {
    let color = match (done, here) {
        (true, _) => GOOD,
        (false, true) => ACCENT,
        (false, false) => Color32::from_rgb(176, 78, 62),
    };
    pen.gauge(at, 37.0, if done || here { 1.0 } else { 0.0 }, color);
    if label.is_empty() {
        let turn = if done { 0.5 } else { 0.0 };
        let rect = Rect::from_center_size(at, vec2(70.0, 70.0));
        skin::turned(pen.painter, "valve", rect, turn, color);
    } else {
        pen.heading(at, Align2::CENTER_CENTER, label, 36.0, TEXT);
    }
}

/// Icons with what is there and what is needed, one row each. Returns the height.
fn costs(pen: &Pen, state: &GameState, cost: Cost, at: Pos2, step: f32) {
    for (i, (kind, amount)) in cost.iter().enumerate() {
        let at = at + vec2(step * i as f32, 0.0);
        let owned = state.player.inventory.count(*kind);
        pen.icon(at, 24.0, Icon::Resource(*kind), 1.0);
        let text = format!("{}/{amount} {}", owned.min(*amount), text::resource(*kind));
        let color = if owned >= *amount { GOOD } else { TEXT };
        pen.text(
            at + vec2(20.0, 0.0),
            Align2::LEFT_CENTER,
            &text,
            17.0,
            color,
        );
    }
}

/// What the ship still needs, pinned to where it belongs, and the hull in a corner.
pub fn shipyard(pen: &Pen, game: &GameView) {
    let state = game.session.state();
    let ship = &state.shipyard;
    let away = state.player.position.distance(ship.position);
    let elsewhere = state.player.swimming || state.below().is_some();
    if away > SHIP_SIGHT || elsewhere || state.run != RunState::Surviving {
        return;
    }
    // Under attack there are other worries.
    let calm = state.day_night.phase == DayPhase::Day && state.enemies.is_empty();
    let facing = config::SHIP_FACING;
    let bow = Vec3::new(facing.x, 0.0, facing.y);
    for (i, part) in ShipPart::ALL.into_iter().enumerate() {
        let (at, aside, name, place) = match part {
            ShipPart::Rudder => (
                bow * -3.4 + Vec3::Y * 1.3,
                vec2(90.0, -110.0),
                tr("RUDDER & COMPASS"),
                tr("In the wreck in the forest"),
            ),
            ShipPart::Sail => (
                Vec3::Y * 3.7,
                vec2(90.0, -70.0),
                tr("SAIL & MAST"),
                tr("In the tidal cave"),
            ),
            ShipPart::Engine => (
                bow * 0.6 + Vec3::Y * 1.1,
                vec2(80.0, 95.0),
                tr("ENGINE CORE"),
                tr("In the buried temple"),
            ),
        };
        let Some(from) = on_screen(game.camera, pen.screen, ship.position + at) else {
            continue;
        };
        if !calm {
            continue;
        }
        let (status, color) = if ship.installed.contains(&part) {
            (tr("INSTALLED"), GOOD)
        } else if state.player.inventory.ship_parts.contains(&part) {
            (tr("CARRIED"), ACCENT)
        } else {
            (tr("MISSING"), BAD)
        };
        // Away from the rest of the ship.
        let middle = game.camera.see(1.0, ship.position).x;
        let end = game.camera.see(1.0, ship.position + at).x;
        let aside = match part {
            ShipPart::Rudder if end < middle => vec2(-aside.x, aside.y),
            _ => aside,
        };
        let missing = color == BAD;
        let size = vec2(248.0, if missing { 78.0 } else { 54.0 });
        let corner = if aside.x < 0.0 {
            from + aside - size
        } else {
            from + aside
        };
        let area = pen.screen.shrink2(vec2(24.0, 0.0));
        let corner = pos2(
            corner.x.clamp(area.left(), area.right() - size.x),
            corner.y.clamp(TOP, pen.screen.bottom() - 330.0),
        );
        let rect = Rect::from_min_size(corner, size);
        let near = pos2(
            from.x.clamp(rect.left(), rect.right()),
            from.y.clamp(rect.top(), rect.bottom()),
        );
        pen.leader(from, near);
        pen.board(rect, EDGE);
        let at = rect.min + vec2(24.0, 24.0);
        pen.picture(at, 28.0, "badge", color);
        let number = (i + 1).to_string();
        pen.heading(at, Align2::CENTER_CENTER, &number, 16.0, Color32::WHITE);
        let at = at + vec2(22.0, 0.0);
        pen.heading(at, Align2::LEFT_CENTER, name, 19.0, TEXT);
        let at = at + vec2(0.0, 20.0);
        pen.heading(at, Align2::LEFT_CENTER, status, 15.0, color);
        if missing {
            let at = at + vec2(0.0, 18.0);
            pen.text(at, Align2::LEFT_CENTER, place, 15.0, FAINT);
        }
    }
    hull(pen, state);
}

fn hull(pen: &Pen, state: &GameState) {
    let work = state.ship_work();
    let (heading, cost, key): (&str, Cost, &str) = match work {
        Some(ShipWork::Repair) => (
            tr("REPAIR HULL:"),
            config::SHIP_REPAIR_COST,
            tr("DEPOSIT RESOURCES"),
        ),
        Some(ShipWork::BuildSlipway) => (
            tr("BUILD SLIPWAY:"),
            config::SLIPWAY_COST,
            tr("DEPOSIT RESOURCES"),
        ),
        Some(ShipWork::InstallParts) => (tr("PART READY"), &[], tr("INSTALL PART")),
        Some(ShipWork::Depart) => (tr("READY TO SAIL"), &[], tr("SET OFF")),
        None => ("", &[], ""),
    };
    let rows = cost.len() as f32;
    let tall = 66.0
        + if work.is_some() {
            78.0 + 28.0 * rows
        } else {
            0.0
        };
    let size = vec2(300.0, tall);
    let rect = Rect::from_min_size(pen.screen.max - size - vec2(24.0, 24.0), size);
    pen.board(rect, EDGE);
    let share = state.shipyard.hp / config::SHIP_MAX_HP;
    let left = rect.left() + 18.0;
    let title = say!("HULL INTEGRITY: {}%", format_args!("{:.0}", share * 100.0));
    let at = pos2(left, rect.top() + 23.0);
    pen.heading(at, Align2::LEFT_CENTER, &title, 20.0, TEXT);
    let bar = Rect::from_min_size(pos2(left, rect.top() + 40.0), vec2(264.0, 11.0));
    let color = if share < 0.35 { BAD } else { ACCENT };
    pen.bar(bar, share, color);
    if work.is_none() {
        return;
    }
    let at = pos2(left, rect.top() + 76.0);
    pen.heading(at, Align2::LEFT_CENTER, heading, 18.0, ACCENT);
    for (i, entry) in cost.iter().enumerate() {
        let at = pos2(left + 12.0, rect.top() + 104.0 + 28.0 * i as f32);
        costs(pen, state, std::slice::from_ref(entry), at, 0.0);
    }
    let near = state.player.position.distance(state.shipyard.position) <= config::SHIP_RANGE;
    if near {
        let at = pos2(rect.center().x, rect.bottom() - 26.0);
        pen.legend(at, &[("E", key)], 16.0);
    } else {
        let at = pos2(rect.center().x, rect.bottom() - 24.0);
        pen.text(
            at,
            Align2::CENTER_CENTER,
            tr("Get closer to work on it"),
            16.0,
            FAINT,
        );
    }
}

/// A heartbeat while something hunts the player in the dark. Returns whether it shows.
pub fn dread(pen: &Pen, state: &GameState, time: f32) -> bool {
    let Some(zone) = state.below() else {
        return false;
    };
    let hunter = (state.bosses.iter())
        .filter(|boss| zone.boss() == Some(boss.kind))
        .find_map(|boss| match boss.state {
            BossState::Stalk { .. } | BossState::Search { .. } => Some((tr("STALKER NEARBY"), 1.0)),
            BossState::Chase
            | BossState::Telegraph { .. }
            | BossState::Attack { .. }
            | BossState::Stagger { .. } => Some((tr("IT SEES YOU"), 1.7)),
            BossState::Patrol { .. } | BossState::Flee { .. } | BossState::Defeated => None,
        });
    let Some((what, pace)) = hunter else {
        return false;
    };
    let size = vec2(270.0, 92.0);
    let corner = pos2(pen.screen.right() - size.x, pen.screen.center().y - 150.0);
    let rect = Rect::from_min_size(corner, size);
    pen.alarm(rect);
    let at = rect.min + vec2(20.0, 23.0);
    let text = say!("DREAD: {}", what);
    pen.heading(at, Align2::LEFT_CENTER, &text, 20.0, Color32::WHITE);
    let line = (0..=80)
        .map(|i| {
            let t = i as f32 / 80.0;
            // Two beats across, moving left.
            let beat = (t * 2.0 + time * pace).fract();
            let bump = |at: f32, wide: f32| (-((beat - at) / wide).powi(2)).exp();
            let y = bump(0.40, 0.030) * 24.0 - bump(0.47, 0.025) * 15.0 + bump(0.62, 0.05) * 7.0;
            pos2(rect.left() + 20.0 + 230.0 * t, rect.top() + 62.0 - y)
        })
        .collect();
    let red = Color32::from_rgb(255, 96, 84);
    pen.painter.add(Shape::line(line, Stroke::new(2.0, red)));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_stand_over_their_place_or_at_the_side_to_turn_to() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1920.0, 1080.0));
        let camera = Camera::new(Vec3::Y * 2.0, 0.0, 0.0);
        let sign = |x: f32, z: f32| signpost(&camera, screen, Vec3::new(x, 2.0, z));
        let (at, edge) = sign(0.0, -50.0);
        assert!(at.distance(screen.center()) < 0.1 && edge == 0.0);
        assert!(sign(5.0, -50.0).0.x > at.x);
        // Beside and behind.
        for z in [-5.0, 0.0, 5.0, 80.0] {
            assert_eq!(sign(60.0, z).1, 1.0, "{z}");
            assert_eq!(sign(-60.0, z).1, -1.0, "{z}");
        }
        assert!(sign(0.0, 40.0).1 != 0.0);
        // Wherever it is, the sign stays clear of the rest of the HUD.
        for i in 0..64 {
            let way = glam::Vec2::from_angle(i as f32 * 0.1);
            for (far, high) in [(3.0, 30.0), (3.0, -30.0), (900.0, 80.0)] {
                let place = Vec3::new(way.x * far, high, way.y * far);
                let (at, _) = signpost(&camera, screen, place);
                assert!((SIDE..=1920.0 - SIDE).contains(&at.x), "{at}");
                assert!((TOP..=1080.0 - BOTTOM).contains(&at.y), "{at}");
            }
        }
    }

    #[test]
    fn markers_are_named_after_what_is_beside_them() {
        let ship = Vec3::new(0.0, 1.0, 100.0);
        let state = GameState::new(1, Vec3::Y, ship, |_| Vec3::Z * 900.0);
        let name = |position| {
            marker_name(
                &state,
                &Marker {
                    number: 1,
                    position,
                },
            )
        };
        assert_eq!(name(ship + Vec3::X * 10.0), "Ship");
        assert_eq!(name(ship + Vec3::X * 300.0), "Marker");
    }
}
