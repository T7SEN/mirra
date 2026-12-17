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
| 2026-12-16 | P1, run 1 | `cargo fmt --all --check` | pass, exit 0 | |
| 2026-12-16 | P1, run 1 | `cargo clippy --workspace --all-targets -- -D warnings` | pass, exit 0 | 13 cargo `unused_workspace_dependencies` warnings remain, one per pin no crate uses yet |
| 2026-12-16 | P1, run 1 | `cargo test --workspace` | pass, exit 0 | 52 tests: 18 stand-in argument tests, 34 xtask tests |
| 2026-12-16 | P1, run 1 | `cargo test -p mirra-core --release --test search -- --ignored` | not yet defined (P2) | exit 101, "no test target named `search`" |
| 2026-12-16 | P1, run 1 | `pnpm typecheck` | pass, exit 0 | |
| 2026-12-16 | P1, run 1 | `pnpm lint` | pass, exit 0 | Oxlint and Prettier clean |
| 2026-12-16 | P1, run 1 | `pnpm test` | pass, exit 0 | 1 of 1 |
| 2026-12-16 | P1, run 1 | `pnpm e2e` | pass, exit 0 | 4 of 4 with axe |
| 2026-12-16 | P1, run 1 | `pnpm contrast` | pass, exit 0 | 63 of 63 |
| 2026-12-16 | P1, run 1 | `pnpm budget` | pass, exit 0 | Stand-in 14,848 bytes, limit 30,720 (REQ-STAND-04, REQ-PERF-06); no installer built yet |
| 2026-12-16 | P1, run 1 | `cargo xtask stand-in-size` | pass, exit 0 | 14,848 bytes |
| 2026-12-16 | P1, run 1 | `cargo tree -p mirra-stand-in -e normal` | pass, exit 0 | windows-sys 0.101.0 and windows-link 0.101.0 only (REQ-STAND-05) |
| 2026-12-16 | P1, run 1 | `dumpbin /imports` on the release stand-in | pass, exit 0 | kernel32, gdi32, user32, gdiplus, dwmapi; no network library (REQ-STAND-05). The first try exited 157 because Git Bash rewrote `/imports` as a path |
| 2026-12-16 | P1, run 1 | `cargo metadata --locked` | pass, exit 0 | REQ-DEV-01 |
| 2026-12-16 | P1, run 1 | Test stand-in window, `mirra-selftest.exe --max-minutes 1`, three runs | pass | Each closed itself after 60.1 s with exit code 0 (REQ-STAND-03); captures at 100% scaling match the stand-in design, with and without a PNG icon (REQ-STAND-02) |
| 2026-12-16 | P1, run 1 | `cargo xtask spike --game "Minecraft" --dry-run` | pass, exit 0 | Picks `content/minecraft.exe`; creates, copies and starts nothing |
| 2026-12-16 | P1, run 1 | Live list check for `mirra-selftest.exe` | pass, 0 entries | 25,764 entries read once |
| 2026-12-16 | P1, run 1 | Path and name, copy rules, placeholder, tracked files and private terms scans | pass, 0 hits each | |
| 2026-12-16 | P1, run 1 | Plain-language pass on changed text | done | One stale count fixed in D-017; code comments unchanged |
| 2026-12-16 | P1, run 2 | `cargo fmt --all --check` | pass, exit 0 | |
| 2026-12-16 | P1, run 2 | `cargo clippy --workspace --all-targets -- -D warnings` | pass, exit 0 | The same 13 cargo `unused_workspace_dependencies` warnings |
| 2026-12-16 | P1, run 2 | `cargo test --workspace` | pass, exit 0 | 61 tests: 18 stand-in argument tests, 43 xtask tests |
| 2026-12-16 | P1, run 2 | `cargo test -p mirra-core --release --test search -- --ignored` | not yet defined (P2) | exit 101, "no test target named `search`" |
| 2026-12-16 | P1, run 2 | `pnpm typecheck` | pass, exit 0 | |
| 2026-12-16 | P1, run 2 | `pnpm lint` | pass, exit 0 | |
| 2026-12-16 | P1, run 2 | `pnpm test` | pass, exit 0 | 1 of 1 |
| 2026-12-16 | P1, run 2 | `pnpm e2e` | pass, exit 0 | 4 of 4 with axe |
| 2026-12-16 | P1, run 2 | `pnpm contrast` | pass, exit 0 | 63 of 63 |
| 2026-12-16 | P1, run 2 | `pnpm budget` | pass, exit 0 | Stand-in 14,848 bytes, limit 30,720 (REQ-STAND-04, REQ-PERF-06); no installer built yet |
| 2026-12-16 | P1, run 2 | `cargo xtask stand-in-size` | pass, exit 0 | 14,848 bytes |
| 2026-12-16 | P1, run 2 | `cargo tree -p mirra-stand-in -e normal` | pass, exit 0 | windows-sys 0.101.0 and windows-link 0.101.0 only (REQ-STAND-05) |
| 2026-12-16 | P1, run 2 | `dumpbin /imports` on the release stand-in | pass, exit 0 | kernel32, gdi32, user32, gdiplus, dwmapi; no network library (REQ-STAND-05) |
| 2026-12-16 | P1, run 2 | `cargo metadata --locked` | pass, exit 0 | REQ-DEV-01 |
| 2026-12-16 | P1, run 2 | Test stand-in window, `mirra-selftest.exe --max-minutes 1`, fourth run | pass | Closed itself after 60.1 s with exit code 0 (REQ-STAND-03); the capture matches the earlier runs |
| 2026-12-16 | P1, run 2 | `cargo xtask spike --game "Minecraft" --dry-run` | pass, exit 0 | Picks `minecraft/runtime/jre-x64/1.8.0_25/bin/javaw.exe`: Discord listed the entry's executables in a different order than in run 1. Creates, copies and starts nothing |
| 2026-12-16 | P1, run 2 | Path and name, copy rules, placeholder, tracked files and private terms scans | pass, 0 hits each | |
| 2026-12-16 | P1, run 2 | Plain-language pass on changed text | done | No change needed |
| 2026-12-16 | P1 | `cargo xtask spike --game "Minecraft" --minutes 2`, run by hand with Discord open | pass, reported by T7SEN | Discord showed "Playing" Minecraft for the stand-in at `minecraft/runtime/jre-x64/1.8.0_25/bin/javaw.exe` (REQ-STAND-06). Seconds to first show not reported; the start time and the card's 0:44 timer put it at 30 s or less, if the timer counts from detection. docs/results/2026-12-16-detection-spike.txt |
| 2026-12-16 | P1, run 3 | `cargo fmt --all --check` | pass, exit 0 | After the follow-up fixes: stand-in exit code, older dark title bar, name cap in UTF-16 units, `spike --exe` |
| 2026-12-16 | P1, run 3 | `cargo clippy --workspace --all-targets -- -D warnings` | pass, exit 0 | The same 13 cargo `unused_workspace_dependencies` warnings |
| 2026-12-16 | P1, run 3 | `cargo test --workspace` | pass, exit 0 | 65 tests: 18 stand-in argument tests, 47 xtask tests |
| 2026-12-16 | P1, run 3 | `cargo test -p mirra-core --release --test search -- --ignored` | not yet defined (P2) | exit 101, "no test target named `search`" |
| 2026-12-16 | P1, run 3 | `pnpm typecheck` | pass, exit 0 | |
| 2026-12-16 | P1, run 3 | `pnpm lint` | pass, exit 0 | |
| 2026-12-16 | P1, run 3 | `pnpm test` | pass, exit 0 | 1 of 1 |
| 2026-12-16 | P1, run 3 | `pnpm e2e` | pass, exit 0 | 4 of 4 with axe |
| 2026-12-16 | P1, run 3 | `pnpm contrast` | pass, exit 0 | 63 of 63 |
| 2026-12-16 | P1, run 3 | `pnpm budget` | pass, exit 0 | Stand-in 14,848 bytes, limit 30,720 (REQ-STAND-04, REQ-PERF-06); no installer built yet |
| 2026-12-16 | P1, run 3 | `cargo xtask stand-in-size` | pass, exit 0 | 14,848 bytes |
| 2026-12-16 | P1, run 3 | `cargo tree -p mirra-stand-in -e normal` | pass, exit 0 | windows-sys 0.101.0 and windows-link 0.101.0 only (REQ-STAND-05) |
| 2026-12-16 | P1, run 3 | `dumpbin /imports` on the release stand-in | pass, exit 0 | kernel32, gdi32, user32, gdiplus, dwmapi; no network library (REQ-STAND-05) |
| 2026-12-16 | P1, run 3 | `cargo metadata --locked` | pass, exit 0 | REQ-DEV-01 |
| 2026-12-16 | P1, run 3 | Test stand-in window, `mirra-selftest.exe --max-minutes 1`, fifth run | pass | Closed itself after 60.1 s with exit code 0 (REQ-STAND-03); dark title bar and layout as before |
| 2026-12-16 | P1, run 3 | `cargo xtask spike --game "Minecraft" --dry-run`, and again with `--exe "content/minecraft.exe"` | pass, exit 0 each | Without `--exe` this read picked the javaw.exe path; with it, `content/minecraft.exe`. Creates, copies and starts nothing |
| 2026-12-16 | P1, run 3 | Path and name, copy rules, placeholder, tracked files and private terms scans | pass, 0 hits each | |
| 2026-12-16 | P1 | `cargo xtask spike --game "Minecraft" --exe "content/minecraft.exe" --minutes 2`, run by hand with Discord open | pass, reported by T7SEN | Discord showed Minecraft as playing in under 4 seconds from starting the command, as T7SEN reported (REQ-STAND-06). Second path tested: `content/minecraft.exe`. docs/results/2026-12-16-detection-spike.txt |
| 2026-12-16 | P2 | `cargo xtask refresh-snapshot` (one read of the live list) | pass, exit 0 | 25,764 entries; 10,448 games and 11,136 executables kept; 0 executables named mirra-selftest.exe; 2,245,344 bytes of JSON, 508,317 bytes at zstd level 19 (REQ-LIST-04) |
| 2026-12-16 | P2, run 1 | `cargo fmt --all --check` | pass, exit 0 | |
| 2026-12-16 | P2, run 1 | `cargo clippy --workspace --all-targets -- -D warnings` | pass, exit 0 | 7 unused workspace dependency warnings (pins for P3 and P4) |
| 2026-12-16 | P2, run 1 | `cargo test --workspace` | pass, exit 0 | 112 passed, 1 ignored: core badges 6, catalog 8, exe_safety 10, gamelist 7, search 5; stand-in 18; xtask 58 |
| 2026-12-16 | P2, run 1 | `cargo test -p mirra-core --release --test search -- --ignored` | pass, exit 0 | `fast_on_bundled`: 10,448 games, 200 queries, max 2.132 ms, median 676.4 µs, limit 5 ms (REQ-SRCH-02, REQ-PERF-05) |
| 2026-12-16 | P2, run 1 | `pnpm typecheck` | pass, exit 0 | |
| 2026-12-16 | P2, run 1 | `pnpm lint` | pass, exit 0 | |
| 2026-12-16 | P2, run 1 | `pnpm test` | pass, exit 0 | 1 of 1 |
| 2026-12-16 | P2, run 1 | `pnpm e2e` | pass, exit 0 | 4 of 4 with axe |
| 2026-12-16 | P2, run 1 | `pnpm contrast` | pass, exit 0 | 63 of 63 |
| 2026-12-16 | P2, run 1 | `pnpm budget` | pass, exit 0 | Stand-in 14,848 bytes, limit 30,720; no installer built yet |
| 2026-12-16 | P2, run 1 | `cargo metadata --locked` | pass, exit 0 | REQ-DEV-01 |
| 2026-12-16 | P2, run 1 | Copy rules, path and name, placeholder, tracked files and private terms scans | pass, 0 hits each | 1 placeholder allowed on record (badge figures) |
| 2026-12-16 | P2, run 2 | `cargo fmt --all --check` | pass, exit 0 | After the review fixes |
| 2026-12-16 | P2, run 2 | `cargo clippy --workspace --all-targets -- -D warnings` | pass, exit 0 | 7 unused workspace dependency warnings (pins for P3 and P4) |
| 2026-12-16 | P2, run 2 | `cargo test --workspace` | pass, exit 0 | 113 passed, 1 ignored: core badges 6, catalog 9, exe_safety 10, gamelist 7, search 5; stand-in 18; xtask 58 |
| 2026-12-16 | P2, run 2 | `cargo test -p mirra-core --release --test search -- --ignored` | pass, exit 0 | `fast_on_bundled`: 10,448 games, 200 queries, max 2.3773 ms, median 558 µs, limit 5 ms (REQ-SRCH-02, REQ-PERF-05) |
| 2026-12-16 | P2, run 2 | `pnpm typecheck` | pass, exit 0 | |
| 2026-12-16 | P2, run 2 | `pnpm lint` | pass, exit 0 | |
| 2026-12-16 | P2, run 2 | `pnpm test` | pass, exit 0 | 1 of 1 |
| 2026-12-16 | P2, run 2 | `pnpm e2e` | pass, exit 0 | 4 of 4 with axe |
| 2026-12-16 | P2, run 2 | `pnpm contrast` | pass, exit 0 | 63 of 63 |
| 2026-12-16 | P2, run 2 | `pnpm budget` | pass, exit 0 | Stand-in 14,848 bytes, limit 30,720; no installer built yet |
| 2026-12-16 | P2, run 2 | `cargo metadata --locked` | pass, exit 0 | REQ-DEV-01 |
| 2026-12-16 | P2, run 2 | Copy rules, path and name, placeholder, tracked files and private terms scans | pass, 0 hits each | 1 placeholder allowed on record (badge figures) |
| 2026-12-16 | P2, run 3 | `cargo fmt --all --check` | pass, exit 0 | After the follow-up fixes: duplicate-id pick by content (D-021), long test files split |
| 2026-12-16 | P2, run 3 | `cargo clippy --workspace --all-targets -- -D warnings` | pass, exit 0 | 7 unused workspace dependency warnings (pins for P3 and P4) |
| 2026-12-16 | P2, run 3 | `cargo test --workspace` | pass, exit 0 | 114 passed, 1 ignored: core badges 6, catalog 9, exe_safety 10, gamelist 8, search 5; stand-in 18; xtask 58 |
| 2026-12-16 | P2, run 3 | `cargo test -p mirra-core --release --test search -- --ignored` | pass, exit 0 | `fast_on_bundled`: 10,448 games, 200 queries, max 722.7 µs, median 331.3 µs, limit 5 ms (REQ-SRCH-02, REQ-PERF-05) |
| 2026-12-16 | P2, run 3 | `pnpm typecheck` | pass, exit 0 | |
| 2026-12-16 | P2, run 3 | `pnpm lint` | pass, exit 0 | |
| 2026-12-16 | P2, run 3 | `pnpm test` | pass, exit 0 | 1 of 1 |
| 2026-12-16 | P2, run 3 | `pnpm e2e` | pass, exit 0 | 4 of 4 with axe |
| 2026-12-16 | P2, run 3 | `pnpm contrast` | pass, exit 0 | 63 of 63 |
| 2026-12-16 | P2, run 3 | `pnpm budget` | pass, exit 0 | Stand-in 14,848 bytes, limit 30,720; no installer built yet |
| 2026-12-16 | P2, run 3 | `cargo metadata --locked` | pass, exit 0 | REQ-DEV-01 |
| 2026-12-16 | P2, run 3 | Copy rules, path and name, placeholder, tracked files and private terms scans | pass, 0 hits each | 1 placeholder allowed on record (badge figures) |
| 2026-12-16 | P2, run 4 | `cargo fmt --all --check` | pass, exit 0 | After a stronger duplicate-id test (fails if either sort in the content key is removed, checked by removing each) |
| 2026-12-16 | P2, run 4 | `cargo clippy --workspace --all-targets -- -D warnings` | pass, exit 0 | 7 unused workspace dependency warnings (pins for P3 and P4) |
| 2026-12-16 | P2, run 4 | `cargo test --workspace` | pass, exit 0 | 114 passed, 1 ignored: core badges 6, catalog 9, exe_safety 10, gamelist 8, search 5; stand-in 18; xtask 58 |
| 2026-12-16 | P2, run 4 | `cargo test -p mirra-core --release --test search -- --ignored` | pass, exit 0 | `fast_on_bundled`: 10,448 games, 200 queries, max 770.4 µs, median 328.5 µs, limit 5 ms (REQ-SRCH-02, REQ-PERF-05) |
| 2026-12-16 | P2, run 4 | `pnpm typecheck` | pass, exit 0 | |
| 2026-12-16 | P2, run 4 | `pnpm lint` | pass, exit 0 | |
| 2026-12-16 | P2, run 4 | `pnpm test` | pass, exit 0 | 1 of 1 |
| 2026-12-16 | P2, run 4 | `pnpm e2e` | pass, exit 0 | 4 of 4 with axe |
| 2026-12-16 | P2, run 4 | `pnpm contrast` | pass, exit 0 | 63 of 63 |
| 2026-12-16 | P2, run 4 | `pnpm budget` | pass, exit 0 | Stand-in 14,848 bytes, limit 30,720; no installer built yet |
| 2026-12-16 | P2, run 4 | `cargo metadata --locked` | pass, exit 0 | REQ-DEV-01 |
| 2026-12-16 | P2, run 4 | Copy rules, path and name, placeholder, tracked files and private terms scans | pass, 0 hits each | 1 placeholder allowed on record (badge figures) |
| 2026-12-16 | P2, refresh 2 | `cargo xtask refresh-snapshot` (one read of the live list, after D-021) | pass, exit 0 | 25,764 entries; 10,448 games and 11,136 executables kept; 0 raw mirra-selftest.exe hits; written file byte for byte the same as the 17:32 snapshot (SHA-256 and 508,317 bytes match), so the repeated-id rule picks the same games from this list |
| 2026-12-16 | P2, run 5 | `cargo fmt --all --check` | pass, exit 0 | After the camelCase fix in search |
| 2026-12-16 | P2, run 5 | `cargo clippy --workspace --all-targets -- -D warnings` | pass, exit 0 | 7 unused workspace dependency warnings, the pins for P3 and P4 |
| 2026-12-16 | P2, run 5 | `cargo test --workspace` | pass, exit 0 | 116 passed, 1 ignored (search 7 with the new `camel_case_word_start_ranks_higher` and `every_folding_lowercase_letter_is_safe`); the new safety test failed with its guard line removed, then passed with it back |
| 2026-12-16 | P2, run 5 | `cargo test -p mirra-core --release --test search -- --ignored --nocapture` | pass, exit 0 | REQ-SRCH-02: 200 queries over 10,448 games, max 907.9 µs, median 376.5 µs |
| 2026-12-16 | P2, run 5 | `pnpm typecheck`, `pnpm lint`, `pnpm test`, `pnpm e2e` | pass, exit 0 each | Vitest 1 of 1; Playwright 4 of 4 with the axe scan |
| 2026-12-16 | P2, run 5 | `pnpm contrast` | pass, exit 0 | 63 of 63 |
| 2026-12-16 | P2, run 5 | `pnpm budget` | pass, exit 0 | Stand-in 14,848 bytes, limit 30,720; no installer built yet |
| 2026-12-16 | P2, run 5 | `cargo metadata --locked` | pass, exit 0 | REQ-DEV-01 |
| 2026-12-16 | P2, run 5 | Copy rules, path and name, placeholder, tracked files and private terms scans | pass, 0 hits each | 1 placeholder allowed on record (badge figures) |
| 2026-12-16 | P2, run 6 | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` | pass, exit 0 each | After two more search tests; 7 unused workspace dependency warnings, the pins for P3 and P4 |
| 2026-12-16 | P2, run 6 | `cargo test --workspace` | pass, exit 0 | 118 passed, 1 ignored (search 9 with `every_folding_letter_is_found_from_a_plain_query` and `bundled_names_with_special_letters_never_panic`, the second searching the bundled names in a debug build); the first failed with the `İ` mapping removed, then passed with it back |
| 2026-12-16 | P2, run 6 | `cargo test -p mirra-core --release --test search -- --ignored --nocapture` | pass, exit 0 | REQ-SRCH-02: 200 queries over 10,448 games, max 1.2655 ms, median 387.2 µs |
| 2026-12-16 | P2, run 6 | `pnpm typecheck`, `pnpm lint`, `pnpm test`, `pnpm e2e`, `pnpm contrast`, `pnpm budget`, `cargo metadata --locked` | pass, exit 0 each | Vitest 1 of 1; Playwright 4 of 4 with the axe scan; 63 of 63; stand-in 14,848 bytes, limit 30,720 |
| 2026-12-16 | P2, run 6 | Copy rules, path and name, placeholder, tracked files and private terms scans | pass, 0 hits each | 1 placeholder allowed on record (badge figures) |
| 2026-12-16 | P3, run 1 | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` | pass, exit 0 each | 6 unused workspace dependency warnings, the Tauri pins for P4 |
| 2026-12-16 | P3, run 1 | `cargo test --workspace` | pass, exit 0 | 157 passed, 1 ignored (process 14, variety 13, store 12 new; no test starts a real process) |
| 2026-12-16 | P3, run 1 | `cargo test -p mirra-core --release --test search -- --ignored --nocapture` | pass, exit 0 | REQ-SRCH-02: 200 queries over 10,448 games, max 783.7 µs, median 380.5 µs |
| 2026-12-16 | P3, run 1 | `pnpm typecheck`, `pnpm lint`, `pnpm test`, `pnpm e2e`, `pnpm contrast`, `pnpm budget`, `cargo metadata --locked` | pass, exit 0 each | Vitest 1 of 1; Playwright 4 of 4 with the axe scan; 63 of 63; stand-in 14,848 bytes, limit 30,720 |
| 2026-12-16 | P3, run 1 | Copy rules, path and name, placeholder, tracked files and private terms scans | pass, 0 hits each | On the 17 code and docs files changed at scan time |
| 2026-12-16 | P3, run 2 | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` | pass, exit 0 each | After the review fixes; 6 unused workspace dependency warnings, the Tauri pins for P4 |
| 2026-12-16 | P3, run 2 | `cargo test --workspace` | pass, exit 0 | 176 passed, 1 ignored (process 27, variety 15, store 16; no test starts a real process) |
| 2026-12-16 | P3, run 2 | `cargo test -p mirra-core --release --test search -- --ignored --nocapture` | pass, exit 0 | REQ-SRCH-02: 200 queries over 10,448 games, max 946.6 µs, median 377.4 µs |
| 2026-12-16 | P3, run 2 | `pnpm typecheck`, `pnpm lint`, `pnpm test`, `pnpm e2e`, `pnpm contrast`, `pnpm budget`, `cargo metadata --locked` | pass, exit 0 each | Vitest 1 of 1; Playwright 4 of 4 with the axe scan; 63 of 63; stand-in 14,848 bytes, limit 30,720 |
| 2026-12-16 | P3, run 2 | Copy rules, path and name, placeholder, tracked files and private terms scans | pass, 0 hits each | On the 27 files changed at scan time |
| 2026-12-16 | P3, run 3 | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` | pass, exit 0 each | After the second review and its fixes; 6 unused workspace dependency warnings, the Tauri pins for P4 |
| 2026-12-16 | P3, run 3 | `cargo test --workspace` | pass, exit 0 | 182 passed, 1 ignored (process 31, variety 14, store 19; the minutes-plus-one test moved from variety to process) |
| 2026-12-16 | P3, run 3 | `cargo test -p mirra-core --release --test search -- --ignored --nocapture` | pass, exit 0 | REQ-SRCH-02: 200 queries over 10,448 games, max 2.9541 ms, median 722 µs (limit 5 ms) |
| 2026-12-16 | P3, run 3 | `pnpm typecheck`, `pnpm lint`, `pnpm test`, `pnpm e2e`, `pnpm contrast`, `pnpm budget`, `cargo metadata --locked` | pass, exit 0 each | Vitest 1 of 1; Playwright 4 of 4 with the axe scan; 63 of 63; stand-in 14,848 bytes, limit 30,720 |
| 2026-12-16 | P3, run 3 | Copy rules, path and name, placeholder, tracked files and private terms scans | pass, 0 hits each | On the 19 files changed since the P3 commits |
| 2026-12-17 | P3, run 4 | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` | pass, exit 0 each | After a review of the run file check; only its tests and doc comment changed; 6 unused workspace dependency warnings, the Tauri pins for P4 |
| 2026-12-17 | P3, run 4 | `cargo test --workspace` | pass, exit 0 | 182 passed, 1 ignored; five weakened copies of the run file check each fail a store test |
| 2026-12-17 | P3, run 4 | `cargo test -p mirra-core --release --test search -- --ignored --nocapture` | pass, exit 0 | REQ-SRCH-02: 200 queries over 10,448 games, max 1.7403 ms, median 668.3 µs |
| 2026-12-17 | P3, run 4 | `pnpm typecheck`, `pnpm lint`, `pnpm test`, `pnpm e2e`, `pnpm contrast`, `pnpm budget`, `cargo metadata --locked` | pass, exit 0 each | Vitest 1 of 1; Playwright 4 of 4 with the axe scan; 63 of 63; stand-in 14,848 bytes, limit 30,720 |
| 2026-12-17 | P3, run 4 | Copy rules, path and name, placeholder, tracked files and private terms scans | pass, 0 hits each | On the 2 files changed since the second P3 commits |
| 2026-12-17 | P3, before the push | The full gate on the committed tree at d413581, plus `cargo doc --no-deps -p mirra-core` | pass, exit 0 each | 182 passed, 1 ignored; REQ-SRCH-02: 200 queries over 10,448 games, max 1.5876 ms, median 479 µs; Vitest 1 of 1; Playwright 4 of 4 with the axe scan; 63 of 63; rustdoc gave one broken-link warning in badges.rs, fixed in the docs fix below; scans on the 29 files changed since the last push, all 107 tracked files and 23 commits 0 hits |
| 2026-12-17 | Docs fix | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` | pass, exit 0 each | 182 passed, 1 ignored; only a doc comment in badges.rs changed |
| 2026-12-17 | Docs fix | `cargo doc --no-deps --workspace` | pass, exit 0 | No rustdoc warning; the badge ladder's check marker in badges.rs is a code span, so it is no longer read as a link and stays searchable |
| 2026-12-17 | P4, spike | `target\release\mirra.exe --spike-cycles 5` after `cargo build -p mirra-app --release --features custom-protocol,spike` | pass, 4.31 MB | REQ-SHELL-01: private working set 4,521,984 bytes 10 s after the fifth window close (budget 20 MB), private bytes 6,459,392; one process left, no WebView2 process; exited by itself, code 0; docs/results/2026-12-17-tray-memory-spike.txt |
| 2026-12-17 | P4, finished shell | `target\release\mirra.exe --spike-cycles 5` after `cargo build -p mirra-app --release --features custom-protocol,spike` | pass, 15.61 MB (report) | REQ-PERF-01 report: private working set 16,371,712 bytes with the catalog loaded, private bytes 19,542,016; one process, exited code 0; docs/results/2026-12-17-tray-memory-spike.txt |
| 2026-12-17 | P4 gate run 1 | `cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace`; `cargo test -p mirra-core --release --test search -- --ignored`; `pnpm typecheck`; `pnpm lint`; `pnpm test`; `pnpm e2e`; `pnpm contrast`; `pnpm budget` | pass, all 10 exit 0 | 258 Rust tests passed, 1 ignored; search timing passed; UI 1 test; e2e 4 passed; contrast 63 of 63; stand-in 14,848 bytes; no installer built yet. Scans: trace 17 hits and voice 15 hits on the first run, fixed (comments named a git-excluded folder, test paths used a user folder, two comment words; the shell voice test's banned-word list added to the voice allow list), then 0 and 0; placeholder 0, private patterns 0, tracked files 0 |
| 2026-12-17 | P4 gate run 2, after the review fixes | the same 10 commands as gate run 1 | pass, all 10 exit 0 | 261 Rust tests passed, 1 ignored; search timing passed; UI 1; e2e 4 passed; contrast 63 of 63; stand-in 14,848 bytes. Scans: trace 0, voice 0, placeholder 0, private patterns 0 (31 patterns, 25 commits), tracked files 0 |
| 2026-12-17 | P4, fixed shell | `target\release\mirra.exe --spike-cycles 5`, then a second launch, after `cargo build -p mirra-app --release --features custom-protocol,spike` | pass, 11.23 MB (report) | After the review fixes: private working set 11,771,904 bytes, private bytes 15,245,312, one process; the second launch exited code 0 and the window opened in the first; exit code 0 with the shutdown log line; docs/results/2026-12-17-tray-memory-spike.txt |
| 2026-12-17 | P4 partial check after the last fixes (a non-fatal retry of a refused hotkey, a PID-reuse test) | `cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace` | pass, all 3 exit 0 | 262 Rust tests passed, 1 ignored; scans trace 0, voice 0, placeholder 0, private patterns 0. The UI commands were not rerun: no UI file changed since gate run 2 |
| 2026-12-17 | P4 follow-up checks on the fixed shell | spike with a second launch; hotkey and tray click on the dev build; startup error box; release identity beside the dev build with folder and registry lists | pass (report) | Spike 12.21 MB; release tray-only 12 MB; the hotkey, the tray click and a second launch each opened the window, and closing destroyed WebView2; the error box showed and the process exited with code 1; release and dev ran side by side; the only machine change was %LOCALAPPDATA%\Mirra, removed after; startup_ms 41 to 57 on warm release starts; docs/results/2026-12-17-tray-memory-spike.txt |
| 2026-12-17 | P4 gate run 3, after the review follow-ups | the same 10 commands as gate run 1 | pass, all 10 exit 0 | 266 Rust tests passed, 1 ignored; search timing passed; UI 1; e2e 4 passed; contrast 63 of 63; stand-in 14,848 bytes. Scans: trace 0, voice 0, placeholder 0, private patterns 0 (31 patterns, 28 commits), tracked files 0 |
| 2026-12-17 | P4 partial check after the Quit guard | `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace`; `cargo fmt --all --check`; the scans | pass, a partial check | clippy exit 0; 267 Rust tests passed, 1 ignored, with `nothing_starts_after_quit`; fmt exit 0; trace, voice, placeholder, private patterns and tracked files 0 |
| 2026-12-17 | P4 tray menu with test games | Recent games Play, Stop, Resume Variety run, Stop, Play then Quit, on the dev build with a scratch data root and two made-up games | pass (report) | Each item did its job; Quit exited with code 0 and stopped the running stand-in; startup cleanup stopped a stand-in left by a killed run; docs/results/2026-12-17-tray-memory-spike.txt |
| 2026-12-17 | P4 tray Resume for a paused run (D-032) | `cargo clippy -p mirra-app --all-targets -- -D warnings`; `cargo test -p mirra-app`; the tray menu check again on the dev build with test games | pass | clippy exit 0; 85 app tests passed with `tray_offers_resume_for_a_paused_run`; Resume after a tray Stop kept 7,000 ms and restarted the game |
| 2026-12-17 | P4 installer build, install and uninstall | `tauri build`; `Mirra_0.1.0_x64-setup.exe /S`; the installed app for 10 s; `uninstall.exe /S /DELETEAPPDATA`; folder and registry lists in the user's own terminal | pass, two findings | Installer 3,589,156 bytes; per user, no admin; installed tray-only 14.38 MB, startup_ms 46; uninstall removed everything it added, data\ included. Findings: the desktop shortcut and HKCU\Software\t7sen\Mirra are not named exceptions; docs/results/2026-12-17-tray-memory-spike.txt |
| 2026-12-17 | P4 partial check after the tray Resume change | `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace`; `cargo fmt --all --check`; the scans | pass, a partial check | clippy exit 0; 268 Rust tests passed, 1 ignored; fmt exit 0; trace, voice, placeholder, private patterns and tracked files 0 |
| 2026-12-17 | P4 full gate on the committed HEAD 09459a5 | the same 10 commands as gate run 1, then `cargo test -p mirra-core --release --test search -- --ignored --nocapture` three times | pass after a timing rerun | 9 of 10 exit 0 on the first run (268 Rust tests, UI 1, e2e 4, contrast 63 of 63, stand-in 14,848, installer 3,589,156); search timing failed once at 6.804 ms (median 644.8 µs), then passed three reruns at 1.594, 1.7448 and 1.6058 ms |
| 2026-12-17 | P4 commit 4515046 built on its own | `git archive 4515046`, then `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` in that folder | pass | clippy exit 0; 183 tests passed, 1 ignored |
| 2026-12-17 | P4 checks closed after the commits | the startup error box text read back; the tray menu on the release build with test games; release cold starts; the installer cases A to D (plain uninstall, silent update to 0.1.1, uninstall in update mode, the uninstaller window with the box ticked) in the user's own terminal | pass, one note | Both box texts read back as written; the release tray menu passed every step; cold starts 27 to 53 ms except one first start at 563 ms, not reproduced; plain uninstall and updates keep data\, the ticked box deletes it, nothing left after; docs/results/2026-12-17-tray-memory-spike.txt |
| 2026-12-17 | P4 Mirra's own Play in real Discord (T7SEN, by hand) | debug build; tray Recent games > Minecraft, then Stop, then Quit, with Discord open | pass | T7SEN: "Playing Minecraft" in about 4 seconds, cleared after Stop. Mirra ran data\games\1402418491272986635\content\minecraft.exe; session.json empty and no process left after Quit |
| 2026-12-17 | P4 installer case E: the 0.1.1 installer window over 0.1.0 | in the user's own terminal: silent 0.1.0 install, app start, marker in data\, then the 0.1.1 installer window with its defaults (only "Run Mirra" unticked), then a silent uninstall with /DELETEAPPDATA | pass | "Uninstall before installing" is the default; the old uninstaller window opens with "Delete the application data" unticked; after the update the entry reads 0.1.1, data\ and the marker are kept, the app logs version 0.1.1; the cleanup left nothing. The window was pressed partly by hand-written commands after the driving script stalled; docs/results/2026-12-17-tray-memory-spike.txt |
