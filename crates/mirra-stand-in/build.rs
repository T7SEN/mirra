// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

fn main() {
    // The bin supplies its own entry point and runtime symbols, so no C runtime is linked.
    println!("cargo:rustc-link-arg-bins=/NODEFAULTLIB");
    println!("cargo:rustc-link-arg-bins=/ENTRY:mainCRTStartup");
    println!("cargo:rustc-link-arg-bins=/SUBSYSTEM:WINDOWS");
}
