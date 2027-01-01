//! Situations that take long to reach by playing, set up for captures and tests.

use std::{cmp::Reverse, f32::consts::FRAC_PI_8};

use glam::{Vec2, Vec3, Vec3Swizzles};
use sim::{
    Animal, AnimalKind, Blueprint, BossAttack, BossKind, BossState, Building, BuildingKind,
    Condition, Enemy, EnemyKind, Flare, GameEvent, GameState, Gear, GridCell, LandmarkKind, Loot,
    Mark, Marker, Mood, NodeKind, Phantom, Puzzle, ResourceKind, Rockfall, RunState, ShipPart,
    Shower, Spot, Stance, Strike, SupplyKind, ToolKind, ToolTier, Zone, config,
};
use worldgen::Heightmap;

use crate::{book::Chapter, camera::Camera, session::Session};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    /// A small camp under attack.
    Enemies,
    /// Choosing where to place a fence.
    Build,
    /// The same, where nothing can be built.
    BuildBlocked,
    /// All kinds of pickups in a row in front of the ship.
    Pickups,
    Swipe,
    Charge,
    Slam,
    Stagger,
    /// The ship about to leave.
    Departure,
    /// Up to the neck in water.
    Drowning,
    /// The beach on the first day, beside the ship.
    Beach,
    /// All workplaces and everything else that a camp can have.
    Workshop,
    /// The hold of the wreck, with its warden on the way.
    Wreck,
    /// The lock of the hold.
    Dials,
    /// The flooded cave.
    Cave,
    /// The temple hall with its lord.
    Temple,
    /// Running from the falling temple.
    Collapse,
    /// The ways in, from outside.
    WreckDoor,
    CaveDoor,
    TempleDoor,
    /// Hungry, cold, wounded and out of one's mind.
    Dread,
    /// A notch in a trunk, and chips.
    Chop,
    /// A palm on its way down.
    Fell,
    /// A stump with its trunk on the ground.
    Felled,
    /// Rock that is about to break.
    Mine,
    /// Iron and coal in the hills.
    IronOre,
    CoalOre,
    /// The middle of the forest.
    Forest,
    /// A river in the lowland.
    River,
    /// The highest fall on the island.
    Waterfall,
    /// Snow on the highest ground.
    Peak,
    /// Inside an ore cave.
    Cavern,
    /// The mouth of one.
    CavernDoor,
    /// The old places.
    Shrine,
    Tower,
    OldCamp,
    StoneCircle,
    /// Deer and boar.
    Animals,
    /// A warm rain in the forest.
    Shower,
    /// The same on the peak.
    Snowfall,
    /// Among corals and fish.
    Reef,
    SunkenShip,
    /// Where the masked people live, and two of them in a fight.
    Village,
    Ambush,
    /// On the summit, before and after.
    Beacon,
    BeaconLit,
    /// It circles.
    Shark,
    /// Planted markers in view, to the side and behind.
    Markers,
    /// What the hands do, each at a moment that shows it.
    Meal,
    Roast,
    Water,
    Tonic,
    Bandage,
    Hammer,
    Take,
    Scoop,
    Throw,
    Thrust,
    Shoot,
    Punch,
    EmptyHands,
    Knife,
    Club,
    Machete,
    Slash,
    Bow,
    BowDrawn,
    /// A house of four rooms, with one wall of it still missing.
    House,
    /// Pieces of a house at different stages.
    Blueprints,
    /// Out at sea, at the surface.
    Swim,
    /// Up to the hips in the sea.
    Wade,
    /// Fish in the shallows.
    Fishing,
    /// What the creatures of the night do besides running.
    Prowlers,
    /// One of them comes down from a tree.
    Pounce,
    /// Chapters of the book.
    BookPack,
    BookHouse,
    BookFood,
}

impl Scene {
    pub const ALL: [Self; 77] = [
        Self::Enemies,
        Self::Build,
        Self::BuildBlocked,
        Self::Pickups,
        Self::Swipe,
        Self::Charge,
        Self::Slam,
        Self::Stagger,
        Self::Departure,
        Self::Drowning,
        Self::Beach,
        Self::Workshop,
        Self::Wreck,
        Self::Dials,
        Self::Cave,
        Self::Temple,
        Self::Collapse,
        Self::WreckDoor,
        Self::CaveDoor,
        Self::TempleDoor,
        Self::Dread,
        Self::Chop,
        Self::Fell,
        Self::Felled,
        Self::Mine,
        Self::IronOre,
        Self::CoalOre,
        Self::Forest,
        Self::River,
        Self::Waterfall,
        Self::Peak,
        Self::Cavern,
        Self::CavernDoor,
        Self::Shrine,
        Self::Tower,
        Self::OldCamp,
        Self::StoneCircle,
        Self::Animals,
        Self::Shower,
        Self::Snowfall,
        Self::Reef,
        Self::SunkenShip,
        Self::Village,
        Self::Ambush,
        Self::Beacon,
        Self::BeaconLit,
        Self::Shark,
        Self::Markers,
        Self::Meal,
        Self::Roast,
        Self::Water,
        Self::Tonic,
        Self::Bandage,
        Self::Hammer,
        Self::Take,
        Self::Scoop,
        Self::Throw,
        Self::Thrust,
        Self::Shoot,
        Self::Punch,
        Self::EmptyHands,
        Self::Knife,
        Self::Club,
        Self::Machete,
        Self::Slash,
        Self::Bow,
        Self::BowDrawn,
        Self::House,
        Self::Blueprints,
        Self::Swim,
        Self::Wade,
        Self::Fishing,
        Self::Prowlers,
        Self::Pounce,
        Self::BookPack,
        Self::BookHouse,
        Self::BookFood,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Enemies => "enemies",
            Self::Build => "build",
            Self::BuildBlocked => "build-blocked",
            Self::Pickups => "pickups",
            Self::Swipe => "swipe",
            Self::Charge => "charge",
            Self::Slam => "slam",
            Self::Stagger => "stagger",
            Self::Departure => "departure",
            Self::Drowning => "drowning",
            Self::Beach => "beach",
            Self::Workshop => "workshop",
            Self::Wreck => "wreck",
            Self::Dials => "dials",
            Self::Cave => "cave",
            Self::Temple => "temple",
            Self::Collapse => "collapse",
            Self::WreckDoor => "wreck-door",
            Self::CaveDoor => "cave-door",
            Self::TempleDoor => "temple-door",
            Self::Dread => "dread",
            Self::Chop => "chop",
            Self::Fell => "fell",
            Self::Felled => "felled",
            Self::Mine => "mine",
            Self::IronOre => "iron-ore",
            Self::CoalOre => "coal-ore",
            Self::Forest => "forest",
            Self::River => "river",
            Self::Waterfall => "waterfall",
            Self::Peak => "peak",
            Self::Cavern => "cavern",
            Self::CavernDoor => "cavern-door",
            Self::Shrine => "shrine",
            Self::Tower => "tower",
            Self::OldCamp => "old-camp",
            Self::StoneCircle => "stone-circle",
            Self::Animals => "animals",
            Self::Shower => "shower",
            Self::Snowfall => "snowfall",
            Self::Reef => "reef",
            Self::SunkenShip => "sunken-ship",
            Self::Village => "village",
            Self::Ambush => "ambush",
            Self::Beacon => "beacon",
            Self::BeaconLit => "beacon-lit",
            Self::Shark => "shark",
            Self::Markers => "markers",
            Self::Meal => "meal",
            Self::Roast => "roast",
            Self::Water => "water",
            Self::Tonic => "tonic",
            Self::Bandage => "bandage",
            Self::Hammer => "hammer",
            Self::Take => "take",
            Self::Scoop => "scoop",
            Self::Throw => "throw",
            Self::Thrust => "thrust",
            Self::Shoot => "shoot",
            Self::Punch => "punch",
            Self::EmptyHands => "empty-hands",
            Self::Knife => "knife",
            Self::Club => "club",
            Self::Machete => "machete",
            Self::Slash => "slash",
            Self::Bow => "bow",
            Self::BowDrawn => "bow-drawn",
            Self::House => "house",
            Self::Blueprints => "blueprints",
            Self::Swim => "swim",
            Self::Wade => "wade",
            Self::Fishing => "fishing",
            Self::Prowlers => "prowlers",
            Self::Pounce => "pounce",
            Self::BookPack => "book-pack",
            Self::BookHouse => "book-house",
            Self::BookFood => "book-food",
        }
    }
}

