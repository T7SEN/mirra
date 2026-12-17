// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! The one driver thread. Once a second it locks the
//! core, ticks the Variety run with the monotonic time since the last tick, takes the state and
//! lets go of the lock; only then does it emit the state and hand the tray its refresh. The lock is never
//! held across the sleep, a download or a call into the main thread.

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use tauri::{AppHandle, Manager};

use crate::commands::emit_app_state;
use crate::logger;
use crate::state::{AppState, Shared, spawn_icon_fetch};

const TICK: Duration = Duration::from_secs(1);

/// Managed so Quit can stop the driver before it pauses the run: a tick after that must not
/// start the next game.
#[derive(Default)]
pub struct Driver {
    quitting: AtomicBool,
}

/// Stops the driver at its next tick. Quit calls it before taking the lock, so a tick already
/// under way finishes first and none starts after the run is paused.
pub fn stop(app: &AppHandle) {
    if let Some(driver) = app.try_state::<Driver>() {
        driver.quitting.store(true, Ordering::SeqCst);
    }
}

/// Starts the driver thread. Needs `Shared` managed first.
pub fn spawn(app: &AppHandle) -> std::io::Result<()> {
    app.manage(Driver::default());
    let app = app.clone();
    thread::Builder::new()
        .name("mirra-driver".into())
        .spawn(move || run(&app))
        .map(|_| ())
}

/// The milliseconds a tick passes to the core, which clamps a long gap (a sleep or a suspend)
/// to 5,000 itself.
pub fn elapsed_ms(elapsed: Duration) -> u64 {
    u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
}

/// The state goes out when the tick moved the run, while a game runs (its time changes each
/// second), and when anything else changed since the driver last sent it, such as the catalog
/// finishing its load.
pub fn should_emit(changed: bool, state: &AppState, last: Option<&AppState>) -> bool {
    changed || state.running.is_some() || last != Some(state)
}

/// A failed check repeats every second while it lasts, so only a change of text is logged.
pub fn fresh_error(last: &mut Option<String>, text: String) -> Option<String> {
    if last.as_deref() == Some(text.as_str()) {
        return None;
    }
    *last = Some(text.clone());
    Some(text)
}

fn run(app: &AppHandle) {
    let mut last_tick = Instant::now();
    let mut last_state: Option<AppState> = None;
    let mut last_error: Option<String> = None;
    loop {
        thread::sleep(TICK);
        let now = Instant::now();
        let elapsed = elapsed_ms(now.saturating_duration_since(last_tick));
        last_tick = now;

        let (Some(driver), Some(shared)) = (app.try_state::<Driver>(), app.try_state::<Shared>())
        else {
            return;
        };
        let ticked = shared.with_core(|core, env| {
            if driver.quitting.load(Ordering::SeqCst) {
                return None;
            }
            let report = core.tick(env, elapsed);
            Some((report, core.app_state(SystemTime::now())))
        });
        let Some((report, state)) = ticked else {
            return;
        };

        for error in &report.errors {
            if let Some(text) = fresh_error(&mut last_error, error.to_string()) {
                logger::line(&format!("error variety tick: {text}"));
            }
        }
        if report.errors.is_empty() {
            last_error = None;
        }
        spawn_icon_fetch(app, report.icon_fetches);
        if !should_emit(report.changed, &state, last_state.as_ref()) {
            continue;
        }
        crate::tray::post_refresh(app, state.clone());
        emit_app_state(app, state.clone());
        last_state = Some(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tray::tests::{running, state};

    #[test]
    fn driver_emits_on_change_and_while_running() {
        let idle = state();
        assert!(should_emit(false, &idle, None), "the first tick sends");
        assert!(!should_emit(false, &idle, Some(&idle)), "nothing new");
        assert!(should_emit(true, &idle, Some(&idle)), "the run moved");

        let mut playing = state();
        playing.running = Some(running("Test Game", 5));
        assert!(should_emit(false, &playing, Some(&playing)), "time moves");
        assert!(should_emit(false, &idle, Some(&playing)), "the game ended");
    }

    #[test]
    fn driver_logs_a_repeated_error_once() {
        let mut last = None;
        assert_eq!(fresh_error(&mut last, "a".into()), Some("a".into()));
        assert_eq!(fresh_error(&mut last, "a".into()), None);
        assert_eq!(fresh_error(&mut last, "b".into()), Some("b".into()));
    }

    #[test]
    fn driver_elapsed_is_whole_milliseconds() {
        assert_eq!(elapsed_ms(Duration::from_micros(1_000_999)), 1_000);
        assert_eq!(elapsed_ms(Duration::MAX), u64::MAX);
    }
}
