// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

//! Checks on the shipped config: the CSP, the capabilities, no window at start, and the dev
//! identity. Each file is read as it is built into Mirra.exe.

use std::error::Error;
use std::path::Path;

use serde_json::Value;

use crate::{DEV_IDENTIFIER, DEV_PRODUCT_NAME, MAIN_WINDOW, use_dev_identity};

type TestResult = Result<(), Box<dyn Error>>;

const CONF: &str = include_str!("../tauri.conf.json");
const DEV_CONF: &str = include_str!("../tauri.dev.conf.json");
const CAPABILITY: &str = include_str!("../capabilities/main.json");

/// The CSP from the security reference, word for word. Only `'self'`, Discord's icon CDN and
/// IPC are allowed (REQ-PRIV-01).
const CSP: &str = "default-src 'self'; img-src 'self' https://cdn.discordapp.com/app-icons/ data:; \
                   style-src 'self' 'unsafe-inline'; font-src 'self'; connect-src ipc: \
                   http://ipc.localhost; frame-src 'none'; object-src 'none'";

fn at<'a>(value: &'a Value, path: &[&str]) -> Result<&'a Value, Box<dyn Error>> {
    path.iter().try_fold(value, |value, key| {
        value
            .get(key)
            .ok_or_else(|| format!("no {key} in {}", path.join(".")).into())
    })
}

#[test]
fn csp_matches_reference() -> TestResult {
    let conf: Value = serde_json::from_str(CONF)?;
    assert_eq!(at(&conf, &["app", "security", "csp"])?.as_str(), Some(CSP));
    Ok(())
}

#[test]
fn capabilities_minimal() -> TestResult {
    let capability: Value = serde_json::from_str(CAPABILITY)?;
    assert_eq!(
        at(&capability, &["windows"])?,
        &serde_json::json!([MAIN_WINDOW])
    );
    assert_eq!(
        at(&capability, &["permissions"])?,
        &serde_json::json!(["core:event:allow-listen", "core:event:allow-unlisten"])
    );
    // A second capability file would add to these, so main.json must be the only one.
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities");
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        files.push(entry?.file_name().to_string_lossy().into_owned());
    }
    assert_eq!(files, ["main.json"]);
    Ok(())
}

#[test]
fn no_window_at_start() -> TestResult {
    let conf: Value = serde_json::from_str(CONF)?;
    assert_eq!(at(&conf, &["app", "windows"])?, &serde_json::json!([]));
    assert_eq!(at(&conf, &["app", "withGlobalTauri"])?, &Value::Bool(false));
    Ok(())
}

#[test]
fn dev_identity_matches_dev_config() -> TestResult {
    let dev: Value = serde_json::from_str(DEV_CONF)?;
    assert_eq!(at(&dev, &["identifier"])?.as_str(), Some(DEV_IDENTIFIER));
    assert_eq!(at(&dev, &["productName"])?.as_str(), Some(DEV_PRODUCT_NAME));

    let mut config: tauri::Config = serde_json::from_str(CONF)?;
    assert_eq!(config.identifier, "com.t7sen.mirra");
    assert_eq!(config.product_name.as_deref(), Some("Mirra"));
    use_dev_identity(&mut config);
    assert_eq!(config.identifier, DEV_IDENTIFIER);
    assert_eq!(config.product_name.as_deref(), Some(DEV_PRODUCT_NAME));
    // The dev data folder, which the Run value of launch with Windows is named after, goes
    // with the dev identity.
    if cfg!(any(debug_assertions, feature = "spike")) {
        assert_eq!(crate::paths::APP_FOLDER, DEV_PRODUCT_NAME);
    } else {
        assert_eq!(crate::paths::APP_FOLDER, "Mirra");
    }
    Ok(())
}