pub fn arrange(session: &mut Session, map: &Heightmap, scene: Scene) {
    session.arrange(|state, look| {
        supplies(state);
        match scene {
            Scene::Enemies => camp(state, look, map),
            Scene::Beach => {
                let ship = state.shipyard.position.xz();
                let from = Vec2::from_angle(1.0).rotate((-ship).normalize_or(Vec2::X));
                stand(state, look, map, ship + from * 9.0, ship);
                look.pitch = 0.0;
                look.yaw -= 0.12;
                state.player.held = Some(ToolKind::Axe);
                state.player.light = None;
                state.player.inventory.resources.clear();
            }
            Scene::Markers => {
                let inland = -near_ship(state, look, map);
                let ship = state.shipyard.position.xz();
                stand(state, look, map, ship + inland * 26.0, ship);
                look.yaw += 0.35;
                let here = state.player.position.xz();
                let side = inland.perp();
                let shrine = state.landmarks.first().map(|mark| mark.position.xz());
                for at in [
                    ship + inland * 4.0 - side * 3.0,
                    here - inland * 5.5 - side * 3.4,
                    here + inland * 240.0 + side * 90.0,
                    shrine.unwrap_or(here) + side * 6.0,
                ] {
                    let number = state.markers.len() as u32 + 1;
                    let position = ground(map, at);
                    state.markers.push(Marker { number, position });
                }
                state
                    .player
                    .inventory
                    .supplies
                    .insert(SupplyKind::Marker, 2);
            }
            Scene::Meal
            | Scene::Roast
            | Scene::Water
            | Scene::Tonic
            | Scene::Bandage
            | Scene::Hammer
            | Scene::Take
            | Scene::Scoop
            | Scene::Throw
            | Scene::Thrust
            | Scene::Shoot
            | Scene::Punch
            | Scene::EmptyHands
            | Scene::Knife
            | Scene::Club
            | Scene::Machete
            | Scene::Slash
            | Scene::Bow
            | Scene::BowDrawn => {
                near_ship(state, look, map);
                look.pitch = -0.1;
                state.player.light = None;
                let tools = &mut state.player.inventory.tools;
                for tool in ToolKind::ALL {
                    if let Some(tier) = tool.only_tier() {
                        tools.insert(tool, tier);
                    }
                }
                state.player.held = match scene {
                    Scene::Punch | Scene::EmptyHands => {
                        tools.clear();
                        None
                    }
                    Scene::Shoot => {
                        let bolts = &mut state.player.inventory.supplies;
                        bolts.insert(SupplyKind::Bolt, 9);
                        Some(ToolKind::Crossbow)
                    }
                    Scene::Thrust => Some(ToolKind::Spear),
                    Scene::Knife => Some(ToolKind::Knife),
                    Scene::Club => Some(ToolKind::Club),
                    Scene::Machete => Some(ToolKind::Machete),
                    Scene::Slash => Some(ToolKind::Cutlass),
                    Scene::Bow | Scene::BowDrawn => {
                        // Lit, but out of the way of both hands.
                        state.player.light = Some(ToolKind::Torch);
                        let supplies = &mut state.player.inventory.supplies;
                        supplies.insert(SupplyKind::Arrow, 9);
                        Some(ToolKind::Bow)
                    }
                    _ => Some(ToolKind::Axe),
                };
            }
            Scene::Workshop => workshop(state, look, map),
            Scene::House => house(state, look, map, |_, _, _| true),
            Scene::Blueprints => {
                // The front wall and the roof are still to come.
                house(state, look, map, |kind, right, _| {
                    kind != BuildingKind::Roof && (kind != BuildingKind::Wall || right < 0.0)
                });
                look.pitch = 0.28;
            }
            Scene::Swim => {
                let out = offshore(state, map, 2.6);
                float(
                    state,
                    ground(map, out).with_y(state.tide_level() - config::FLOAT_DEPTH),
                );
                state.player.inventory.tools.clear();
                *look = Camera::facing(state.player.position, state.shipyard.position);
                look.yaw += 0.35;
                look.pitch = -0.12;
            }
            Scene::Wade => {
                let out = offshore(state, map, 0.75);
                state.player.position = ground(map, out);
                state.player.light = None;
                *look = Camera::facing(state.player.position, state.shipyard.position);
                look.yaw += 2.4;
                look.pitch = -0.80;
            }
            Scene::Fishing => {
                let out = offshore(state, map, 1.0);
                state.player.position = ground(map, out);
                state.player.light = None;
                *look = Camera::facing(state.player.position, state.shipyard.position);
                look.yaw += 2.6;
                look.pitch = -0.55;
                let ahead = Vec2::new(look.yaw.sin(), -look.yaw.cos());
                for (far, across) in [(1.9, 0.1), (2.6, -0.9), (3.0, 0.8), (3.8, 0.0)] {
                    let place = out + ahead * far + ahead.perp() * across;
                    let id = state.allocate_id();
                    state.animals.push(Animal {
                        id,
                        kind: AnimalKind::Fish,
                        position: ground(map, place).with_y(state.tide_level() - 0.55),
                        facing: Vec2::from_angle(across * 2.0).rotate(ahead.perp()),
                        hp: 1.0,
                        mood: Mood::Flee { ticks_left: 300 },
                        home: None,
                    });
                }
            }
            Scene::Prowlers | Scene::Pounce => prowlers(state, look, map, scene),
            Scene::BookPack | Scene::BookHouse | Scene::BookFood => {
                near_ship(state, look, map);
            }
            Scene::Wreck => {
                inside(state, look, Zone::Forest, (18.0, 11.5), (19.5, 16.0));
                lair_boss(state, 0, (19.6, 14.4), BossState::Chase);
            }
            Scene::Dials => {
                inside(state, look, Zone::Forest, (17.3, 18.95), (17.2, 17.0));
                state.lairs[0].puzzle = Puzzle::Dials { set: [2, 4, 1] };
                look.pitch = -0.08;
            }
            Scene::Cave => {
                inside(state, look, Zone::TidalCave, (12.0, 9.4), (16.0, 14.0));
                lair_boss(state, 1, (15.0, 13.2), BossState::Chase);
            }
            Scene::Temple => {
                inside(state, look, Zone::Ruins, (12.0, 15.6), (12.0, 22.0));
                lair_boss(state, 2, (12.6, 18.8), telegraph(BossAttack::Slam, 10));
            }
            Scene::Collapse => {
                inside(state, look, Zone::Ruins, (12.0, 14.0), (12.0, 4.0));
                state.lairs[2].puzzle = Puzzle::Collapsing {
                    ticks_left: config::seconds(31),
                };
                let at = state.player.position;
                for (x, z, ticks_left) in [(1.5, -4.0, 20), (-1.8, -6.5, 34), (0.4, -9.0, 60)] {
                    let at = at + Vec3::new(x, 0.0, z);
                    state.rocks.push(Rockfall { at, ticks_left });
                }
                lair_boss(state, 2, (12.0, 17.5), BossState::Chase);
            }
            Scene::WreckDoor => door(state, look, map, 0),
            Scene::CaveDoor => door(state, look, map, 1),
            Scene::TempleDoor => door(state, look, map, 2),
            Scene::Dread => {
                inside(state, look, Zone::Forest, (12.0, 1.9), (3.0, 1.9));
                inside(state, look, Zone::Forest, (21.0, 11.0), (21.0, 2.0));
                state.player.light = None;
                state.player.hp = 31.0;
                let vitals = &mut state.player.vitals;
                vitals.hunger = 9.0;
                vitals.thirst = 14.0;
                vitals.warmth = 12.0;
                vitals.sanity = 11.0;
                vitals
                    .ailments
                    .insert(sim::Ailment::Bleeding, config::seconds(20));
                let at = state.player.position - Vec3::Z * 6.0;
                state.phantom = Some(Phantom {
                    position: at,
                    ticks_left: 100,
                });
                let at = state.player.position + Vec3::new(1.2, 0.05, -2.8);
                state.flares.push(Flare {
                    position: at,
                    velocity: Vec3::ZERO,
                    ticks_left: config::FLARE_TICKS,
                });
            }
            Scene::Build | Scene::BuildBlocked => {
                let facing = near_ship(state, look, map);
                look.pitch = -0.42;
                if scene == Scene::BuildBlocked {
                    let at = state.player.position.xz() + facing * 3.2;
                    add_building(state, BuildingKind::SpikeTrap, at);
                    state.player.inventory.resources.clear();
                }
            }
            Scene::Pickups => {
                let facing = near_ship(state, look, map);
                let side = Vec2::new(-facing.y, facing.x);
                look.pitch = -0.25;
                let loots = (ResourceKind::ALL.into_iter())
                    .map(|kind| Loot::Resource { kind, amount: 1 })
                    .chain(
                        [SupplyKind::Flare, SupplyKind::Water]
                            .map(|kind| Loot::Supply { kind, amount: 1 }),
                    )
                    .chain([Loot::ShipPart(ShipPart::Sail)]);
                for (i, loot) in loots.enumerate() {
                    let across = side * ((i % 8) as f32 - 3.5) * 0.9;
                    let ahead = facing * (3.0 + 1.3 * (i / 8) as f32);
                    let at = state.player.position.xz() + ahead + across;
                    state.spawn_pickup(loot, ground(map, at));
                }
            }
            Scene::Swipe => boss(state, look, map, BossKind::WreckWarden, 6.0, |b| {
                *b = telegraph(BossAttack::Swipe, 12)
            }),
            Scene::Charge => boss(state, look, map, BossKind::WreckWarden, 11.0, |b| {
                *b = telegraph(BossAttack::Charge, 16)
            }),
            Scene::Slam => boss(state, look, map, BossKind::CoralGolem, 8.0, |b| {
                *b = telegraph(BossAttack::Slam, 20)
            }),
            Scene::Stagger => boss(state, look, map, BossKind::IslandLord, 6.0, |b| {
                *b = BossState::Stagger { ticks_left: 40 }
            }),
            Scene::Chop => work(state, look, map, NodeKind::Tree, 0.72, 2.0),
            Scene::Fell | Scene::Felled => work(state, look, map, NodeKind::Palm, 0.2, 2.1),
            Scene::Mine => work(state, look, map, NodeKind::Rock, 1.0, 2.1),
            Scene::IronOre => work(state, look, map, NodeKind::IronVein, 1.0, 2.4),
            Scene::CoalOre => work(state, look, map, NodeKind::CoalSeam, 0.85, 2.4),
            Scene::Forest | Scene::Shower => {
                let spots = (state.nodes.iter()).filter(|n| n.kind == NodeKind::Tree);
                let crowd = |at: Vec3| {
                    let near = state
                        .nodes
                        .iter()
                        .filter(|n| n.position.distance(at) < 14.0);
                    near.count()
                };
                let Some(at) = spots.map(|n| n.position).max_by_key(|at| crowd(*at)) else {
                    return;
                };
                let from = at.xz() + Vec2::new(1.8, 1.2);
                state.player.position = ground(map, from);
                state.player.grounded = true;
                *look = Camera::facing(state.player.position, ground(map, from + Vec2::X * 9.0));
                look.pitch = 0.02;
                if scene == Scene::Shower {
                    state.shower = rain();
                }
            }
            Scene::River => {
                // Of the widest river, a calm stretch above the beach.
                let calm = (map.rivers().iter())
                    .flat_map(|river| river.points.windows(25))
                    .filter(|p| p.iter().all(|p| !p.falls && p.level > 2.5))
                    .max_by(|a, b| a[0].half_width.total_cmp(&b[0].half_width));
                let Some(calm) = calm else { return };
                let (near, far) = (Vec2::from(calm[0].at), Vec2::from(calm[14].at));
                let aside = (far - near).normalize_or(Vec2::X).perp();
                stand(
                    state,
                    look,
                    map,
                    near + aside * (calm[0].half_width + 1.5),
                    far,
                );
                look.pitch = -0.14;
            }
            Scene::Waterfall => {
                let falls = (map.rivers().iter())
                    .flat_map(|river| river.points.windows(16).filter(|p| p[0].falls))
                    .filter(|p| p[1..].iter().all(|p| !p.falls));
                let height = |p: &&[worldgen::RiverPoint]| p[0].level - p[1].level;
                let Some(fall) = falls.max_by(|a, b| height(a).total_cmp(&height(b))) else {
                    return;
                };
                let foot = Vec2::from(fall[9].at);
                stand(state, look, map, foot, Vec2::from(fall[1].at));
                look.pitch = 0.16;
            }
            Scene::Peak | Scene::Snowfall => {
                let side = map.samples_per_side();
                let (top, _) = (map.samples().iter().enumerate())
                    .max_by(|a, b| a.1.total_cmp(b.1))
                    .expect("a map has samples");
                let at = Vec2::new(map.world_coord(top % side), map.world_coord(top / side));
                // The best view is from somewhere level with room in front.
                let from = (0..32)
                    .map(|i| at + Vec2::from_angle(i as f32 * FRAC_PI_8 / 2.0) * 90.0)
                    .filter(|at| map.river_at(at.x, at.y).is_none())
                    .filter(|at| map.height_at(at.x, at.y) > config::SNOW_LINE + 12.0)
                    .max_by(|a, b| {
                        let up = |at: &Vec2| map.normal_at(at.x, at.y)[1];
                        up(a).total_cmp(&up(b))
                    })
                    .unwrap_or(at);
                stand(state, look, map, from, at);
                look.pitch = 0.12;
                if scene == Scene::Snowfall {
                    look.pitch = 0.35;
                    state.shower = rain();
                }
            }
            Scene::Cavern => {
                let Some(plan) = sim::plans().iter().find(|plan| plan.cavern() == Some(0)) else {
                    return;
                };
                let entry = plan.mark(Mark::Entry);
                // Towards the vein with the best view.
                let doors = sim::Doors {
                    gate: true,
                    crack: true,
                };
                let vein = (state.nodes.iter())
                    .filter(|n| sim::plan_at(n.position).is_some_and(|p| p.cavern() == Some(0)))
                    .map(|n| n.position)
                    .filter(|at| plan.is_clear(entry.xz(), at.xz().lerp(entry.xz(), 0.3), doors))
                    .max_by(|a, b| a.distance(entry).total_cmp(&b.distance(entry)))
                    .unwrap_or(entry + Vec3::X);
                let from = vein.xz() + (entry.xz() - vein.xz()).normalize_or(Vec2::X) * 3.2;
                state.player.position = Vec3::new(from.x, plan.floor_at(from), from.y);
                state.player.grounded = true;
                state.player.light = Some(ToolKind::Torch);
                state.player.held = Some(ToolKind::Pickaxe);
                *look = Camera::facing(state.player.position, vein);
                look.pitch = -0.12;
            }
            Scene::CavernDoor => {
                let Some(mouth) = state.caverns.first().map(|at| at.xz()) else {
                    return;
                };
                let way = (state.shipyard.position.xz() - mouth).normalize_or(Vec2::X);
                stand(state, look, map, mouth + way * 8.0, mouth);
                look.pitch += 0.12;
            }
            Scene::Shrine => landmark(state, look, map, LandmarkKind::Shrine),
            Scene::Tower => landmark(state, look, map, LandmarkKind::Tower),
            Scene::OldCamp => landmark(state, look, map, LandmarkKind::Camp),
            Scene::StoneCircle => landmark(state, look, map, LandmarkKind::StoneCircle),
            Scene::Animals => {
                landmark(state, look, map, LandmarkKind::StoneCircle);
                let forward = Vec2::new(look.yaw.sin(), -look.yaw.cos());
                let at = state.player.position.xz();
                let eats = Mood::Graze { ticks_left: 900 };
                let runs = Mood::Flee { ticks_left: 300 };
                let warns = Mood::Threaten { ticks_left: 90 };
                for (kind, ahead, across, mood) in [
                    (AnimalKind::Deer, 6.4, -3.6, eats),
                    (AnimalKind::Goat, 7.6, -0.9, eats),
                    (AnimalKind::Bear, 6.6, 1.9, warns),
                    (AnimalKind::Wolf, 5.0, 4.2, runs),
                    (AnimalKind::Boar, 4.2, -2.3, warns),
                    (AnimalKind::Alligator, 3.9, 1.0, warns),
                    (AnimalKind::Fox, 2.9, -0.9, runs),
                    (AnimalKind::Rabbit, 2.3, 0.0, eats),
                ] {
                    let id = state.allocate_id();
                    let place = at + forward * ahead + forward.perp() * across;
                    state.animals.push(Animal {
                        id,
                        kind,
                        position: ground(map, place),
                        facing: Vec2::from_angle(0.5 + across * 0.4).rotate(-forward.perp()),
                        hp: 1.0,
                        mood,
                        home: None,
                    });
                }
                look.pitch = -0.18;
            }
            Scene::Reef => {
                dive(state, look, map, 4.5);
            }
            Scene::Shark => {
                let ahead = dive(state, look, map, 8.0);
                for (kind, far, across, up, mood) in [
                    (
                        AnimalKind::Shark,
                        6.0,
                        0.8,
                        2.1,
                        Mood::Threaten { ticks_left: 300 },
                    ),
                    (
                        AnimalKind::Turtle,
                        3.4,
                        -1.7,
                        1.0,
                        Mood::Flee { ticks_left: 300 },
                    ),
                ] {
                    let id = state.allocate_id();
                    let to = ahead * far + ahead.perp() * across;
                    let position = state.player.position + Vec3::new(to.x, up, to.y);
                    state.animals.push(Animal {
                        id,
                        kind,
                        position,
                        facing: Vec2::from_angle(0.7).rotate(-ahead.perp()),
                        hp: 1.0,
                        mood,
                        home: None,
                    });
                }
                look.pitch = 0.0;
            }
            Scene::Village => {
                folk(state, look, map, LandmarkKind::Village, [1.8, -14.5]);
                for folk in &mut state.animals {
                    folk.mood = Mood::Graze { ticks_left: 300 };
                }
            }
            Scene::Ambush => {
                folk(state, look, map, LandmarkKind::Village, [1.2, -9.0]);
                let (at, ahead) = (state.player.position.xz(), look.forward().xz().normalize());
                state.animals.truncate(5);
                for (folk, (far, across, mood)) in state.animals.iter_mut().zip([
                    (2.5, -0.7, Mood::Strike { ticks_left: 30 }),
                    (4.0, 1.5, Mood::Charge { ticks_left: 9 }),
                    (6.5, -2.4, Mood::Strike { ticks_left: 27 }),
                    (7.2, 3.1, Mood::Charge { ticks_left: 9 }),
                    (4.6, 0.3, Mood::Strike { ticks_left: 45 }),
                ]) {
                    folk.position = ground(map, at + ahead * far + ahead.perp() * across);
                    folk.facing = (at - folk.position.xz()).normalize();
                    folk.mood = mood;
                }
                state.player.held = Some(ToolKind::Spear);
            }
            Scene::Beacon | Scene::BeaconLit => {
                folk(state, look, map, LandmarkKind::Beacon, [2.0, -9.5]);
                if scene == Scene::BeaconLit {
                    state.animals.clear();
                    for landmark in &mut state.landmarks {
                        landmark.searched |= landmark.kind == LandmarkKind::Beacon;
                    }
                }
            }
            Scene::SunkenShip => {
                let kind = LandmarkKind::SunkenShip;
                let Some(wreck) = state.landmarks.iter().find(|l| l.kind == kind).copied() else {
                    return;
                };
                let from = wreck.place([4.5, -7.0]);
                let at = ground(map, from) + Vec3::Y * 1.2;
                float(state, at);
                *look = Camera::facing(at, wreck.position);
                look.pitch = -0.12;
            }
            Scene::Departure => {
                state.shipyard.installed.extend(ShipPart::ALL);
                state.shipyard.hp = config::SHIP_MAX_HP * 0.7;
                state.run = RunState::Departing {
                    ticks_left: config::DEPARTURE_TICKS / 2,
                };
                near_ship(state, look, map);
            }
            Scene::Drowning => {
                // Along the line out to sea until the water is deep enough.
                let out = state.shipyard.position.xz().normalize_or(Vec2::X);
                let mut at = state.shipyard.position.xz();
                while map.height_at(at.x, at.y) > -1.0 && at.length() < 900.0 {
                    at += out;
                }
                state.player.position = ground(map, at);
                state.player.breath_ticks = config::BREATH_TICKS / 3;
                // High tide.
                state.tick = u64::from(config::TIDE_PERIOD_TICKS / 4);
                state.day_night.elapsed_ticks = config::TIDE_PERIOD_TICKS / 4;
                *look = Camera::facing(state.player.position, state.shipyard.position);
            }
        }
    });
    // What the rules would report, and how many seconds ago.
    let gesture = match scene {
        Scene::Meal => Some((GameEvent::SupplyUsed(SupplyKind::Meal), 0.80)),
        Scene::Roast => Some((GameEvent::SupplyUsed(SupplyKind::Roast), 0.80)),
        Scene::Water => Some((GameEvent::SupplyUsed(SupplyKind::Water), 0.95)),
        Scene::Tonic => Some((GameEvent::SupplyUsed(SupplyKind::Tonic), 0.60)),
        Scene::Bandage => Some((GameEvent::SupplyUsed(SupplyKind::Bandage), 1.30)),
        Scene::Hammer => Some((GameEvent::ShipRepaired, 0.40)),
        Scene::Take => Some((GameEvent::LandmarkSearched(LandmarkKind::Camp), 0.28)),
        Scene::Scoop => Some((GameEvent::Drank, 0.90)),
        Scene::Throw => Some((GameEvent::FlareThrown, 0.10)),
        _ => None,
    };
    if let Some((event, seconds)) = gesture {
        let input = sim::PlayerInput {
            yaw: -session.view(map).yaw,
            ..Default::default()
        };
        session.report(event);
        session.rehearse(&input, (seconds / config::TICK_SECONDS) as u32, map);
    }
    // Strikes for real, and stops at the moment worth seeing.
    let ticks = match scene {
        Scene::Chop | Scene::Mine | Scene::CoalOre => 2 * config::ATTACK_TICKS - 14,
        Scene::Fell => config::ATTACK_TICKS + 76,
        Scene::Felled => config::ATTACK_TICKS + 200,
        Scene::Thrust | Scene::Punch => config::ATTACK_TICKS - config::ATTACK_HIT_TICKS_LEFT + 1,
        Scene::Shoot => 14,
        Scene::Club | Scene::Machete | Scene::Slash => {
            let attack =
                (session.state().player.held).map_or(ToolKind::Axe.attack(), ToolKind::attack);
            attack.ticks - attack.hits_at + 1
        }
        Scene::BowDrawn => {
            let attack = ToolKind::Bow.attack();
            attack.ticks - attack.hits_at - 3
        }
        _ => 0,
    };
    if ticks > 0 {
        let yaw = -session.view(map).yaw;
        for tick in 0..ticks {
            let input = sim::PlayerInput {
                yaw,
                attack: tick < 2 * config::ATTACK_TICKS
                    && scene != Scene::Fell
                    && scene != Scene::Felled
                    || tick < config::ATTACK_TICKS,
                ..Default::default()
            };
            session.rehearse(&input, 1, map);
        }
    }
    let moving = match scene {
        Scene::Swim => Some((1.0, 200)),
        Scene::Wade => Some((0.6, 60)),
        _ => None,
    };
    if let Some((forwards, ticks)) = moving {
        let input = sim::PlayerInput {
            yaw: -session.view(map).yaw,
            movement: Vec2::new(0.0, forwards),
            ..Default::default()
        };
        session.rehearse(&input, ticks, map);
    }
    match scene {
        Scene::Build | Scene::BuildBlocked => session.hold_up(BuildingKind::Fence),
        Scene::Blueprints => session.hold_up(BuildingKind::Roof),
        Scene::BookPack => session.open_book(Chapter::Pack),
        Scene::BookHouse => session.open_book(Chapter::House),
        Scene::BookFood => session.open_book(Chapter::Food),
        _ => {}
    }
}

