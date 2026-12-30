//! Hunger, thirst, warmth and the mind, and what goes wrong with a body.

use std::f32::consts::TAU;

use glam::{Vec3, Vec3Swizzles};

use super::{Ground, combat, movement::slope, random};
use crate::{
    config::{self, TICK_SECONDS, VITAL_LOW, VITAL_MAX},
    model::{
        Ailment, BossState, DayPhase, GameEvent, GameState, Gear, Phantom, Player, PlayerInput,
        Rejection, SupplyKind, Vitals, Zone,
    },
};

pub fn step(
    state: &mut GameState,
    input: &PlayerInput,
    ground: &impl Ground,
    events: &mut Vec<GameEvent>,
) {
    let chill = state.chill();
    let peace = state.peace();
    // Whoever is out in the rain catches some of it.
    let rain = if state.is_showering() && !state.is_sheltered() {
        config::THIRST_RATE * 1.5
    } else {
        0.0
    };
    let vitals = &mut state.player.vitals;
    let running = input.sprint && input.movement.length_squared() > 0.0;
    let effort = if running { config::EXERTION } else { 1.0 };
    let change = |value: &mut f32, per_second: f32| {
        *value = (*value + per_second * TICK_SECONDS).clamp(0.0, VITAL_MAX);
    };
    change(&mut vitals.hunger, -config::HUNGER_RATE * effort);
    change(&mut vitals.thirst, -config::THIRST_RATE * effort + rain);
    change(&mut vitals.warmth, chill);
    change(&mut vitals.sanity, peace);
    let second = state.tick.is_multiple_of(config::TICK_HZ.into());
    if second {
        let damage = state.player.vitals.damage();
        if damage > 0.0 {
            combat::wound(&mut state.player, damage, events);
        }
    }
    (state.player.vitals.ailments).retain(|_, left| {
        *left = left.saturating_sub(1);
        *left > 0
    });
    dream(state, ground, events);
}

impl Vitals {
    /// Hit points lost per second.
    fn damage(&self) -> f32 {
        let empty = |value: f32, damage: f32| if value <= 0.0 { damage } else { 0.0 };
        let ailments: f32 = self.ailments.keys().map(|ailment| ailment.damage()).sum();
        ailments
            + empty(self.hunger, config::STARVING_DAMAGE)
            + empty(self.thirst, config::STARVING_DAMAGE)
            + empty(self.warmth, config::FREEZING_DAMAGE)
    }

    /// Whether the body has what it takes to heal by itself.
    pub fn is_healthy(&self) -> bool {
        self.hunger > VITAL_LOW && self.thirst > VITAL_LOW && self.ailments.is_empty()
    }

    /// Factor on the recovery of stamina.
    pub(super) fn vigour(&self) -> f32 {
        let low = self.hunger.min(self.thirst).min(self.warmth) < VITAL_LOW;
        if low { config::WEAK_FACTOR } else { 1.0 }
    }

    /// How much the hands shake, from 0 to 1.
    pub fn tremble(&self) -> f32 {
        let cold = 1.0 - (self.warmth / 40.0).min(1.0);
        let fear = 1.0 - (self.sanity / config::DREAD).min(1.0);
        (cold + fear * 0.6).min(1.0)
    }
}

impl GameState {
    /// Change of warmth per second.
    fn chill(&self) -> f32 {
        let soaked = self.player.depth > 0.9;
        let below = self.below().is_some();
        let night = match self.day_night.phase {
            DayPhase::Day => false,
            DayPhase::Night => true,
        };
        if self.is_by_fire() {
            return config::WARM_RATE;
        }
        let coat = self.player.inventory.gear.contains(&Gear::WarmCoat);
        if soaked && (night || below) {
            let through = if coat { 0.5 } else { 1.0 };
            return -config::SOAKED_RATE * through;
        }
        let frost = self.frost();
        let wet = self.is_showering() && !self.is_sheltered();
        if !(night || below || wet || frost > 0.0) {
            return config::WARM_RATE;
        }
        if coat {
            return 0.0;
        }
        let through = if self.player.light.is_some() {
            config::TORCH_CHILL
        } else {
            1.0
        };
        let cold = if night || below { 1.0 } else { 0.0 } + frost;
        let rain = if wet { config::RAIN_CHILL } else { 0.0 };
        // A roof keeps some of the cold away.
        let indoors = if self.is_roofed(self.player.position) {
            config::ROOF_CHILL
        } else {
            1.0
        };
        -config::CHILL_RATE * through * indoors * (cold + rain)
    }

