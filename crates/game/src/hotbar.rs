//! The six slots at the bottom of the screen, and what pressing their number does.

use sim::{GameState, PlayerCommand, SupplyKind, ToolKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// The first tools share a slot with others of their kind; pressing again changes over.
    Axe,
    Weapon,
    Light,
    Meal,
    Bandage,
    Hammer,
}

/// What a slot shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Content {
    Tool(ToolKind),
    Supply(SupplyKind),
}

impl Slot {
    pub const ALL: [Self; 6] = [
        Self::Axe,
        Self::Weapon,
        Self::Light,
        Self::Meal,
        Self::Bandage,
        Self::Hammer,
    ];

    fn tools(self) -> &'static [ToolKind] {
        match self {
            Self::Axe => &[ToolKind::Axe, ToolKind::Pickaxe],
            Self::Weapon => &[ToolKind::Spear, ToolKind::Crossbow],
            Self::Light => &[ToolKind::Torch, ToolKind::PhosphorTorch],
            Self::Hammer => &[ToolKind::Hammer],
            Self::Meal | Self::Bandage => &[],
        }
    }

    pub fn content(self, state: &GameState) -> Content {
        match self {
            Self::Meal => Content::Supply(SupplyKind::Meal),
            Self::Bandage => Content::Supply(SupplyKind::Bandage),
            Self::Axe | Self::Weapon | Self::Light | Self::Hammer => {
                let tools = self.tools();
                let owned = |tool: &&ToolKind| state.player.inventory.tools.contains_key(tool);
                let used = tools.iter().find(|tool| in_use(state, **tool));
                let shown = used.or_else(|| tools.iter().find(owned));
                Content::Tool(shown.copied().unwrap_or(tools[0]))
            }
        }
    }

    /// Whether what is in it is in the player's hands.
    pub fn is_in_use(self, state: &GameState) -> bool {
        self.tools().iter().any(|tool| in_use(state, *tool))
    }

    /// What its number key does, if there is anything to use.
    pub fn press(self, state: &GameState) -> Option<PlayerCommand> {
        let owned = |tool: &ToolKind| state.player.inventory.tools.contains_key(tool);
        match self {
            Self::Meal => Some(PlayerCommand::Use(SupplyKind::Meal)),
            Self::Bandage => Some(PlayerCommand::Use(SupplyKind::Bandage)),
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
}