/// Puts the player into a lair, at a place given in tiles, with a view of another one.
fn inside(
    state: &mut GameState,
    look: &mut Camera,
    zone: Zone,
    at: (f32, f32),
    towards: (f32, f32),
) {
    let Some(plan) = sim::plan(zone) else { return };
    let place = |(x, z): (f32, f32)| {
        let at = plan.origin() + Vec2::new(x, z) * sim::TILE;
        Vec3::new(at.x, plan.floor_at(at), at.y)
    };
    for lair in &mut state.lairs {
        lair.open = true;
    }
    state.player.position = place(at);
    state.player.grounded = true;
    state.player.light = Some(ToolKind::Torch);
    *look = Camera::facing(state.player.position, place(towards));
    look.pitch = -0.05;
}

fn lair_boss(state: &mut GameState, index: usize, at: (f32, f32), doing: BossState) {
    let zone = state.bosses[index].kind.zone();
    let Some(plan) = sim::plan(zone) else { return };
    let at = plan.origin() + Vec2::new(at.0, at.1) * sim::TILE;
    let boss = &mut state.bosses[index];
    boss.position = Vec3::new(at.x, plan.floor_at(at), at.y);
    boss.facing = (state.player.position.xz() - at).normalize_or(Vec2::X);
    boss.state = doing;
}

