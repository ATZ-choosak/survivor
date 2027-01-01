//! Decides what there is to hear, by comparing the game with how it was a frame ago. Knows
//! nothing about devices or files.

use glam::{Vec3, Vec3Swizzles};
use sim::{
    AnimalKind, BossAttack, BossKind, BossState, DayPhase, EnemyKind, EntityId, GameEvent,
    GameState, Mood, NodeKind, PlayerAction, Recipe, ResourceKind, Stance, Strike, SupplyKind,
    Target, ToolKind, ToolTier, config,
};
use worldgen::Heightmap;

use super::{Chance, sound::Sound};

/// Metres between two steps, walking and running.
const STRIDE: (f32, f32) = (2.0, 2.6);
/// Below this the beach is sand; grass starts higher up.
const SAND: f32 = 4.5;
/// Steeper ground than this is rock.
const ROCK_SLOPE: f32 = 0.85;
/// Whoever moves further than this in a frame has gone through a door.
const JUMP: f32 = 4.0;

/// One sound to play now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cue {
    pub sound: Sound,
    /// `None` for what is in the head of the player.
    pub place: Option<Vec3>,
    pub volume: f32,
    pub pitch: f32,
}

/// What was known about somebody a frame ago.
#[derive(Debug, Clone, Copy)]
struct Known {
    id: EntityId,
    kind: EnemyKind,
    at: Vec3,
    /// Metres since the last step.
    walked: f32,
    cooldown: u32,
    /// Seconds until it growls again.
    quiet: f32,
    seen: bool,
}

/// An animal that has shown its teeth.
#[derive(Debug, Clone, Copy)]
struct Beast {
    id: EntityId,
    /// Seconds until it growls again.
    quiet: f32,
    seen: bool,
}

#[derive(Debug, Clone, Copy)]
struct KnownBoss {
    at: Vec3,
    walked: f32,
    state: BossState,
    /// Seconds in which it does not roar again.
    hoarse: f32,
}

#[derive(Debug, Clone, Copy)]
struct Body {
    at: Vec3,
    walked: f32,
    grounded: bool,
    swimming: bool,
    /// Speed downwards while in the air.
    falling: f32,
    attack: Option<u32>,
    bolts: u32,
    exhausted: bool,
}

#[derive(Debug, Default)]
pub struct Ears {
    body: Option<Body>,
    enemies: Vec<Known>,
    bosses: Vec<KnownBoss>,
    beasts: Vec<Beast>,
    /// Where the last tree or rock was struck.
    struck: Vec3,
    /// Seconds until these may be heard again.
    hurt: f32,
    pant: f32,
    heart: f32,
    bell: f32,
    /// Until the next beat of the drums in a village, and how many there were.
    drum: f32,
    beats: u32,
    /// Until something stirs in a cave again.
    mutter: f32,
}

impl Ears {
    pub fn listen(
        &mut self,
        state: &GameState,
        events: &[GameEvent],
        map: &Heightmap,
        seconds: f32,
        chance: &mut Chance,
        cues: &mut Vec<Cue>,
    ) {
        for wait in [
            &mut self.hurt,
            &mut self.pant,
            &mut self.heart,
            &mut self.bell,
            &mut self.drum,
            &mut self.mutter,
        ] {
            *wait -= seconds;
        }
        // First the events, while the places of those who just died are still known.
        for event in events {
            self.react(event, state, map, cues);
        }
        self.player(state, map, cues);
        self.creatures(state, seconds, chance, cues);
        self.lords(state, seconds, cues);
        self.beasts(state, seconds, chance, cues);
        if state.below().is_none() {
            self.dread(state, chance, cues);
        }
    }

    /// Drums in the villages, and what is heard in front of a cave.
    fn dread(&mut self, state: &GameState, chance: &mut Chance, cues: &mut Vec<Cue>) {
        let me = state.player.position;
        if self.drum <= 0.0 {
            let drummers = (state.animals.iter())
                .filter(|folk| folk.kind == AnimalKind::Shaman)
                .filter_map(|folk| state.landmarks.get(folk.home?.landmark as usize));
            let near = drummers.min_by(|a, b| {
                let away = |mark: &sim::Landmark| mark.position.distance_squared(me);
                away(a).total_cmp(&away(b))
            });
            self.drum = 1.0;
            if let Some(village) = near {
                // Two quick ones, then a pause.
                self.beats = (self.beats + 1) % 3;
                let (wait, volume, pitch) = match self.beats {
                    0 => (1.15, 1.5, 0.62),
                    1 => (0.24, 1.0, 0.85),
                    _ => (0.46, 1.2, 0.74),
                };
                self.drum = wait;
                cues.push(Cue {
                    volume,
                    pitch,
                    ..at(Sound::BruteStep, me + (village.position - me) * 0.45)
                });
            }
        }
        if self.mutter <= 0.0 {
            let mouths = state.lairs.iter().map(|lair| lair.entrance);
            let near = (mouths.chain(state.caverns.iter().copied()))
                .map(|mouth| (mouth, mouth.distance(me)))
                .filter(|(_, away)| *away < 24.0)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            self.mutter = 1.0;
            if let Some((mouth, _)) = near {
                self.mutter = 6.0 + 7.0 * chance.roll();
                let (sound, pitch) = if chance.roll() < 0.5 {
                    (Sound::BruteGrowl, 0.5)
                } else {
                    (Sound::CrawlerGrowl, 0.45)
                };
                cues.push(Cue {
                    volume: 0.7,
                    pitch,
                    ..at(sound, mouth + Vec3::Y)
                });
            }
        }
    }

