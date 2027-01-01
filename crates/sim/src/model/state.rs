use std::{collections::BTreeSet, f32::consts::TAU};

use glam::{Vec2, Vec3};
use rand_chacha::{ChaCha8Rng, rand_core::SeedableRng};
use serde::{Deserialize, Serialize};

use super::{
    Animal, Blueprint, Boss, BossKind, BossState, Building, BuildingKind, Enemy, EntityId, Flare,
    HerbKind, Inventory, Lair, Landmark, Loot, Marker, Node, NodeGrid, NoteId, Patch, Phantom,
    Picked, Pickup, Recipe, Rockfall, Shipyard, Shower, Sound, Spit, Spot, SupplyKind, ToolKind,
    Vitals,
};
use crate::config;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DayPhase {
    Day,
    Night,
}

impl DayPhase {
    pub const fn duration_ticks(self) -> u32 {
        match self {
            Self::Day => config::DAY_TICKS,
            Self::Night => config::NIGHT_TICKS,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayNightState {
    /// Starts at 1.
    pub day: u32,
    pub phase: DayPhase,
    pub elapsed_ticks: u32,
}

impl DayNightState {
    /// How far through the current phase, from 0 to 1. Drives lighting and the HUD clock.
    pub fn progress(&self) -> f32 {
        self.elapsed_ticks as f32 / self.phase.duration_ticks() as f32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum PlayerAction {
    Free,
    Attack {
        ticks_left: u32,
    },
    Dodge {
        ticks_left: u32,
        /// World `(x, z)` direction, chosen at the start.
        direction: Vec2,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Player {
    /// Feet position in world space.
    pub position: Vec3,
    pub velocity: Vec3,
    /// Heading in radians: 0 looks along -z, and positive turns left.
    pub yaw: f32,
    pub grounded: bool,
    pub hp: f32,
    pub stamina: f32,
    /// How far the feet are below the surface of the sea or of a river; 0 on dry land.
    #[serde(default)]
    pub depth: f32,
    /// Time left under water.
    pub breath_ticks: u32,
    /// Whether they swim, at the surface or below it.
    #[serde(default)]
    pub swimming: bool,
    pub action: PlayerAction,
    pub inventory: Inventory,
    /// The tool in the right hand. `None` stands for the spear, or bare hands without one.
    #[serde(default)]
    pub held: Option<ToolKind>,
    /// The burning torch in the left hand.
    #[serde(default)]
    pub light: Option<ToolKind>,
    #[serde(default)]
    pub vitals: Vitals,
    /// Whether they hold their breath to stay unheard.
    #[serde(default)]
    pub silent: bool,
}

/// Rain that burns, between times without it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Weather {
    Clear { ticks_left: u32 },
    AcidRain { ticks_left: u32 },
}

impl Default for Weather {
    fn default() -> Self {
        Self::Clear {
            ticks_left: config::FIRST_STORM_TICKS,
        }
    }
}

impl Player {
    /// The tool that an attack uses.
    pub fn weapon(&self) -> Option<ToolKind> {
        let owned = |tool: &ToolKind| self.inventory.tools.contains_key(tool);
        (self.held.filter(owned)).or(Some(ToolKind::Spear).filter(owned))
    }

    /// How an attack with what is in the hands goes.
    pub fn attack(&self) -> config::Attack {
        (self.weapon()).map_or(config::Attack::USUAL, ToolKind::attack)
    }

    pub fn is_dodging(&self) -> bool {
        matches!(self.action, PlayerAction::Dodge { .. })
    }
}

/// A deliberate use of resources, chosen from a menu or a build preview.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlayerCommand {
    Craft(Recipe),
    /// Makes a worn tool as good as new.
    Mend(ToolKind),
    /// Takes a tool into the right hand.
    Hold(ToolKind),
    /// Lights this torch, or puts it out.
    Light(ToolKind),
    /// Eats or applies one.
    Use(SupplyKind),
    /// Arms a trap, or lights or fuels a fire.
    Tend(EntityId),
    /// Lights a flare and throws it ahead.
    Throw,
    /// Drives a marker into the ground ahead.
    PlantMarker,
    /// Pulls the marker with this number out.
    TakeMarker(u32),
    /// Picks a small plant. Which one grows where is decoration, so whoever draws it says so.
    Gather(Patch, HerbKind),
    /// Places a building and pays for all of it.
    Build {
        kind: BuildingKind,
        spot: Spot,
    },
    /// Marks out a building, which costs nothing yet.
    Plan {
        kind: BuildingKind,
        spot: Spot,
    },
    /// Brings one piece of material to a blueprint.
    Supply(EntityId),
    /// Takes away a blueprint or a building.
    Dismantle(EntityId),
    Repair(EntityId),
}

/// Player intent for one tick, already translated from keys and mouse.
///
/// `jump`, `dodge`, `attack`, `interact` and `command` are presses: set them for a single tick.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PlayerInput {
    /// Local movement: x is right, y is forward. Length at most 1.
    pub movement: Vec2,
    pub yaw: f32,
    /// Up is positive. Swimmers go where they look.
    pub pitch: f32,
    /// Up at 1 or down at -1 in the water. Held down, not a press.
    pub climb: f32,
    pub sprint: bool,
    pub jump: bool,
    pub dodge: bool,
    pub attack: bool,
    pub interact: bool,
    /// Held down, not a press.
    pub hold_breath: bool,
    pub command: Option<PlayerCommand>,
}

/// Overall progress of a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunState {
    Surviving,
    /// All parts are installed: hold the ship until the timer runs out, then be there. At 0 the
    /// ship waits for the player.
    Departing {
        ticks_left: u32,
    },
    Escaped,
    Dead,
}

/// Everything needed to resume a run. Terrain is rebuilt from `world_seed`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameState {
    pub world_seed: u32,
    pub rng: ChaCha8Rng,
    pub tick: u64,
    pub run: RunState,
    pub day_night: DayNightState,
    pub player: Player,
    pub shipyard: Shipyard,
    pub buildings: Vec<Building>,
    #[serde(default)]
    pub blueprints: Vec<Blueprint>,
    pub pickups: Vec<Pickup>,
    pub enemies: Vec<Enemy>,
    #[serde(default)]
    pub spits: Vec<Spit>,
    pub bosses: Vec<Boss>,
    /// Empty until resources are scattered for the first time.
    #[serde(default)]
    pub nodes: Vec<Node>,
    /// Of `nodes`; made by [`Self::grow_nodes`].
    #[serde(skip)]
    pub(crate) grid: NodeGrid,
    #[serde(default)]
    pub weather: Weather,
    #[serde(default)]
    pub shower: Shower,
    /// In the order of [`super::Zone::LAIRS`]. Empty until [`Self::open_lairs`]; without them, the
    /// bosses live in the open and carry the parts themselves.
    #[serde(default)]
    pub lairs: Vec<Lair>,
    /// The mouths of the ore caves, on the island. Empty until [`Self::settle`].
    #[serde(default)]
    pub caverns: Vec<Vec3>,
    #[serde(default)]
    pub landmarks: Vec<Landmark>,
    /// Those around the player.
    #[serde(default)]
    pub animals: Vec<Animal>,
    /// The pages that have been read.
    #[serde(default)]
    pub notes: BTreeSet<NoteId>,
    #[serde(default)]
    pub flares: Vec<Flare>,
    #[serde(default)]
    pub markers: Vec<Marker>,
    /// Where no small plants grow at the moment.
    #[serde(default)]
    pub picked: Vec<Picked>,
    #[serde(default)]
    pub rocks: Vec<Rockfall>,
    #[serde(default)]
    pub phantom: Option<Phantom>,
    /// The loudest thing in the current tick.
    #[serde(default)]
    pub sound: Option<Sound>,
    pub(crate) next_id: u32,
}

impl GameState {
    /// `boss_position` places each boss; the caller knows where the zones are.
    pub fn new(
        world_seed: u32,
        player_position: Vec3,
        ship_position: Vec3,
        boss_position: impl Fn(BossKind) -> Vec3,
    ) -> Self {
        Self {
            world_seed,
            rng: ChaCha8Rng::seed_from_u64(world_seed.into()),
            tick: 0,
            run: RunState::Surviving,
            day_night: DayNightState {
                day: 1,
                phase: DayPhase::Day,
                elapsed_ticks: 0,
            },
            player: Player {
                position: player_position,
                velocity: Vec3::ZERO,
                yaw: 0.0,
                grounded: false,
                hp: config::PLAYER_MAX_HP,
                stamina: config::PLAYER_MAX_STAMINA,
                depth: 0.0,
                breath_ticks: config::BREATH_TICKS,
                swimming: false,
                action: PlayerAction::Free,
                inventory: Inventory::default(),
                held: None,
                light: None,
                vitals: Vitals::default(),
                silent: false,
            },
            shipyard: Shipyard::new(ship_position),
            buildings: Vec::new(),
            blueprints: Vec::new(),
            pickups: Vec::new(),
            enemies: Vec::new(),
            spits: Vec::new(),
            bosses: BossKind::ALL
                .map(|kind| {
                    let position = boss_position(kind);
                    Boss {
                        kind,
                        position,
                        home: position,
                        facing: Vec2::NEG_Y,
                        hp: kind.spec().max_hp,
                        state: BossState::Patrol { waypoint: position },
                    }
                })
                .into(),
            nodes: Vec::new(),
            grid: NodeGrid::default(),
            weather: Weather::default(),
            shower: Shower::default(),
            lairs: Vec::new(),
            caverns: Vec::new(),
            landmarks: Vec::new(),
            animals: Vec::new(),
            notes: BTreeSet::new(),
            flares: Vec::new(),
            markers: Vec::new(),
            picked: Vec::new(),
            rocks: Vec::new(),
            phantom: None,
            sound: None,
            next_id: 0,
        }
    }

    /// Moves a new game to a time of its first day or night, with the tide that belongs to it.
    pub fn start_at(&mut self, phase: DayPhase, elapsed_ticks: u32) {
        let (phase, elapsed_ticks) = match phase {
            // The night has to begin in a tick of its own, or its wave would not.
            DayPhase::Night if elapsed_ticks == 0 => (DayPhase::Day, config::DAY_TICKS - 1),
            DayPhase::Day | DayPhase::Night => {
                (phase, elapsed_ticks.min(phase.duration_ticks() - 1))
            }
        };
        self.day_night.phase = phase;
        self.day_night.elapsed_ticks = elapsed_ticks;
        self.tick = u64::from(match phase {
            DayPhase::Day => elapsed_ticks,
            DayPhase::Night => config::DAY_TICKS + elapsed_ticks,
        });
    }

    /// Returns an id that this run has never used.
    pub fn allocate_id(&mut self) -> EntityId {
        let id = EntityId(self.next_id);
        self.next_id += 1;
        id
    }

    pub fn spawn_pickup(&mut self, loot: Loot, position: Vec3) -> EntityId {
        let id = self.allocate_id();
        self.pickups.push(Pickup { id, loot, position });
        id
    }

    /// Sea height relative to its mean level, in metres.
    pub fn tide_level(&self) -> f32 {
        let period = u64::from(config::TIDE_PERIOD_TICKS);
        let cycle = (self.tick % period) as f32 / period as f32;
        config::TIDE_AMPLITUDE * (cycle * TAU).sin()
    }
}
