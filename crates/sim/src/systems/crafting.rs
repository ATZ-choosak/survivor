use crate::model::{GameEvent, Inventory, Rejection, ToolKind, ToolTier};

/// Makes a tool, replacing a lower tier. Tiers may be skipped.
pub fn craft(
    inventory: &mut Inventory,
    tool: ToolKind,
    tier: ToolTier,
    events: &mut Vec<GameEvent>,
) -> Result<(), Rejection> {
    if inventory
        .tools
        .get(&tool)
        .is_some_and(|&owned| owned >= tier)
    {
        return Err(Rejection::NotAnUpgrade);
    }
    if !inventory.pay(tier.cost()) {
        return Err(Rejection::NotEnoughResources);
    }
    inventory.tools.insert(tool, tier);
    events.push(GameEvent::ToolCrafted { tool, tier });
    Ok(())
}
