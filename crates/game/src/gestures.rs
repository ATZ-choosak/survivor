//! What the hands do besides holding and striking: eating, drinking, picking up and so on. The
//! rules know nothing of it; it follows from what they report. Plain data, no GPU.

use sim::{GameEvent, PlayerAction, SupplyKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gesture {
    /// From a cup or a bottle.
    Drink(SupplyKind),
    Eat(SupplyKind),
    /// Winds a bandage around the left arm.
    Wrap,
    /// A flare has just left the hand.
    Throw,
    /// Reaches out for something in front.
    Take,
    /// Drinks out of the hand.
    Scoop,
    /// Knocks a building together.
    Hammer,
}

impl Gesture {
    pub fn seconds(self) -> f32 {
        match self {
            Self::Drink(_) => 1.9,
            Self::Eat(_) => 2.1,
            Self::Wrap => 2.4,
            Self::Throw => 0.55,
            Self::Take => 0.6,
            Self::Scoop => 1.5,
            Self::Hammer => 1.1,
        }
    }

    fn of(event: &GameEvent) -> Option<Self> {
        match event {
            GameEvent::SupplyUsed(kind) => match kind {
                SupplyKind::Water | SupplyKind::Antidote | SupplyKind::Tonic => {
                    Some(Self::Drink(*kind))
                }
                SupplyKind::Meal
                | SupplyKind::Roast
                | SupplyKind::GrilledFish
                | SupplyKind::SmokedMeat
                | SupplyKind::FishSoup
                | SupplyKind::Stew => Some(Self::Eat(*kind)),
                SupplyKind::Bandage => Some(Self::Wrap),
                SupplyKind::Bolt
                | SupplyKind::VenomBolt
                | SupplyKind::Arrow
                | SupplyKind::Flare
                | SupplyKind::Marker => None,
            },
            GameEvent::FlareThrown => Some(Self::Throw),
            GameEvent::Drank => Some(Self::Scoop),
            GameEvent::MarkerPlanted(_)
            | GameEvent::BuildingPlaced { .. }
            | GameEvent::BuildingRepaired { .. }
            | GameEvent::SlipwayBuilt
            | GameEvent::ShipRepaired
            | GameEvent::ShipPartInstalled(_) => Some(Self::Hammer),
            GameEvent::LootPickedUp(_)
            | GameEvent::Supplied { .. }
            | GameEvent::Dismantled { .. }
            | GameEvent::MarkerTaken(_)
            | GameEvent::BuildingTended { .. }
            | GameEvent::LandmarkSearched(_)
            | GameEvent::DeviceUsed(_) => Some(Self::Take),
            // Everything else happens without the hands.
            _ => None,
        }
    }
}

/// The gesture of the moment.
#[derive(Debug, Default)]
pub struct Gestures {
    /// Its own clock, which nobody sets.
    seconds: f64,
    now: Option<(Gesture, f64)>,
}

impl Gestures {
    /// Lets some time pass.
    pub fn advance(&mut self, seconds: f64, action: PlayerAction) {
        self.seconds += seconds;
        // Striking and dodging come first.
        if self.phase().is_none() || action != PlayerAction::Free {
            self.now = None;
        }
    }

    pub fn notice(&mut self, event: &GameEvent, action: PlayerAction) {
        let Some(gesture) = Gesture::of(event) else {
            return;
        };
        // What a blow knocks loose needs no reaching for, and no meal is cut short by it.
        let busy = action != PlayerAction::Free || self.now.is_some();
        if gesture != Gesture::Take || !busy {
            self.now = Some((gesture, self.seconds));
        }
    }

    fn phase(&self) -> Option<f32> {
        let (gesture, begin) = self.now?;
        let phase = (self.seconds - begin) as f32 / gesture.seconds();
        (0.0..1.0).contains(&phase).then_some(phase)
    }

    /// What the hands do, and how much of it is done, from 0 to 1.
    pub fn current(&self) -> Option<(Gesture, f32)> {
        Some((self.now?.0, self.phase()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::{Loot, ResourceKind};

    const FREE: PlayerAction = PlayerAction::Free;

    #[test]
    fn a_meal_takes_its_time_and_a_blow_ends_it() {
        let mut gestures = Gestures::default();
        let meal = Gesture::Eat(SupplyKind::Meal);
        gestures.advance(10.0, FREE);
        gestures.notice(&GameEvent::SupplyUsed(SupplyKind::Meal), FREE);
        gestures.advance(1.0, FREE);
        let (gesture, phase) = gestures.current().unwrap();
        assert_eq!(gesture, meal);
        assert!((phase - 1.0 / meal.seconds()).abs() < 1e-3);

        // Nothing picked up on the side cuts it short.
        let loot = Loot::Resource {
            kind: ResourceKind::Wood,
            amount: 1,
        };
        gestures.notice(&GameEvent::LootPickedUp(loot), FREE);
        assert_eq!(gestures.current().unwrap().0, meal);
        gestures.advance(0.1, PlayerAction::Attack { ticks_left: 9 });
        assert_eq!(gestures.current(), None);

        gestures.notice(&GameEvent::LootPickedUp(loot), FREE);
        assert_eq!(gestures.current().unwrap().0, Gesture::Take);
        gestures.advance(0.9, FREE);
        assert_eq!(gestures.current(), None);
    }
}
