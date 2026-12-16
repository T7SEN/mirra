// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

import { render, screen } from "@testing-library/react";
import { expect, it } from "vitest";
import { App } from "./App.tsx";

// Vitest, jsdom and the DOM matchers all run on the empty app.
it("placeholder_page_renders", () => {
  render(<App />);
  expect(screen.getByRole("heading", { name: "Mirra" })).toBeInTheDocument();
});
