# Decisions

Each entry records a departure from the project brief, or a choice the brief leaves open, with its date and source. Entries are never rewritten; a later entry replaces an earlier one and says so.

## D-001 American spelling

- Decision: American spelling everywhere (color, behavior, license), where the brief uses British spelling.
- Source: T7SEN, 2026-12-16, with the other voice rules (no dashes, a list of banned words).

## D-002 Data root

- Decision: Mirra keeps its data in `%LOCALAPPDATA%\Mirra\data\`, with stand-ins under `data\games\`.
- Reason: the per-user installer puts the program itself in `%LOCALAPPDATA%\Mirra\`, so the data gets its own subfolder.
- Source: T7SEN, 2026-12-16.

## D-003 Both Discord settings on the first run page

- Decision: the first run page names both Discord settings: the one under Activity Privacy that shares detected activities, and the one under Data & Privacy that badge progress needs.
- Reason: Discord's support pages say badge progress needs both, not Activity Privacy alone.
- Source: research, 2026-12-16; T7SEN approved the plan that includes it.

## D-004 Window size

- Decision: the window is resizable, 1000x680 by default and at least 800x560.
- Source: T7SEN, 2026-12-16.

## D-005 Badge ladders are community figures

- Decision: the Game Variety and Game Time ladders are labeled "Community figures, not confirmed by Discord" and stay unconfirmed until T7SEN checks them against a real Discord profile.
- Reason: Discord publishes no thresholds, tier names or tier count.
- Source: T7SEN, 2026-12-16.

## D-006 Choices in the approved setup plan

- Decision: TypeScript 6.0.3 (replaced by D-009); Rust edition 2024; fastrand for the Variety shuffle; GDI+ drawing PNG icons in the stand-in; the stand-in embedded in Mirra.exe; the 15 executables that carry an `arguments` field skipped in v1; a release workflow without tauri-action.
- Source: T7SEN, 2026-12-16, approval of the setup plan.

## D-007 Detectable list counts

- Decision: plans and copy use the counts read from Discord's list: 25,751 entries, 10,469 of them with a launchable Windows executable. The brief says about 21,700.
- Source: research, 2026-12-16, a read of `discord.com/api/applications/detectable`.

## D-008 Separate dev identity

- Decision: debug builds use the identifier `com.t7sen.mirra-dev`, the product name Mirra-dev and the data root `%LOCALAPPDATA%\Mirra-dev\data\`, so dev and release builds never share data.
- Source: T7SEN, 2026-12-16.

## D-009 Oxlint and TypeScript 7

- Decision: Oxlint 1.98.0 with oxlint-tsgolint 7.0.2009 lints the UI, type-aware, and TypeScript 7.0.2 type checks it. They replace ESLint, typescript-eslint and TypeScript 6.0.3.
- Reason: typescript-eslint 8.76.0 accepts only TypeScript below 6.1. At P0 each of the 44 rules the lint config names was confirmed to exist and to fire on a sample file (docs/results/2026-12-16-oxlint-rules.txt), so none falls back or is dropped. The other active rules come from Oxlint's correctness category for the enabled plugins (D-014) and were not tested one by one.
- Source: T7SEN, 2026-12-16, confirmed again later the same day.

## D-010 License: GPL-3.0-or-later

- Decision: Mirra is licensed under the GNU General Public License, version 3 or any later version. The brief proposed MIT.
- Reason: T7SEN wants copies to stay open source and to credit the author. Under GPL-3.0, anyone who gives others a copy or a changed version must offer them its source under the same license and keep the copyright notice. MIT also requires the notice, but it lets anyone ship a closed-source version.
- Source: T7SEN, 2026-12-16: copies must stay open source and must credit the author; the "or later" variant.

## D-011 Attribution term under GPL-3.0 section 7(b)

- Decision: NOTICE holds the copyright notice "Copyright (C) 2026 T7SEN (https://github.com/T7SEN)" and one added term, as section 7(b) of GPL-3.0 allows: copies and changed versions must keep the author attribution "Mirra by T7SEN (https://github.com/T7SEN)". LICENSE stays the unchanged GPL-3.0 text.
- Consequences: every source file starts with a two-line notice (the SPDX identifier, then the attribution and a pointer to NOTICE), because section 7 requires a notice in the source files that says where the added term is. The portable zip (P7) ships NOTICE next to LICENSE, and the Settings page (P6) shows the attribution with its legal notices.
- Source: T7SEN, 2026-12-16, including the notice name with the GitHub link.

## D-012 One-day hold on new package versions, strict

- Decision: pnpm-workspace.yaml sets `minimumReleaseAge: 1440` and `minimumReleaseAgeStrict: true`, and no package is excluded from the hold. A version published less than a day ago stops the install. In an interactive terminal pnpm offers to add it to `minimumReleaseAgeExclude`; that offer is always declined. At the defaults the hold is not strict, and pnpm adds such a version to the exclude list on its own and installs it.
- Reason: at P0, three pins (vite 8.4.4, lucide-react 1.92.0, tw-animate-css 1.5.0) were under a day old. T7SEN chose to wait until they matured rather than exclude them.
- Source: T7SEN, 2026-12-16, who chose to wait; pnpm.io/settings/dependency-resolution and the pnpm 12.29.0 CHANGELOG (the 12.3.0 entry on `minimumReleaseAgeStrict`), read 2026-12-16.

## D-013 shadcn CLI as a pinned devDependency

- Decision: `shadcn` 4.24.1 is a devDependency of app/ui with an exact pin, and components are added with `pnpm exec shadcn add` instead of `pnpm dlx`.
- Reason: shadcn 4's init makes index.css import `shadcn/tailwind.css`, which holds the custom variants, keyframes and utilities its components use. That file ships inside the CLI package, so the build needs the package installed. As a devDependency it adds 209 packages to the lockfile (246 before init, 455 after) and nothing to the app bundle, and the local CLI keeps every added component on the pinned version.
- Source: T7SEN, 2026-12-16.

## D-014 Oxlint plugins

- Decision: `.oxlintrc.json` enables the typescript, react, import, oxc, unicorn, jsx-a11y and vitest plugins, with the correctness category as errors and the 44 named rules on top. At P0 that is 222 active rules (`oxlint --print-config`).
- Reason: a `plugins` list replaces Oxlint's default set, so naming only typescript, react and import had switched off the default oxc and unicorn correctness rules. jsx-a11y catches accessibility mistakes in JSX before the axe scan sees a page, and vitest checks the tests themselves.
- Source: T7SEN, 2026-12-16, after the P0 review.

## D-015 xtask reads the live list with reqwest

- Decision: xtask, the development task runner, depends on the pinned reqwest 0.13.5 (blocking, `rustls`, gzip) and serde_json 1.0.157 to read `https://discord.com/api/applications/detectable` for `cargo xtask spike` and, from P2, `cargo xtask refresh-snapshot`. The stack table had listed reqwest for the shell only, and serde_json for the core and the shell.
- Consequences: rustls brings its default provider, aws-lc-rs 1.20.0 with aws-lc-sys 0.48.0. On the build PC both built without CMake or NASM (`cargo build -p xtask`, 18 s). xtask fetches only that one URL. P4 still chooses the TLS provider for the app itself and records it here.
- Source: T7SEN, 2026-12-16, who picked reqwest over Windows curl.exe and over a list file downloaded by hand.