    /// Change of sanity per second.
    fn peace(&self) -> f32 {
        let at = self.player.position;
        let terror = (self.bosses.iter())
            .filter(|boss| boss.state != BossState::Defeated)
            .any(|boss| boss.position.distance(at) < config::TERROR_RANGE);
        let dark = self.is_dark();
        if dark || terror {
            let share = |on: bool, rate: f32| if on { rate } else { 0.0 };
            return -share(dark, config::DARK_RATE) - share(terror, config::TERROR_RATE);
        }
        if self.is_by_fire() {
            config::CALM_RATE * 3.0
        } else if self.below().is_some() {
            0.0
        } else {
            config::CALM_RATE
        }
    }
}

impl GameState {
    /// What the player should eat, drink or apply right now, of what they carry.
    pub fn care(&self) -> Option<SupplyKind> {
        let player = &self.player;
        let vitals = &player.vitals;
        let sick = |ailment: Ailment| vitals.ailments.contains_key(&ailment);
        [
            (
                SupplyKind::Bandage,
                player.hp < 60.0 || sick(Ailment::Bleeding),
            ),
            (SupplyKind::Antidote, sick(Ailment::Poisoned)),
            (SupplyKind::Water, vitals.thirst < 40.0),
            (
                SupplyKind::GrilledFish,
                player.hp < 60.0 || vitals.hunger < 40.0,
            ),
            (
                SupplyKind::SmokedMeat,
                player.hp < 60.0 || vitals.hunger < 40.0,
            ),
            (SupplyKind::Roast, player.hp < 60.0 || vitals.hunger < 40.0),
            (SupplyKind::Meal, player.hp < 60.0 || vitals.hunger < 40.0),
            (
                SupplyKind::FishSoup,
                player.hp < 60.0 || vitals.hunger < 40.0,
            ),
            (SupplyKind::Stew, player.hp < 60.0 || vitals.hunger < 30.0),
            (SupplyKind::Tonic, vitals.sanity < config::DREAD),
        ]
        .into_iter()
        .find(|&(kind, urgent)| urgent && player.inventory.supply(kind) > 0 && player.needs(kind))
        .map(|(kind, _)| kind)
    }
}

/// Lets a troubled mind see somebody who is not there.
fn dream(state: &mut GameState, ground: &impl Ground, events: &mut Vec<GameEvent>) {
    let at = state.player.position;
    if let Some(phantom) = &mut state.phantom {
        phantom.ticks_left -= 1;
        let gone = phantom.ticks_left == 0 || phantom.position.distance(at) < 3.5;
        if gone {
            state.phantom = None;
        }
        return;
    }
    let troubled = state.player.vitals.sanity < config::DREAD;
    if !troubled || random(&mut state.rng) * config::PHANTOM_EVERY as f32 >= 1.0 {
        return;
    }
    events.push(GameEvent::Whisper);
    // Somewhere ahead, in the corner of the eye.
    let turn = state.player.yaw + (random(&mut state.rng) - 0.5) * TAU / 3.0;
    let distance = 7.0 + 5.0 * random(&mut state.rng);
    let place = at.xz() - glam::Vec2::new(turn.sin(), turn.cos()) * distance;
    let position = Vec3::new(place.x, ground.height_at(place.x, place.y), place.y);
    let stands = slope(ground, position).length() < config::MAX_SLOPE
        && (position.y - at.y).abs() < 2.0
        && position.y > state.sea_at(position) - 1.0;
    if stands {
        state.phantom = Some(Phantom {
            position,
            ticks_left: config::PHANTOM_TICKS,
        });
    }
}