    fn react(
        &mut self,
        event: &GameEvent,
        state: &GameState,
        map: &Heightmap,
        cues: &mut Vec<Cue>,
    ) {
        let me = state.player.position + Vec3::Y;
        match event {
            GameEvent::Damaged { target, amount } => self.blow(*target, *amount, state, map, cues),
            GameEvent::NodeStruck { index } => {
                let Some(node) = state.nodes.get(*index) else {
                    return;
                };
                self.struck = node.position + Vec3::Y;
                let sound = match node.kind {
                    NodeKind::Palm | NodeKind::Tree | NodeKind::Wreck => Sound::Chop,
                    NodeKind::Rock | NodeKind::IronVein | NodeKind::CoalSeam => Sound::Mine,
                };
                cues.push(at(sound, self.struck));
            }
            GameEvent::Harvested(kind) => {
                let sound = match kind {
                    NodeKind::Palm | NodeKind::Tree => Sound::TreeFall,
                    NodeKind::Wreck => Sound::WoodBreak,
                    NodeKind::Rock | NodeKind::IronVein | NodeKind::CoalSeam => Sound::RockBreak,
                };
                cues.push(at(sound, self.struck));
            }
            GameEvent::Gathered(_) => cues.push(Cue {
                volume: 1.5,
                ..at(Sound::StepGrass, me)
            }),
            GameEvent::ToolBroke(_) => cues.push(at(Sound::ToolBreak, me)),
            GameEvent::EnemyDefeated { id, kind } => {
                if let Some(known) = self.enemies.iter().find(|known| known.id == *id) {
                    let sound = match kind {
                        EnemyKind::Crawler => Sound::CrawlerDie,
                        EnemyKind::Brute => Sound::BruteDie,
                    };
                    cues.push(at(sound, known.at));
                }
            }
            GameEvent::BuildingDestroyed { .. } => {
                // It is gone already, but whoever did it stands next to it.
                cues.push(at(Sound::WoodBreak, self.struck));
            }
            GameEvent::BossDefeated(kind) => {
                if let Some(boss) = state.bosses.iter().find(|boss| boss.kind == *kind) {
                    cues.push(Cue {
                        pitch: voice(*kind),
                        ..at(Sound::BossDie, boss.position + Vec3::Y)
                    });
                }
            }
            GameEvent::BossStalks(_) => cues.push(inside(Sound::Stalked)),
            GameEvent::PhaseChanged { phase, .. } => cues.push(inside(match phase {
                DayPhase::Day => Sound::Dawn,
                DayPhase::Night => Sound::Nightfall,
            })),
            GameEvent::WaveStarted { .. } | GameEvent::DepartureStarted => {
                cues.push(inside(Sound::WaveHorn));
            }
            GameEvent::StormStarted => cues.push(inside(Sound::StormBegin)),
            GameEvent::BeaconLit => cues.push(inside(Sound::Dawn)),
            GameEvent::FolkWarn { id, kind } => {
                if let Some(folk) = state.animals.iter().find(|folk| folk.id == *id) {
                    let (sound, pitch) = match kind {
                        AnimalKind::Chief => (Sound::BruteGrowl, 1.0),
                        AnimalKind::Shaman => (Sound::CrawlerGrowl, 1.35),
                        AnimalKind::Frozen => (Sound::CrawlerGrowl, 0.6),
                        _ => (Sound::BruteGrowl, 1.45),
                    };
                    cues.push(Cue {
                        pitch,
                        ..at(sound, folk.position + Vec3::Y * 1.5)
                    });
                }
            }
            GameEvent::FolkStrike { id, .. } => {
                if let Some(folk) = state.animals.iter().find(|folk| folk.id == *id) {
                    cues.push(Cue {
                        pitch: 0.7,
                        ..at(Sound::CrawlerAttack, folk.position + Vec3::Y * 1.5)
                    });
                }
            }
            GameEvent::StormEnded => cues.push(inside(Sound::StormEnd)),
            GameEvent::PlayerDied => cues.push(inside(Sound::Death)),
            // The state of the boss tells the same.
            GameEvent::BossHunts(_) | GameEvent::BossFlees(_) => {}
            GameEvent::EnemyThreatens { id, .. } => {
                // The throat gives away what is coming.
                if let Some(known) = self.enemies.iter_mut().find(|known| known.id == *id) {
                    known.quiet = known.quiet.max(2.0);
                    let sound = match known.kind {
                        EnemyKind::Crawler => Sound::CrawlerGrowl,
                        EnemyKind::Brute => Sound::BruteGrowl,
                    };
                    cues.push(Cue {
                        pitch: 1.25,
                        ..at(sound, known.at)
                    });
                }
            }
            GameEvent::EnemyStrikes { id, strike } => self.strike(*id, *strike, cues),
            GameEvent::EnemyGuarded { id } => {
                if let Some(known) = self.enemies.iter().find(|known| known.id == *id) {
                    cues.push(at(Sound::HitWood, known.at));
                }
            }
            GameEvent::EnemyEvaded { id } => {
                if let Some(known) = self.enemies.iter().find(|known| known.id == *id) {
                    cues.push(Cue {
                        pitch: 0.8,
                        ..at(Sound::Swing, known.at)
                    });
                }
            }
            GameEvent::SpitBurst(place) => cues.push(Cue {
                volume: 0.6,
                pitch: 1.5,
                ..at(Sound::Splash, *place)
            }),
            GameEvent::Splashed { speed } => cues.push(Cue {
                volume: (0.25 + 0.12 * speed).min(1.3),
                pitch: (1.25 - 0.05 * speed).max(0.85),
                ..at(Sound::Splash, state.player.position + Vec3::Y * 0.5)
            }),
            GameEvent::BlueprintPlaced { .. } => cues.push(Cue {
                volume: 0.5,
                pitch: 1.3,
                ..at(Sound::HitWood, me)
            }),
            GameEvent::Supplied { material, .. } => {
                let sound = match material {
                    ResourceKind::Stone
                    | ResourceKind::Scrap
                    | ResourceKind::Iron
                    | ResourceKind::Nails
                    | ResourceKind::IronOre
                    | ResourceKind::Coal => Sound::Mine,
                    ResourceKind::Wood
                    | ResourceKind::Fiber
                    | ResourceKind::Rope
                    | ResourceKind::Canvas
                    | ResourceKind::Resin
                    | ResourceKind::Coconut
                    | ResourceKind::Herb
                    | ResourceKind::Bone
                    | ResourceKind::VenomGland
                    | ResourceKind::PhosphorGland
                    | ResourceKind::Plank
                    | ResourceKind::Pulley
                    | ResourceKind::Meat
                    | ResourceKind::Fish => Sound::Chop,
                };
                cues.push(Cue {
                    volume: 0.55,
                    pitch: 1.15,
                    ..at(sound, me)
                });
            }
            GameEvent::BuildingPlaced { .. } => cues.push(at(Sound::HitWood, me)),
            GameEvent::Dismantled { .. } => cues.push(at(Sound::WoodBreak, me)),
            GameEvent::SupplyUsed(kind) => match kind {
                SupplyKind::Meal
                | SupplyKind::Roast
                | SupplyKind::GrilledFish
                | SupplyKind::SmokedMeat
                | SupplyKind::Stew => cues.push(inside(Sound::Eat)),
                SupplyKind::Bandage
                | SupplyKind::Bolt
                | SupplyKind::VenomBolt
                | SupplyKind::Arrow
                | SupplyKind::Water
                | SupplyKind::Antidote
                | SupplyKind::Tonic
                | SupplyKind::Flare
                | SupplyKind::FishSoup
                | SupplyKind::Marker => {}
            },
            GameEvent::ToolCrafted { tier, .. } => cues.push(at(
                match tier {
                    ToolTier::Wood | ToolTier::Stone => Sound::HitWood,
                    ToolTier::Metal => Sound::Smith,
                },
                me,
            )),
            GameEvent::Crafted(recipe) => match recipe {
                Recipe::Smelt
                | Recipe::Upgrade(_)
                | Recipe::Material(ResourceKind::Iron | ResourceKind::Nails) => {
                    cues.push(at(Sound::Smith, me));
                }
                Recipe::Tool(..) | Recipe::Material(_) | Recipe::Supply(_) | Recipe::Gear(_) => {}
            },
            GameEvent::ToolMended(_) | GameEvent::ShipPartInstalled(_) => {
                // All parts are put in at once.
                if !cues.iter().any(|cue| cue.sound == Sound::Smith) {
                    cues.push(at(Sound::Smith, me));
                }
            }
            // These have no sound yet.
            GameEvent::LootPickedUp(_)
            | GameEvent::BuildingRepaired { .. }
            | GameEvent::BuildingTended { .. }
            | GameEvent::TrapSprung { .. }
            | GameEvent::AlarmRaised { .. }
            | GameEvent::AnimalKilled { .. }
            | GameEvent::LandmarkSearched(_)
            | GameEvent::Drank
            | GameEvent::SlipwayBuilt
            | GameEvent::CommandRejected(_)
            | GameEvent::ShipRepaired
            | GameEvent::DepartureFailed
            | GameEvent::Ailing(_)
            | GameEvent::Cured(_)
            | GameEvent::NoteFound(_)
            | GameEvent::FlareThrown
            | GameEvent::MarkerPlanted(_)
            | GameEvent::MarkerTaken(_)
            | GameEvent::LairOpened(_)
            | GameEvent::LairEntered(_)
            | GameEvent::LairLeft(_)
            | GameEvent::WallBroken(_)
            | GameEvent::DeviceUsed(_)
            | GameEvent::PuzzleFailed(_)
            | GameEvent::PuzzleAdvanced(..)
            | GameEvent::RocksFell
            | GameEvent::TempleFell
            | GameEvent::Whisper
            | GameEvent::Escaped => {}
        }
    }