## D-016 Release and dev profiles for a no_std stand-in

- Decision: the workspace sets `panic = "abort"` in both the dev and release profiles, and `lto = true`, `codegen-units = 1` and `strip = true` in release. `opt-level = "z"` applies to the stand-in package only.
- Reason: the stand-in has no unwinding runtime, and Cargo does not allow `panic` or `lto` per package, so both apply to the whole workspace. `strip` could be set per package; it is workspace-wide so no release binary ships debug symbols. Tests still unwind, because Cargo ignores `panic` for test targets. The core keeps the default optimization level, since the release search test is a gate.
- Source: the stand-in's build settings and build checks on rustc 1.100.1, 2026-12-16.

## D-017 Stand-in drawing fallback without a bitmap icon

- Decision: if `GdiplusStartup` fails at run time, the stand-in draws the same layout with plain GDI (`FillRect` and `DrawTextW`): the base color, a square tile with the first letter, the game name, the dot with "Running" and the one line of text. That path shows no icon. With GDI+ working, the PNG icon fills a rounded tile through a texture brush, which keeps the corners smooth.
- Reason: the plan's fallback was GDI with a BMP icon written by the shell, kept for the case where GDI+ does not work on the PC at all. GDI+ worked on the build PC (three self-test runs, two with a PNG icon), so the BMP path is not built. The text-only fallback keeps the window readable if GDI+ fails to start on another machine. If gdiplus.dll is missing outright, the stand-in does not start, because the import is static.
- Source: build and self-test checks, 2026-12-16.

