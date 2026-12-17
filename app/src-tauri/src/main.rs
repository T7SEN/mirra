// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

// Release builds are GUI programs: no console window behind the tray.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
#[cfg(test)]
mod config_tests;
mod driver;
mod icons;
mod install;
mod logger;
mod net;
mod paths;
mod publish;
#[cfg(feature = "spike")]
mod spike;
mod state;
mod tray;
mod win_process;

use std::path::PathBuf;
use std::time::SystemTime;

use mirra_core::Cleanup;
use tauri::{AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use crate::state::{
    Core, HOTKEY_NOT_WORKING, Load, NoticeKind, Shared, SystemClock, apply_os_settings,
    hotkey_working, parse_hotkey, spawn_catalog_load,
};
use crate::win_process::WinProcessApi;

/// The window's label; the capability in capabilities/main.json names it.
pub const MAIN_WINDOW: &str = "main";

/// Debug builds and the memory spike run as their own app, with their own single-instance
/// lock, so they never take over an installed Mirra. The same switch picks `paths::APP_FOLDER`.
pub const DEV_IDENTIFIER: &str = "com.t7sen.mirra-dev";
pub const DEV_PRODUCT_NAME: &str = "Mirra-dev";

/// `ExitRequested` carries no code when the last window closes, and `Some(code)` when
/// `app.exit` asked for it, so only the first keeps Mirra alive in the tray.
pub fn keep_alive_on_exit_request(code: Option<i32>) -> bool {
    code.is_none()
}

/// Gives the config the dev identifier and product name, as tauri.dev.conf.json holds them.
pub fn use_dev_identity(config: &mut tauri::Config) {
    config.identifier = DEV_IDENTIFIER.to_string();
    config.product_name = Some(DEV_PRODUCT_NAME.to_string());
}

/// Focuses the window, or builds it on a new thread when none exists. The tray, the hotkey
/// and a second launch call this from main-thread event handlers, where building a WebView2
/// window can deadlock; a build error goes to the log.
pub fn open_window(app: &AppHandle) -> tauri::Result<()> {
    if focus_window(app)? {
        return Ok(());
    }
    let app = app.clone();
    std::thread::Builder::new()
        .name("mirra-window".into())
        .spawn(move || {
            if let Err(error) = show_window(&app) {
                logger::error("open window", &error);
            }
        })?;
    Ok(())
}

/// Brings the window forward; false when there is none.
fn focus_window(app: &AppHandle) -> tauri::Result<bool> {
    let Some(window) = app.get_webview_window(MAIN_WINDOW) else {
        return Ok(false);
    };
    window.unminimize()?;
    window.show()?;
    window.set_focus()?;
    Ok(true)
}

/// Focuses the window, or builds it and waits until it exists. Never on the main thread. It is
/// never hidden: a hidden WebView2 keeps its memory, so closing destroys it and the next open
/// builds it again.
pub fn show_window(app: &AppHandle) -> tauri::Result<()> {
    if focus_window(app)? {
        return Ok(());
    }
    let webview_dir = paths::data_root()
        .map(|root| root.join(paths::WEBVIEW_DIR))
        .map_err(|_| tauri::Error::UnknownPath)?;
    WebviewWindowBuilder::new(app, MAIN_WINDOW, WebviewUrl::App("index.html".into()))
        .title("Mirra")
        .inner_size(1000.0, 680.0)
        .min_inner_size(800.0, 560.0)
        .resizable(true)
        .center()
        .data_directory(webview_dir)
        .build()?;
    Ok(())
}

/// The startup cleanup's counts. A leftover left alone is either a PID another program holds
/// now or one Windows would not open (a stand-in from a Mirra run as administrator); both close
/// by themselves at their time limit, so they are logged and not shown.
fn log_cleanup(cleanup: Option<&Cleanup>) {
    let Some(cleanup) = cleanup else {
        return;
    };
    logger::line(&format!(
        "startup_cleanup stopped={} already_gone={} left_alone={} kept={}",
        cleanup.stopped,
        cleanup.already_gone,
        cleanup.not_ours,
        cleanup.kept.len()
    ));
    if let Some(error) = &cleanup.save_error {
        logger::error("startup cleanup save", error);
    }
}

/// Startup after the single-instance check. Only what
/// the tray cannot work without stops Mirra; everything else is logged and skipped.
fn start(app: &AppHandle, root: PathBuf) {
    if let Err(error) = paths::ensure_layout(&root) {
        // The logs folder may be the one missing; this line is written only if it exists.
        logger::init(&root);
        logger::error("data folder", &error);
        exit_with_box(&error);
    }
    logger::init(&root);
    logger::line(&format!("start version={}", app.package_info().version));

    let (core, report) = Core::open(root, &WinProcessApi, &SystemClock);
    log_cleanup(report.cleanup.as_ref());
    if let Some(error) = &report.tracker_error {
        logger::error("session file", error);
    }
    if let Some(error) = &report.settings_error {
        logger::error("settings file", error);
    }
    if let Some(error) = &report.run_error {
        logger::error("variety file", error);
    }
    let settings = core.settings.clone();
    let state = core.app_state(SystemTime::now());
    app.manage(Shared::new(core));

    if let Err(error) = tray::build(app, &state) {
        // A tray app without its tray has no way to be used or quit.
        logger::error("tray", &error);
        std::process::exit(1);
    }
    match win_process::current_process_created()
        .and_then(|created| logger::startup_ms(created, SystemTime::now()))
    {
        Some(ms) => logger::line(&format!("startup_ms={ms}")),
        None => logger::line("startup_ms unknown"),
    }

    // No lock is held here: registering the hotkey runs on this, the main thread.
    if let Err(error) = apply_os_settings(app, &settings) {
        logger::error("launch with Windows or hotkey", &error);
    }
    let saved_hotkey = parse_hotkey(settings.hotkey.as_deref()).ok().flatten();
    if !hotkey_working(app, saved_hotkey.as_deref())
        && let Some(shared) = app.try_state::<Shared>()
    {
        shared
            .lock()
            .raise_notice(NoticeKind::SettingsProblem, HOTKEY_NOT_WORKING.to_string());
    }
    if let Err(error) = spawn_catalog_load(app.clone(), Load::FreshCacheFirst) {
        logger::error("catalog load", &error);
    }
    if let Err(error) = driver::spawn(app) {
        logger::error("driver", &error);
    }
    #[cfg(feature = "spike")]
    spike::start(app);
}

/// Mirra cannot run without its data folder and has no tray yet, so a box says why.
fn exit_with_box(error: &paths::PathError) -> ! {
    win_process::error_box("Mirra", &commands::startup_error_copy(error));
    std::process::exit(1);
}

fn main() {
    let root = match paths::data_root() {
        Ok(root) => root,
        // No data root means no log either; the box is all there is.
        Err(error) => exit_with_box(&error),
    };
    let mut context = tauri::generate_context!();
    if cfg!(any(debug_assertions, feature = "spike")) {
        use_dev_identity(context.config_mut());
    }
    let app = tauri::Builder::default()
        // First, so a second launch hands over and exits before anything else runs.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Err(error) = open_window(app) {
                logger::error("open window", &error);
            }
        }))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .app_name(paths::APP_FOLDER)
                .build(),
        )
        // No global handler: the hotkey registered at startup or in Settings opens the window.
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        // No script in the page: links never open from the UI, which calls Mirra's commands only.
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::search,
            commands::play,
            commands::stop,
            commands::variety_start,
            commands::variety_pause,
            commands::variety_resume,
            commands::variety_stop,
            commands::set_settings,
            commands::set_pinned,
            commands::delete_all_fakes,
            commands::open_data_folder,
            commands::refresh_catalog,
        ])
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                if window.destroy().is_err() {
                    // The window stays; the user can close it again.
                }
            }
        })
        .setup(move |app| {
            start(app.handle(), root);
            Ok(())
        })
        .build(context);
    let app = match app {
        Ok(app) => app,
        Err(_) => std::process::exit(1),
    };
    app.run(|app, event| match event {
        RunEvent::ExitRequested { code, api, .. } if keep_alive_on_exit_request(code) => {
            api.prevent_exit();
        }
        // Every exit, not only tray Quit (Windows ending the session, an installer closing
        // Mirra), stops the stand-in and pauses the run; it runs once.
        RunEvent::Exit => tray::shutdown(app),
        _ => {}
    });
}

#[cfg(test)]
mod tests {
    use super::keep_alive_on_exit_request;

    #[test]
    fn exit_guard_keeps_tray_alive_only_without_code() {
        assert!(keep_alive_on_exit_request(None));
        assert!(!keep_alive_on_exit_request(Some(0)));
        assert!(!keep_alive_on_exit_request(Some(1)));
    }
}
