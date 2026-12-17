// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! The tray icon and its menu (REQ-SHELL-03). The menu is data first (tray\model.rs), and the
//! Tauri menu is made from that data on the main thread only: menu calls from another thread
//! wait on the main thread, which may itself be waiting for the core lock.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::SystemTime;

use mirra_core::TrackerEnv;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::commands::ui_error;
use crate::logger;
use crate::publish::publish;
use crate::state::{AppState, Core, IconFetch, Shared, ShellError, spawn_icon_fetch};

mod model;
#[cfg(test)]
pub(crate) mod tests;

pub use model::{
    NOW_PLAYING_ID, RECENT_ID, TrayAction, TrayEntry, TrayItem, menu_shape, menu_text,
    now_playing_text, tray_menu_items,
};

pub const TRAY_ID: &str = "main";

struct Built {
    shape: Vec<TrayEntry>,
    now_playing: Option<MenuItem<Wry>>,
    text: String,
}

/// The menu on screen. Touched on the main thread only, so its lock never waits.
struct TrayMenu(Mutex<Option<Built>>);

fn make_item(app: &AppHandle, item: &TrayItem) -> tauri::Result<MenuItem<Wry>> {
    let id = item
        .action
        .as_ref()
        .map_or_else(|| NOW_PLAYING_ID.to_string(), TrayAction::menu_id);
    MenuItem::with_id(app, id, menu_text(&item.text), item.enabled, None::<&str>)
}

fn make_menu(app: &AppHandle, entries: &[TrayEntry]) -> tauri::Result<(Menu<Wry>, Built)> {
    let menu = Menu::new(app)?;
    let mut now_playing = None;
    let mut text = String::new();
    for entry in entries {
        match entry {
            TrayEntry::Item(tray_item) => {
                let made = make_item(app, tray_item)?;
                if tray_item.action.is_none() {
                    now_playing = Some(made.clone());
                    text.clone_from(&tray_item.text);
                }
                menu.append(&made)?;
            }
            TrayEntry::Submenu {
                text,
                enabled,
                items,
            } => {
                let submenu = Submenu::with_id(app, RECENT_ID, menu_text(text), *enabled)?;
                for tray_item in items {
                    submenu.append(&make_item(app, tray_item)?)?;
                }
                menu.append(&submenu)?;
            }
            TrayEntry::Separator => menu.append(&PredefinedMenuItem::separator(app)?)?,
        }
    }
    let built = Built {
        shape: menu_shape(entries),
        now_playing,
        text,
    };
    Ok((menu, built))
}

/// Builds the tray with the menu for `state`. Main thread only, as in setup.
pub fn build(app: &AppHandle, state: &AppState) -> tauri::Result<()> {
    let (menu, built) = make_menu(app, &tray_menu_items(state))?;
    let mut tray = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("Mirra")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| on_menu_event(app, event.id().as_ref()))
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
                && crate::open_window(tray.app_handle()).is_err()
            {
                // Nothing to show; the tray stays usable.
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    app.manage(TrayMenu(Mutex::new(Some(built))));
    Ok(())
}

/// Brings the menu up to date with `state`: the Now playing text alone when the rest is the
/// same, the whole menu otherwise. Main thread only.
pub fn refresh(app: &AppHandle, state: &AppState) {
    let Some(held) = app.try_state::<TrayMenu>() else {
        return;
    };
    let mut held = held.0.lock().unwrap_or_else(PoisonError::into_inner);
    let entries = tray_menu_items(state);
    let text = now_playing_text(state.running.as_ref());
    if let Some(built) = held.as_mut()
        && built.shape == menu_shape(&entries)
    {
        if built.text != text
            && let Some(now_playing) = &built.now_playing
            && now_playing.set_text(menu_text(&text)).is_ok()
        {
            built.text = text;
        }
        return;
    }
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    match make_menu(app, &entries) {
        Ok((menu, built)) => match tray.set_menu(Some(menu)) {
            Ok(()) => *held = Some(built),
            Err(error) => logger::error("tray menu", &error),
        },
        Err(error) => logger::error("tray menu", &error),
    }
}

/// `refresh` from any thread: it runs on the main thread, after the caller let go of the lock.
pub fn post_refresh(app: &AppHandle, state: AppState) {
    let handle = app.clone();
    if app
        .run_on_main_thread(move || refresh(&handle, &state))
        .is_err()
    {
        // The event loop is gone, so Mirra is exiting; there is no menu to update.
    }
}

type Action =
    Box<dyn FnOnce(&mut Core, &TrackerEnv<'_>) -> Result<Vec<IconFetch>, ShellError> + Send>;

/// Runs a tray action on its own thread, so a stop that waits for a slow stand-in, or for the
/// lock, never freezes the tray.
fn act(app: &AppHandle, what: &'static str, action: Action) {
    let handle = app.clone();
    let spawned = thread::Builder::new()
        .name("mirra-tray-action".into())
        .spawn(move || run_action(&handle, what, action));
    if let Err(error) = spawned {
        logger::error(what, &error);
    }
}

/// The way a command does it: lock, act, take a snapshot, let go of the lock, then publish. A
/// failure has no window to show it in, so it becomes a notice the window shows when it opens,
/// and goes to the log; a success clears an earlier one.
fn run_action(app: &AppHandle, what: &str, action: Action) {
    let Some(shared) = app.try_state::<Shared>() else {
        return;
    };
    let (result, snapshot) = shared.with_core(|core, env| {
        let result = action(core, env);
        core.note_tray_result(result.as_ref().err().map(|error| ui_error(error).message));
        (result, core.snapshot(SystemTime::now()))
    });
    publish(app, snapshot);
    match result {
        Ok(fetches) => spawn_icon_fetch(app, fetches),
        Err(error) => logger::error(what, &error),
    }
}

/// Set once the shutdown has run, so Quit and the exit event that follows it do it once.
static SHUT_DOWN: AtomicBool = AtomicBool::new(false);

/// Before any exit (REQ-SHELL-12): the driver stops first, then the run is paused and saved and
/// the running stand-in stopped, through the tracker. Runs once.
pub fn shutdown(app: &AppHandle) {
    if SHUT_DOWN.swap(true, Ordering::SeqCst) {
        return;
    }
    crate::driver::stop(app);
    if let Some(shared) = app.try_state::<Shared>() {
        let report = shared.with_core(|core, env| core.quit(env));
        for error in &report.errors {
            logger::error("quit", error);
        }
    }
    logger::line("quit");
}

/// Tray Quit: the shutdown, then exit whatever it found.
pub fn quit(app: &AppHandle) {
    shutdown(app);
    app.exit(0);
}

fn on_menu_event(app: &AppHandle, id: &str) {
    let Some(action) = TrayAction::from_menu_id(id) else {
        return;
    };
    match action {
        TrayAction::Open => {
            if let Err(error) = crate::open_window(app) {
                logger::error("open window", &error);
            }
        }
        TrayAction::Quit => quit(app),
        TrayAction::Stop => act(
            app,
            "tray stop",
            Box::new(|core, env| core.stop(env).map(|()| Vec::new())),
        ),
        TrayAction::Resume => act(
            app,
            "tray resume",
            Box::new(|core, env| core.variety_resume(env)),
        ),
        TrayAction::Play(game_id) => act(
            app,
            "tray play",
            Box::new(move |core, env| {
                core.play(env, &game_id)
                    .map(|outcome| outcome.icon_fetch.into_iter().collect())
            }),
        ),
    }
}
