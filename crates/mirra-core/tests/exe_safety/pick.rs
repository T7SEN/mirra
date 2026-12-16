// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! REQ-SAFE-02: which executable becomes the stand-in.

use super::*;

/// REQ-SAFE-02: only non-launcher win32 executables are usable.
#[test]
fn skips_launcher_and_non_windows() {
    assert!(is_usable(&win("game.exe")));
    assert!(!is_usable(&exe("game.exe", "win32", true)));
    assert!(!is_usable(&exe("game.exe", "darwin", false)));
    assert!(!is_usable(&exe("game.exe", "linux", false)));
    assert!(!is_usable(&exe("game.exe", "Win32", false)));
    assert!(!is_usable(&win("../game.exe")));

    let only_unusable = game(vec![
        exe("launcher.exe", "win32", true),
        exe("game", "darwin", false),
    ]);
    assert_eq!(pick_launch_executable(&only_unusable), None);
}

/// REQ-SAFE-02: reserved names never become a stand-in, whatever their case or folder.
#[test]
fn refuses_reserved() {
    for name in [
        "Discord.exe",
        "steam/steam.exe",
        "MIRRA-SELFTEST.EXE",
        "bin\\Explorer.EXE",
        "battle.net.exe",
    ] {
        assert!(!is_usable(&win(name)), "used reserved {name:?}");
    }
    assert!(is_usable(&win("steam/game.exe")));
}

/// REQ-SAFE-02: the file must end in `.exe`, in any case, with a name before it.
#[test]
fn requires_exe_suffix() {
    for name in [
        "game.bat",
        "game",
        ".exe",
        "game.exe.txt",
        "bin/.exe",
        "game.ex",
    ] {
        assert!(!is_usable(&win(name)), "used {name:?}");
    }
    for name in ["GAME.EXE", "Game.Exe", "x.exe", "bin/game.exe"] {
        assert!(is_usable(&win(name)), "refused {name:?}");
    }
}

/// Every order of the items, by swapping in place, so the test needs no permutation crate.
fn permutations(items: &[Executable]) -> Vec<Vec<Executable>> {
    fn heap(k: usize, items: &mut [Executable], out: &mut Vec<Vec<Executable>>) {
        if k <= 1 {
            out.push(items.to_vec());
            return;
        }
        for i in 0..k {
            heap(k - 1, items, out);
            let j = if k.is_multiple_of(2) { i } else { 0 };
            items.swap(j, k - 1);
        }
    }
    let mut work = items.to_vec();
    let mut out = Vec::new();
    heap(work.len(), &mut work, &mut out);
    out
}

/// REQ-SAFE-02: Discord reorders executables between reads; the pick must not follow it.
#[test]
fn pick_ignores_executable_order() {
    let all = [
        win("content/minecraft.exe"),
        win("minecraft/runtime/jre-x64/1.8.0_25/bin/javaw.exe"),
        win("minecraft.windows.exe"),
        exe("minecraftlauncher.exe", "win32", true),
        exe("minecraft", "darwin", false),
    ];
    let orders = permutations(&all);
    assert_eq!(orders.len(), 120);

    let expected_all = usable_executables(&game(all.to_vec()));
    assert_eq!(expected_all.len(), 3);
    for order in orders {
        let g = game(order);
        assert_eq!(
            pick_launch_executable(&g),
            Some(target("content", "minecraft.exe"))
        );
        assert_eq!(usable_executables(&g), expected_all);
    }

    // Duplicates under the sort key collapse to one, and the spelling kept does not depend on
    // the input order either.
    let a = game(vec![win("Bin/Game.exe"), win("bin\\game.exe")]);
    let b = game(vec![win("bin/game.exe"), win("Bin\\Game.exe")]);
    assert_eq!(usable_executables(&a).len(), 1);
    assert_eq!(usable_executables(&a), usable_executables(&b));
}
