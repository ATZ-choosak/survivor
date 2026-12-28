use crate::model::{DayNightState, DayPhase, GameEvent};

pub fn step(state: &mut DayNightState, events: &mut Vec<GameEvent>) {
    state.elapsed_ticks += 1;
    if state.elapsed_ticks < state.phase.duration_ticks() {
        return;
    }
    state.elapsed_ticks = 0;
    state.phase = match state.phase {
        DayPhase::Day => DayPhase::Night,
        DayPhase::Night => {
            state.day += 1;
            DayPhase::Day
        }
    };
    events.push(GameEvent::PhaseChanged {
        day: state.day,
        phase: state.phase,
    });
}
