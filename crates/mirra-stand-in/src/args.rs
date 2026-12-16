// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! Command-line parsing for the stand-in, over raw UTF-16 and without allocation.

/// Room for 255 UTF-16 units of title plus the terminating NUL.
pub const TITLE_CAP: usize = 256;
/// Room for 519 UTF-16 units of icon path plus the terminating NUL.
pub const ICON_CAP: usize = 520;
pub const DEFAULT_MAX_MINUTES: u32 = 720;
/// SetTimer clamps longer waits to USER_TIMER_MAXIMUM, so the stand-in never asks for more.
pub const TIMER_MAX_MS: u32 = 0x7FFF_FFFF;

pub struct Args {
    /// NUL-terminated UTF-16; `title_len` units before the NUL.
    pub title: [u16; TITLE_CAP],
    pub title_len: usize,
    /// NUL-terminated UTF-16; `icon_len` is 0 when no icon was given.
    pub icon: [u16; ICON_CAP],
    pub icon_len: usize,
    pub max_minutes: u32,
}

const SPACE: u16 = b' ' as u16;
const TAB: u16 = b'\t' as u16;
const QUOTE: u16 = b'"' as u16;
const BACKSLASH: u16 = b'\\' as u16;
const FALLBACK_TITLE: &[u8] = b"Mirra";

/// Receives the decoded units of one argument, so one decoder serves matching, counting and copying.
trait Sink {
    fn put(&mut self, unit: u16);
}

struct Count(usize);

impl Sink for Count {
    fn put(&mut self, _: u16) {
        self.0 += 1;
    }
}

struct Matches<'a> {
    name: &'a [u8],
    seen: usize,
    equal: bool,
}

impl Sink for Matches<'_> {
    fn put(&mut self, unit: u16) {
        let expected = self.name.get(self.seen).map(|&b| u16::from(b));
        self.equal &= expected == Some(unit);
        self.seen += 1;
    }
}

/// Copies what fits and remembers the first unit that did not, for the surrogate check.
struct Fill<'a> {
    dst: &'a mut [u16],
    seen: usize,
    first_dropped: u16,
}

impl Sink for Fill<'_> {
    fn put(&mut self, unit: u16) {
        let cap = self.dst.len();
        match self.dst.get_mut(self.seen) {
            Some(slot) => *slot = unit,
            None if self.seen == cap => self.first_dropped = unit,
            None => {}
        }
        self.seen += 1;
    }
}

/// `value` turns `None` once a non-digit or an overflow is seen.
struct Minutes {
    value: Option<u32>,
    digits: usize,
}

impl Sink for Minutes {
    fn put(&mut self, unit: u16) {
        let digit = unit.checked_sub(u16::from(b'0')).filter(|&d| d <= 9);
        self.digits += 1;
        self.value = match (self.value, digit) {
            (Some(acc), Some(d)) => acc
                .checked_mul(10)
                .and_then(|v| v.checked_add(u32::from(d))),
            _ => None,
        };
    }
}

fn is_blank(unit: u16) -> bool {
    unit == SPACE || unit == TAB
}

/// The program name ends at the next quote when it starts with one, with no escapes, as
/// CommandLineToArgvW reads it; the C runtime rules apply only to the arguments after it.
fn skip_program_name(cmd: &[u16]) -> usize {
    match cmd.split_first() {
        Some((&QUOTE, rest)) => rest
            .iter()
            .position(|&u| u == QUOTE)
            .map_or(cmd.len(), |p| p + 2),
        _ => cmd.iter().position(|&u| is_blank(u)).unwrap_or(cmd.len()),
    }
}

/// Decodes the argument starting at `start` and returns the index just past it.
fn decode(cmd: &[u16], start: usize, sink: &mut impl Sink) -> usize {
    let mut i = start;
    let mut in_quotes = false;
    while let Some(&unit) = cmd.get(i) {
        if !in_quotes && is_blank(unit) {
            break;
        }
        if unit == BACKSLASH {
            let run = cmd
                .get(i..)
                .map_or(0, |s| s.iter().take_while(|&&u| u == BACKSLASH).count());
            i += run;
            if cmd.get(i) == Some(&QUOTE) {
                (0..run / 2).for_each(|_| sink.put(BACKSLASH));
                if run % 2 == 1 {
                    sink.put(QUOTE);
                    i += 1;
                }
            } else {
                (0..run).for_each(|_| sink.put(BACKSLASH));
            }
        } else if unit == QUOTE {
            if in_quotes && cmd.get(i + 1) == Some(&QUOTE) {
                sink.put(QUOTE);
                i += 2;
            } else {
                in_quotes = !in_quotes;
                i += 1;
            }
        } else {
            sink.put(unit);
            i += 1;
        }
    }
    i
}