## D-018 A stable pick of the stand-in path

- Decision: `pick_launch_executable` sorts a game's usable executables by their relative name, lowercased with `/` separators, in plain character order, and takes the first. Names that are equal under that key count once, keeping the spelling that sorts first as written. A usable executable is `win32`, not a launcher, a safe relative name, an `.exe` file and not on the reserved list. xtask's spike uses the same rules from mirra-core.
- Reason: Discord returns an entry's executables in a different order from one read to the next. On 2026-12-16 two reads gave Minecraft the same executables in two orders, so "the first usable executable" changed between reads, and with it the stand-in's path. Sorting makes the pick depend only on which names are listed. For Minecraft the pick is `content/minecraft.exe`, the path Discord showed as playing in under 4 seconds in the P1 spike. A list change that adds or removes a name can still move the pick; keeping the chosen path for each game would remove that too, but needs the settings store, so it was not chosen.
- Source: T7SEN, 2026-12-16, "Sort usable names (Recommended)".

## D-019 A Discord error is not shown as offline

- Decision: `Notice` gains a third variant, `DiscordError(u16)`, for an HTTP error status from Discord. A missing connection and a timeout stay `Notice::Offline`. The shell picks its copy from the notice and from the source, so a saved copy is never called the built-in list.
- Reason: the planned `Notice` had only `Offline` and `ListChanged`, so a 403 or a 503 from Discord would have told a user who is online that they are offline. Mirra never shows one error as another.
- Source: P2 review, 2026-12-16.

## D-020 A much shorter list does not replace a good one

- Decision: a list from Discord that parses but holds fewer than half as many games as the cached list (or as the bundled snapshot when there is no cache) is treated as a changed list. Mirra keeps the copy it has, shows `Notice::ListChanged` and does not write the new list.
- Reason: without a floor, a list with one launchable game would replace a cache of more than 10,000 games with no notice. The refresh that builds the snapshot already refuses fewer than 5,000 games. Half leaves room for Discord to drop entries from its list.
- Source: P2 review, 2026-12-16.

## D-021 A repeated id keeps the same entry on every read

- Decision: when Discord's list holds two launchable entries with the same id, the parser keeps the one that sorts first by its content: name, then the sorted aliases, then the icon hash, then the sorted executables. The game keeps the place where its id first appears.
- Reason: Discord reorders its list between reads, so keeping the first copy could change the game, and with it the stand-in path, from one read to the next. This is the duplicate case of D-018. The snapshot refresh no longer sorts the raw list itself, because the parser's pick no longer depends on order.
- Source: T7SEN, 2026-12-16, after the P2 commits.

## D-022 Runtime interfaces that report failed stops and saves

- Decision: the process tracker, the Variety run and the settings store keep the planned names and tests, with these changes. Tracker calls also take the file system and the clock, because they write the session file and stamp the start time. A tracker exists only after the leftover cleanup ran. A stop returns an error when the terminate call fails, and the record stays. Starting a game stops the running one first, and a failed stop starts nothing new. If the session file cannot be saved after a start, the new stand-in is stopped again and the error says whether that worked. A failed run holds the game's id, and the shell writes the sentence with the game's name. Planning refuses a setting outside its range and a run with no game left. The run keeps a restart count per game and a flag, never saved, that says the stand-in was started by this process, so a run resumed after a restart starts its game again without using up its one restart. Pausing stops the stand-in. A settings or run file that cannot be read for a reason other than a missing file is reported, not replaced with defaults. A stop reads the creation time and ends the process through one open handle, so the PID cannot pass to another process in between, and a check that cannot be made is an error, never a sign the process is gone. Entries the startup cleanup could not stop are tried again at each start. A start that fails pauses the Variety run instead of counting as a crash. A start reports what the retry of the leftovers found, and a stop whose save fails still says whether it ended the process or found it gone. A run file whose settings are out of range, or whose state no run step produces, such as a current game that already finished, is set aside like a corrupt one, so no game is counted twice. A theme value that names no known theme, or a Library limit of 0, resets only that field; any other damaged value still sets the whole settings file aside. Repeated ids in the saved game lists are dropped on load. A session file that does not parse and cannot be set aside gets its own error. One call stops every stand-in before the copies are deleted, and the shell can list the leftovers after any call.
- Reason: the planned shapes had no way to report a failed stop or a failed save, would have spent the restart on every resume, and would have let a later save overwrite a settings file Mirra could not read. Mirra never shows a failed stop as stopped or a failed save as saved. A paused stand-in would also have closed itself at its time limit and looked like an early death. Reading the creation time and ending the process in two separate calls by PID left a moment in which Windows could give that PID to another program.
- Source: T7SEN, 2026-12-16, P3 plan answers; the handle, leftover, start-failure and settings-field changes come from the first P3 review; the start and stop reports, the run phase check, the list cleanup, the set-aside error and the stop-all call come from T7SEN's request to close the open P3 items and the second P3 review.

