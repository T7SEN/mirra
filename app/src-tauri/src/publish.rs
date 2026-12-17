// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! Every state the window and the tray see goes out here. A thread takes its snapshot under
//! the core lock and publishes after letting go of it, so two snapshots can arrive out of
//! order; the older one is dropped, because the newer one is already out.

use std::sync::{Mutex, PoisonError};

use tauri::AppHandle;

use crate::state::Snapshot;

/// The number of the last snapshot sent.
static LAST_SENT: Mutex<u64> = Mutex::new(0);

/// True when `seq` is newer than every snapshot sent so far; records it as sent.
pub fn take_turn(last_sent: &mut u64, seq: u64) -> bool {
    if seq <= *last_sent {
        return false;
    }
    *last_sent = seq;
    true
}

/// Sends the snapshot to the tray and the window unless a newer one went out first. The lock
/// is held while sending so the two messages queue in number order. It never waits on the main
/// thread: from another thread both sends only queue a message for it.
pub fn publish(app: &AppHandle, snapshot: Snapshot) {
    let mut last_sent = LAST_SENT.lock().unwrap_or_else(PoisonError::into_inner);
    if !take_turn(&mut last_sent, snapshot.seq) {
        return;
    }
    crate::tray::post_refresh(app, snapshot.state.clone());
    crate::commands::emit_app_state(app, snapshot.state);
}

#[cfg(test)]
mod tests {
    use super::take_turn;

    #[test]
    fn older_snapshots_are_dropped() {
        let mut last_sent = 0;
        assert!(take_turn(&mut last_sent, 1));
        assert!(take_turn(&mut last_sent, 3), "a gap is fine");
        assert!(!take_turn(&mut last_sent, 2), "overtaken by 3");
        assert!(!take_turn(&mut last_sent, 3), "already sent");
        assert!(take_turn(&mut last_sent, 4));
        assert_eq!(last_sent, 4);
    }
}
