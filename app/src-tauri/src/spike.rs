// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! The P4 tray memory spike, built only with the `spike` feature. `--spike-cycles <n>` opens
//! and destroys the window n times, writes when it finished to `data\logs\spike.log`, keeps
//! the tray alone for the memory read, then exits on its own.

use std::io::Write;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Manager};

const SETTLE: Duration = Duration::from_secs(3);
const WINDOW_UP: Duration = Duration::from_secs(2);
const BETWEEN: Duration = Duration::from_secs(1);
/// Long enough for a read 10 s after the last close, short enough that nothing lingers.
const TRAY_ONLY: Duration = Duration::from_secs(50);

fn cycles_from_args() -> Option<u32> {
    let mut args = std::env::args();
    while let Some(arg) = args.next() {
        if arg == "--spike-cycles" {
            return args.next().and_then(|n| n.parse().ok());
        }
    }
    None
}

fn unix_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

fn log(line: &str) {
    let Ok(root) = crate::paths::data_root() else {
        return;
    };
    let dir = root.join("logs");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("spike.log"))
    {
        let _ = writeln!(file, "{line}");
    }
}

pub fn start(app: &AppHandle) {
    let Some(cycles) = cycles_from_args() else {
        return;
    };
    let app = app.clone();
    thread::spawn(move || {
        log(&format!(
            "start_unix_ms={} pid={}",
            unix_ms(),
            std::process::id()
        ));
        thread::sleep(SETTLE);
        for cycle in 1..=cycles {
            let opened = crate::show_window(&app).is_ok();
            thread::sleep(WINDOW_UP);
            let destroyed = app
                .get_webview_window(crate::MAIN_WINDOW)
                .map(|window| window.destroy().is_ok())
                .unwrap_or(false);
            log(&format!(
                "cycle={cycle} opened={opened} destroyed={destroyed} unix_ms={}",
                unix_ms()
            ));
            thread::sleep(BETWEEN);
        }
        log(&format!("cycles_done_unix_ms={}", unix_ms()));
        thread::sleep(TRAY_ONLY);
        log(&format!("exit_unix_ms={}", unix_ms()));
        app.exit(0);
    });
}