## D-023 A list past the size cap reads as a changed list

- Decision: `FetchError` gains `TooLarge`, for an answer whose body passes the 32 MiB cap. The catalog shows it as `Notice::ListChanged` and keeps the copy it has.
- Reason: the three planned errors were no connection, a timeout and an HTTP status. A list Discord sent in full but that is too large to read fits none of them, and calling it offline or an error status would show one problem as another.
- Source: P4 plan, 2026-12-17.

## D-024 The stand-in is built into its own target folder for embedding

- Decision: the app's build script runs `cargo build --release --locked -p mirra-stand-in` into `target\stand-in-embed`, without the outer build's compiler wrappers, and embeds the result with `include_bytes!`. Debug builds load the UI from the dev server address, so `cargo build`, `cargo clippy` and `cargo test` need no built UI; `tauri build` turns on `custom-protocol` and embeds `app/ui/dist`.
- Reason: Mirra.exe must carry the stand-in so the portable zip is one file. A build script cannot wait on the target folder the outer build has locked, and the stand-in must be built the same way under clippy as under a release build. The MSVC linker stamps a time in each build, so the embedded copy is checked against the inner build's own output, not against `target\release`.
- Source: P4 plan, 2026-12-17.

## D-025 IPC uses snake_case fields and ids as strings

- Decision: every type the UI receives keeps Rust's snake_case field names, and every Discord id is a string. The UI reads settings as `SettingsView`, where the pinned and recent ids become games and the played list becomes a count. `set_settings` takes `SettingsInput`, which holds only the fields the user edits. Pins change through `set_pinned`. The recent, played and tracked figures belong to the shell.
- Reason: a u64 id does not fit a JavaScript number. One naming rule for the stored files and the IPC avoids a second set of names. A settings call that sent the whole file back could overwrite lists the shell had changed meanwhile.
- Source: P4 plan, 2026-12-17.

## D-026 Debug and spike builds use the dev identity

