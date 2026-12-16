# Test log

One row per gate command, written after the command ran. Raw output worth keeping goes to docs/results/.

| Date | Phase | Command | Result | Note |
| --- | --- | --- | --- | --- |
| 2026-12-16 | P0, run 1 | `cargo fmt --all --check` | pass, exit 0 | |
| 2026-12-16 | P0, run 1 | `cargo clippy --workspace --all-targets -- -D warnings` | pass, exit 0 | Cargo prints 17 `unused_workspace_dependencies` warnings, one per pin no crate uses yet; they are not clippy lints and do not fail the command |
| 2026-12-16 | P0, run 1 | `cargo test --workspace` | pass, exit 0 | 0 tests; mirra-core is empty until P2 |
| 2026-12-16 | P0, run 1 | `cargo test -p mirra-core --release --test search -- --ignored` | not yet defined (P2) | exit 101, "no test target named `search`" |
| 2026-12-16 | P0, run 1 | `pnpm typecheck` | pass, exit 0 | `tsc -b` in app/ui, then `tsc -p scripts/tsconfig.json` |
| 2026-12-16 | P0, run 1 | `pnpm lint` | pass, exit 0 | Oxlint type-aware: 8 files, 143 rules, 0 diagnostics; Prettier check clean |
| 2026-12-16 | P0, run 1 | `pnpm test` | pass, exit 0 | 1 of 1: `placeholder_page_renders` |
| 2026-12-16 | P0, run 1 | `pnpm e2e` | pass, exit 0 | 4 of 4: `placeholder_page_passes_axe` at 1000x680 and 800x560, scale 1 and 1.5, axe WCAG 2.2 AA tags, 0 violations |
| 2026-12-16 | P0, run 1 | `pnpm contrast` | pass, exit 0 | 25 of 25 theme pairs at or above 4.5:1 |
| 2026-12-16 | P0, run 1 | `pnpm budget` | pass, exit 0 | Stand-in size not yet defined (P1); no installer built yet |
| 2026-12-16 | P0, run 1 | `cargo metadata --locked` | pass, exit 0 | REQ-DEV-01 |
| 2026-12-16 | P0, run 1 | `pnpm install --frozen-lockfile` | pass, exit 0 | REQ-DEV-01 |
| 2026-12-16 | P0, run 1 | Path and name scan of changed files | pass, 0 hits | 40 files |
| 2026-12-16 | P0, run 1 | Tracked files check | pass, 0 hits | 40 files listed |
| 2026-12-16 | P0, run 1 | Placeholder scan of changed files | pass, 0 hits | 40 files |
| 2026-12-16 | P0, run 1 | Copy rules scan of changed files | pass, 0 hits | 37 files; LICENSE and the two lockfiles skipped |
| 2026-12-16 | P0, run 1 | Private terms scan | not run | The terms list is not added yet |
| 2026-12-16 | P0, run 1 | Plain-language pass on changed text | done | Two passes, before and after the install; wording fixed in the README and in D-010 to D-013 |
| 2026-12-16 | P0, run 2 | `cargo fmt --all --check` | pass, exit 0 | |
| 2026-12-16 | P0, run 2 | `cargo clippy --workspace --all-targets -- -D warnings` | pass, exit 0 | The same 17 cargo warnings as run 1 |
| 2026-12-16 | P0, run 2 | `cargo test --workspace` | pass, exit 0 | 0 tests; mirra-core is empty until P2 |
| 2026-12-16 | P0, run 2 | `cargo test -p mirra-core --release --test search -- --ignored` | not yet defined (P2) | exit 101, "no test target named `search`" |
| 2026-12-16 | P0, run 2 | `pnpm typecheck` | pass, exit 0 | `tsc -b` in app/ui, then `tsc -p scripts/tsconfig.json` |
| 2026-12-16 | P0, run 2 | `pnpm lint` | pass, exit 0 | Oxlint type-aware: 8 files, 222 rules, 0 warnings and 0 errors; Prettier check clean |
| 2026-12-16 | P0, run 2 | `pnpm test` | pass, exit 0 | 1 of 1: `placeholder_page_renders` |
| 2026-12-16 | P0, run 2 | `pnpm e2e` | pass, exit 0 | 4 of 4: `placeholder_page_passes_axe` at 1000x680 and 800x560, scale 1 and 1.5, 0 violations |
| 2026-12-16 | P0, run 2 | `pnpm contrast` | pass, exit 0 | 63 of 63 pairs: text at 4.5:1, rings, dots and icons at 3:1; lowest is Daylight OK on base at 3.16 against 3:1 |
| 2026-12-16 | P0, run 2 | `pnpm budget` | pass, exit 0 | Stand-in size not yet defined (P1); no installer built yet |
| 2026-12-16 | P0, run 2 | `pnpm build` | pass, exit 0 | REQ-DEV-02; Vite build of the placeholder page, JS 219.34 kB (68.63 kB gzip) |
| 2026-12-16 | P0, run 2 | `cargo metadata --locked` | pass, exit 0 | REQ-DEV-01 |
| 2026-12-16 | P0, run 2 | `pnpm install --frozen-lockfile` | pass, exit 0 | REQ-DEV-01; the lockfile passes the strict one-day hold |
| 2026-12-16 | P0, run 2 | Path and name scan of changed files | pass, 0 hits | 40 files |
| 2026-12-16 | P0, run 2 | Tracked files check | pass, 0 hits | 40 files listed |
| 2026-12-16 | P0, run 2 | Placeholder scan of changed files | pass, 0 hits | 40 files |
| 2026-12-16 | P0, run 2 | Copy rules scan of changed files | pass, 0 hits | 37 files; LICENSE and the two lockfiles skipped |
| 2026-12-16 | P0, run 2 | Private terms scan | not run | The terms list is not added yet |
| 2026-12-16 | P0, run 2 | Plain-language pass on changed text | done | No changes beyond the fixes |
| 2026-12-16 | P0, after run 2 | Private terms scan | pass, 0 hits | Run once the terms list was added: 40 files before the commits, then 40 files and the 4 commit messages before the push |
