// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

import { spawnSync } from "node:child_process";
import { existsSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";

// "8 MB or less" is read as 8,000,000 bytes, the stricter of the decimal and binary readings.
const INSTALLER_MAX_BYTES = 8_000_000;

const root = join(import.meta.dirname, "..");
const nsisDir = join(root, "target", "release", "bundle", "nsis");

let failures = 0;

// xtask owns the stand-in build and its limit, so this script only reports its result.
const standIn = spawnSync("cargo", ["xtask", "stand-in-size"], {
  cwd: root,
  stdio: "inherit",
  shell: false,
  timeout: 600_000,
});
// A timeout sets both error and signal, so error is checked first and counted once.
if (standIn.error !== undefined) {
  failures += 1;
  console.log(`FAIL stand-in size: cargo did not finish (${standIn.error.message})`);
} else if (standIn.signal !== null) {
  failures += 1;
  console.log(`FAIL stand-in size: cargo was stopped by ${standIn.signal}`);
} else if (standIn.status !== 0) {
  failures += 1;
}

const installers = existsSync(nsisDir)
  ? readdirSync(nsisDir).filter((name) => name.endsWith("-setup.exe"))
  : [];

if (installers.length === 0) {
  console.log("installer size: no installer built yet, nothing to check");
} else {
  for (const name of installers) {
    const bytes = statSync(join(nsisDir, name)).size;
    const pass = bytes <= INSTALLER_MAX_BYTES;
    if (!pass) {
      failures += 1;
    }
    const limit = INSTALLER_MAX_BYTES.toLocaleString("en-US");
    console.log(
      `${pass ? "ok  " : "FAIL"} installer ${name}: ${bytes.toLocaleString("en-US")} bytes (limit ${limit})`,
    );
  }
}

if (failures > 0) {
  process.exitCode = 1;
}