    /// The attack itself.
    fn strike(&mut self, id: EntityId, strike: Strike, cues: &mut Vec<Cue>) {
        let Some(known) = self.enemies.iter_mut().find(|known| known.id == id) else {
            return;
        };
        known.quiet = known.quiet.max(2.0);
        let throat = match known.kind {
            EnemyKind::Crawler => Sound::CrawlerAttack,
            EnemyKind::Brute => Sound::BruteAttack,
        };
        match strike {
            Strike::Bite | Strike::Lunge | Strike::Pounce | Strike::Sweep | Strike::Charge => {
                cues.push(at(throat, known.at));
            }
            Strike::Spit => cues.push(Cue {
                pitch: 1.35,
                ..at(throat, known.at)
            }),
            Strike::Slam => {
                cues.push(at(throat, known.at));
                cues.push(Cue {
                    volume: 0.6,
                    pitch: 1.2,
                    ..at(Sound::BossSlam, known.at)
                });
            }
        }
    }

    /// Something was hit.
    fn blow(
        &mut self,
        target: Target,
        amount: f32,
        state: &GameState,
        map: &Heightmap,
        cues: &mut Vec<Cue>,
    ) {
        match target {
            Target::Player => {
                // Hunger and acid hurt a little all the time.
                if amount >= 2.0 && self.hurt <= 0.0 && state.player.hp > 0.0 {
                    self.hurt = 0.45;
                    cues.push(at(Sound::Hurt, state.player.position + Vec3::Y * 1.6));
                }
            }
            Target::Enemy(id) => {
                let Some(known) = self.enemies.iter().find(|known| known.id == id) else {
                    return;
                };
                // Poison and thorns work slowly and quietly.
                if amount >= 2.0 {
                    cues.push(at(Sound::HitFlesh, known.at));
                    if state.enemies.iter().any(|enemy| enemy.id == id) {
                        cues.push(at(
                            match known.kind {
                                EnemyKind::Crawler => Sound::CrawlerHurt,
                                EnemyKind::Brute => Sound::BruteHurt,
                            },
                            known.at,
                        ));
                    }
                }
            }
            Target::Animal(id) => {
                let animal = state.animals.iter().find(|animal| animal.id == id);
                // Whoever died of it lay right in front of the player.
                let place = animal.map_or(state.player.position, |animal| animal.position);
                cues.push(at(Sound::HitFlesh, place + Vec3::Y * 0.6));
            }
            Target::Boss(kind) => {
                let Some(boss) = state.bosses.iter().find(|boss| boss.kind == kind) else {
                    return;
                };
                let place = boss.position + Vec3::Y * 1.4;
                let sound = match kind {
                    BossKind::WreckWarden | BossKind::IslandLord => Sound::HitFlesh,
                    BossKind::CoralGolem => Sound::HitStone,
                };
                cues.push(at(sound, place));
                cues.push(Cue {
                    pitch: voice(kind),
                    ..at(Sound::BossHurt, place)
                });
            }
            Target::Building(id) => {
                if let Some(building) = state.buildings.iter().find(|b| b.id == id) {
                    let middle = building.centre();
                    let ground = map.height_at(middle.x, middle.y);
                    self.struck = Vec3::new(middle.x, ground + 0.6, middle.y);
                    if amount >= 2.0 {
                        cues.push(at(Sound::HitWood, self.struck));
                    }
                }
            }
            Target::Ship => {
                cues.push(at(Sound::HitWood, state.shipyard.position + Vec3::Y));
                if self.bell <= 0.0 {
                    self.bell = 6.0;
                    cues.push(inside(Sound::ShipBell));
                }
            }
        }
    }