fn rain() -> Shower {
    Shower::Falling {
        ticks_left: config::seconds(60),
    }
}

/// Under water.
fn float(state: &mut GameState, at: Vec3) {
    state.player.position = at;
    state.player.grounded = false;
    state.player.swimming = true;
    state.player.light = None;
}

/// Above the thickest part of a reef near the ship where the water is about this deep. Returns
/// the direction of the view.
fn dive(state: &mut GameState, look: &mut Camera, map: &Heightmap, deep: f32) -> Vec2 {
    let ship = state.shipyard.position.xz();
    let places = (-60..=60).flat_map(|x| (-60..=60).map(move |z| Vec2::new(x as f32, z as f32)));
    let thick = |at: Vec2| {
        (0..12)
            .map(|i| at + Vec2::from_angle(i as f32 * 0.52) * (1.5 + i as f32 * 0.4))
            .filter(|at| crate::meadow::on_reef(ground(map, *at)))
            .count()
    };
    let at = (places.map(|offset| ship + offset * 5.0))
        .filter(|at| (map.height_at(at.x, at.y) + deep).abs() < 0.7)
        .max_by_key(|at| (thick(*at), Reverse((at.distance(ship) * 10.0) as u32)));
    let at = at.unwrap_or(ship);
    let ahead = (0..16)
        .map(|i| Vec2::from_angle(i as f32 * FRAC_PI_8))
        .max_by_key(|way| thick(at + *way * 5.0))
        .unwrap_or(Vec2::X);
    let from = ground(map, at - ahead * 2.0) + Vec3::Y * 0.4;
    float(state, from);
    *look = Camera::facing(from, from + Vec3::new(ahead.x, 0.0, ahead.y));
    look.pitch = -0.18;
    ahead
}