/// Venom on the skin.
pub fn poison(player: &mut Player, events: &mut Vec<GameEvent>) {
    let ailment = Ailment::Poisoned;
    // Much less than what a bite leaves in the blood.
    let ticks = ailment.ticks() / config::SPIT_POISON_SHARE;
    let left = player.vitals.ailments.entry(ailment).or_insert(0);
    *left = ticks.max(*left);
    events.push(GameEvent::Ailing(ailment));
}

/// Counts a blow, and what comes of every few of them.
pub fn suffer_blow(player: &mut Player, events: &mut Vec<GameEvent>) {
    let vitals = &mut player.vitals;
    vitals.blows = vitals.blows.wrapping_add(1);
    let mut catch = |ailment: Ailment, every: u32| {
        if vitals.blows.is_multiple_of(every) {
            vitals.ailments.insert(ailment, ailment.ticks());
            events.push(GameEvent::Ailing(ailment));
        }
    };
    catch(Ailment::Bleeding, config::BLEEDING_EVERY);
    catch(Ailment::Poisoned, config::POISON_EVERY);
}

impl Player {
    /// Whether using one of these would change anything.
    pub fn needs(&self, kind: SupplyKind) -> bool {
        let Some(remedy) = kind.remedy() else {
            return false;
        };
        let vitals = &self.vitals;
        // Nobody wastes a meal on the last bite.
        let helps = |gain: f32, value: f32, max: f32| gain > 0.0 && value + gain * 0.4 <= max;
        helps(remedy.hunger, vitals.hunger, VITAL_MAX)
            || helps(remedy.thirst, vitals.thirst, VITAL_MAX)
            || helps(remedy.sanity, vitals.sanity, VITAL_MAX)
            || (remedy.hp > 0.0 && self.hp < config::PLAYER_MAX_HP)
            || (remedy.cures).is_some_and(|ailment| vitals.ailments.contains_key(&ailment))
    }
}

/// Eats, drinks or applies one.
pub fn use_supply(
    state: &mut GameState,
    kind: SupplyKind,
    events: &mut Vec<GameEvent>,
) -> Result<(), Rejection> {
    let player = &mut state.player;
    let remedy = kind.remedy().ok_or(Rejection::NotUsable)?;
    if !player.needs(kind) {
        return Err(Rejection::NotUsable);
    }
    match player.inventory.supplies.get_mut(&kind) {
        Some(left) if *left > 0 => *left -= 1,
        Some(_) | None => return Err(Rejection::NotUsable),
    }
    player.hp = (player.hp + remedy.hp).min(config::PLAYER_MAX_HP);
    let vitals = &mut player.vitals;
    let gain = |value: &mut f32, amount: f32| *value = (*value + amount).min(VITAL_MAX);
    gain(&mut vitals.hunger, remedy.hunger);
    gain(&mut vitals.thirst, remedy.thirst);
    gain(&mut vitals.warmth, remedy.warmth);
    gain(&mut vitals.sanity, remedy.sanity);
    if let Some(ailment) = remedy.cures
        && vitals.ailments.remove(&ailment).is_some()
    {
        events.push(GameEvent::Cured(ailment));
    }
    events.push(GameEvent::SupplyUsed(kind));
    Ok(())
}

/// What the player gives away by moving. Everything louder is reported where it happens.
pub fn footsteps(state: &mut GameState, input: &PlayerInput) {
    let speed = state.player.velocity.xz().length();
    if speed < 0.5 || state.below().is_none_or(|zone| zone == Zone::Beach) {
        return;
    }
    let reach = if input.sprint && speed > config::WALK_SPEED {
        config::SPRINT_NOISE
    } else {
        config::WALK_NOISE
    };
    state.make_noise(state.player.position, reach);
}
