//! The eight slots at the bottom of the screen, and what pressing their number does.

use sim::{GameState, PlayerCommand, SupplyKind, ToolKind, config};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// The first tools share a slot with others of their kind; pressing again changes over.
    Axe,
    Weapon,
    Light,
    Hammer,
    Food,
    Water,
    /// Whichever cure is needed most.
    Medicine,
    Flare,
}

/// What a slot shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Content {
    Tool(ToolKind),
    Supply(SupplyKind),
}

impl Slot {
    pub const ALL: [Self; 8] = [
        Self::Axe,
        Self::Weapon,
        Self::Light,
        Self::Hammer,
        Self::Food,
        Self::Water,
        Self::Medicine,
        Self::Flare,
    ];

    fn tools(self) -> &'static [ToolKind] {
        match self {
            Self::Axe => &[ToolKind::Axe, ToolKind::Pickaxe],
            Self::Weapon => &[
                ToolKind::Spear,
                ToolKind::Cutlass,
                ToolKind::Machete,
                ToolKind::Club,
                ToolKind::Knife,
                ToolKind::Bow,
                ToolKind::Crossbow,
            ],
            Self::Light => &[ToolKind::Torch, ToolKind::PhosphorTorch],
            Self::Hammer => &[ToolKind::Hammer],
            Self::Food | Self::Water | Self::Medicine | Self::Flare => &[],
        }
    }

    fn supply(self, state: &GameState) -> Option<SupplyKind> {
        match self {
            Self::Food => Some(food(state)),
            Self::Water => Some(SupplyKind::Water),
            Self::Medicine => Some(medicine(state)),
            Self::Flare => Some(SupplyKind::Flare),
            Self::Axe | Self::Weapon | Self::Light | Self::Hammer => None,
        }
    }

    pub fn content(self, state: &GameState) -> Content {
        if let Some(kind) = self.supply(state) {
            return Content::Supply(kind);
        }
        let tools = self.tools();
        let owned = |tool: &&ToolKind| state.player.inventory.tools.contains_key(tool);
        let used = tools.iter().find(|tool| in_use(state, **tool));
        let shown = used.or_else(|| tools.iter().find(owned));
        Content::Tool(shown.copied().unwrap_or(tools[0]))
    }

    /// Whether what is in it is in the player's hands.
    pub fn is_in_use(self, state: &GameState) -> bool {
        self.tools().iter().any(|tool| in_use(state, *tool))
    }

    /// What its number key does, if there is anything to use.
    pub fn press(self, state: &GameState) -> Option<PlayerCommand> {
        let owned = |tool: &ToolKind| state.player.inventory.tools.contains_key(tool);
        match self {
            Self::Flare => Some(PlayerCommand::Throw),
            Self::Food | Self::Water | Self::Medicine => self.supply(state).map(PlayerCommand::Use),
            Self::Axe | Self::Weapon | Self::Hammer => {
                let tools = self.tools();
                // The one after the tool in hand, or the first.
                let current = tools.iter().position(|tool| in_use(state, *tool));
                let start = current.map_or(0, |index| index + 1);
                (0..tools.len())
                    .map(|i| tools[(start + i) % tools.len()])
                    .find(owned)
                    .map(PlayerCommand::Hold)
            }
            Self::Light => match state.player.light {
                Some(ToolKind::Torch) if owned(&ToolKind::PhosphorTorch) => {
                    Some(PlayerCommand::Light(ToolKind::PhosphorTorch))
                }
                // Lighting the same one again puts it out.
                Some(tool) => Some(PlayerCommand::Light(tool)),
                None => (self.tools().iter().copied())
                    .find(owned)
                    .map(PlayerCommand::Light),
            },
        }
    }
}

/// The best meal that is carried, but no feast for a little hunger.
fn food(state: &GameState) -> SupplyKind {
    const ALL: [SupplyKind; 6] = [
        SupplyKind::Stew,
        SupplyKind::Roast,
        SupplyKind::FishSoup,
        SupplyKind::SmokedMeat,
        SupplyKind::GrilledFish,
        SupplyKind::Meal,
    ];
    let player = &state.player;
    let carried = |kind: &SupplyKind| player.inventory.supply(*kind) > 0;
    let missing = config::VITAL_MAX - player.vitals.hunger;
    let fills = |kind: &SupplyKind| kind.remedy().map_or(0.0, |remedy| remedy.hunger);
    (ALL.into_iter())
        .find(|kind| carried(kind) && fills(kind) - 15.0 <= missing)
        .or_else(|| ALL.into_iter().rev().find(carried))
        .unwrap_or(SupplyKind::Meal)
}