    fn player(&mut self, state: &GameState, map: &Heightmap, cues: &mut Vec<Cue>) {
        let player = &state.player;
        let feet = player.position;
        let supplies = &player.inventory;
        let attack = match player.action {
            PlayerAction::Attack { ticks_left } => Some(ticks_left),
            PlayerAction::Free | PlayerAction::Dodge { .. } => None,
        };
        let now = Body {
            at: feet,
            walked: 0.0,
            grounded: player.grounded,
            swimming: player.swimming,
            falling: (-player.velocity.y).max(0.0),
            attack,
            bolts: (player.weapon())
                .map_or(&[][..], |tool| tool.ammunition())
                .iter()
                .map(|kind| supplies.supply(*kind))
                .sum(),
            exhausted: false,
        };
        let Some(before) = self.body.replace(now) else {
            return;
        };
        let moved = (feet - before.at).xz().length();
        let mut walked = before.walked;
        if moved < JUMP {
            walked += moved;
        }
        if player.swimming {
            if !before.swimming {
                walked = 0.0;
            } else if walked > 1.9 {
                cues.push(at(Sound::Stroke, feet + Vec3::Y));
                walked = 0.0;
            }
        } else if player.grounded {
            let speed = player.velocity.xz().length();
            let running = speed > config::WALK_SPEED + 0.5;
            if !before.grounded && before.falling > 4.5 {
                cues.push(Cue {
                    volume: (before.falling / 9.0).min(1.3),
                    ..at(Sound::Land, feet)
                });
                cues.push(at(underfoot(state, map), feet));
                walked = 0.0;
            } else if walked > if running { STRIDE.1 } else { STRIDE.0 } {
                cues.push(Cue {
                    volume: if running { 1.35 } else { 0.8 },
                    ..at(underfoot(state, map), feet)
                });
                walked = 0.0;
            }
        } else if before.grounded && player.velocity.y > 1.0 {
            cues.push(at(Sound::Jump, feet + Vec3::Y * 1.5));
        }

        let begins = attack.is_some_and(|left| before.attack.is_none_or(|old| left > old));
        let shoots = player.weapon().is_some_and(ToolKind::shoots);
        if begins && !shoots {
            cues.push(at(Sound::Swing, feet + Vec3::Y * 1.3));
        }
        if shoots && attack.is_some() && now.bolts < before.bolts {
            cues.push(at(Sound::Shoot, feet + Vec3::Y * 1.4));
        }

        let alive = player.hp > 0.0;
        let low = config::PLAYER_MAX_STAMINA * if before.exhausted { 0.5 } else { 0.2 };
        let exhausted = alive && player.stamina < low;
        if exhausted && !player.swimming && self.pant <= 0.0 {
            self.pant = 1.25;
            cues.push(at(Sound::Pant, feet + Vec3::Y * 1.6));
        }
        let life = player.hp / config::PLAYER_MAX_HP;
        if alive && life < 0.3 && self.heart <= 0.0 {
            self.heart = 0.62 + 1.4 * life;
            cues.push(Cue {
                volume: 1.0 - 2.0 * life,
                ..inside(Sound::Heartbeat)
            });
        }
        self.body = Some(Body {
            walked,
            exhausted,
            ..now
        });
    }

