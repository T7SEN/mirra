// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! The game model shared by the list parser, the catalog cache and search.

use serde::{Deserialize, Serialize};

/// One executable from a Discord entry. Executables that carry an `arguments` field never reach
/// this type: the parser drops them, because a file name alone cannot reproduce them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Executable {
    pub name: String,
    pub os: String,
    pub is_launcher: bool,
}

/// A detectable game. Discord sends `id` as a string; the parser turns it into a number.
/// `icon_hash` holds only values that passed the hash check.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Game {
    pub id: u64,
    pub name: String,
    pub aliases: Vec<String>,
    pub icon_hash: Option<String>,
    pub executables: Vec<Executable>,
}

/// Where a stand-in goes under `games\<id>\`. `rel_dir` uses `\` and may be empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchTarget {
    pub rel_dir: String,
    pub file_name: String,
}
