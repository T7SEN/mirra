// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! The bundled snapshot of Discord's list, which the app falls back on when Discord cannot be
//! reached. It keeps only what the app can launch, written in Discord's own shape so the app
//! reads it with the same parser as the live list, and in a fixed order so a refresh changes
//! the file only when the list itself changed.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use mirra_core::exe_safety::{is_usable, usable_executables};
use mirra_core::{Executable, Game, parse_detectable};
use serde_json::Value;

use crate::Env;
use crate::list::{self, LIST_URL};

/// Discord's list holds over 10,000 launchable games; far fewer means a broken or changed read,
/// and a bad read must never replace a good snapshot. A snapshot needs more than this many games.
pub const MIN_GAMES: usize = 5_000;
pub const ZSTD_LEVEL: i32 = 19;
pub const SELFTEST_NAME: &str = "mirra-selftest.exe";

/// What a refresh would write, with the counts it prints.
#[derive(Debug)]
pub struct Snapshot {
    pub entries: usize,
    pub games: usize,
    pub executables: usize,
    pub selftest_hits: usize,
    pub json: Vec<u8>,
    pub compressed: Vec<u8>,
}

pub fn output_path(workspace_root: &Path) -> PathBuf {
    workspace_root
        .join("crates")
        .join("mirra-core")
        .join("assets")
        .join("gamelist.json.zst")
}

/// Whether the file name, after the last `/` or `\`, is the self-test name in any case.
pub fn is_selftest_name(name: &str) -> bool {
    name.rsplit(['/', '\\'])
        .next()
        .is_some_and(|file| file.eq_ignore_ascii_case(SELFTEST_NAME))
}

/// Raw executables named like the self-test, in any folder or os, before any rule runs.
fn selftest_hits(entries: &[Value]) -> usize {
    entries
        .iter()
        .filter_map(|entry| entry.get("executables").and_then(Value::as_array))
        .flatten()
        .filter_map(|exe| exe.get("name").and_then(Value::as_str))
        .filter(|name| is_selftest_name(name))
        .count()
}

/// The trim drops the self-test name as reserved, so a raw hit would vanish unseen; the only
/// place left to notice Discord listing it is the raw list.
fn refuse_selftest_hits(hits: usize) -> Result<(), String> {
    match hits {
        0 => Ok(()),
        1 => Err(format!(
            "refused: 1 executable in the list is named {SELFTEST_NAME}; the snapshot was not written"
        )),
        _ => Err(format!(
            "refused: {hits} executables in the list are named {SELFTEST_NAME}; the snapshot was not written"
        )),
    }
}