    fn creatures(
        &mut self,
        state: &GameState,
        seconds: f32,
        chance: &mut Chance,
        cues: &mut Vec<Cue>,
    ) {
        for known in &mut self.enemies {
            known.seen = false;
        }
        for enemy in &state.enemies {
            let place = enemy.position + Vec3::Y * 0.7;
            let Some(known) = self.enemies.iter_mut().find(|known| known.id == enemy.id) else {
                self.enemies.push(Known {
                    id: enemy.id,
                    kind: enemy.kind,
                    at: place,
                    walked: 0.0,
                    cooldown: enemy.attack_cooldown_ticks,
                    quiet: 1.0 + 5.0 * chance.roll(),
                    seen: true,
                });
                continue;
            };
            let (stride, step, growl, attack) = match enemy.kind {
                EnemyKind::Crawler => (
                    1.1,
                    Sound::CrawlerStep,
                    Sound::CrawlerGrowl,
                    Sound::CrawlerAttack,
                ),
                EnemyKind::Brute => (1.7, Sound::BruteStep, Sound::BruteGrowl, Sound::BruteAttack),
            };
            known.walked += (place - known.at).xz().length();
            known.at = place;
            known.seen = true;
            known.quiet -= seconds;
            if known.walked > stride {
                known.walked = 0.0;
                cues.push(at(step, place));
            }
            if enemy.attack_cooldown_ticks > known.cooldown {
                cues.push(at(attack, place));
                known.quiet = known.quiet.max(2.0);
            } else if known.quiet <= 0.0 {
                known.quiet = 4.0 + 6.0 * chance.roll();
                cues.push(match enemy.stance {
                    // Whoever lies in wait is silent. Only a twig cracks now and then.
                    Stance::Lurk { .. } | Stance::Climb { .. } | Stance::Perch { .. } => {
                        at(Sound::StepGrass, place)
                    }
                    Stance::Rush
                    | Stance::Flank { .. }
                    | Stance::Circle { .. }
                    | Stance::Windup { .. }
                    | Stance::Strike { .. }
                    | Stance::Recover { .. }
                    | Stance::Sidestep { .. }
                    | Stance::Guard { .. }
                    | Stance::Retreat { .. } => at(growl, place),
                });
            }
            known.cooldown = enemy.attack_cooldown_ticks;
        }
        self.enemies.retain(|known| known.seen);
    }

