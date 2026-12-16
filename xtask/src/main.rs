// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

mod launch;
mod list;
mod pathcheck;
mod size;
mod snapshot;
mod spike;

use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// What the tasks read from the environment, gathered once here so the modules stay testable.
pub struct Env {
    pub cargo: OsString,
    pub workspace_root: PathBuf,
    pub target_dir: Option<PathBuf>,
    pub local_app_data: Option<PathBuf>,
}

const USAGE: &str = "usage: cargo xtask <task>\n\
    \n\
    tasks:\n  \
    stand-in-size      build the release stand-in and check it against the size limit\n  \
    spike              start the stand-in under a real game's path (run by hand only)\n  \
    refresh-snapshot   read Discord's live list and rewrite the bundled snapshot";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args = env::args_os()
        .skip(1)
        .map(|arg| {
            arg.into_string()
                .map_err(|arg| format!("an argument is not valid Unicode: {arg:?}"))
        })
        .collect::<Result<Vec<String>, String>>()?;
    let env = read_env()?;
    match args.split_first() {
        Some((task, rest)) if task == "stand-in-size" => {
            if !rest.is_empty() {
                return Err(format!("stand-in-size takes no arguments\n{USAGE}"));
            }
            size::build_and_check(&env.cargo, &env.workspace_root, env.target_dir.as_deref())
                .map(|_| ())
        }
        Some((task, rest)) if task == "spike" => spike::run(rest, &env),
        Some((task, rest)) if task == "refresh-snapshot" => {
            if !rest.is_empty() {
                return Err(format!("refresh-snapshot takes no arguments\n{USAGE}"));
            }
            snapshot::run(&env)
        }
        Some((task, _)) => Err(format!("unknown task {task:?}\n{USAGE}")),
        None => Err(USAGE.to_owned()),
    }
}

fn read_env() -> Result<Env, String> {
    let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("the xtask folder has no parent")?
        .to_path_buf();
    Ok(Env {
        cargo: env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo")),
        workspace_root,
        target_dir: env::var_os("CARGO_TARGET_DIR")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from),
        local_app_data: env::var_os("LOCALAPPDATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from),
    })
}
