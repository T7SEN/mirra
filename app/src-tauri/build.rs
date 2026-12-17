// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! Builds the stand-in in release and copies it to `OUT_DIR`, so Mirra.exe embeds it and the
//! portable zip stays one file (REQ-STAND-07). The stand-in gets its own target folder,
//! `target\stand-in-embed`, because the outer build holds the lock on the usual one.

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() -> Result<(), String> {
    build_stand_in()?;
    tauri_build::build();
    Ok(())
}

fn build_stand_in() -> Result<(), String> {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").map_err(|e| e.to_string())?);
    let workspace = manifest
        .parent()
        .and_then(|app| app.parent())
        .ok_or("the app crate is not two folders below the workspace")?
        .to_path_buf();
    let target_dir = workspace.join("target").join("stand-in-embed");
    let cargo = env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());

    let mut cmd = Command::new(cargo);
    cmd.current_dir(&workspace)
        .args([
            "build",
            "--release",
            "--locked",
            "-p",
            "mirra-stand-in",
            "--target-dir",
        ])
        .arg(&target_dir);
    // The outer build's wrappers and flags (clippy's driver among them) are not meant for
    // this inner build, which builds the stand-in the same way whatever the outer build is.
    for var in [
        "RUSTC_WORKSPACE_WRAPPER",
        "RUSTC_WRAPPER",
        "CARGO_ENCODED_RUSTFLAGS",
        "CARGO_TARGET_DIR",
        "CARGO_BUILD_TARGET",
    ] {
        cmd.env_remove(var);
    }
    // A build script's stdout is read as instructions to cargo, so the inner build gets none.
    cmd.stdout(std::process::Stdio::null());
    let status = cmd
        .status()
        .map_err(|e| format!("could not run cargo: {e}"))?;
    if !status.success() {
        return Err(format!("the stand-in build failed: {status}"));
    }

    let built = target_dir.join("release").join("mirra-stand-in.exe");
    let out = PathBuf::from(env::var("OUT_DIR").map_err(|e| e.to_string())?);
    std::fs::copy(&built, out.join("mirra-stand-in.exe"))
        .map_err(|e| format!("could not copy {}: {e}", built.display()))?;
    println!("cargo:rustc-env=MIRRA_STAND_IN_BUILT={}", built.display());

    for path in [
        workspace.join("crates").join("mirra-stand-in"),
        workspace.join("Cargo.toml"),
        workspace.join("Cargo.lock"),
    ] {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    Ok(())
}
