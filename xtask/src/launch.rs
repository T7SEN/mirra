// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use crate::pathcheck::is_link_or_reparse;

/// Quotes one argument the way `CommandLineToArgvW` reads it back.
pub fn quote_arg(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
        return arg.to_owned();
    }
    let mut out = String::from('"');
    let mut backslashes = 0usize;
    for c in arg.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                out.push_str(&"\\".repeat(backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            _ => {
                out.push_str(&"\\".repeat(backslashes));
                out.push(c);
                backslashes = 0;
            }
        }
    }
    out.push_str(&"\\".repeat(backslashes * 2));
    out.push('"');
    out
}

pub fn stand_in_args(title: &str, minutes: u32) -> [String; 4] {
    [
        "--title".to_owned(),
        title.to_owned(),
        "--max-minutes".to_owned(),
        minutes.to_string(),
    ]
}

pub fn command_line(exe: &Path, title: &str, minutes: u32) -> String {
    let mut line = quote_arg(&exe.display().to_string());
    for arg in stand_in_args(title, minutes) {
        line.push(' ');
        line.push_str(&quote_arg(&arg));
    }
    line
}

/// Writes `bytes` to `dest` unless the file already holds exactly them. Returns whether it wrote.
/// Refuses a link or junction at `dest` or at the partial file, so neither read nor write follows
/// one out of the games root.
pub fn install(bytes: &[u8], dest: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(dest) {
        Ok(meta) if is_link_or_reparse(&meta) => {
            return Err(format!(
                "refused: {} is a link or a junction",
                dest.display()
            ));
        }
        Ok(meta) if !meta.is_file() => {
            return Err(format!("refused: {} is not a regular file", dest.display()));
        }
        Ok(_) => {
            let existing =
                fs::read(dest).map_err(|e| format!("could not read {}: {e}", dest.display()))?;
            if existing == bytes {
                return Ok(false);
            }
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(format!("could not read {}: {e}", dest.display())),
    }

    // Written beside the target and renamed, so a half-written exe never carries the game's name.
    let partial = dest.with_extension("exe.part");
    match fs::symlink_metadata(&partial) {
        Ok(meta) if is_link_or_reparse(&meta) => {
            return Err(format!(
                "refused: {} is a link or a junction",
                partial.display()
            ));
        }
        Ok(meta) if meta.is_file() => fs::remove_file(&partial)
            .map_err(|e| format!("could not remove the stale {}: {e}", partial.display()))?,
        Ok(_) => {
            return Err(format!(
                "refused: {} is not a regular file",
                partial.display()
            ));
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(format!("could not read {}: {e}", partial.display())),
    }

    // create_new fails on anything that appeared at the name since the check, a link included.
    let written = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&partial)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_all()
        });
    if let Err(e) = written {
        if e.kind() != ErrorKind::AlreadyExists {
            let _ = fs::remove_file(&partial);
        }
        return Err(format!("could not write {}: {e}", partial.display()));
    }
    fs::rename(&partial, dest).map_err(|e| {
        let _ = fs::remove_file(&partial);
        format!("could not move the stand-in to {}: {e}", dest.display())
    })?;
    Ok(true)
}

/// Starts the stand-in detached from this console and returns its PID without waiting.
pub fn start(exe: &Path, title: &str, minutes: u32) -> Result<u32, String> {
    let child = Command::new(exe)
        .args(stand_in_args(title, minutes))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("could not start {}: {e}", exe.display()))?;
    Ok(child.id())
}

#[cfg(test)]
#[path = "launch_tests.rs"]
mod tests;