/// In front of an old place.
/// In front of a place where somebody lives, with all of them at home.
fn folk(
    state: &mut GameState,
    look: &mut Camera,
    map: &Heightmap,
    kind: LandmarkKind,
    from: [f32; 2],
) {
    let Some(index) = state.landmarks.iter().position(|l| l.kind == kind) else {
        return;
    };
    let mark = state.landmarks[index];
    stand(state, look, map, mark.place(from), mark.place([0.0, 1.0]));
    look.pitch += 0.08;
    for (slot, &kind) in mark.kind.folk().iter().enumerate() {
        let id = state.allocate_id();
        let angle = (slot as f32 + 0.5) * std::f32::consts::TAU / mark.kind.folk().len() as f32;
        let out = Vec2::from_angle(angle) * mark.kind.ring();
        let position = ground(map, mark.position.xz() + out);
        state.animals.push(Animal {
            id,
            kind,
            position,
            facing: (state.player.position - position).xz().normalize(),
            hp: kind.spec().max_hp,
            mood: Mood::Threaten { ticks_left: 90 },
            home: Some(sim::Home {
                landmark: index as u32,
                slot: slot as u32,
            }),
        });
    }
}

fn landmark(state: &mut GameState, look: &mut Camera, map: &Heightmap, kind: LandmarkKind) {
    let Some(landmark) = state.landmarks.iter().find(|l| l.kind == kind).copied() else {
        return;
    };
    let from = landmark.place([2.5, -10.0]);
    stand(state, look, map, from, landmark.place([0.0, 2.0]));
    look.pitch += 0.10;
}