- Decision: debug builds, and release builds with the `spike` feature, use the data root `%LOCALAPPDATA%\Mirra-dev\data\`. A debug build also sets its identifier to `com.t7sen.mirra-dev` and its product name to `Mirra-dev` at run time. `tauri.dev.conf.json` does the same for `tauri dev`. The autostart value is named after the data folder: `Mirra` in release, `Mirra-dev` in debug.
- Reason: a plain `cargo build` reads only `tauri.conf.json`, so without this a debug build would share the release identifier and with it the single-instance lock (D-008). The spike measures a release build, but it is not a release and must not write under the release data root.
- Source: P4 plan, 2026-12-17.

## D-027 Shell behavior chosen at P4

- Decision: Play while a Variety run is playing is refused: "A Variety run is playing. Pause or stop it first." Stop during a live run pauses the run. Delete all fake games pauses a live run, stops every stand-in and deletes every game folder except those of stand-ins still running, then says how many stayed and that they close by themselves. When session.json cannot be read or set aside at start, Mirra opens with Play and Variety off and says to restart it, then to move session.json out of the data folder if it happens again. A leftover that runs at a higher integrity level is logged only. Window icons come from Discord's CDN; the shell keeps a PNG only for the stand-in window. The 20 MB tray budget is judged on the private working set, with private bytes recorded beside it.
- Reason: a Library start would stop the run's stand-in and spend its one restart. Deleting the files of a running stand-in fails or leaves a broken copy. Without the session file Mirra cannot know what already runs, so it starts nothing new. REQ-SHELL-01 names the private working set; private bytes also count pages that are not in memory.
- Source: T7SEN, 2026-12-17, P4 plan answers.

## D-028 TLS through rustls with aws-lc-rs

- Decision: reqwest uses rustls with its default provider, aws-lc-rs (aws-lc-sys builds from source). The release Mirra.exe with the UI embedded is 8,818,176 bytes.
- Reason: a build on the development PC (Windows 11, Visual Studio Build Tools, no CMake and no NASM on the path) compiled aws-lc-sys without extra tools, and the client builds without a network. ring through `rustls-no-provider` would add a feature and a provider install for no gain on this PC.
- Source: P4 build test, 2026-12-17.

## D-029 Shell tests use a test game name that core never reserves

- Decision: shell tests over the fake process API give their test games the executable `mirra-test/mirra-shell-test.exe`, and `test_game_names_are_not_in_the_bundled_list` checks the bundled snapshot for it. Tests that start a real process still use only `mirra-selftest.exe`.
- Reason: `mirra-selftest.exe` is on the core's reserved list, so `pick_launch_executable` refuses it and a shell test could never reach a start with it. These tests write the copy into a temp folder and never run it.
- Source: P4 build, 2026-12-17.

## D-030 Shell changes from the P4 review

- Decision: every exit runs the Quit shutdown once (the driver stops, a playing run is paused and saved, the running stand-in is stopped), not only tray Quit. The window is built on its own thread, because the tray, the hotkey and a second launch call from main-thread handlers. A hotkey needs Ctrl, Alt or the Windows key. A saved hotkey Windows refused at start shows a notice, and saving it again retries it. An unreadable variety.json turns Variety off with a notice and is never written over. One catalog load runs at a time. The network client ignores proxy settings from the environment. The CSP allows images from `https://cdn.discordapp.com/app-icons/` only. Delete all fake games refuses a games folder that is a link.
- Reason: Windows ending the session or an installer closing Mirra skipped the shutdown and left a stand-in running. Tauri documents that building a WebView2 window from an event handler can deadlock on Windows. A bare key as a hotkey takes that key from every app. A proxy would be a third host, and the CSP named the whole CDN where Mirra uses one path.
- Source: P4 review, 2026-12-17.

## D-031 Shell follow-ups from the P4 review

- Decision: every command runs on a blocking worker thread (`spawn_blocking`), and every tray action on a thread of its own, so the main thread never waits on the core lock. Each state change takes a numbered snapshot under the lock, and one gate sends the snapshots to the tray and the window, dropping any that a newer one overtook. A failed tray action shows a notice in the window, cleared by the next action that works. Quit sets a flag under the lock, so a Play, a Variety start or a Resume that was waiting for the lock is refused and starts no stand-in after the shutdown. If Mirra cannot set up its data folder at start, a Windows message box (`MessageBoxW`) says why before it exits. The call sits in `win_process.rs`, the one shell file allowed `unsafe`, and needs the windows-sys feature `Win32_UI_WindowsAndMessaging`. One network test opens a socket on 127.0.0.1 that never answers, to check the built client's timeout. Nothing reaches the network.
- Reason: Tauri runs a command without `async` on the main thread, so a stop that waited for a slow stand-in, or for the lock, froze the tray and the window for up to 5 seconds. A snapshot taken before a Stop could reach the window after it and show the game as playing for up to a second. A tray failure and a data folder failure were only logged, where nobody sees them. T7SEN chose the message box.
- Source: P4 review items 5, 6, 10, 14 and 15, and T7SEN, 2026-12-17 ("Message box (Recommended)").

## D-032 Tray Resume for a paused Variety run

- Decision: the tray menu shows "Resume Variety run" while a Variety run is paused, as well as while the resume offer after a restart waits. It calls `variety_resume`, which already resumes a paused run.
- Reason: a tray Stop pauses a run, and the tray then had no way to resume it, so the window was the only way back to the run.
- Source: T7SEN, 2026-12-17 ("Yes I do want one."), after the tray menu check.

## D-033 The installer's desktop shortcut and install key stay

- Decision: the NSIS installer keeps two Tauri defaults that were not on Mirra's list of places it may write to. The first is a desktop shortcut to Mirra itself, which an install adds, a silent one included. The second is the key `HKCU\Software\t7sen\Mirra`, which holds the install folder. An uninstall removes the shortcut. It removes the key only when "Delete app data" is ticked, so a plain uninstall leaves the key behind. Both join the named exceptions to REQ-PRIV-02.
- Reason: the installer check on 2026-12-17 found both. T7SEN chose to keep Tauri's behavior rather than change the uninstall hook.
- Source: T7SEN, 2026-12-17 ("If it creates the shortcut for Mirra it self then leave it." and "Leave it as is.").