    /// Bears and wolves growl as long as they are angry.
    fn beasts(
        &mut self,
        state: &GameState,
        seconds: f32,
        chance: &mut Chance,
        cues: &mut Vec<Cue>,
    ) {
        for beast in &mut self.beasts {
            beast.seen = false;
        }
        for animal in &state.animals {
            let growl = match animal.kind {
                AnimalKind::Bear => Sound::BearGrowl,
                AnimalKind::Wolf => Sound::WolfGrowl,
                // There are no recordings of these yet.
                AnimalKind::Deer
                | AnimalKind::Boar
                | AnimalKind::Shark
                | AnimalKind::Turtle
                | AnimalKind::Goat
                | AnimalKind::Alligator
                | AnimalKind::Fox
                | AnimalKind::Rabbit
                | AnimalKind::Fish
                // These have a voice of their own when they warn.
                | AnimalKind::Masked
                | AnimalKind::Shaman
                | AnimalKind::Chief
                | AnimalKind::Frozen => continue,
            };
            match animal.mood {
                Mood::Threaten { .. } | Mood::Charge { .. } | Mood::Strike { .. } => {}
                Mood::Graze { .. } | Mood::Roam { .. } | Mood::Flee { .. } => continue,
            }
            let index = (self.beasts.iter().position(|beast| beast.id == animal.id))
                .unwrap_or_else(|| {
                    self.beasts.push(Beast {
                        id: animal.id,
                        quiet: 0.0,
                        seen: true,
                    });
                    self.beasts.len() - 1
                });
            let beast = &mut self.beasts[index];
            beast.seen = true;
            beast.quiet -= seconds;
            if beast.quiet <= 0.0 {
                beast.quiet = 2.2 + 2.5 * chance.roll();
                cues.push(at(growl, animal.position + Vec3::Y * 0.8));
            }
        }
        self.beasts.retain(|beast| beast.seen);
    }

    fn lords(&mut self, state: &GameState, seconds: f32, cues: &mut Vec<Cue>) {
        if self.bosses.len() != state.bosses.len() {
            self.bosses.clear();
            self.bosses
                .extend(state.bosses.iter().map(|boss| KnownBoss {
                    at: boss.position,
                    walked: 0.0,
                    state: boss.state,
                    hoarse: 0.0,
                }));
            return;
        }
        for (known, boss) in self.bosses.iter_mut().zip(&state.bosses) {
            let place = boss.position + Vec3::Y * 1.6;
            let mut say = |sound| {
                cues.push(Cue {
                    pitch: voice(boss.kind),
                    ..at(sound, place)
                });
            };
            let moved = (boss.position - known.at).xz().length();
            known.at = boss.position;
            known.hoarse -= seconds;
            if moved < JUMP {
                known.walked += moved;
            }
            if known.walked > 2.1 {
                known.walked = 0.0;
                say(Sound::BossStep);
            }
            let before = std::mem::replace(&mut known.state, boss.state);
            if std::mem::discriminant(&before) == std::mem::discriminant(&boss.state) {
                continue;
            }
            match boss.state {
                BossState::Chase => {
                    let calm = match before {
                        BossState::Patrol { .. }
                        | BossState::Stalk { .. }
                        | BossState::Search { .. } => true,
                        BossState::Chase
                        | BossState::Flee { .. }
                        | BossState::Telegraph { .. }
                        | BossState::Attack { .. }
                        | BossState::Stagger { .. }
                        | BossState::Defeated => false,
                    };
                    if calm && known.hoarse <= 0.0 {
                        known.hoarse = 8.0;
                        cues.push(at(
                            match boss.kind {
                                BossKind::WreckWarden => Sound::WardenRoar,
                                BossKind::CoralGolem => Sound::GolemRoar,
                                BossKind::IslandLord => Sound::LordRoar,
                            },
                            place,
                        ));
                    }
                }
                BossState::Telegraph { attack, .. } => say(match attack {
                    BossAttack::Swipe => Sound::WindupSwipe,
                    BossAttack::Charge => Sound::WindupCharge,
                    BossAttack::Slam => Sound::WindupSlam,
                }),
                BossState::Attack { attack, .. } => match attack {
                    BossAttack::Swipe => say(Sound::BossBlow),
                    BossAttack::Slam => say(Sound::BossSlam),
                    // Its steps are loud enough.
                    BossAttack::Charge => {}
                },
                BossState::Flee { .. } => say(Sound::BossFlee),
                BossState::Patrol { .. }
                | BossState::Stalk { .. }
                | BossState::Search { .. }
                | BossState::Stagger { .. }
                | BossState::Defeated => {}
            }
        }
    }
}

