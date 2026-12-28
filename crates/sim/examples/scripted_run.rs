//! Plays a short scripted run without a window: `cargo run -p sim --example scripted_run`.

use glam::{Vec2, Vec3};
use sim::{config::TICK_HZ, *};

struct Flat;

impl Ground for Flat {
    fn height_at(&self, _x: f32, _z: f32) -> f32 {
        0.0
    }
}

struct Demo {
    state: GameState,
    events: Vec<GameEvent>,
}

impl Demo {
    fn step(&mut self, input: PlayerInput) {
        self.state.step(&input, &Flat, &mut self.events);
        for event in self.events.drain(..) {
            println!("          * {event:?}");
        }
    }

    fn walk_to(&mut self, target: Vec3, sprint: bool) {
        loop {
            let offset = target - self.state.player.position;
            if offset.length() < 1.0 {
                return;
            }
            self.step(PlayerInput {
                movement: Vec2::Y,
                yaw: (-offset.x).atan2(-offset.z),
                sprint,
                ..PlayerInput::default()
            });
        }
    }

    fn interact(&mut self) {
        self.step(PlayerInput {
            interact: true,
            ..PlayerInput::default()
        });
    }

    fn wait_for(&mut self, phase: DayPhase) {
        while self.state.day_night.phase != phase {
            self.step(PlayerInput::default());
        }
    }

    fn report(&self, label: &str) {
        let GameState {
            tick,
            day_night,
            player,
            shipyard,
            ..
        } = &self.state;
        let seconds = tick / u64::from(TICK_HZ);
        let (installed, total) = shipyard.progress();
        println!(
            "[{:02}:{:02}] {label}\n        day {} {:?} {:.0}% | HP {:.0} | stamina {:.0} | ship {installed}/{total} | {:?} | carrying {:?}",
            seconds / 60,
            seconds % 60,
            day_night.day,
            day_night.phase,
            day_night.progress() * 100.0,
            player.hp,
            player.stamina,
            player.inventory.resources,
            player.inventory.ship_parts,
        );
    }
}

fn main() {
    let ship = Vec3::new(10.0, 0.0, 0.0);
    let wood = Vec3::new(-20.0, 0.0, -30.0);
    let part = Vec3::new(-60.0, 0.0, -80.0);
    let mut state = GameState::new(1, Vec3::ZERO, ship, |_| part);
    state.spawn_pickup(
        Loot::Resource {
            kind: ResourceKind::Wood,
            amount: 5,
        },
        wood,
    );
    state.spawn_pickup(Loot::ShipPart(ShipPart::Rudder), part);
    let mut demo = Demo {
        state,
        events: Vec::new(),
    };

    demo.report("start on the beach");
    demo.walk_to(wood, false);
    demo.interact();
    demo.report("collected wood");
    demo.walk_to(part, true);
    demo.interact();
    demo.report("sprinted to the rudder");
    demo.walk_to(ship, false);
    demo.interact();
    demo.report("installed it on the ship");
    demo.wait_for(DayPhase::Night);
    demo.report("night falls");
    demo.wait_for(DayPhase::Day);
    demo.report("survived until morning");
}
