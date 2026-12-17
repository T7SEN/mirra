// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! The two jobs that touch the network, each on its own thread: loading the catalog and
//! downloading icons. The blocking client is built and dropped on that thread, never on the
//! main thread or inside an async runtime, and no lock is held while it waits.

use std::thread;
use std::time::SystemTime;

use mirra_core::{Clock, FetchError, Fetcher, load_catalog, refresh_catalog};
use tauri::{AppHandle, Manager};

use super::{IconFetch, Shared, ShellError};
use crate::icons::ensure_icon;
use crate::net::Net;

/// Stands in for the client when it could not be built, so the load still falls back to the
/// list in hand with a notice.
struct NoClient(FetchError);

impl Fetcher for NoClient {
    fn fetch_detectable(&self) -> Result<Vec<u8>, FetchError> {
        Err(self.0.clone())
    }
}

fn version(app: &AppHandle) -> String {
    app.package_info().version.to_string()
}

/// How a load treats a cache younger than a day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Load {
    /// Startup: a fresh cache is used without asking Discord.
    FreshCacheFirst,
    /// The user asked for a refresh: Discord first, the cache only as the fallback.
    AskDiscord,
}

fn load_and_publish(app: &AppHandle, load: Load) {
    let Some(shared) = app.try_state::<Shared>() else {
        return;
    };
    let fs = shared.lock().fs.clone();
    let fetch = |fetcher: &dyn Fetcher, clock: &dyn Clock| match load {
        Load::FreshCacheFirst => load_catalog(&fs, fetcher, clock),
        Load::AskDiscord => refresh_catalog(&fs, fetcher),
    };
    let catalog = match Net::new(&version(app)) {
        Ok(net) => fetch(&net, &shared.clock),
        Err(error) => fetch(&NoClient(error), &shared.clock),
    };
    let state = {
        let mut core = shared.lock();
        core.catalog_fetching = false;
        core.set_catalog(catalog);
        core.app_state(SystemTime::now())
    };
    crate::commands::emit_app_state(app, state);
}

/// Loads the catalog on a new thread (at startup a fresh cache first, on a refresh Discord
/// first; the copy in hand is the fallback), then puts it in the core and emits the state.
/// Needs `Shared` managed first.
///
/// One load at a time: while one runs, another call does nothing, because the running load
/// publishes its list when it ends, and an older load finishing late could replace a newer list.
pub fn spawn_catalog_load(app: AppHandle, load: Load) -> Result<(), ShellError> {
    let shared = app
        .try_state::<Shared>()
        .ok_or(ShellError::PluginMissing("state"))?;
    {
        let mut core = shared.lock();
        if core.catalog_fetching {
            return Ok(());
        }
        core.catalog_fetching = true;
    }
    let thread_app = app.clone();
    let spawned = thread::Builder::new()
        .name("mirra-catalog".into())
        .spawn(move || load_and_publish(&thread_app, load));
    match spawned {
        Ok(_) => Ok(()),
        Err(error) => {
            shared.lock().catalog_fetching = false;
            Err(ShellError::Thread(error.to_string()))
        }
    }
}

/// Downloads the icons a start went without, for the stand-in's next start. Any failure means
/// no icon, never an error (REQ-ICON-02).
pub fn spawn_icon_fetch(app: &AppHandle, fetches: Vec<IconFetch>) {
    if fetches.is_empty() {
        return;
    }
    let Some(shared) = app.try_state::<Shared>() else {
        return;
    };
    let (fs, root) = {
        let core = shared.lock();
        (core.fs.clone(), core.root.clone())
    };
    let version = version(app);
    // A thread that cannot start only costs the icon, which the next start asks for again.
    let _ = thread::Builder::new()
        .name("mirra-icons".into())
        .spawn(move || {
            let Ok(net) = Net::new(&version) else {
                return;
            };
            for fetch in fetches {
                let _ = ensure_icon(&net, &fs, &root, fetch.app_id, &fetch.hash);
            }
        });
}
