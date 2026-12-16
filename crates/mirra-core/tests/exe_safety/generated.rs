// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! REQ-SAFE-03: generated names never leave the games root.

use super::*;

/// Segments the rules accept, so that many generated names reach the oracle.
const PLAIN: &[&str] = &[
    "game",
    "win64",
    "Bin",
    "play.exe",
    "a.b",
    "lead space",
    "\u{e9}",
    "\u{65e5}\u{672c}",
    "\u{1f600}",
    "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz",
];

/// Segments that alone make a name unsafe.
const HOSTILE: &[&str] = &[
    ".",
    "..",
    "",
    "con",
    "nul.txt",
    "com1",
    " ",
    "trail ",
    "dot.",
    "...",
    "a:b",
    "x*",
    "q?",
    "tab\t",
    "conin$",
    "lpt\u{b2}",
];

fn fixed_piece() -> impl Strategy<Value = String> {
    prop_oneof![
        3 => prop::sample::select(PLAIN).prop_map(String::from),
        1 => prop::sample::select(HOSTILE).prop_map(String::from),
    ]
}

/// Joins pieces with either separator behind an optional prefix that would root the name.
fn joined(piece: impl Strategy<Value = String>) -> impl Strategy<Value = String> {
    let segment = (piece, prop::sample::select(&["/", "\\"][..]));
    let prefix = prop_oneof![
        3 => Just(""),
        1 => prop::sample::select(&["/", "\\", "C:", "C:\\"][..]),
    ];
    (prefix, prop::collection::vec(segment, 1..=6)).prop_map(|(prefix, parts)| {
        let mut name = prefix.to_owned();
        for (i, (segment, separator)) in parts.iter().enumerate() {
            if i > 0 {
                name.push_str(separator);
            }
            name.push_str(segment);
        }
        name
    })
}

/// The fixed pools reach the oracle often; arbitrary text covers what the pools never spell.
fn name_strategy() -> impl Strategy<Value = String> {
    let free = prop_oneof![
        2 => "\\PC{0,12}",
        1 => any::<char>().prop_map(String::from),
        1 => fixed_piece(),
    ];
    prop_oneof![joined(fixed_piece()), joined(free)]
}

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        cases: 2048,
        ..ProptestConfig::default()
    })]

    /// REQ-SAFE-03: no accepted name can resolve outside the games root.
    #[test]
    fn prop_accepted_paths_stay_inside_root(name in name_strategy()) {
        let root = Path::new("C:\\data\\games");
        if let Ok(t) = check_relative(&name) {
            let path = game_path(root, 42, &t);
            prop_assert!(path.is_some(), "no path for accepted {:?}", name);
            let path = path.unwrap_or_default();
            prop_assert!(path.starts_with(root));
            let added = path.strip_prefix(root);
            prop_assert!(added.is_ok());
            let added = added.unwrap_or(Path::new(""));
            prop_assert!(added.components().count() >= 2);
            for component in added.components() {
                match component {
                    Component::Normal(part) => {
                        prop_assert!(part != "." && part != "..", "dot part in {:?}", name);
                    }
                    other => prop_assert!(false, "{:?} in {:?}", other, name),
                }
            }
        }
    }
}
