//! What stands on which page of the crafting book. Plain data; `ui/book.rs` draws it.

use sim::{BuildingKind, GameState, Goal, Recipe, Rejection, ResourceKind, Station, SupplyKind};

/// A part of the book, opened with a ribbon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chapter {
    /// What the player carries, and how they are.
    Pack,
    Tools,
    Food,
    Materials,
    /// Pieces that make up a house.
    House,
    /// Where things are made, and what makes a camp.
    Camp,
    Defence,
    Ship,
}

/// Something to make in the hands, or to mark out in the world.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Make(Recipe),
    Build(BuildingKind),
}

impl Chapter {
    pub const ALL: [Self; 8] = [
        Self::Pack,
        Self::Tools,
        Self::Food,
        Self::Materials,
        Self::House,
        Self::Camp,
        Self::Defence,
        Self::Ship,
    ];

    /// Everything in it, in the order of the pages.
    pub fn entries(self) -> impl Iterator<Item = Entry> {
        let makes = Recipe::ALL.into_iter().map(Entry::Make);
        let builds = BuildingKind::ALL.into_iter().map(Entry::Build);
        makes.chain(builds).filter(move |e| e.chapter() == self)
    }

    /// Where the things of a station begin.
    pub fn of_station(station: Station) -> Self {
        match station {
            Station::Campfire => Self::Food,
            Station::Bench => Self::Tools,
            Station::Forge => Self::Materials,
            Station::Slipway => Self::Ship,
            Station::CartographyTable => Self::Tools,
        }
    }
}

impl Entry {
    pub fn chapter(self) -> Chapter {
        match self {
            Self::Make(recipe) => match recipe {
                Recipe::Tool(..) | Recipe::Gear(_) => Chapter::Tools,
                Recipe::Material(_) | Recipe::Smelt => Chapter::Materials,
                Recipe::Upgrade(_) => Chapter::Ship,
                Recipe::Supply(kind) => match kind {
                    SupplyKind::Meal
                    | SupplyKind::Water
                    | SupplyKind::Roast
                    | SupplyKind::GrilledFish
                    | SupplyKind::SmokedMeat
                    | SupplyKind::FishSoup
                    | SupplyKind::Stew
                    | SupplyKind::Bandage
                    | SupplyKind::Antidote
                    | SupplyKind::Tonic => Chapter::Food,
                    SupplyKind::Bolt
                    | SupplyKind::VenomBolt
                    | SupplyKind::Arrow
                    | SupplyKind::Flare
                    | SupplyKind::Marker => Chapter::Tools,
                },
            },
            Self::Build(kind) => match kind {
                BuildingKind::Foundation
                | BuildingKind::Floor
                | BuildingKind::Wall
                | BuildingKind::WindowWall
                | BuildingKind::StoneWall
                | BuildingKind::HalfWall
                | BuildingKind::Doorway
                | BuildingKind::Door
                | BuildingKind::Stairs
                | BuildingKind::Roof
                | BuildingKind::Gable
                | BuildingKind::Pillar
                | BuildingKind::Bed => Chapter::House,
                BuildingKind::Torch
                | BuildingKind::Campfire
                | BuildingKind::Bench
                | BuildingKind::Forge
                | BuildingKind::CartographyTable
                | BuildingKind::Tent
                | BuildingKind::Hammock
                | BuildingKind::Generator
                | BuildingKind::Spotlight => Chapter::Camp,
                BuildingKind::Fence
                | BuildingKind::SpikeTrap
                | BuildingKind::ThornFence
                | BuildingKind::Tripwire
                | BuildingKind::SteelTrap
                | BuildingKind::PitchMoat
                | BuildingKind::NoiseAlarm
                | BuildingKind::Bait => Chapter::Defence,
            },
        }
    }

    pub fn cost(self) -> &'static [(ResourceKind, u32)] {
        match self {
            Self::Make(recipe) => recipe.spec().map_or(&[], |spec| spec.cost),
            Self::Build(kind) => kind.spec().cost,
        }
    }

    /// Where it has to be made.
    pub fn station(self) -> Option<Station> {
        match self {
            Self::Make(recipe) => recipe.spec().map(|spec| spec.station),
            Self::Build(kind) => kind.spec().station,
        }
    }

    /// Whether everything for it is there right now, and if not, what is missing.
    pub fn is_ready(self, state: &GameState) -> Result<(), Rejection> {
        match self {
            Self::Make(recipe) => state.can_craft(recipe).map(|_| ()),
            Self::Build(kind) => {
                state.has_part(kind.spec().part)?;
                state.has_workplace(kind)?;
                if state.player.inventory.can_afford(kind.spec().cost) {
                    Ok(())
                } else {
                    Err(Rejection::NotEnoughResources)
                }
            }
        }
    }

    /// What is needed next, if it is in the book.
    pub fn wanted(state: &GameState) -> Option<Self> {
        match state.goal() {
            Goal::Build(kind) => Some(Self::Build(kind)),
            Goal::Craft(recipe) => Some(Self::Make(recipe)),
            Goal::Rekindle
            | Goal::RepairShip
            | Goal::BuildSlipway
            | Goal::InstallParts
            | Goal::Defeat(_)
            | Goal::Read(_)
            | Goal::Enter(_)
            | Goal::Solve(_)
            | Goal::Take(_)
            | Goal::Leave(_)
            | Goal::LightBeacon
            | Goal::Depart
            | Goal::HoldOut => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_stands_on_exactly_one_page() {
        let count: usize = Chapter::ALL
            .map(|chapter| chapter.entries().count())
            .iter()
            .sum();
        assert_eq!(count, Recipe::ALL.len() + BuildingKind::ALL.len());
        for chapter in Chapter::ALL {
            assert_eq!(chapter == Chapter::Pack, chapter.entries().next().is_none());
        }
        for station in Station::ALL {
            let chapter = Chapter::of_station(station);
            assert!(
                chapter
                    .entries()
                    .any(|entry| entry.station() == Some(station))
            );
        }
    }
}
