// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

use super::*;

#[test]
fn groups_thousands() {
    assert_eq!(group_thousands(0), "0");
    assert_eq!(group_thousands(999), "999");
    assert_eq!(group_thousands(1_000), "1,000");
    assert_eq!(group_thousands(30_720), "30,720");
    assert_eq!(group_thousands(1_234_567), "1,234,567");
}

#[test]
fn size_line_marks_the_limit() {
    assert_eq!(
        size_line(30_720),
        "ok   stand-in mirra-stand-in.exe: 30,720 bytes (limit 30,720)"
    );
    assert_eq!(
        size_line(30_721),
        "FAIL stand-in mirra-stand-in.exe: 30,721 bytes (limit 30,720)"
    );
}

#[test]
fn finds_the_exe_under_the_target_dir() {
    let root = Path::new("C:\\ws");
    assert_eq!(
        stand_in_path(root, None),
        Path::new("C:\\ws\\target\\release\\mirra-stand-in.exe")
    );
    assert_eq!(
        stand_in_path(root, Some(Path::new("out"))),
        Path::new("C:\\ws\\out\\release\\mirra-stand-in.exe")
    );
    assert_eq!(
        stand_in_path(root, Some(Path::new("D:\\t"))),
        Path::new("D:\\t\\release\\mirra-stand-in.exe")
    );
}