/// What helps most of what is carried.
fn medicine(state: &GameState) -> SupplyKind {
    const ALL: [SupplyKind; 3] = [SupplyKind::Bandage, SupplyKind::Antidote, SupplyKind::Tonic];
    let player = &state.player;
    let carried = |kind: &SupplyKind| player.inventory.supply(*kind) > 0;
    let ailing = |kind: &SupplyKind| {
        (kind.remedy().and_then(|remedy| remedy.cures))
            .is_some_and(|ailment| player.vitals.ailments.contains_key(&ailment))
    };
    (ALL.into_iter().find(|kind| carried(kind) && ailing(kind)))
        .or_else(|| {
            ALL.into_iter()
                .find(|kind| carried(kind) && player.needs(*kind))
        })
        .or_else(|| ALL.into_iter().find(carried))
        .unwrap_or(SupplyKind::Bandage)
}

fn in_use(state: &GameState, tool: ToolKind) -> bool {
    state.player.weapon() == Some(tool) || state.player.light == Some(tool)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use sim::ToolTier;

    #[test]
    fn a_slot_cycles_through_what_is_owned() {
        let mut state = GameState::new(1, Vec3::ZERO, Vec3::X * 50.0, |_| Vec3::Z * 900.0);
        assert_eq!(Slot::Axe.press(&state), None);
        let tools = &mut state.player.inventory.tools;
        tools.insert(ToolKind::Axe, ToolTier::Wood);
        tools.insert(ToolKind::Pickaxe, ToolTier::Wood);
        tools.insert(ToolKind::Torch, ToolTier::Wood);
        for tool in [ToolKind::Axe, ToolKind::Pickaxe, ToolKind::Axe] {
            assert_eq!(Slot::Axe.press(&state), Some(PlayerCommand::Hold(tool)));
            state.player.held = Some(tool);
            assert!(Slot::Axe.is_in_use(&state));
            assert_eq!(Slot::Axe.content(&state), Content::Tool(tool));
        }
        let light = Some(PlayerCommand::Light(ToolKind::Torch));
        assert_eq!(Slot::Light.press(&state), light);
        state.player.light = Some(ToolKind::Torch);
        assert_eq!(Slot::Light.press(&state), light, "puts it out");
        let glow = (ToolKind::PhosphorTorch, ToolTier::Wood);
        state.player.inventory.tools.extend([glow]);
        let glow = Some(PlayerCommand::Light(ToolKind::PhosphorTorch));
        assert_eq!(Slot::Light.press(&state), glow);
    }

    #[test]
    fn the_food_slot_offers_a_meal_as_large_as_the_hunger() {
        let mut state = GameState::new(1, Vec3::ZERO, Vec3::X * 50.0, |_| Vec3::Z * 900.0);
        assert_eq!(Slot::Food.supply(&state), Some(SupplyKind::Meal));
        let supplies = &mut state.player.inventory.supplies;
        supplies.extend([(SupplyKind::Stew, 1), (SupplyKind::GrilledFish, 1)]);
        state.player.vitals.hunger = 5.0;
        assert_eq!(Slot::Food.supply(&state), Some(SupplyKind::Stew));
        state.player.vitals.hunger = config::VITAL_MAX - 5.0;
        assert_eq!(Slot::Food.supply(&state), Some(SupplyKind::GrilledFish));
    }

    #[test]
    fn the_medicine_slot_offers_the_cure_that_is_needed() {
        let mut state = GameState::new(1, Vec3::ZERO, Vec3::X * 50.0, |_| Vec3::Z * 900.0);
        let press = |state: &GameState| Slot::Medicine.press(state);
        assert_eq!(press(&state), Some(PlayerCommand::Use(SupplyKind::Bandage)));
        let supplies = [SupplyKind::Bandage, SupplyKind::Antidote, SupplyKind::Tonic];
        state
            .player
            .inventory
            .supplies
            .extend(supplies.map(|s| (s, 1)));
        state.player.vitals.sanity = 20.0;
        assert_eq!(press(&state), Some(PlayerCommand::Use(SupplyKind::Tonic)));
        (state.player.vitals.ailments).insert(sim::Ailment::Poisoned, 100);
        assert_eq!(
            press(&state),
            Some(PlayerCommand::Use(SupplyKind::Antidote))
        );
    }
}