impl Cue {
    /// In the head of the player.
    pub fn at(sound: Sound, place: Vec3) -> Self {
        at(sound, place)
    }

    pub fn inside(sound: Sound) -> Self {
        inside(sound)
    }
}

fn at(sound: Sound, place: Vec3) -> Cue {
    Cue {
        sound,
        place: Some(place),
        volume: 1.0,
        pitch: 1.0,
    }
}

fn inside(sound: Sound) -> Cue {
    Cue {
        sound,
        place: None,
        volume: 1.0,
        pitch: 1.0,
    }
}

/// The same throat, larger or smaller.
fn voice(kind: BossKind) -> f32 {
    match kind {
        BossKind::WreckWarden => 1.12,
        BossKind::CoralGolem => 0.92,
        BossKind::IslandLord => 0.78,
    }
}

/// What the player walks on.
fn underfoot(state: &GameState, map: &Heightmap) -> Sound {
    let feet = state.player.position;
    if state.player.depth > 0.06 {
        return Sound::StepWater;
    }
    if state.below().is_some() {
        return Sound::StepStone;
    }
    let rise = |x: f32, z: f32| {
        map.height_at(feet.x + x, feet.z + z) - map.height_at(feet.x - x, feet.z - z)
    };
    let slope = rise(1.0, 0.0).hypot(rise(0.0, 1.0)) / 2.0;
    if slope > ROCK_SLOPE {
        Sound::StepStone
    } else if feet.y > config::SNOW_LINE {
        Sound::StepSnow
    } else if feet.y < SAND {
        Sound::StepSand
    } else {
        Sound::StepGrass
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Generated, World};
    use sim::{Enemy, ResourceKind};
    use std::sync::LazyLock;

    static WORLD: LazyLock<World> = LazyLock::new(|| Generated::new(1).unwrap().world);

    struct Listener {
        ears: Ears,
        chance: Chance,
        state: GameState,
    }

    impl Listener {
        fn new() -> Self {
            let sites = &WORLD.sites;
            let mut state = GameState::new(1, sites.spawn, sites.ship, |kind| sites.boss(kind));
            state.player.grounded = true;
            let mut listener = Self {
                ears: Ears::default(),
                chance: Chance(1),
                state,
            };
            assert_eq!(listener.hear(&[]), [], "nothing at the start");
            listener
        }

        fn hear(&mut self, events: &[GameEvent]) -> Vec<Sound> {
            let mut cues = Vec::new();
            let chance = &mut self.chance;
            (self.ears).listen(
                &self.state,
                events,
                &WORLD.map,
                1.0 / 60.0,
                chance,
                &mut cues,
            );
            cues.iter().map(|cue| cue.sound).collect()
        }

        fn walk(&mut self, speed: f32) -> usize {
            self.state.player.velocity.x = speed;
            let mut steps = 0;
            // 24 metres there and back, on the same ground.
            for i in 0..240 {
                self.state.player.position.x += if i % 80 < 40 { 0.1 } else { -0.1 };
                steps += self.hear(&[]).len();
            }
            steps
        }
    }

    #[test]
    fn steps_follow_the_distance() {
        let mut listener = Listener::new();
        assert!((11..=12).contains(&listener.walk(config::WALK_SPEED)));
        assert!((8..=10).contains(&listener.walk(config::SPRINT_SPEED)));
        listener.state.player.position.x += 300.0;
        assert_eq!(listener.hear(&[]), [], "a door is no step");
        listener.state.player.grounded = false;
        assert_eq!(listener.walk(config::WALK_SPEED), 0, "in the air");
    }

    #[test]
    fn a_swing_is_heard_once() {
        let mut listener = Listener::new();
        let mut heard = Vec::new();
        for ticks_left in (0..config::ATTACK_TICKS).rev() {
            listener.state.player.action = PlayerAction::Attack { ticks_left };
            heard.extend(listener.hear(&[]));
        }
        assert_eq!(heard, [Sound::Swing]);
    }

    #[test]
    fn pain_is_not_repeated_too_soon() {
        let mut listener = Listener::new();
        let hit = |amount| GameEvent::Damaged {
            target: Target::Player,
            amount,
        };
        assert_eq!(listener.hear(&[hit(0.1)]), [], "acid only stings");
        assert_eq!(listener.hear(&[hit(9.0), hit(9.0)]), [Sound::Hurt]);
        assert_eq!(listener.hear(&[hit(9.0)]), []);
        for _ in 0..40 {
            listener.hear(&[]);
        }
        assert_eq!(listener.hear(&[hit(9.0)]), [Sound::Hurt]);
        listener.state.player.hp = 10.0;
        assert_eq!(listener.hear(&[]), [Sound::Heartbeat]);
        assert_eq!(listener.hear(&[]), []);
    }

    #[test]
    fn enemies_attack_and_die_where_they_are() {
        let mut listener = Listener::new();
        let id = EntityId(900);
        let kind = EnemyKind::Brute;
        let position = listener.state.player.position + Vec3::X * 5.0;
        listener.state.enemies.push(Enemy::new(id, kind, position));
        assert_eq!(listener.hear(&[]), []);
        listener.state.enemies[0].attack_cooldown_ticks = 60;
        assert_eq!(listener.hear(&[]), [Sound::BruteAttack], "chews on a wall");
        let strike = Strike::Sweep;
        let heard = listener.hear(&[GameEvent::EnemyThreatens { id, strike }]);
        assert_eq!(heard, [Sound::BruteGrowl]);
        let heard = listener.hear(&[GameEvent::EnemyStrikes { id, strike }]);
        assert_eq!(heard, [Sound::BruteAttack]);
        listener.state.enemies.clear();
        let died = GameEvent::EnemyDefeated { id, kind };
        assert_eq!(listener.hear(&[died]), [Sound::BruteDie]);
        assert_eq!(listener.hear(&[died]), [], "forgotten by now");
    }

    #[test]
    fn a_boss_warns_before_each_attack() {
        for (attack, sound) in [
            (BossAttack::Swipe, Sound::WindupSwipe),
            (BossAttack::Charge, Sound::WindupCharge),
            (BossAttack::Slam, Sound::WindupSlam),
        ] {
            let mut listener = Listener::new();
            assert_eq!(listener.state.bosses.len(), 3);
            listener.hear(&[]);
            listener.state.bosses[0].state = BossState::Telegraph {
                attack,
                ticks_left: 9,
            };
            assert_eq!(listener.hear(&[]), [sound]);
            assert_eq!(listener.hear(&[]), []);
        }
    }

    #[test]
    fn warnings_and_silent_events() {
        let mut listener = Listener::new();
        let wave = GameEvent::WaveStarted { day: 1 };
        let night = GameEvent::PhaseChanged {
            day: 1,
            phase: DayPhase::Night,
        };
        let loot = GameEvent::LootPickedUp(sim::Loot::Resource {
            kind: ResourceKind::Wood,
            amount: 1,
        });
        let heard = listener.hear(&[night, wave, loot, GameEvent::StormStarted]);
        let expected = [Sound::Nightfall, Sound::WaveHorn, Sound::StormBegin];
        assert_eq!(heard, expected);
    }

    #[test]
    fn food_iron_and_angry_animals_are_heard() {
        let mut listener = Listener::new();
        let used = GameEvent::SupplyUsed(SupplyKind::Roast);
        assert_eq!(listener.hear(&[used]), [Sound::Eat]);
        let made = GameEvent::Crafted(Recipe::Smelt);
        assert_eq!(listener.hear(&[made]), [Sound::Smith]);
        listener.state.animals.push(sim::Animal {
            id: EntityId(901),
            kind: AnimalKind::Wolf,
            position: listener.state.player.position + Vec3::X * 9.0,
            facing: glam::Vec2::X,
            hp: 10.0,
            mood: Mood::Roam {
                to: glam::Vec2::ZERO,
                ticks_left: 9,
            },
            home: None,
        });
        assert_eq!(listener.hear(&[]), []);
        let animal = listener.state.animals.last_mut().unwrap();
        animal.mood = Mood::Charge { ticks_left: 9 };
        assert_eq!(listener.hear(&[]), [Sound::WolfGrowl]);
        assert_eq!(listener.hear(&[]), [], "it takes a breath");
    }

    #[test]
    #[ignore = "a measurement, not a check"]
    fn time_per_frame() {
        let mut listener = Listener::new();
        for i in 0..40 {
            let position = listener.state.player.position + Vec3::X * i as f32;
            let enemy = Enemy::new(EntityId(900 + i), EnemyKind::Crawler, position);
            listener.state.enemies.push(enemy);
        }
        let feet = listener.state.player.position;
        let camera = crate::camera::Camera::new(feet + Vec3::Y * 1.65, 0.3, -0.7);
        let start = std::time::Instant::now();
        for _ in 0..1000 {
            listener.hear(&[]);
        }
        let ears = start.elapsed();
        let start = std::time::Instant::now();
        for _ in 0..1000 {
            std::hint::black_box(crate::aim::action(&camera, &listener.state, &WORLD.map));
        }
        println!(
            "per frame: ears {:?}, aim {:?}",
            ears / 1000,
            start.elapsed() / 1000
        );
    }
}
