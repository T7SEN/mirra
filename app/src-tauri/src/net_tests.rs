// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! Nothing here reaches the network. Every request is refused before it is sent or never sent,
//! except one to a socket on 127.0.0.1 that never answers, which checks the built client's
//! timeout.

use std::error::Error;
use std::io::{self, Read};
use std::time::{Duration, Instant};

use mirra_core::FetchError;

use super::{
    CapError, DeadlineReader, ErrorFacts, LIST_CAP, LIST_URL, MAX_REDIRECTS, Net, allowed_url,
    build_client, client_config, follow_redirect, map_error, map_facts, map_read_error,
    read_capped,
};

type TestResult = Result<(), Box<dyn Error>>;

const ICON: &str = "https://cdn.discordapp.com/app-icons/356869127241072640/0123abcd.png";

/// Hands out one byte per read, so the cap is checked across many small reads.
struct Trickle<'a>(&'a [u8]);

impl Read for Trickle<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match (self.0.split_first(), buf.first_mut()) {
            (Some((byte, rest)), Some(slot)) => {
                *slot = *byte;
                self.0 = rest;
                Ok(1)
            }
            _ => Ok(0),
        }
    }
}

/// Gives `good` bytes once, then fails with `kind` on every read.
struct FailAfter {
    good: Option<Vec<u8>>,
    kind: io::ErrorKind,
}

impl Read for FailAfter {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self.good.take() {
            Some(bytes) => {
                let count = bytes.len().min(buf.len());
                buf.get_mut(..count)
                    .zip(bytes.get(..count))
                    .map(|(slot, part)| slot.copy_from_slice(part))
                    .ok_or_else(|| io::Error::other("bad slice"))?;
                Ok(count)
            }
            None => Err(io::Error::from(self.kind)),
        }
    }
}

/// Fails once with `Interrupted`, then reads from the slice.
struct InterruptedOnce<'a> {
    interrupted: bool,
    inner: &'a [u8],
}

impl Read for InterruptedOnce<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if !self.interrupted {
            self.interrupted = true;
            return Err(io::Error::from(io::ErrorKind::Interrupted));
        }
        self.inner.read(buf)
    }
}

#[test]
fn allowed_url_accepts_the_list_and_icons() {
    assert!(allowed_url(LIST_URL));
    assert!(allowed_url(ICON));
    assert!(allowed_url(
        "https://cdn.discordapp.com/app-icons/1/a_0123456789abcdef.png"
    ));
    assert!(allowed_url(&format!(
        "https://cdn.discordapp.com/app-icons/{}/{}.png",
        u64::MAX,
        "f".repeat(64)
    )));
}

