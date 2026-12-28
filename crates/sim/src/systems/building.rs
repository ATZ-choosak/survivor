use glam::{Vec2, Vec3Swizzles};

use super::Ground;
use crate::{
    config,
    model::{
        BossState, Building, BuildingKind, EntityId, GameEvent, GameState, GridCell, Rejection,
        ToolKind,
    },
};

impl GameState {
    /// Whether the player could place this building now, and if not, why.
    pub fn can_build(
        &self,
        kind: BuildingKind,
        cell: GridCell,
        ground: &impl Ground,
    ) -> Result<(), Rejection> {
        let player = self.player.position.xz();
        if cell.centre().distance(player) > config::BUILD_RANGE {
            return Err(Rejection::OutOfReach);
        }
        if !is_buildable(cell, ground) {
            return Err(Rejection::BadGround);
        }
        let spec = kind.spec();
        let in_the_way = |at: Vec2| cell.distance(at) < config::BODY_RADIUS;
        let taken = self.buildings.iter().any(|b| b.cell == cell)
            || cell.distance(self.shipyard.position.xz()) < config::SHIP_HULL
            || spec.solid_height.is_some()
                && (in_the_way(player)
                    || self.enemies.iter().any(|e| in_the_way(e.position.xz()))
                    || (self.bosses.iter())
                        .filter(|boss| boss.state != BossState::Defeated)
                        .any(|boss| cell.distance(boss.position.xz()) < config::BOSS_RADIUS));
        if taken {
            return Err(Rejection::Occupied);
        }
        if !self.player.inventory.can_afford(spec.cost) {
            return Err(Rejection::NotEnoughResources);
        }
        Ok(())
    }
}

pub fn build(
    state: &mut GameState,
    kind: BuildingKind,
    cell: GridCell,
    rotation: u8,
    ground: &impl Ground,
    events: &mut Vec<GameEvent>,
) -> Result<(), Rejection> {
    state.can_build(kind, cell, ground)?;
    let spec = kind.spec();
    if !state.player.inventory.pay(spec.cost) {
        return Err(Rejection::NotEnoughResources);
    }
    let id = state.allocate_id();
    state.buildings.push(Building {
        id,
        kind,
        cell,
        rotation: rotation % 4,
        hp: spec.max_hp,
    });
    events.push(GameEvent::BuildingPlaced { id, kind });
    Ok(())
}

/// Restores one building with one blow of the hammer.
pub fn repair(
    state: &mut GameState,
    id: EntityId,
    events: &mut Vec<GameEvent>,
) -> Result<(), Rejection> {
    let player = &mut state.player;
    let building = (state.buildings.iter_mut())
        .find(|building| building.id == id)
        .ok_or(Rejection::NothingToRepair)?;
    if building.cell.centre().distance(player.position.xz()) > config::BUILD_RANGE {
        return Err(Rejection::OutOfReach);
    }
    let hammer = (player.inventory.tools.get(&ToolKind::Hammer)).ok_or(Rejection::NeedsHammer)?;
    let restored = hammer.hammer_repair();
    let max_hp = building.kind.spec().max_hp;
    if building.hp >= max_hp {
        return Err(Rejection::NothingToRepair);
    }
    if !player.inventory.pay(config::REPAIR_COST) {
        return Err(Rejection::NotEnoughResources);
    }
    building.hp = (building.hp + restored).min(max_hp);
    events.push(GameEvent::BuildingRepaired { id });
    Ok(())
}

/// Above the mean sea level and roughly level.
fn is_buildable(cell: GridCell, ground: &impl Ground) -> bool {
    let centre = cell.centre();
    let height = ground.height_at(centre.x, centre.y);
    let half = config::BUILDING_CELL / 2.0;
    height > 0.0
        && [(-half, -half), (half, -half), (-half, half), (half, half)]
            .into_iter()
            .all(|(dx, dz)| {
                let corner = ground.height_at(centre.x + dx, centre.y + dz);
                (corner - height).abs() <= config::MAX_BUILD_RISE
            })
}
