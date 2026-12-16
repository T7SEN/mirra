// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! Parser for Discord's detectable list. Discord can change the list at any time, so the outer
//! shape is checked strictly while a single bad entry or executable is dropped on its own,
//! without costing the rest of the list.

use std::collections::HashSet;

use serde_json::{Map, Value};

use crate::exe_safety::pick_launch_executable;
use crate::model::{Executable, Game};

const MAX_HASH_HEX: usize = 64;
const ANIMATED_PREFIX: &str = "a_";

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ListError {
    #[error("the list is not JSON")]
    NotJson,
    #[error("the list is not a JSON array")]
    NotArray,
    #[error("the list holds no launchable game")]
    NoLaunchableGames,
}

/// Parses Discord's list: strict on the outer shape, tolerant per entry, and keeps only games
/// with a launch target.
pub fn parse_detectable(bytes: &[u8]) -> Result<Vec<Game>, ListError> {
    let value: Value = serde_json::from_slice(bytes).map_err(|_| ListError::NotJson)?;
    let Value::Array(entries) = value else {
        return Err(ListError::NotArray);
    };

    let mut seen = HashSet::new();
    let games: Vec<Game> = entries
        .iter()
        .filter_map(parse_entry)
        .filter(|game| pick_launch_executable(game).is_some())
        .filter(|game| seen.insert(game.id))
        .collect();

    if games.is_empty() {
        return Err(ListError::NoLaunchableGames);
    }
    Ok(games)
}

/// One entry, or `None` when it is malformed. Executables with an `arguments` field are dropped.
pub fn parse_entry(entry: &Value) -> Option<Game> {
    let object = entry.as_object()?;
    let id = parse_id(object.get("id")?)?;
    let name = object.get("name")?.as_str()?;
    if name.trim().is_empty() {
        return None;
    }

    let aliases = match object.get("aliases") {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        _ => Vec::new(),
    };

    let icon_hash = object
        .get("icon_hash")
        .and_then(Value::as_str)
        .filter(|hash| is_valid_icon_hash(hash))
        .map(str::to_owned);

    let executables = match object.get("executables") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => items.iter().filter_map(parse_executable).collect(),
        Some(_) => return None,
    };

    Some(Game {
        id,
        name: name.to_owned(),
        aliases,
        icon_hash,
        executables,
    })
}

/// Discord sends ids as strings because they overflow a JavaScript number; a numeric id has
/// already lost precision somewhere, so it is refused rather than trusted.
fn parse_id(value: &Value) -> Option<u64> {
    let text = value.as_str()?;
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse::<u64>().ok().filter(|id| *id != 0)
}

fn parse_executable(value: &Value) -> Option<Executable> {
    let object: &Map<String, Value> = value.as_object()?;
    // A file name alone cannot reproduce an executable Discord matches with arguments.
    if object.get("arguments").is_some_and(|args| !args.is_null()) {
        return None;
    }
    let name = object.get("name")?.as_str()?;
    let os = object.get("os")?.as_str()?;
    let is_launcher = match object.get("is_launcher") {
        None => false,
        Some(flag) => flag.as_bool()?,
    };
    Some(Executable {
        name: name.to_owned(),
        os: os.to_owned(),
        is_launcher,
    })
}

/// `^(a_)?[0-9a-f]{1,64}$`, checked by hand.
pub fn is_valid_icon_hash(hash: &str) -> bool {
    let hex = hash.strip_prefix(ANIMATED_PREFIX).unwrap_or(hash);
    (1..=MAX_HASH_HEX).contains(&hex.len())
        && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