#[test]
fn allowed_url_refuses_lookalikes_and_tricks() {
    let refused = [
        "",
        "https://discord.com",
        "https://discord.com/",
        "https://discord.com/api/applications/detectable/",
        "https://discord.com/api/applications/detectable?x=1",
        "https://discord.com/api/applications/detectable#top",
        "https://discord.com/api/applications/detectable?",
        "https://discord.com/api/applications",
        "https://discord.com/api/users/@me",
        "http://discord.com/api/applications/detectable",
        "HTTPS://discord.com/api/applications/detectable",
        "https://DISCORD.com/api/applications/detectable",
        "https://discord.com:443/api/applications/detectable",
        "https://discord.com:8443/api/applications/detectable",
        "https://user@discord.com/api/applications/detectable",
        "https://user:pass@discord.com/api/applications/detectable",
        "https://evil.example@discord.com/api/applications/detectable",
        "https://discord.com@evil.example/api/applications/detectable",
        "https://discord.com.evil.example/api/applications/detectable",
        "https://evil.example/api/applications/detectable",
        "https://discord.com/api/./applications/detectable",
        "https://discord.com/api/x/../applications/detectable",
        "https://discord.com/api/%61pplications/detectable",
        "https://discord.com\\api\\applications\\detectable",
        " https://discord.com/api/applications/detectable",
        "https://discord.com/api/applications/detectable ",
        "https://discord.com/api/applications/detect\table",
        "https://discord.com/api/applications/detectable\n",
        "ftp://discord.com/api/applications/detectable",
        "file:///C:/Windows/win.ini",
        "https://cdn.discordapp.com/app-icons/",
        "https://cdn.discordapp.com/app-icons/123",
        "https://cdn.discordapp.com/app-icons/123/",
        "https://cdn.discordapp.com/app-icons/123/abc",
        "https://cdn.discordapp.com/app-icons/123/abc.jpg",
        "https://cdn.discordapp.com/app-icons/123/abc.PNG",
        "https://cdn.discordapp.com/app-icons/123/ABC.png",
        "https://cdn.discordapp.com/app-icons/123/xyz.png",
        "https://cdn.discordapp.com/app-icons/123/.png",
        "https://cdn.discordapp.com/app-icons/123/a_.png",
        "https://cdn.discordapp.com/app-icons/0/abc.png",
        "https://cdn.discordapp.com/app-icons/0123/abc.png",
        "https://cdn.discordapp.com/app-icons/-1/abc.png",
        "https://cdn.discordapp.com/app-icons/+1/abc.png",
        "https://cdn.discordapp.com/app-icons/18446744073709551616/abc.png",
        "https://cdn.discordapp.com/app-icons/123/abc/def.png",
        "https://cdn.discordapp.com/app-icons/123/../abc.png",
        "https://cdn.discordapp.com/app-icons/123/%2e%2e/abc.png",
        "https://cdn.discordapp.com/app-icons/123%2fabc.png",
        "https://cdn.discordapp.com/app-icons/123\\abc.png",
        "https://cdn.discordapp.com/app-icons/123/abc.png?size=64",
        "https://cdn.discordapp.com/app-icons/123/abc.png#x",
        "https://cdn.discordapp.com:443/app-icons/123/abc.png",
        "https://x@cdn.discordapp.com/app-icons/123/abc.png",
        "https://cdn.discordapp.com.evil.example/app-icons/123/abc.png",
        "https://cdn.discordapp.com/avatars/123/abc.png",
        "https://media.discordapp.net/app-icons/123/abc.png",
        "http://cdn.discordapp.com/app-icons/123/abc.png",
        "https://cdn.discordapp.com/app-icons/１２３/abc.png",
        "https://cdn.discordapp.com/app-icons/123/ａbc.png",
    ];
    for url in refused {
        assert!(!allowed_url(url), "accepted {url:?}");
    }
    let too_long = format!(
        "https://cdn.discordapp.com/app-icons/1/{}.png",
        "a".repeat(65)
    );
    assert!(!allowed_url(&too_long));
}

#[test]
fn fetcher_refuses_other_hosts() -> TestResult {
    let net = Net::new("0.0.0-test")?;
    // Each is refused by the first check in `get_capped`, before a request is built.
    let refused = [
        "https://evil.example/api/applications/detectable",
        "https://discord.com/api/users/@me",
        "https://discord.com:8443/api/applications/detectable",
        "https://discord.com@evil.example/api/applications/detectable",
        "https://cdn.discordapp.com/app-icons/123/../../evil.png",
        "http://discord.com/api/applications/detectable",
        "file:///C:/Windows/win.ini",
        "not a url",
    ];
    for url in refused {
        assert_eq!(
            net.get_capped(url, LIST_CAP),
            Err(FetchError::Offline),
            "{url}"
        );
    }
    Ok(())
}

#[test]
fn body_cap_enforced() -> TestResult {
    assert_eq!(read_capped(&b""[..], 0)?, Vec::<u8>::new());
    assert_eq!(read_capped(&b"abcd"[..], 4)?, b"abcd".to_vec());
    assert_eq!(read_capped(&b"abcde"[..], 4), Err(CapError::TooLarge));
    assert_eq!(read_capped(&b"a"[..], 0), Err(CapError::TooLarge));
    assert_eq!(read_capped(Trickle(b"abcd"), 4)?, b"abcd".to_vec());
    assert_eq!(read_capped(Trickle(b"abcde"), 4), Err(CapError::TooLarge));
    assert_eq!(read_capped(&b"abc"[..], u64::MAX)?, b"abc".to_vec());

    let at_cap = read_capped(io::repeat(7).take(LIST_CAP), LIST_CAP)?;
    assert_eq!(u64::try_from(at_cap.len())?, LIST_CAP);
    assert_eq!(
        read_capped(io::repeat(7).take(LIST_CAP + 1), LIST_CAP),
        Err(CapError::TooLarge)
    );
    Ok(())
}

#[test]
fn read_capped_reports_read_errors() -> TestResult {
    let failing = FailAfter {
        good: Some(b"partial".to_vec()),
        kind: io::ErrorKind::ConnectionReset,
    };
    assert_eq!(read_capped(failing, LIST_CAP), Err(CapError::Read));
    let interrupted = InterruptedOnce {
        interrupted: false,
        inner: b"abc",
    };
    assert_eq!(read_capped(interrupted, 3)?, b"abc".to_vec());
    Ok(())
}