fn door(state: &mut GameState, look: &mut Camera, map: &Heightmap, index: usize) {
    let to = state.lairs[index].entrance.xz();
    let way = (state.shipyard.position.xz() - to).normalize_or(Vec2::X);
    let from = to + Vec2::from_angle(0.35).rotate(way) * 8.5;
    stand(state, look, map, from, to);
    look.pitch += 0.12;
}

/// Puts the player in front of the nearest tree or rock of a kind, with the right tool. `left` is
/// its health as a share.
fn work(
    state: &mut GameState,
    look: &mut Camera,
    map: &Heightmap,
    kind: NodeKind,
    left: f32,
    distance: f32,
) {
    let ship = state.shipyard.position;
    let nodes = state.nodes.iter().filter(|n| n.kind == kind);
    let Some(at) =
        (nodes.map(|n| n.position)).min_by(|a, b| a.distance(ship).total_cmp(&b.distance(ship)))
    else {
        return;
    };
    // From above, with the light, wherever nothing stands in the way.
    let from = (0..16)
        .map(|i| at.xz() + Vec2::from_angle(i as f32 * FRAC_PI_8) * distance)
        .min_by_key(|from| {
            let crowd = state
                .nodes
                .iter()
                .filter(|n| n.position.xz().distance(*from) < 4.0);
            crowd.count() * 100 + ((map.height_at(from.x, from.y) - at.y).abs() * 20.0) as usize
        })
        .unwrap_or(at.xz());
    state.player.position = ground(map, from);
    state.player.grounded = true;
    *look = Camera::facing(state.player.position, at);
    look.pitch = -0.32;
    (state.nodes).retain(|n| n.position == at || n.position.xz().distance(from) > 1.8);
    for node in &mut state.nodes {
        if node.position == at {
            node.hp = left * kind.max_hp();
        }
    }
    state.player.held = Some(match kind {
        NodeKind::Palm | NodeKind::Tree | NodeKind::Wreck => ToolKind::Axe,
        NodeKind::Rock | NodeKind::IronVein | NodeKind::CoalSeam => ToolKind::Pickaxe,
    });
    state.player.light = None;
}

fn telegraph(attack: BossAttack, ticks_left: u32) -> BossState {
    BossState::Telegraph { attack, ticks_left }
}

/// Where the sea is this deep now, straight out from the ship.
fn offshore(state: &GameState, map: &Heightmap, deep: f32) -> Vec2 {
    let out = state.shipyard.position.xz().normalize_or(Vec2::X);
    let mut at = state.shipyard.position.xz();
    while map.height_at(at.x, at.y) > state.tide_level() - deep && at.length() < 900.0 {
        at += out * 0.5;
    }
    at
}

