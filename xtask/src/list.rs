// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

use std::fmt;
use std::io::Read;
use std::time::Duration;

use serde_json::Value;

use crate::pathcheck::check_relative;

pub const LIST_URL: &str = "https://discord.com/api/applications/detectable";
pub const BODY_CAP_BYTES: u64 = 32 * 1024 * 1024;
const SUGGESTIONS: usize = 5;

/// Fetches Discord's detectable list. Only `LIST_URL` is accepted.
pub fn fetch(url: &str) -> Result<Vec<Value>, String> {
    if url != LIST_URL {
        return Err(format!("refused: {url} is not {LIST_URL}"));
    }
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        // Longer than the app's 15 s: this is one 13 MB read on a dev machine, run by hand.
        .timeout(Duration::from_secs(60))
        .user_agent(concat!("Mirra-xtask/", env!("CARGO_PKG_VERSION")))
        .gzip(true)
        // A redirect could lead to another host; without it a 3xx fails the status check.
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| format!("could not set up the HTTP client: {e}"))?;
    let response = client
        .get(url)
        .send()
        .map_err(|e| format!("could not reach Discord: {e}"))?;
    let status = response.status();
    if status != reqwest::StatusCode::OK {
        return Err(format!("Discord answered with HTTP {status}, not 200"));
    }
    let body = read_capped(response, BODY_CAP_BYTES)?;
    parse_list(&body)
}

/// Reads at most `cap` bytes and fails, never truncates, when the body is larger.
pub fn read_capped<R: Read>(reader: R, cap: u64) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    reader
        .take(cap.saturating_add(1))
        .read_to_end(&mut body)
        .map_err(|e| format!("could not read the list: {e}"))?;
    if body.len() as u64 > cap {
        return Err(format!("the list is larger than {cap} bytes"));
    }
    Ok(body)
}

pub fn parse_list(body: &[u8]) -> Result<Vec<Value>, String> {
    match serde_json::from_slice::<Value>(body) {
        Ok(Value::Array(entries)) => Ok(entries),
        Ok(_) => Err("the list is not a JSON array".to_owned()),
        Err(e) => Err(format!("the list is not valid JSON: {e}")),
    }
}

pub fn entry_id(entry: &Value) -> &str {
    entry.get("id").and_then(Value::as_str).unwrap_or_default()
}

pub fn entry_name(entry: &Value) -> &str {
    entry
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
}

#[derive(Debug, PartialEq, Eq)]
pub enum ResolveError {
    EmptyQuery,
    NoMatch {
        query: String,
        similar: Vec<(String, String)>,
    },
    Ambiguous {
        query: String,
        matches: Vec<(String, String)>,
    },
    IdMismatch {
        query: String,
        id: String,
    },
}

impl fmt::Display for ResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyQuery => write!(f, "--game is empty"),
            Self::NoMatch { query, similar } => {
                write!(f, "no entry is named {query:?}")?;
                if similar.is_empty() {
                    write!(f, ", and none has it in its name")
                } else {
                    write!(f, ". Entries whose names contain it:")?;
                    for (id, name) in similar {
                        write!(f, "\n  {id}  {name}")?;
                    }
                    Ok(())
                }
            }
            Self::Ambiguous { query, matches } => {
                write!(f, "{} entries are named {query:?}:", matches.len())?;
                for (id, name) in matches {
                    write!(f, "\n  {id}  {name}")?;
                }
                write!(f, "\nRun it again with --id <id> to choose one.")
            }
            Self::IdMismatch { query, id } => {
                write!(f, "no entry has id {id} and the name {query:?}")
            }
        }
    }
}

fn pair(entry: &Value) -> (String, String) {
    (entry_id(entry).to_owned(), entry_name(entry).to_owned())
}

/// Finds the one entry named `query` (trimmed, any case), narrowed by `id` when given.
pub fn resolve<'a>(
    list: &'a [Value],
    query: &str,
    id: Option<&str>,
) -> Result<&'a Value, ResolveError> {
    let query = query.trim();
    if query.is_empty() {
        return Err(ResolveError::EmptyQuery);
    }
    let wanted = query.to_lowercase();
    let exact: Vec<&Value> = list
        .iter()
        .filter(|e| entry_name(e).to_lowercase() == wanted)
        .collect();

    if let Some(id) = id {
        return exact
            .into_iter()
            .find(|e| entry_id(e) == id)
            .ok_or_else(|| ResolveError::IdMismatch {
                query: query.to_owned(),
                id: id.to_owned(),
            });
    }
    match exact.as_slice() {
        [one] => Ok(one),
        [] => Err(ResolveError::NoMatch {
            query: query.to_owned(),
            similar: list
                .iter()
                .filter(|e| entry_name(e).to_lowercase().contains(&wanted))
                .take(SUGGESTIONS)
                .map(pair)
                .collect(),
        }),
        many => Err(ResolveError::Ambiguous {
            query: query.to_owned(),
            matches: many.iter().map(|e| pair(e)).collect(),
        }),
    }
}

/// The first win32, non-launcher executable without arguments whose name passes the path rules.
/// On failure, returns one line per executable saying why it was skipped.
pub fn pick_executable(entry: &Value) -> Result<String, Vec<String>> {
    let executables = match entry.get("executables").and_then(Value::as_array) {
        Some(list) if !list.is_empty() => list,
        _ => return Err(vec!["the entry lists no executables".to_owned()]),
    };
    let mut skipped = Vec::new();
    for exe in executables {
        let name = exe.get("name").and_then(Value::as_str).unwrap_or_default();
        let os = exe.get("os").and_then(Value::as_str).unwrap_or_default();
        let why = if os != "win32" {
            format!("os is {os:?}, not \"win32\"")
        } else if exe.get("is_launcher").and_then(Value::as_bool) == Some(true) {
            "it is a launcher".to_owned()
        } else if exe.get("arguments").is_some() {
            "it needs arguments, which v1 skips".to_owned()
        } else {
            match check_relative(name) {
                Ok(_) => return Ok(name.to_owned()),
                Err(rule) => rule,
            }
        };
        skipped.push(format!("{name:?}: {why}"));
    }
    Err(skipped)
}

#[cfg(test)]
#[path = "list_tests.rs"]
mod tests;