/// An entry's id as a number, or `None` when it has none the core would accept as digits.
fn numeric_id(entry: &Value) -> Option<u64> {
    let text = entry.get("id").and_then(Value::as_str)?;
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// Puts the raw entries in an order Discord's own order cannot change. The core keeps the first
/// entry of a duplicate id, so without this the winner would follow Discord's order. Inner
/// arrays are sorted first so two copies of one entry with reordered executables or aliases
/// compare the same.
fn canonical_order(mut entries: Vec<Value>) -> Vec<Value> {
    for entry in &mut entries {
        for key in ["executables", "aliases"] {
            if let Some(items) = entry.get_mut(key).and_then(Value::as_array_mut) {
                items.sort_by_cached_key(Value::to_string);
            }
        }
    }
    entries.sort_by_cached_key(|entry| {
        let id = numeric_id(entry);
        (id.is_none(), id, entry.to_string())
    });
    entries
}

/// Keeps each game's usable executables in the core's order, written with `/` separators.
/// Duplicates the core folds together collapse to one, so the result does not depend on
/// which spelling Discord listed first. Aliases are sorted with exact repeats removed, and
/// games are sorted by id.
pub fn trim(games: Vec<Game>) -> Vec<Game> {
    let mut trimmed: Vec<Game> = games
        .into_iter()
        .map(|game| {
            let executables = usable_executables(&game)
                .iter()
                .map(|target| Executable {
                    name: list::slash_form(target),
                    os: "win32".to_owned(),
                    is_launcher: false,
                })
                .filter(is_usable)
                .collect();
            let mut aliases = game.aliases;
            aliases.sort();
            aliases.dedup();
            Game {
                executables,
                aliases,
                ..game
            }
        })
        .filter(|game| !game.executables.is_empty())
        .collect();
    trimmed.sort_by_key(|game| game.id);
    trimmed
}

/// Refuses a snapshot of `min_games` games or fewer, too small to be a real list, or one that
/// holds the self-test name, which would let the app's own test show as a game.
pub fn check(games: &[Game], min_games: usize) -> Result<(), String> {
    if games.len() <= min_games {
        return Err(format!(
            "refused: only {} games remain, not more than {min_games}; the snapshot was not written",
            games.len()
        ));
    }
    if let Some(game) = games.iter().find(|game| {
        game.executables
            .iter()
            .any(|exe| is_selftest_name(&exe.name))
    }) {
        return Err(format!(
            "refused: {} ({}) holds {SELFTEST_NAME}; the snapshot was not written",
            game.name, game.id
        ));
    }
    Ok(())
}

/// One JSON string, escaped by `serde_json`.
fn push_str(out: &mut Vec<u8>, text: &str) -> Result<(), String> {
    serde_json::to_writer(&mut *out, text).map_err(|e| format!("could not write the JSON: {e}"))
}

/// Compact JSON in Discord's shape and key order. Keys are written by hand because a
/// `serde_json` map sorts its keys; `icon_hash` is left out when there is none, as Discord does.
pub fn to_json(games: &[Game]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    out.push(b'[');
    for (index, game) in games.iter().enumerate() {
        if index > 0 {
            out.push(b',');
        }
        out.extend_from_slice(b"{\"id\":");
        push_str(&mut out, &game.id.to_string())?;
        out.extend_from_slice(b",\"name\":");
        push_str(&mut out, &game.name)?;
        out.extend_from_slice(b",\"aliases\":[");
        for (alias_index, alias) in game.aliases.iter().enumerate() {
            if alias_index > 0 {
                out.push(b',');
            }
            push_str(&mut out, alias)?;
        }
        out.push(b']');
        if let Some(hash) = &game.icon_hash {
            out.extend_from_slice(b",\"icon_hash\":");
            push_str(&mut out, hash)?;
        }
        out.extend_from_slice(b",\"executables\":[");
        for (exe_index, exe) in game.executables.iter().enumerate() {
            if exe_index > 0 {
                out.push(b',');
            }
            out.extend_from_slice(b"{\"name\":");
            push_str(&mut out, &exe.name)?;
            out.extend_from_slice(b",\"os\":");
            push_str(&mut out, &exe.os)?;
            let tail: &[u8] = if exe.is_launcher {
                b",\"is_launcher\":true}"
            } else {
                b",\"is_launcher\":false}"
            };
            out.extend_from_slice(tail);
        }
        out.extend_from_slice(b"]}");
    }
    out.push(b']');
    Ok(out)
}

pub fn compress(json: &[u8]) -> Result<Vec<u8>, String> {
    zstd::encode_all(json, ZSTD_LEVEL).map_err(|e| format!("could not compress the JSON: {e}"))
}

/// Everything a refresh does short of the network and the disk.
pub fn build(bytes: &[u8], min_games: usize) -> Result<Snapshot, String> {
    let raw = list::parse_list(bytes)?;
    let entries = raw.len();
    let selftest_hits = selftest_hits(&raw);
    refuse_selftest_hits(selftest_hits)?;
    let ordered = serde_json::to_vec(&Value::Array(canonical_order(raw)))
        .map_err(|e| format!("could not reorder the list: {e}"))?;
    let games = parse_detectable(&ordered).map_err(|e| format!("refused: {e}"))?;
    let games = trim(games);
    check(&games, min_games)?;
    let json = to_json(&games)?;
    let compressed = compress(&json)?;
    Ok(Snapshot {
        entries,
        games: games.len(),
        executables: games.iter().map(|game| game.executables.len()).sum(),
        selftest_hits,
        json,
        compressed,
    })
}

/// Writes through a temp file in the same folder, so a failed write never leaves a half file
/// where the build expects the snapshot.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let folder = path
        .parent()
        .ok_or_else(|| format!("{} has no parent folder", path.display()))?;
    let file_name = path
        .file_name()
        .ok_or_else(|| format!("{} has no file name", path.display()))?;
    fs::create_dir_all(folder)
        .map_err(|e| format!("could not create {}: {e}", folder.display()))?;
    let mut temp_name = file_name.to_os_string();
    temp_name.push(".tmp");
    let temp = folder.join(temp_name);

    let written = File::create(&temp)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(&temp, path));
    written.map_err(|e| {
        // The temp file is only ever Mirra's own leftover, so removing it is safe.
        let _ = fs::remove_file(&temp);
        format!("could not write {}: {e}", path.display())
    })
}

pub fn run(env: &Env) -> Result<(), String> {
    println!("fetching {LIST_URL}");
    let bytes = list::fetch_bytes(LIST_URL)?;
    let snapshot = build(&bytes, MIN_GAMES)?;
    let path = output_path(&env.workspace_root);
    write_atomic(&path, &snapshot.compressed)?;

    println!("entries in the list:     {}", snapshot.entries);
    println!("games kept:              {}", snapshot.games);
    println!("executables kept:        {}", snapshot.executables);
    println!("raw {SELFTEST_NAME} hits: {}", snapshot.selftest_hits);
    println!("JSON bytes:              {}", snapshot.json.len());
    println!("compressed bytes:        {}", snapshot.compressed.len());
    println!("written to:              {}", path.display());
    Ok(())
}

#[cfg(test)]
#[path = "snapshot_tests.rs"]
mod tests;
