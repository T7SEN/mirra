// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! Building the core at startup and taking in a loaded catalog.

use std::collections::HashMap;
use std::path::PathBuf;

use mirra_core::store::load_run;
use mirra_core::{
    Catalog, Cleanup, Clock, DiskFs, Phase, ProcessApi, SearchIndex, Settings, StoreError, Tracker,
    TrackerEnv, TrackerError, load_settings,
};

use super::{Core, LoadedCatalog};
use crate::paths;

/// What startup found, for the log. Nothing here is shown as an error: the notices in
/// `AppState` carry what the user needs.
#[derive(Debug, Default)]
pub struct StartupReport {
    /// The cleanup of the last session's stand-ins. `not_ours` also counts a leftover Windows
    /// refused to open (one from a Mirra run as administrator): it is left alone and closes by
    /// itself, so it is logged and gets no message.
    pub cleanup: Option<Cleanup>,
    /// Why no tracker exists, when none does; the `SessionProblem` notice says it to the user.
    pub tracker_error: Option<TrackerError>,
    /// Why settings.json could not be loaded; defaults are in use and saving is off.
    pub settings_error: Option<StoreError>,
    /// Why variety.json could not be loaded; no run is offered.
    pub run_error: Option<StoreError>,
}

impl Core {
    /// Opens the data root: one `DiskFs` (clone `core.fs` for every other use, so all writes
    /// share its lock), the settings, the tracker with its startup cleanup, and the saved run.
    /// The caller creates the folders first (`paths::ensure_layout`), and loads the catalog
    /// afterwards on a background thread (`spawn_catalog_load`).
    ///
    /// Takes the process API and clock rather than a whole `TrackerEnv`, because the env's `fs`
    /// is the `DiskFs` this creates.
    pub fn open(root: PathBuf, api: &dyn ProcessApi, clock: &dyn Clock) -> (Core, StartupReport) {
        let fs = DiskFs::new(root.clone());
        let games_root = paths::games_root(&root);
        let env = TrackerEnv {
            api,
            fs: &fs,
            clock,
        };
        let mut report = StartupReport::default();

        let (settings, settings_unreadable) = match load_settings(&fs) {
            Ok(settings) => (settings, false),
            Err(error) => {
                report.settings_error = Some(error);
                (Settings::default(), true)
            }
        };

        let (tracker, tracker_problem) = match Tracker::open(&env, games_root.clone()) {
            Ok((tracker, cleanup)) => {
                report.cleanup = Some(cleanup);
                (Some(tracker), None)
            }
            Err(error) => {
                report.tracker_error = Some(error.clone());
                (None, Some(error))
            }
        };

        let (run, run_unreadable) = match load_run(&fs) {
            Ok(run) => (run, false),
            Err(error) => {
                report.run_error = Some(error);
                (None, true)
            }
        };
        // A finished or failed run is shown as it ended; only one still under way is offered.
        let resume_offer = run.as_ref().is_some_and(|run| {
            matches!(
                run.phase,
                Phase::Idle | Phase::Playing { .. } | Phase::Gap { .. } | Phase::Paused(_)
            )
        });

        let core = Core {
            fs,
            root,
            games_root,
            tracker,
            tracker_problem,
            catalog: None,
            catalog_loading: true,
            catalog_fetching: false,
            settings,
            settings_unreadable,
            run,
            run_unreadable,
            resume_offer,
            notices: Vec::new(),
            state_seq: 0,
            quitting: false,
        };
        (core, report)
    }

    /// Takes in a loaded catalog and builds its search index. `load_catalog` never fails, but
    /// a list with no games (a broken build's snapshot) never replaces one in hand; its notice
    /// still shows, so the cause stays visible.
    pub fn set_catalog(&mut self, catalog: Catalog) {
        self.catalog_loading = false;
        if catalog.games.is_empty()
            && let Some(loaded) = self.catalog.as_mut()
        {
            loaded.catalog.notice = catalog.notice;
            return;
        }
        let index = SearchIndex::new(&catalog.games);
        let by_id: HashMap<u64, usize> = catalog
            .games
            .iter()
            .enumerate()
            .map(|(position, game)| (game.id, position))
            .collect();
        self.catalog = Some(LoadedCatalog {
            catalog,
            index,
            by_id,
        });
    }
}
