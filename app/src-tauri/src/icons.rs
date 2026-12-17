// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! Game icons (REQ-ICON-01, 02). The window shows them straight from Discord's CDN, which the
//! CSP allows; the shell downloads one only for the stand-in window, the first time a game is
//! played, and keeps it as `data\icons\<appId>.png`. Any failure means no icon, never an error.

use std::path::{Path, PathBuf};

use mirra_core::{FetchError, Fs};

use crate::net::{ICON_PREFIX, Net};

pub const ICON_CAP: u64 = 4 * 1024 * 1024;

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
const MAX_HASH_DIGITS: usize = 64;

/// `^(a_)?[0-9a-f]{1,64}$`, checked again here although the list parser already dropped bad
/// hashes, because the URL is built from it.
pub fn valid_hash(hash: &str) -> bool {
    let digits = hash.strip_prefix("a_").unwrap_or(hash);
    !digits.is_empty()
        && digits.len() <= MAX_HASH_DIGITS
        && digits
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// `https://cdn.discordapp.com/app-icons/<id>/<hash>.png`, or `None` for a bad hash.
pub fn icon_url(app_id: u64, hash: &str) -> Option<String> {
    if !valid_hash(hash) {
        return None;
    }
    let url = format!("{ICON_PREFIX}{app_id}/{hash}.png");
    // Id 0 is not a Discord id, and the network gate refuses it; ask it rather than repeat it.
    crate::net::allowed_url(&url).then_some(url)
}

/// The eight-byte PNG signature.
pub fn is_png(bytes: &[u8]) -> bool {
    bytes.starts_with(&PNG_SIGNATURE)
}

/// `icons\<appId>.png`, relative to the data root.
pub fn icon_rel_path(app_id: u64) -> PathBuf {
    PathBuf::from(crate::paths::ICONS_DIR).join(format!("{app_id}.png"))
}

/// The cached icon's absolute path, if the file is there. Only its metadata is read.
pub fn cached_icon(fs: &dyn Fs, data_root: &Path, app_id: u64) -> Option<PathBuf> {
    let rel = icon_rel_path(app_id);
    fs.modified(&rel).map(|_| data_root.join(rel))
}

/// The accept-or-reject step after a download: only a whole PNG within the cap is kept.
/// `get_capped` already refused a body over the cap, so this checks the signature.
pub fn accept_icon(fetched: Result<Vec<u8>, FetchError>) -> Option<Vec<u8>> {
    fetched.ok().filter(|bytes| is_png(bytes))
}

/// Returns the absolute path of the cached icon, downloading it first when it is not cached.
/// An existing file is never replaced, because a running stand-in may hold it open. Every
/// failure (bad hash, network, over `ICON_CAP`, not a PNG, a failed write) returns `None`.
pub fn ensure_icon(
    net: &Net,
    fs: &dyn Fs,
    data_root: &Path,
    app_id: u64,
    hash: &str,
) -> Option<PathBuf> {
    if let Some(path) = cached_icon(fs, data_root, app_id) {
        return Some(path);
    }
    let url = icon_url(app_id, hash)?;
    let bytes = accept_icon(net.get_capped(&url, ICON_CAP))?;
    let rel = icon_rel_path(app_id);
    fs.write_atomic(&rel, &bytes).ok()?;
    Some(data_root.join(rel))
}

/// No test here downloads: each one either never builds a request or stops at the cache.
#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::io::{self, Read};

    use mirra_core::{DiskFs, FetchError, Fs};

    use super::{
        ICON_CAP, accept_icon, cached_icon, ensure_icon, icon_rel_path, icon_url, is_png,
        valid_hash,
    };
    use crate::net::{CapError, Net, allowed_url, read_capped};

    type TestResult = Result<(), Box<dyn Error>>;

    const PNG_START: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

    #[test]
    fn icon_hash_validation() {
        for good in [
            "0",
            "a",
            "0123456789abcdef",
            "a_0",
            "a_abcdef",
            &"f".repeat(64),
            &format!("a_{}", "0".repeat(64)),
        ] {
            assert!(valid_hash(good), "refused {good:?}");
        }
        for bad in [
            "",
            "a_",
            "A",
            "ABC",
            "g",
            "a_g",
            "A_abc",
            "a__abc",
            "_abc",
            "a_a_abc",
            "abc.png",
            "../abc",
            "abc/def",
            "abc\\def",
            "abc%2f",
            " abc",
            "abc ",
            "ａbc",
            "１",
            &"f".repeat(65),
            &format!("a_{}", "0".repeat(65)),
        ] {
            assert!(!valid_hash(bad), "accepted {bad:?}");
        }
    }

    #[test]
    fn icon_url_builds_only_allowed_urls() {
        let url = icon_url(356_869_127_241_072_640, "a_0123abcd");
        assert_eq!(
            url.as_deref(),
            Some("https://cdn.discordapp.com/app-icons/356869127241072640/a_0123abcd.png")
        );
        assert!(url.is_some_and(|url| allowed_url(&url)));
        assert!(icon_url(u64::MAX, "f").is_some_and(|url| allowed_url(&url)));
        assert_eq!(icon_url(1, "../x"), None);
        assert_eq!(icon_url(1, ""), None);
        assert_eq!(icon_url(0, "abc"), None);
    }

    #[test]
    fn oversized_icon_rejected() -> TestResult {
        let mut body = PNG_START.to_vec();
        body.resize(usize::try_from(ICON_CAP + 1)?, 0);
        assert_eq!(read_capped(&body[..], ICON_CAP), Err(CapError::TooLarge));
        assert_eq!(
            read_capped(io::repeat(0).take(ICON_CAP + 1), ICON_CAP),
            Err(CapError::TooLarge)
        );
        let at_cap = read_capped(io::repeat(0).take(ICON_CAP), ICON_CAP)?;
        assert_eq!(u64::try_from(at_cap.len())?, ICON_CAP);
        assert_eq!(accept_icon(Err(FetchError::TooLarge)), None);
        Ok(())
    }

    #[test]
    fn non_png_rejected() {
        assert!(is_png(&PNG_START));
        let mut png = PNG_START.to_vec();
        png.extend_from_slice(b"\0\0\0\rIHDR");
        assert!(is_png(&png));
        assert!(!is_png(b""));
        assert!(!is_png(&PNG_START[..7]));
        assert!(!is_png(b"GIF89a\0\0\0\0"));
        assert!(!is_png(b"\xFF\xD8\xFF\xE0\0\x10JFIF"));
        assert!(!is_png(b"<html><body>not found</body></html>"));
        assert!(!is_png(b"\x89png\r\n\x1a\n"));

        assert_eq!(accept_icon(Ok(png.clone())), Some(png));
        assert_eq!(accept_icon(Ok(b"GIF89a\0\0\0\0".to_vec())), None);
        assert_eq!(accept_icon(Ok(Vec::new())), None);
        assert_eq!(accept_icon(Err(FetchError::Offline)), None);
        assert_eq!(accept_icon(Err(FetchError::Http(404))), None);
        assert_eq!(accept_icon(Err(FetchError::Timeout)), None);
    }

    #[test]
    fn icon_rel_path_is_under_icons() {
        assert_eq!(
            icon_rel_path(42),
            std::path::Path::new("icons").join("42.png")
        );
    }

    #[test]
    fn cached_icon_found_only_when_present() -> TestResult {
        let dir = tempfile::TempDir::new()?;
        let fs = DiskFs::new(dir.path().to_path_buf());
        assert_eq!(cached_icon(&fs, dir.path(), 42), None);
        fs.write_atomic(&icon_rel_path(42), &PNG_START)?;
        assert_eq!(
            cached_icon(&fs, dir.path(), 42),
            Some(dir.path().join("icons").join("42.png"))
        );
        Ok(())
    }

    #[test]
    fn ensure_icon_returns_cached_path_without_download() -> TestResult {
        let dir = tempfile::TempDir::new()?;
        let fs = DiskFs::new(dir.path().to_path_buf());
        // Id 0 has no CDN URL, so if the cache were missed this would return None instead of
        // reaching the network. The bytes are not a PNG, which proves the file was left as it
        // was.
        let seeded = b"seeded, not a png".to_vec();
        fs.write_atomic(&icon_rel_path(0), &seeded)?;
        let net = Net::new("0.0.0-test")?;
        let path = ensure_icon(&net, &fs, dir.path(), 0, "abc");
        let expected = dir.path().join("icons").join("0.png");
        assert_eq!(path.as_deref(), Some(expected.as_path()));
        assert_eq!(std::fs::read(&expected)?, seeded);
        Ok(())
    }

    #[test]
    fn ensure_icon_refuses_a_bad_hash() -> TestResult {
        let dir = tempfile::TempDir::new()?;
        let fs = DiskFs::new(dir.path().to_path_buf());
        let net = Net::new("0.0.0-test")?;
        assert_eq!(ensure_icon(&net, &fs, dir.path(), 42, "../x"), None);
        assert_eq!(ensure_icon(&net, &fs, dir.path(), 42, ""), None);
        assert_eq!(fs.modified(&icon_rel_path(42)), None);
        Ok(())
    }
}
