// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

use super::*;
use std::string::String;
use std::vec::Vec;

const EXE: &str = r#""C:\Mirra stand-in\game.exe""#;

fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn run(rest: &str) -> Args {
    parse(&w(&std::format!("{EXE} {rest}")))
}

fn title(a: &Args) -> String {
    assert_eq!(a.title[a.title_len], 0);
    String::from_utf16(&a.title[..a.title_len]).unwrap()
}

fn icon(a: &Args) -> String {
    assert_eq!(a.icon[a.icon_len], 0);
    String::from_utf16(&a.icon[..a.icon_len]).unwrap()
}

/// Every argument after the program name, decoded.
fn tokens(cmd: &str) -> Vec<String> {
    struct Units(Vec<u16>);
    impl Sink for Units {
        fn put(&mut self, unit: u16) {
            self.0.push(unit);
        }
    }
    let cmd = w(cmd);
    let mut out = Vec::new();
    let mut pos = skip_program_name(&cmd);
    while let Some((start, end)) = next_token(&cmd, pos) {
        let mut units = Units(Vec::new());
        decode(&cmd, start, &mut units);
        out.push(String::from_utf16(&units.0).unwrap());
        pos = end;
    }
    out
}

/// Mirrors how std::process::Command quotes one argument on Windows.
fn std_quote(arg: &str) -> String {
    let quote = arg.is_empty() || arg.contains([' ', '\t']);
    let mut out = String::new();
    if quote {
        out.push('"');
    }
    let mut backslashes = 0;
    for c in arg.chars() {
        if c == '\\' {
            backslashes += 1;
        } else {
            if c == '"' {
                (0..=backslashes).for_each(|_| out.push('\\'));
            }
            backslashes = 0;
        }
        out.push(c);
    }
    if quote {
        (0..backslashes).for_each(|_| out.push('\\'));
        out.push('"');
    }
    out
}

#[test]
fn parses_basic() {
    let a = run(r"--title Hello --icon C:\icons\1.png --max-minutes 30");
    assert_eq!(
        (title(&a).as_str(), icon(&a).as_str()),
        ("Hello", r"C:\icons\1.png")
    );
    assert_eq!(a.max_minutes, 30);
}

