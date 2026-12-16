// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";

// The e2e build loads at every window size and scale, and axe finds nothing.
test("placeholder_page_passes_axe", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "Mirra" })).toBeVisible();
  const results = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"])
    .analyze();
  expect(results.violations).toEqual([]);
});