#[test]
fn client_has_timeouts() {
    let config = client_config("1.2.3");
    assert_eq!(config.connect_timeout, Duration::from_secs(5));
    assert_eq!(config.total_timeout, Duration::from_secs(15));
    assert_eq!(config.user_agent, "Mirra/1.2.3");
    assert!(config.https_only);
    assert!(config.gzip);
    assert!(!config.referer);
    assert_eq!(config.max_redirects, 3);
    assert_eq!(LIST_CAP, 32 * 1024 * 1024);
}

#[test]
fn built_client_gives_up_on_a_silent_server() -> TestResult {
    // Windows completes the connection from the listen queue and nothing ever answers, so the
    // TLS handshake waits until the client's own timeout ends it.
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let url = format!("https://127.0.0.1:{}/", listener.local_addr()?.port());
    let mut config = client_config("1.2.3");
    config.total_timeout = Duration::from_millis(300);
    let client = build_client(&config)?;
    let started = Instant::now();
    let Err(error) = client.get(&url).send() else {
        return Err("a server that never answers gave a response".into());
    };
    assert!(error.is_timeout(), "{error:?}");
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "took {:?}",
        started.elapsed()
    );
    drop(listener);
    Ok(())
}

#[test]
fn net_builds_offline() -> TestResult {
    let net = Net::new(env!("CARGO_PKG_VERSION"))?;
    drop(net);
    Ok(())
}

#[test]
fn redirects_follow_only_allowed_urls() {
    // `previous` holds the first URL too, so 1 to 3 are the first three redirects.
    assert!(follow_redirect(LIST_URL, 1, MAX_REDIRECTS));
    assert!(follow_redirect(ICON, 3, MAX_REDIRECTS));
    assert!(!follow_redirect(LIST_URL, 4, MAX_REDIRECTS));
    assert!(!follow_redirect("https://evil.example/", 1, MAX_REDIRECTS));
    assert!(!follow_redirect(
        "http://discord.com/api/applications/detectable",
        1,
        MAX_REDIRECTS
    ));
}

#[test]
fn errors_map_without_panic() -> TestResult {
    let cases = [
        (None, false, FetchError::Offline),
        (None, true, FetchError::Timeout),
        (Some(404), false, FetchError::Http(404)),
        (Some(503), true, FetchError::Timeout),
        (Some(0), false, FetchError::Http(0)),
        (Some(u16::MAX), false, FetchError::Http(u16::MAX)),
    ];
    for (status, timeout, expected) in cases {
        assert_eq!(map_facts(ErrorFacts { timeout, status }), expected);
    }

    // A real reqwest error made without a request: a URL that does not parse. Timeout and
    // connect errors need a socket, so `map_facts` above stands in for them.
    let net = Net::new("0.0.0-test")?;
    let builder_error = match net.client.get("not a url").build() {
        Ok(_) => return Err("a bad URL built a request".into()),
        Err(error) => error,
    };
    assert_eq!(map_error(&builder_error), FetchError::Offline);
    let wrapped = io::Error::other(builder_error);
    assert_eq!(map_read_error(&wrapped), FetchError::Offline);

    assert_eq!(
        map_read_error(&io::Error::from(io::ErrorKind::TimedOut)),
        FetchError::Timeout
    );
    assert_eq!(
        map_read_error(&io::Error::from(io::ErrorKind::ConnectionReset)),
        FetchError::Offline
    );
    assert_eq!(
        map_read_error(&io::Error::other("odd")),
        FetchError::Offline
    );
    Ok(())
}

#[test]
fn deadline_reader_stops_after_the_deadline() -> TestResult {
    let mut late = DeadlineReader::new(&b"abc"[..], Instant::now());
    assert_eq!(read_capped(&mut late, LIST_CAP), Err(CapError::Read));
    assert_eq!(late.failure(), FetchError::Timeout);

    let far = Instant::now()
        .checked_add(Duration::from_secs(3600))
        .ok_or("no instant an hour ahead")?;
    let mut on_time = DeadlineReader::new(&b"abc"[..], far);
    assert_eq!(read_capped(&mut on_time, LIST_CAP)?, b"abc".to_vec());

    let mut reset = DeadlineReader::new(
        FailAfter {
            good: None,
            kind: io::ErrorKind::ConnectionReset,
        },
        far,
    );
    assert_eq!(read_capped(&mut reset, LIST_CAP), Err(CapError::Read));
    assert_eq!(reset.failure(), FetchError::Offline);

    let mut slow = DeadlineReader::new(
        FailAfter {
            good: Some(b"ab".to_vec()),
            kind: io::ErrorKind::TimedOut,
        },
        far,
    );
    assert_eq!(read_capped(&mut slow, LIST_CAP), Err(CapError::Read));
    assert_eq!(slow.failure(), FetchError::Timeout);
    Ok(())
}
