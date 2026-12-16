// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The release stand-in size limit.
pub const STAND_IN_LIMIT_BYTES: u64 = 30_720;
pub const STAND_IN_EXE: &str = "mirra-stand-in.exe";

/// Where cargo puts the release stand-in, matching how cargo itself reads CARGO_TARGET_DIR when
/// it runs from the workspace root.
pub fn stand_in_path(workspace_root: &Path, target_dir: Option<&Path>) -> PathBuf {
    let target = match target_dir {
        Some(dir) if dir.is_absolute() => dir.to_path_buf(),
        Some(dir) => workspace_root.join(dir),
        None => workspace_root.join("target"),
    };
    target.join("release").join(STAND_IN_EXE)
}

pub fn group_thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn size_line(bytes: u64) -> String {
    let mark = if bytes <= STAND_IN_LIMIT_BYTES {
        "ok  "
    } else {
        "FAIL"
    };
    format!(
        "{mark} stand-in {STAND_IN_EXE}: {} bytes (limit {})",
        group_thousands(bytes),
        group_thousands(STAND_IN_LIMIT_BYTES)
    )
}

/// Builds the release stand-in with the cargo that started xtask, prints the size line and
/// returns the exe path, or fails on a build error or a size over the limit.
pub fn build_and_check(
    cargo: &OsString,
    workspace_root: &Path,
    target_dir: Option<&Path>,
) -> Result<PathBuf, String> {
    let status = Command::new(cargo)
        .args(["build", "-p", "mirra-stand-in", "--release", "--locked"])
        .current_dir(workspace_root)
        .status()
        .map_err(|e| format!("could not start cargo: {e}"))?;
    if !status.success() {
        println!("FAIL stand-in {STAND_IN_EXE}: release build failed ({status})");
        return Err("the stand-in release build failed".to_owned());
    }
    let exe = stand_in_path(workspace_root, target_dir);
    let bytes = fs::metadata(&exe)
        .map_err(|e| format!("could not read {}: {e}", exe.display()))?
        .len();
    println!("{}", size_line(bytes));
    if bytes > STAND_IN_LIMIT_BYTES {
        return Err("the stand-in is over its size limit".to_owned());
    }
    Ok(exe)
}

#[cfg(test)]
#[path = "size_tests.rs"]
mod tests;
