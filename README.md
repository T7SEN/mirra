# Mirra

Show any game on Discord. No installs, no tokens, no ads.

Mirra is a tray app for Windows 10 and 11 that lets Discord show you as playing a game you pick, without the game installed. It starts a tiny stand-in program whose file name and folder match that game's entry in Discord's public list of detectable games, the list Discord uses to recognize running games.

## Status

Early development. There is no release yet.

## Build from source

You need Windows 10 or 11 (x64), Rust 1.100.1 with the MSVC build tools, Node 26.15.0 and pnpm 12.29.0.

```powershell
pnpm install --frozen-lockfile
cargo test --workspace
pnpm test
```

## License

Copyright (C) 2026 T7SEN (https://github.com/T7SEN)

Mirra is free software under the GNU General Public License, version 3 or (at your option) any later version, with one added term under section 7(b): copies and changed versions must keep the author attribution. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
