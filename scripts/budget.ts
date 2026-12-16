// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

import { existsSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";

// "8 MB or less" is read as 8,000,000 bytes, the stricter of the decimal and binary readings.
const INSTALLER_MAX_BYTES = 8_000_000;

const root = join(import.meta.dirname, "..");
const nsisDir = join(root, "target", "release", "bundle", "nsis");

let failures = 0;

// The stand-in crate does not exist yet; its size check joins this script with that crate.
console.log("stand-in size: not yet defined (P1)");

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