/// The next argument as `(start, end)` raw indices; an empty quoted argument still counts.
fn next_token(cmd: &[u16], pos: usize) -> Option<(usize, usize)> {
    let skipped = cmd.get(pos..)?.iter().take_while(|&&u| is_blank(u)).count();
    let start = pos + skipped;
    if start >= cmd.len() {
        return None;
    }
    Some((start, decode(cmd, start, &mut Count(0))))
}

fn token_is(cmd: &[u16], start: usize, name: &[u8]) -> bool {
    let mut m = Matches {
        name,
        seen: 0,
        equal: true,
    };
    decode(cmd, start, &mut m);
    m.equal && m.seen == name.len()
}

fn is_high_surrogate(unit: u16) -> bool {
    (0xD800..=0xDBFF).contains(&unit)
}

fn is_low_surrogate(unit: u16) -> bool {
    (0xDC00..=0xDFFF).contains(&unit)
}

fn fill_title(args: &mut Args, cmd: &[u16], start: Option<usize>) {
    let max = TITLE_CAP - 1;
    let mut len = 0;
    if let (Some(start), Some(dst)) = (start, args.title.get_mut(..max)) {
        let mut fill = Fill {
            dst,
            seen: 0,
            first_dropped: 0,
        };
        decode(cmd, start, &mut fill);
        len = fill.seen.min(max);
        let cuts_pair = fill.seen > max && is_low_surrogate(fill.first_dropped);
        if cuts_pair && is_high_surrogate(args.title[max - 1]) {
            len = max - 1;
        }
    }
    if len == 0 {
        for (slot, &b) in args.title.iter_mut().zip(FALLBACK_TITLE) {
            *slot = u16::from(b);
        }
        len = FALLBACK_TITLE.len();
    }
    args.title[len] = 0;
    args.title_len = len;
}

/// A cut path would point at the wrong file, so an icon that does not fit is dropped whole.
fn fill_icon(args: &mut Args, cmd: &[u16], start: usize) {
    let max = ICON_CAP - 1;
    let mut count = Count(0);
    decode(cmd, start, &mut count);
    if count.0 == 0 || count.0 > max {
        return;
    }
    if let Some(dst) = args.icon.get_mut(..max) {
        decode(
            cmd,
            start,
            &mut Fill {
                dst,
                seen: 0,
                first_dropped: 0,
            },
        );
        args.icon[count.0] = 0;
        args.icon_len = count.0;
    }
}

fn read_minutes(cmd: &[u16], start: usize) -> u32 {
    let mut m = Minutes {
        value: Some(0),
        digits: 0,
    };
    decode(cmd, start, &mut m);
    match m.value {
        _ if m.digits == 0 => DEFAULT_MAX_MINUTES,
        Some(0) => 1,
        Some(v) => v,
        None => DEFAULT_MAX_MINUTES,
    }
}

/// Parses the full command line as `GetCommandLineW` returns it, program name first.
pub fn parse(cmdline: &[u16]) -> Args {
    let end = cmdline
        .iter()
        .position(|&u| u == 0)
        .unwrap_or(cmdline.len());
    let cmd = cmdline.get(..end).unwrap_or(&[]);
    let mut args = Args {
        title: [0; TITLE_CAP],
        title_len: 0,
        icon: [0; ICON_CAP],
        icon_len: 0,
        max_minutes: DEFAULT_MAX_MINUTES,
    };
    // Raw starts of the last value seen for each flag; decoding waits until the end.
    let (mut title, mut icon, mut minutes) = (None, None, None);
    let mut pos = skip_program_name(cmd);
    while let Some((start, end)) = next_token(cmd, pos) {
        pos = end;
        let slot = if token_is(cmd, start, b"--title") {
            &mut title
        } else if token_is(cmd, start, b"--icon") {
            &mut icon
        } else if token_is(cmd, start, b"--max-minutes") {
            &mut minutes
        } else {
            continue;
        };
        if let Some((value, value_end)) = next_token(cmd, pos) {
            *slot = Some(value);
            pos = value_end;
        }
    }
    fill_title(&mut args, cmd, title);
    if let Some(start) = icon {
        fill_icon(&mut args, cmd, start);
    }
    if let Some(start) = minutes {
        args.max_minutes = read_minutes(cmd, start);
    }
    args
}

/// The self-exit delay in milliseconds for `max_minutes`.
pub fn timer_ms(max_minutes: u32) -> u32 {
    let ms = u64::from(max_minutes) * 60_000;
    u32::try_from(ms.min(u64::from(TIMER_MAX_MS))).unwrap_or(TIMER_MAX_MS)
}

#[cfg(test)]
#[path = "args_tests.rs"]
mod tests;
