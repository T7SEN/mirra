// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

#![no_std]
//! The stand-in's platform-free parts, kept in a library so their tests run on the host.

#[cfg(test)]
extern crate std;

pub mod args;