#[test]
fn parses_quoted_unicode_title() {
    assert_eq!(
        title(&run(r#"--title "Pokémon 対戦 🎮 \"Ultra\"""#)),
        "Pokémon 対戦 🎮 \"Ultra\""
    );
}

#[test]
fn truncates_long_title_at_255() {
    let a = run(&std::format!("--title {}", "x".repeat(300)));
    assert_eq!((a.title_len, title(&a)), (255, "x".repeat(255)));
    assert_eq!(
        run(&std::format!("--title {}", "y".repeat(255))).title_len,
        255
    );
}

#[test]
fn truncation_keeps_surrogate_pairs_whole() {
    let a = run(&std::format!("--title {}🎮tail", "a".repeat(254)));
    assert_eq!(title(&a), "a".repeat(254));
    let b = run(&std::format!("--title {}🎮", "a".repeat(253)));
    assert_eq!(title(&b), std::format!("{}🎮", "a".repeat(253)));
}

#[test]
fn default_max_minutes_is_720() {
    assert_eq!(run("--title A").max_minutes, DEFAULT_MAX_MINUTES);
    assert_eq!(DEFAULT_MAX_MINUTES, 720);
    for bad in [r#""""#, "abc", "+5", "-1", "5m", "１２"] {
        assert_eq!(
            run(&std::format!("--max-minutes {bad}")).max_minutes,
            720,
            "{bad}"
        );
    }
}

#[test]
fn rejects_zero_minutes_to_1() {
    assert_eq!(run("--max-minutes 0").max_minutes, 1);
    assert_eq!(run("--max-minutes 000").max_minutes, 1);
}

#[test]
fn overflowing_minutes_fall_back_to_default() {
    assert_eq!(run("--max-minutes 4294967295").max_minutes, u32::MAX);
    assert_eq!(run("--max-minutes 4294967296").max_minutes, 720);
    assert_eq!(run("--max-minutes 99999999999999999999").max_minutes, 720);
}

#[test]
fn missing_title_defaults_to_mirra() {
    assert_eq!(title(&parse(&[])), "Mirra");
    assert_eq!(title(&run("--max-minutes 5")), "Mirra");
    assert_eq!(title(&run(r#"--title """#)), "Mirra");
    assert_eq!(title(&run(r#"--title Good --title """#)), "Mirra");
}

#[test]
fn timer_minutes_to_ms_is_exact() {
    for m in 1..=720u32 {
        assert_eq!(u64::from(timer_ms(m)), u64::from(m) * 60_000);
    }
    assert_eq!(timer_ms(35_791), 35_791 * 60_000);
    assert_eq!(timer_ms(35_792), TIMER_MAX_MS);
    assert_eq!(timer_ms(u32::MAX), TIMER_MAX_MS);
}

#[test]
fn backslash_and_quote_rules_match_crt_table() {
    let cases: [(&str, &[&str]); 6] = [
        (r#""a b c" d e"#, &["a b c", "d", "e"]),
        (r#""ab\"c" "\\" d"#, &["ab\"c", "\\", "d"]),
        (r#"a\\\b d"e f"g h"#, &[r"a\\\b", "de fg", "h"]),
        (r#"a\\\"b c d"#, &[r#"a\"b"#, "c", "d"]),
        (r#"a\\\\"b c" d e"#, &[r"a\\b c", "d", "e"]),
        (r#"trail\\ \\"#, &[r"trail\\", r"\\"]),
    ];
    for (cmd, want) in cases {
        assert_eq!(tokens(&std::format!("prog {cmd}")), want, "{cmd}");
    }
}

#[test]
fn double_quote_inside_quotes_is_literal() {
    assert_eq!(tokens(r#"prog a"b"" c d"#), ["ab\" c d"]);
    assert_eq!(tokens(r#"prog "x""y" z"#), ["x\"y", "z"]);
    assert_eq!(tokens(r#"prog a""b"#), ["ab"]);
}

#[test]
fn quoted_program_name_with_spaces_is_skipped() {
    assert_eq!(
        tokens(r#""C:\Program Files\a\b.exe" --title X"#),
        ["--title", "X"]
    );
    assert_eq!(tokens(r#""C:\a\"b c"#), [r"b", "c"]);
    assert_eq!(tokens(r"C:\a.exe x"), ["x"]);
    assert_eq!(title(&parse(&w(r#""C:\x y\--title Z""#))), "Mirra");
    assert!(tokens(r#""unterminated --title X"#).is_empty());
}

#[test]
fn icon_over_519_units_is_dropped() {
    let fits = "i".repeat(519);
    assert_eq!(icon(&run(&std::format!("--icon {fits}"))), fits);
    let a = run(&std::format!("--icon {fits}x --title T"));
    assert_eq!((a.icon_len, title(&a).as_str()), (0, "T"));
    assert_eq!(run(r#"--icon a.png --icon """#).icon_len, 0);
}

#[test]
fn unknown_flags_are_ignored() {
    let a = run("--verbose --title A extra --TITLE B -title C --icon x.png");
    assert_eq!((title(&a).as_str(), icon(&a).as_str()), ("A", "x.png"));
}

#[test]
fn tabs_separate_and_a_nul_ends_the_line() {
    assert_eq!(title(&run("--title\tTabbed\t--max-minutes\t2")), "Tabbed");
    let mut cmd = w(&std::format!("{EXE} --title A"));
    cmd.push(0);
    cmd.extend(w(" --title B"));
    assert_eq!(title(&parse(&cmd)), "A");
}

#[test]
fn trailing_flag_without_value_is_ignored() {
    let a = run("--title A --icon b.png --max-minutes 9 --title");
    assert_eq!((title(&a).as_str(), a.max_minutes), ("A", 9));
    assert_eq!(run("--max-minutes 9 --max-minutes   ").max_minutes, 9);
    assert_eq!(run("--icon b.png --icon").icon_len, 5);
}

#[test]
fn last_occurrence_wins_and_next_token_is_the_value() {
    let a = run("--title A --title B --max-minutes 3 --max-minutes 4");
    assert_eq!((title(&a).as_str(), a.max_minutes), ("B", 4));
    assert_eq!(title(&run("--title --icon x.png")), "--icon");
}

#[test]
fn std_command_quoting_round_trips() {
    let titles = [
        r#"Say "hi" to me"#,
        r"C:\Program Files\",
        r#"a\\"b c\"#,
        r#"\"\\" """#,
        "tab\there",
        "plain",
    ];
    for t in titles {
        let cmd = std::format!("{EXE} --title {} --max-minutes 7", std_quote(t));
        let a = parse(&w(&cmd));
        assert_eq!((title(&a).as_str(), a.max_minutes), (t, 7), "{cmd}");
    }
}
