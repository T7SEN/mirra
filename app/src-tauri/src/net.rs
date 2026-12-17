// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! The only network code (REQ-NET-01 to 03): a blocking reqwest client over rustls, used from
//! background threads only, that reaches two URL prefixes and nothing else.

use std::io::{self, Read};
use std::time::{Duration, Instant};

use mirra_core::{FetchError, Fetcher};
use reqwest::redirect;

pub const LIST_URL: &str = "https://discord.com/api/applications/detectable";
pub const ICON_PREFIX: &str = "https://cdn.discordapp.com/app-icons/";
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
pub const TOTAL_TIMEOUT: Duration = Duration::from_secs(15);
pub const LIST_CAP: u64 = 32 * 1024 * 1024;
/// Redirects followed in one request, and only to URLs `allowed_url` accepts.
pub const MAX_REDIRECTS: usize = 3;

const ICON_HOST: &str = "cdn.discordapp.com";
/// A Discord snowflake fits a u64, which has at most 20 digits.
const MAX_ID_DIGITS: usize = 20;
const READ_CHUNK: usize = 64 * 1024;

/// True only for `LIST_URL` itself and for URLs under `ICON_PREFIX`.
///
/// The raw text is checked before parsing because the parser normalizes exactly the tricks this
/// must refuse: it turns `\` into `/`, drops `:443`, lowercases the host and resolves `..` and
/// `%2e%2e`. The parse then has to give back the same text, so nothing was normalized away.
pub fn allowed_url(url: &str) -> bool {
    let shape_ok = url == LIST_URL
        || url
            .strip_prefix(ICON_PREFIX)
            .is_some_and(icon_path_is_valid);
    shape_ok && parses_unchanged(url)
}

/// `<digits>/<hash>.png` with nothing before, between or after.
fn icon_path_is_valid(rest: &str) -> bool {
    let Some((id, file)) = rest.split_once('/') else {
        return false;
    };
    let id_ok = !id.is_empty()
        && id.len() <= MAX_ID_DIGITS
        && id.bytes().all(|byte| byte.is_ascii_digit())
        && !id.starts_with('0')
        && id.parse::<u64>().is_ok();
    id_ok
        && file
            .strip_suffix(".png")
            .is_some_and(crate::icons::valid_hash)
}

fn parses_unchanged(url: &str) -> bool {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return false;
    };
    let host_ok = matches!(parsed.host_str(), Some("discord.com") | Some(ICON_HOST));
    parsed.as_str() == url
        && parsed.scheme() == "https"
        && host_ok
        && parsed.port().is_none()
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && parsed.query().is_none()
        && parsed.fragment().is_none()
}

/// Why a capped read failed.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum CapError {
    /// The body is longer than the cap; nothing is returned.
    #[error("the body passed the size cap")]
    TooLarge,
    /// The read failed part way.
    #[error("the body could not be read")]
    Read,
}

/// Reads at most `cap` bytes; one byte more is `TooLarge`.
///
/// The buffer grows with what arrives instead of being sized from the cap, so a 32 MiB cap
/// never costs 32 MiB for a small body.
pub fn read_capped(mut reader: impl Read, cap: u64) -> Result<Vec<u8>, CapError> {
    let mut body = Vec::new();
    let mut chunk = vec![0_u8; READ_CHUNK];
    loop {
        match reader.read(&mut chunk) {
            Ok(0) => return Ok(body),
            Ok(count) => {
                // A reader that claims more than the buffer holds is broken, not a panic.
                let bytes = chunk.get(..count).ok_or(CapError::Read)?;
                let total = u64::try_from(body.len())
                    .unwrap_or(u64::MAX)
                    .saturating_add(u64::try_from(count).unwrap_or(u64::MAX));
                if total > cap {
                    return Err(CapError::TooLarge);
                }
                body.extend_from_slice(bytes);
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return Err(CapError::Read),
        }
    }
}

/// Every setting the client is built with, kept apart from the builder so a test can read the
/// values without a client or a network.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientConfig {
    pub connect_timeout: Duration,
    pub total_timeout: Duration,
    pub user_agent: String,
    pub https_only: bool,
    pub gzip: bool,
    /// Off: a redirect would otherwise send a `Referer` header, and the request carries nothing
    /// but the GET and the user agent.
    pub referer: bool,
    pub max_redirects: usize,
}

/// The settings for `Mirra/<version>`.
pub fn client_config(version: &str) -> ClientConfig {
    ClientConfig {
        connect_timeout: CONNECT_TIMEOUT,
        total_timeout: TOTAL_TIMEOUT,
        user_agent: format!("Mirra/{version}"),
        https_only: true,
        gzip: true,
        referer: false,
        max_redirects: MAX_REDIRECTS,
    }
}

/// Whether to follow a redirect to `next`. `previous` counts every URL already requested,
/// the first one included, so it is one more than the redirects followed so far.
pub fn follow_redirect(next: &str, previous: usize, max_redirects: usize) -> bool {
    previous <= max_redirects && allowed_url(next)
}

/// Builds the client. Cookies stay off because reqwest's `cookies` feature is not compiled in.
/// Proxies are reqwest's defaults with its `system-proxy` feature off: only the `ALL_PROXY`,
/// `HTTPS_PROXY` and `NO_PROXY` environment variables, and TLS still runs end to end to Discord
/// through one. A refused redirect stops, so its 3xx comes back as `Http`.
fn build_client(config: &ClientConfig) -> Result<reqwest::blocking::Client, reqwest::Error> {
    let max_redirects = config.max_redirects;
    let policy = redirect::Policy::custom(move |attempt| {
        if follow_redirect(
            attempt.url().as_str(),
            attempt.previous().len(),
            max_redirects,
        ) {
            attempt.follow()
        } else {
            attempt.stop()
        }
    });
    reqwest::blocking::Client::builder()
        .connect_timeout(config.connect_timeout)
        .timeout(config.total_timeout)
        .user_agent(config.user_agent.as_str())
        .https_only(config.https_only)
        .gzip(config.gzip)
        .referer(config.referer)
        .redirect(policy)
        // No proxy from the environment: a proxy would be a third host (D-030).
        .no_proxy()
        .build()
}

