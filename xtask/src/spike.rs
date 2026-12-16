// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! The detection spike. Only a person runs it, by hand, with a game they pick: it is the one
//! command that starts a stand-in under a real game's name.

use std::fs;
use std::path::{Path, PathBuf};

use crate::Env;
use crate::launch;
use crate::list::{self, LIST_URL};
use crate::pathcheck::{self, is_app_id};
use crate::size;

const DEFAULT_MINUTES: u32 = 2;
const MAX_MINUTES: u32 = 10;

#[derive(Debug, PartialEq, Eq)]
pub struct SpikeArgs {
    pub game: String,
    pub id: Option<String>,
    pub exe: Option<String>,
    pub minutes: u32,
    pub dry_run: bool,
}

pub const USAGE: &str = "usage: cargo xtask spike --game \"<name>\" [--id <appId>] [--exe \"<path>\"] [--minutes <1-10>] [--dry-run]";

pub fn parse_args(args: &[String]) -> Result<SpikeArgs, String> {
    let mut game = None;
    let mut id = None;
    let mut exe = None;
    let mut minutes = None;
    let mut dry_run = false;
    let mut iter = args.iter();
    while let Some(flag) = iter.next() {
        let mut value = |slot: &mut Option<String>| -> Result<(), String> {
            if slot.is_some() {
                return Err(format!("{flag} is given twice"));
            }
            let v = iter.next().ok_or_else(|| format!("{flag} needs a value"))?;
            *slot = Some(v.clone());
            Ok(())
        };
        match flag.as_str() {
            "--game" => value(&mut game)?,
            "--id" => value(&mut id)?,
            "--exe" => value(&mut exe)?,
            "--minutes" => value(&mut minutes)?,
            "--dry-run" if dry_run => return Err("--dry-run is given twice".to_owned()),
            "--dry-run" => dry_run = true,
            other => return Err(format!("unknown argument {other:?}\n{USAGE}")),
        }
    }

    let game = game.ok_or_else(|| format!("--game is required\n{USAGE}"))?;
    if game.trim().is_empty() {
        return Err("--game is empty".to_owned());
    }
    if let Some(id) = &id
        && !is_app_id(id)
    {
        return Err(format!("--id {id:?} is not 1 to 20 digits"));
    }
    if exe.as_deref().is_some_and(|e| e.trim().is_empty()) {
        return Err("--exe is empty".to_owned());
    }
    let minutes = match minutes {
        None => DEFAULT_MINUTES,
        Some(text) => parse_minutes(&text)?,
    };
    Ok(SpikeArgs {
        game,
        id,
        exe,
        minutes,
        dry_run,
    })
}

fn parse_minutes(text: &str) -> Result<u32, String> {
    let error =
        || format!("--minutes must be a whole number from 1 to {MAX_MINUTES}, not {text:?}");
    if text.is_empty() || text.len() > 2 || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(error());
    }
    match text.parse::<u32>() {
        Ok(n) if (1..=MAX_MINUTES).contains(&n) => Ok(n),
        _ => Err(error()),
    }
}

/// Everything the spike settles before it touches the disk.
#[derive(Debug)]
pub struct Plan {
    pub id: String,
    pub name: String,
    pub executable: String,
    pub dest: PathBuf,
}

pub fn plan(
    entries: &[serde_json::Value],
    args: &SpikeArgs,
    local_app_data: &Path,
) -> Result<Plan, String> {
    let entry =
        list::resolve(entries, &args.game, args.id.as_deref()).map_err(|e| e.to_string())?;
    let id = list::entry_id(entry).to_owned();
    let name = list::entry_name(entry).to_owned();
    if !is_app_id(&id) {
        return Err(format!(
            "the entry {name:?} has an id that is not 1 to 20 digits: {id:?}"
        ));
    }
    let picked = match &args.exe {
        Some(wanted) => list::pick_named(entry, wanted),
        None => list::pick_executable(entry),
    };
    let executable = picked.map_err(|reasons| {
        let mut text = format!("{name} ({id}) has no executable the spike can use:");
        for reason in reasons {
            text.push_str("\n  ");
            text.push_str(&reason);
        }
        text
    })?;
    let dest = pathcheck::destination(local_app_data, &id, &executable)?;
    Ok(Plan {
        id,
        name,
        executable,
        dest,
    })
}

pub fn run(args: &[String], env: &Env) -> Result<(), String> {
    let args = parse_args(args)?;
    let local_app_data = env
        .local_app_data
        .as_deref()
        .ok_or("LOCALAPPDATA is not set")?;
    // Checked before the download so a bad environment fails fast.
    let games_root = pathcheck::games_root(local_app_data)?;

    println!("fetching {LIST_URL}");
    let entries = list::fetch(LIST_URL)?;
    let plan = plan(&entries, &args, local_app_data)?;
    let line = launch::command_line(&plan.dest, &plan.name, args.minutes);

    println!("entry:       {} {}", plan.id, plan.name);
    println!("executable:  {}", plan.executable);
    println!("destination: {}", plan.dest.display());
    if args.dry_run {
        println!("command:     {line}");
        println!("dry run: no folder created, nothing copied, nothing started");
        return Ok(());
    }

    let stand_in =
        size::build_and_check(&env.cargo, &env.workspace_root, env.target_dir.as_deref())?;
    let bytes =
        fs::read(&stand_in).map_err(|e| format!("could not read {}: {e}", stand_in.display()))?;
    pathcheck::prepare_destination(&games_root, &plan.dest)?;
    if launch::install(&bytes, &plan.dest)? {
        println!("copied the stand-in to {}", plan.dest.display());
    } else {
        println!("the stand-in at the destination is already current");
    }
    println!("command:     {line}");
    let pid = launch::start(&plan.dest, &plan.name, args.minutes)?;
    let unit = if args.minutes == 1 {
        "minute"
    } else {
        "minutes"
    };
    println!("started PID {pid}");
    println!(
        "It exits on its own after {} {unit}. Check Discord for \"Playing {}\" within 30 seconds.",
        args.minutes, plan.name
    );
    Ok(())
}

#[cfg(test)]
#[path = "spike_tests.rs"]
mod tests;