/// A house of two by two modules with a roof. What is not `done`, by kind and place, is still a
/// blueprint, and each has got more than the one before.
fn house(
    state: &mut GameState,
    look: &mut Camera,
    map: &Heightmap,
    done: impl Fn(BuildingKind, f32, f32) -> bool,
) {
    use BuildingKind::{Bed, Campfire, Door, Foundation, Gable, Roof, StoneWall, Wall, WindowWall};
    use std::f32::consts::{FRAC_PI_2, PI};
    let ship = state.shipyard.position.xz();
    let inland = (-ship).normalize_or(Vec2::X);
    let middle = ship + inland * 26.0;
    let from = middle + Vec2::from_angle(0.55).rotate(-inland) * 9.0;
    stand(state, look, map, from, middle);
    look.pitch = 0.10;
    state.player.light = None;
    let high = (-3..=3)
        .flat_map(|x| (-3..=3).map(move |z| middle + Vec2::new(x as f32, z as f32)))
        .map(|at| map.height_at(at.x, at.y))
        .fold(f32::MIN, f32::max);
    let whole = Spot {
        middle,
        base: Some(high + 0.10),
        yaw: inland.x.atan2(inland.y),
    };
    let (floor, eaves) = (config::FOUNDATION, config::FOUNDATION + config::STOREY);
    let mut late = 0;
    for (kind, right, back, up, turn) in [
        (Foundation, -1.5, -1.5, 0.0, 0.0),
        (Foundation, 1.5, -1.5, 0.0, 0.0),
        (Foundation, -1.5, 1.5, 0.0, 0.0),
        (Foundation, 1.5, 1.5, 0.0, 0.0),
        (Door, -1.5, -3.0, floor, 0.0),
        (Wall, 1.5, -3.0, floor, 0.0),
        (WindowWall, 3.0, -1.5, floor, FRAC_PI_2),
        (Wall, 3.0, 1.5, floor, FRAC_PI_2),
        (WindowWall, -3.0, -1.5, floor, FRAC_PI_2),
        (Wall, -3.0, 1.5, floor, FRAC_PI_2),
        (StoneWall, -1.5, 3.0, floor, 0.0),
        (Wall, 1.5, 3.0, floor, 0.0),
        (Gable, 3.0, -1.5, eaves, -FRAC_PI_2),
        (Gable, 3.0, 1.5, eaves, FRAC_PI_2),
        (Gable, -3.0, -1.5, eaves, -FRAC_PI_2),
        (Gable, -3.0, 1.5, eaves, FRAC_PI_2),
        (Roof, -1.5, -1.5, eaves, PI),
        (Roof, 1.5, -1.5, eaves, PI),
        (Roof, -1.5, 1.5, eaves, 0.0),
        (Roof, 1.5, 1.5, eaves, 0.0),
        (Bed, 2.0, 1.4, floor, 0.0),
        (Campfire, 0.0, -6.0, f32::NAN, 0.0),
    ] {
        let spot = Spot {
            middle: whole.place(Vec2::new(right, back)),
            base: whole
                .base
                .map(|base| base + up)
                .filter(|base| !base.is_nan()),
            yaw: whole.yaw + turn,
        };
        let id = state.allocate_id();
        if done(kind, right, back) {
            state.buildings.push(Building {
                id,
                kind,
                spot,
                hp: kind.spec().max_hp,
                condition: if kind == Campfire {
                    Condition::Active {
                        ticks_left: config::seconds(200),
                    }
                } else {
                    Condition::Ready
                },
            });
        } else {
            late += 1;
            let share = |amount: u32| (amount * late).div_ceil(6);
            state.blueprints.push(Blueprint {
                id,
                kind,
                spot,
                delivered: (kind.spec().cost.iter())
                    .map(|(_, amount)| share(*amount).min(*amount))
                    .collect(),
            });
        }
    }
}

/// In the forest at night, with creatures that lie in wait, circle, spit and guard.
fn prowlers(state: &mut GameState, look: &mut Camera, map: &Heightmap, scene: Scene) {
    let ship = state.shipyard.position.xz();
    // A tree with room in front of it, and another one not far away.
    let trees: Vec<(usize, Vec3)> = (state.nodes.iter().enumerate())
        .filter(|(_, node)| node.kind == NodeKind::Tree && node.hp > 0.0)
        .map(|(i, node)| (i, node.position))
        .collect();
    let crowd = |at: Vec2, far: f32| {
        (trees.iter())
            .filter(|(_, tree)| tree.xz().distance(at) < far)
            .count()
    };
    let chosen = (trees.iter().copied())
        .filter(|(_, at)| at.xz().distance(ship) < 260.0 && crowd(at.xz(), 24.0) >= 5)
        .filter(|(_, at)| map.normal_at(at.x, at.z)[1] > 0.985)
        .min_by_key(|(_, at)| 100 * crowd(at.xz(), 5.0) + 99 - crowd(at.xz(), 24.0).min(99));
    let Some((node, tree)) = chosen else { return };
    let from = (0..16)
        .map(|i| tree.xz() + Vec2::from_angle(i as f32 * FRAC_PI_8) * 6.5)
        .min_by(|a, b| {
            let rise = |at: &Vec2| (map.height_at(at.x, at.y) - tree.y).abs();
            rise(a).total_cmp(&rise(b))
        })
        .expect("there are sixteen");
    state.player.position = ground(map, from);
    state.player.grounded = true;
    state.player.light = Some(ToolKind::Torch);
    *look = Camera::facing(state.player.position, tree);
    look.pitch = 0.10;
    let ahead = (tree.xz() - from).normalize_or(Vec2::X);
    let side = ahead.perp();
    let trunk = NodeKind::Tree.radius() + config::BODY_RADIUS + 0.02;
    let mut add = |kind, at: Vec3, stance, velocity| {
        let id = state.allocate_id();
        let mut enemy = Enemy::new(id, kind, at);
        enemy.stance = stance;
        enemy.velocity = velocity;
        enemy.facing = (from - at.xz()).normalize_or(Vec2::X);
        state.enemies.push(enemy);
    };
    let clings = tree.xz() - (ahead + side * 0.6).normalize() * trunk;
    if scene == Scene::Pounce {
        let at = Vec3::new(from.x, tree.y + 2.6, from.y) + (ahead * 3.2).extend(0.0).xzy();
        let stance = Stance::Strike {
            strike: Strike::Pounce,
            ticks_left: 30,
            landed: false,
        };
        let down = Vec3::new(-ahead.x * 7.0, -3.0, -ahead.y * 7.0);
        add(EnemyKind::Crawler, at, stance, down);
        return;
    }
    let perch = Stance::Perch {
        node: node as u32,
        ticks_left: 200,
    };
    let up = Vec3::new(clings.x, tree.y + 2.9, clings.y);
    add(EnemyKind::Crawler, up, perch, Vec3::ZERO);
    let calm = Vec3::ZERO;
    let at = |far: f32, across: f32| ground(map, from + ahead * far + side * across);
    let spits = Stance::Windup {
        strike: Strike::Spit,
        ticks_left: 6,
    };
    add(EnemyKind::Crawler, at(6.8, -2.6), spits, calm);
    let circles = Stance::Circle {
        ticks_left: 90,
        left: true,
    };
    add(EnemyKind::Crawler, at(4.6, 2.8), circles, calm);
    let guards = Stance::Guard { ticks_left: 30 };
    add(EnemyKind::Brute, at(4.4, -1.1), guards, calm);
    let gob = at(3.6, -0.9) + Vec3::Y * 1.5;
    state.spits.push(sim::Spit {
        position: gob,
        velocity: Vec3::new(-ahead.x, 0.1, -ahead.y) * 9.0,
        ticks_left: 60,
    });
}

