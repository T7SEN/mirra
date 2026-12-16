// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! The run's state machine: every way a run moves from one phase to the next.

use super::{Action, MAX_TICK_MS, MINUTE_MS, Phase, Run};

/// Starts `queue[index]` from zero with a fresh restart budget, or ends the run when the queue
/// holds no such game (a hand-edited or truncated run file).
fn start_at(run: &mut Run, index: usize, actions: &mut Vec<Action>) {
    match run.queue.get(index).copied() {
        Some(id) => {
            run.phase = Phase::Playing {
                index,
                played_ms: 0,
            };
            run.restarts = 0;
            run.live = true;
            actions.push(Action::Start(id));
        }
        None => {
            run.phase = Phase::Done;
            run.live = false;
        }
    }
    actions.push(Action::Save);
}

fn tick_playing(
    run: &mut Run,
    index: usize,
    played_ms: u64,
    elapsed: u64,
    alive: bool,
) -> Vec<Action> {
    let mut actions = Vec::new();
    let Some(id) = run.queue.get(index).copied() else {
        run.phase = Phase::Done;
        run.live = false;
        actions.push(Action::Save);
        return actions;
    };
    if !run.live {
        // The stand-in from before a restart or pause is gone; this is not a death.
        run.live = true;
        actions.push(Action::Start(id));
        return actions;
    }
    if !alive {
        if run.restarts == 0 {
            run.restarts = 1;
            actions.push(Action::Start(id));
        } else {
            actions.push(Action::Stop(id));
            run.phase = Phase::Failed { game_id: id };
            run.live = false;
        }
        actions.push(Action::Save);
        return actions;
    }

    let counted = played_ms.saturating_add(elapsed);
    if counted < run.config.play_ms() {
        run.phase = Phase::Playing {
            index,
            played_ms: counted,
        };
        if counted / MINUTE_MS > played_ms / MINUTE_MS {
            actions.push(Action::Save);
        }
        return actions;
    }

    actions.push(Action::Stop(id));
    actions.push(Action::Finished(id));
    run.finished.push(id);
    let next = index.saturating_add(1);
    if next >= run.queue.len() {
        run.phase = Phase::Done;
        run.live = false;
        actions.push(Action::Save);
    } else if run.config.gap_secs == 0 {
        start_at(run, next, &mut actions);
    } else {
        run.phase = Phase::Gap {
            index: next,
            left_ms: run.config.gap_ms(),
        };
        run.live = false;
        actions.push(Action::Save);
    }
    actions
}

/// Moves the run on by `elapsed_ms` (clamped to `MAX_TICK_MS`) of monotonic time. `alive` says
/// whether the current game's stand-in runs; it is expected to be false on the tick that starts
/// a game and during a gap. Time counts only while playing, live and alive. A stand-in that dies
/// after a live start is restarted once; a second death ends the run as `Failed`. A `Start` the
/// tracker refused goes to `start_failed`, never here as a dead stand-in.
pub fn tick(run: &mut Run, elapsed_ms: u64, alive: bool) -> Vec<Action> {
    let elapsed = elapsed_ms.min(MAX_TICK_MS);
    match run.phase {
        Phase::Idle => {
            let mut actions = Vec::new();
            start_at(run, 0, &mut actions);
            actions
        }
        Phase::Playing { index, played_ms } => tick_playing(run, index, played_ms, elapsed, alive),
        Phase::Gap { index, left_ms } => {
            let left_ms = left_ms.saturating_sub(elapsed);
            if left_ms > 0 {
                run.phase = Phase::Gap { index, left_ms };
                return Vec::new();
            }
            let mut actions = Vec::new();
            start_at(run, index, &mut actions);
            actions
        }
        Phase::Paused(_) | Phase::Done | Phase::Failed { .. } => Vec::new(),
    }
}

/// Pauses a playing run (stopping its stand-in, so `--max-minutes` cannot end it while paused)
/// or a run in a gap. Other phases are left as they are.
pub fn pause(run: &mut Run) -> Vec<Action> {
    let mut actions = Vec::new();
    match run.phase {
        Phase::Playing { index, .. } => {
            if run.live
                && let Some(id) = run.queue.get(index).copied()
            {
                actions.push(Action::Stop(id));
            }
        }
        Phase::Gap { .. } => {}
        Phase::Idle | Phase::Paused(_) | Phase::Done | Phase::Failed { .. } => return actions,
    }
    let inner = std::mem::replace(&mut run.phase, Phase::Idle);
    run.phase = Phase::Paused(Box::new(inner));
    run.live = false;
    actions.push(Action::Save);
    actions
}

/// Resumes a paused run. A paused game starts again with its counted time kept and without
/// spending its restart.
pub fn resume(run: &mut Run) -> Vec<Action> {
    let mut actions = Vec::new();
    let phase = std::mem::replace(&mut run.phase, Phase::Idle);
    let Phase::Paused(inner) = phase else {
        run.phase = phase;
        return actions;
    };
    run.phase = *inner;
    if let Phase::Playing { index, .. } = run.phase
        && let Some(id) = run.queue.get(index).copied()
    {
        run.live = true;
        actions.push(Action::Start(id));
    }
    actions.push(Action::Save);
    actions
}

/// Called by the shell when the tracker returned an error for a `Start`. The run pauses with its
/// time and restart count kept, so the user can resume once the cause is fixed and the error is
/// never counted as the stand-in dying. No `Stop` is asked for: either nothing started, or the
/// error is `SessionNotSaved` with `still_running: true`, and then the shell calls
/// `Tracker::stop` itself. Outside `Playing` it changes nothing.
pub fn start_failed(run: &mut Run) -> Vec<Action> {
    if !matches!(run.phase, Phase::Playing { .. }) {
        return Vec::new();
    }
    let inner = std::mem::replace(&mut run.phase, Phase::Idle);
    run.phase = Phase::Paused(Box::new(inner));
    run.live = false;
    vec![Action::Save]
}