/// What `map_error` reads from a `reqwest::Error`, as plain values so every combination can be
/// tested without a socket.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ErrorFacts {
    pub timeout: bool,
    pub status: Option<u16>,
}

/// A timeout wins over everything else, because a connect timeout is also a connect error and
/// the user should hear that Discord was slow, not that the PC is offline. Connect, DNS, TLS,
/// redirect and builder failures all mean no answer, so they are `Offline`.
pub fn map_facts(facts: ErrorFacts) -> FetchError {
    if facts.timeout {
        FetchError::Timeout
    } else if let Some(code) = facts.status {
        FetchError::Http(code)
    } else {
        FetchError::Offline
    }
}

/// Real timeout and connect errors need a socket, so tests reach them only through `map_facts`.
pub fn map_error(error: &reqwest::Error) -> FetchError {
    map_facts(ErrorFacts {
        timeout: error.is_timeout(),
        status: error.status().map(|status| status.as_u16()),
    })
}

/// A failed body read. reqwest wraps its own errors, a per-read timeout among them, in an
/// `io::Error`.
pub fn map_read_error(error: &io::Error) -> FetchError {
    if error.kind() == io::ErrorKind::TimedOut {
        return FetchError::Timeout;
    }
    error
        .get_ref()
        .and_then(|inner| inner.downcast_ref::<reqwest::Error>())
        .map_or(FetchError::Offline, map_error)
}

/// A second hold on the whole-request deadline, and the record of why a read failed. The
/// client's own `timeout` covers the headers and then each read again, so a slow body could
/// outlast it; `get_capped` therefore also sets the timeout on the request, which reqwest
/// keeps as one deadline through the body. This stops the next read once the deadline passed
/// even if that ever changes, and remembers a timeout that `read_capped` reports only as `Read`.
pub struct DeadlineReader<R> {
    inner: R,
    deadline: Instant,
    failure: FetchError,
}

impl<R: Read> DeadlineReader<R> {
    pub fn new(inner: R, deadline: Instant) -> DeadlineReader<R> {
        DeadlineReader {
            inner,
            deadline,
            failure: FetchError::Offline,
        }
    }

    /// What the last failed read means for the caller.
    pub fn failure(&self) -> FetchError {
        self.failure.clone()
    }
}

impl<R: Read> Read for DeadlineReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if Instant::now() >= self.deadline {
            self.failure = FetchError::Timeout;
            return Err(io::Error::from(io::ErrorKind::TimedOut));
        }
        let result = self.inner.read(buf);
        if let Err(error) = &result
            && error.kind() != io::ErrorKind::Interrupted
        {
            self.failure = map_read_error(error);
        }
        result
    }
}

/// The HTTP client. Build it on a background thread: reqwest's blocking client must not be
/// created or dropped inside an async runtime.
pub struct Net {
    client: reqwest::blocking::Client,
}

impl Net {
    /// A client with the timeouts above, user agent `Mirra/<version>`, gzip on, no cookies and
    /// no redirects off the allowed URLs. Building it opens no connection.
    pub fn new(version: &str) -> Result<Net, FetchError> {
        let client = build_client(&client_config(version)).map_err(|_| FetchError::Offline)?;
        Ok(Net { client })
    }

    /// GET `url` if `allowed_url` says so, reading at most `cap` bytes.
    ///
    /// A refused URL is `Offline` and sends nothing: no variant fits a URL Mirra itself built
    /// wrong, and every caller already treats `Offline` as "no answer". The cap counts decoded
    /// bytes, so a small gzip body that inflates past it is `TooLarge` too.
    pub fn get_capped(&self, url: &str, cap: u64) -> Result<Vec<u8>, FetchError> {
        if !allowed_url(url) {
            return Err(FetchError::Offline);
        }
        let deadline = Instant::now()
            .checked_add(TOTAL_TIMEOUT)
            .unwrap_or_else(Instant::now);
        let response = self
            .client
            .get(url)
            .timeout(TOTAL_TIMEOUT)
            .send()
            .map_err(|error| map_error(&error))?;
        // The redirect policy already holds to the allowed URLs; this catches any path around it.
        if !allowed_url(response.url().as_str()) {
            return Err(FetchError::Offline);
        }
        let status = response.status();
        if !status.is_success() {
            return Err(FetchError::Http(status.as_u16()));
        }
        // With gzip on the length is usually absent, so this only saves a read when it is there.
        if response.content_length().is_some_and(|length| length > cap) {
            return Err(FetchError::TooLarge);
        }
        let mut reader = DeadlineReader::new(response, deadline);
        match read_capped(&mut reader, cap) {
            Ok(body) => Ok(body),
            Err(CapError::TooLarge) => Err(FetchError::TooLarge),
            Err(CapError::Read) => Err(reader.failure()),
        }
    }
}

impl Fetcher for Net {
    fn fetch_detectable(&self) -> Result<Vec<u8>, FetchError> {
        self.get_capped(LIST_URL, LIST_CAP)
    }
}

#[cfg(test)]
#[path = "net_tests.rs"]
mod tests;
