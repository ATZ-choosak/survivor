//! Shared by the test binaries that fight bosses.

use glam::{Vec2, Vec3Swizzles};
use sim::{config::*, *};

/// A patient fighter: walks out of a swipe or charge, jumps over a slam, dodges only as a last
/// resort, and strikes in between.
pub fn duel(state: &GameState, kind: BossKind) -> PlayerInput {
    let boss = state.bosses.iter().find(|b| b.kind == kind).unwrap();
    let offset = (boss.position - state.player.position).xz();
    let input = PlayerInput {
        yaw: (-offset.x).atan2(-offset.y),
        ..Default::default()
    };
    let close = offset.length() < ATTACK_RANGE + 0.5;
    let approach = PlayerInput {
        movement: if close { Vec2::ZERO } else { Vec2::Y },
        ..input
    };
    let can_dodge = state.player.stamina >= DODGE_STAMINA;
    match boss.state {
        BossState::Telegraph { attack, ticks_left } => {
            let last_moment = ticks_left <= 3;
            let (movement, jump, dodge) = match attack {
                BossAttack::Swipe => {
                    let caught = offset.length() < attack.spec().reach + 0.2;
                    (Vec2::NEG_Y, false, last_moment && caught && can_dodge)
                }
                BossAttack::Charge => (Vec2::X, false, false),
                BossAttack::Slam => (Vec2::ZERO, last_moment, false),
            };
            PlayerInput {
                movement,
                jump,
                dodge,
                ..input
            }
        }
        BossState::Attack { .. } => input,
        BossState::Stagger { .. } => PlayerInput {
            attack: close && state.player.stamina > DODGE_STAMINA + ATTACK_STAMINA,
            ..approach
        },
        BossState::Patrol { .. }
        | BossState::Chase
        | BossState::Stalk { .. }
        | BossState::Search { .. }
        | BossState::Flee { .. } => approach,
        BossState::Defeated => PlayerInput::default(),
    }
}
