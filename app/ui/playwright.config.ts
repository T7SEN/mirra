// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

import { defineConfig, devices } from "@playwright/test";

const PORT = 4173;
const SIZES = [
  { width: 1000, height: 680 },
  { width: 800, height: 560 },
] as const;
const SCALES = [1, 1.5] as const;

export default defineConfig({
  testDir: "./e2e",
  timeout: 30_000,
  // The whole run stays under the 10-minute command limit, server start included.
  globalTimeout: 540_000,
  forbidOnly: true,
  retries: 0,
  reporter: [["list"]],
  use: {
    baseURL: `http://127.0.0.1:${PORT}`,
  },
  projects: SIZES.flatMap((size) =>
    SCALES.map((scale) => ({
      name: `${size.width}x${size.height}@${scale}x`,
      use: { ...devices["Desktop Chrome"], viewport: size, deviceScaleFactor: scale },
    })),
  ),
  // Playwright starts the preview server and stops it when the run ends, so none is left running.
  webServer: {
    command: "pnpm run build:e2e && pnpm run preview:e2e",
    url: `http://127.0.0.1:${PORT}`,
    reuseExistingServer: false,
    timeout: 120_000,
  },
});