/// Something of everything, as in the middle of a game.
fn supplies(state: &mut GameState) {
    let inventory = &mut state.player.inventory;
    for (kind, amount) in [
        (ResourceKind::Wood, 23),
        (ResourceKind::Stone, 9),
        (ResourceKind::Fiber, 14),
        (ResourceKind::Scrap, 6),
        (ResourceKind::Rope, 5),
        (ResourceKind::Canvas, 3),
        (ResourceKind::Resin, 4),
        (ResourceKind::Plank, 8),
        (ResourceKind::Iron, 2),
        (ResourceKind::Nails, 7),
        (ResourceKind::PhosphorGland, 2),
    ] {
        inventory.resources.insert(kind, amount);
    }
    for (tool, tier) in [
        (ToolKind::Axe, ToolTier::Stone),
        (ToolKind::Pickaxe, ToolTier::Metal),
        (ToolKind::Spear, ToolTier::Metal),
        (ToolKind::Hammer, ToolTier::Metal),
        (ToolKind::Torch, ToolTier::Wood),
    ] {
        inventory.tools.insert(tool, tier);
    }
    inventory.supplies.insert(SupplyKind::Meal, 3);
    inventory.supplies.insert(SupplyKind::Bandage, 2);
    inventory.gear.insert(Gear::Compass);
    state.player.held = Some(ToolKind::Spear);
}

fn ground(map: &Heightmap, at: Vec2) -> Vec3 {
    Vec3::new(at.x, map.height_at(at.x, at.y), at.y)
}

/// Stands the player inland of the ship with a view of it. Returns the direction of the view.
fn near_ship(state: &mut GameState, look: &mut Camera, map: &Heightmap) -> Vec2 {
    let ship = state.shipyard.position.xz();
    let inland = (-ship).normalize_or(Vec2::X);
    stand(state, look, map, ship + inland * 11.0, ship);
    -inland
}

fn stand(state: &mut GameState, look: &mut Camera, map: &Heightmap, at: Vec2, towards: Vec2) {
    state.player.position = ground(map, at);
    state.player.grounded = true;
    *look = Camera::facing(state.player.position, ground(map, towards));
    // Nothing in the way of the view.
    let middle = (at + towards) / 2.0;
    let radius = at.distance(towards) / 2.0 + 3.0;
    (state.nodes).retain(|node| node.position.xz().distance(middle) > radius);
}

/// Puts the player in front of a boss, which turns to the side so that its marks show.
fn boss(
    state: &mut GameState,
    look: &mut Camera,
    map: &Heightmap,
    kind: BossKind,
    distance: f32,
    change: impl FnOnce(&mut BossState),
) {
    state.shipyard.installed.insert(ShipPart::Rudder);
    let index = BossKind::ALL.iter().position(|k| *k == kind).unwrap();
    let home = state.bosses[index].position.xz();
    // From the side with the least difference in height, for a clear view.
    let flattest = (0..16)
        .map(|i| home + Vec2::from_angle(i as f32 * FRAC_PI_8) * distance)
        .min_by(|a, b| {
            let rise =
                |at: &Vec2| (map.height_at(at.x, at.y) - map.height_at(home.x, home.y)).abs();
            rise(a).total_cmp(&rise(b))
        })
        .unwrap();
    stand(state, look, map, flattest, home);
    look.pitch = -0.22;
    let towards = (flattest - home).normalize();
    let boss = &mut state.bosses[index];
    boss.facing = Vec2::from_angle(0.6).rotate(towards);
    boss.hp *= 0.4;
    change(&mut boss.state);
}

fn add_building(state: &mut GameState, kind: BuildingKind, at: Vec2) {
    let cell = GridCell::containing(at.x, at.y);
    let id = state.allocate_id();
    // Walls stand across the way to the player.
    let way = (at - state.player.position.xz()).abs();
    state.buildings.push(Building {
        id,
        kind,
        spot: Spot::of_cell(cell, u8::from(way.x > way.y)),
        hp: kind.spec().max_hp,
        condition: if matches!(kind, BuildingKind::Campfire | BuildingKind::Generator) {
            Condition::Active {
                ticks_left: config::seconds(200),
            }
        } else {
            Condition::Ready
        },
    });
}

/// A ring of palisades around a fire in the middle of the night, like the picture that the look
/// of the game follows.
fn camp(state: &mut GameState, look: &mut Camera, map: &Heightmap) {
    let facing = -near_ship(state, look, map);
    let ship = state.shipyard.position.xz();
    // The player looks inland over the camp.
    stand(state, look, map, ship + facing * 7.0, ship + facing * 30.0);
    look.pitch = -0.10;
    let side = Vec2::new(-facing.y, facing.x);
    let player = state.player.position.xz();
    for (kind, ahead, across) in [
        (BuildingKind::Campfire, 5.0, -1.5),
        (BuildingKind::Fence, 9.0, -7.0),
        (BuildingKind::Fence, 10.0, -5.0),
        (BuildingKind::Fence, 11.0, -3.0),
        (BuildingKind::Fence, 11.0, 3.0),
        (BuildingKind::Fence, 10.0, 5.0),
        (BuildingKind::Fence, 8.0, 7.0),
        (BuildingKind::ThornFence, 12.0, -1.0),
        (BuildingKind::ThornFence, 12.0, 1.0),
        (BuildingKind::Torch, 9.0, -2.6),
        (BuildingKind::Torch, 8.5, 4.4),
        (BuildingKind::SpikeTrap, 14.5, 0.0),
    ] {
        add_building(state, kind, player + facing * ahead + side * across);
    }
    for (i, (kind, ahead, across)) in [
        (EnemyKind::Crawler, 7.0, 1.2),
        (EnemyKind::Crawler, 15.0, -3.4),
        (EnemyKind::Brute, 15.0, 3.0),
        (EnemyKind::Crawler, 17.0, 0.4),
        (EnemyKind::Brute, 18.0, -6.0),
        (EnemyKind::Crawler, 19.0, 6.0),
        (EnemyKind::Crawler, 16.0, -9.0),
        (EnemyKind::Crawler, 20.0, 9.0),
    ]
    .into_iter()
    .enumerate()
    {
        let id = state.allocate_id();
        let position = ground(map, player + facing * ahead + side * across);
        let mut enemy = Enemy::new(id, kind, position);
        if i == 0 {
            enemy.stance = Stance::Windup {
                strike: kind.plain_strike(),
                ticks_left: 8,
            };
        }
        state.enemies.push(enemy);
    }
    state.shipyard.installed.insert(ShipPart::Rudder);
    state.player.light = Some(ToolKind::Torch);
    state.player.hp = 82.0;
    state.player.stamina = 75.0;
}

fn workshop(state: &mut GameState, look: &mut Camera, map: &Heightmap) {
    let facing = near_ship(state, look, map);
    let side = Vec2::new(-facing.y, facing.x);
    look.pitch = -0.24;
    let player = state.player.position.xz();
    for (i, kind) in BuildingKind::ALL.into_iter().enumerate() {
        let across = side * ((i % 6) as f32 - 2.5) * 2.6;
        let ahead = facing * (4.0 + 3.0 * (i / 6) as f32);
        add_building(state, kind, player + ahead + across);
    }
}
