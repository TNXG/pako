use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use super::types::{PackageChange, PackageVersionChange, TransactionDiff};

#[derive(Debug, Clone)]
pub struct PacmanLogSnapshot {
    path: PathBuf,
    offset: u64,
}

impl PacmanLogSnapshot {
    /// Record current byte length of `path` (0 if missing/unreadable).
    pub fn capture(path: &Path) -> Self {
        let offset = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        Self {
            path: path.to_path_buf(),
            offset,
        }
    }

    /// Read bytes appended since `capture` (from 0 if file shrunk/rotated) and parse ALPM changes.
    pub fn diff_since(&self) -> TransactionDiff {
        let mut file = match File::open(&self.path) {
            Ok(file) => file,
            Err(_) => return TransactionDiff::default(),
        };
        let len = file.metadata().map(|m| m.len()).unwrap_or(0);
        let start = if len < self.offset { 0 } else { self.offset };
        if file.seek(SeekFrom::Start(start)).is_err() {
            return TransactionDiff::default();
        }
        let mut buf = Vec::new();
        if file.read_to_end(&mut buf).is_err() {
            return TransactionDiff::default();
        }
        parse_transaction_diff(&String::from_utf8_lossy(&buf))
    }
}

/// Pure parser for `[timestamp] [ALPM] installed|upgraded|downgraded|removed ...` lines.
pub fn parse_transaction_diff(content: &str) -> TransactionDiff {
    let mut diff = TransactionDiff::default();
    for line in content.lines() {
        let Some(rest) = alpm_rest(line) else {
            continue;
        };
        let Some((action, body)) = rest.split_once(char::is_whitespace) else {
            continue;
        };
        let body = body.trim();
        match action {
            "installed" => {
                if let Some(change) = parse_simple(body) {
                    diff.installed.push(change);
                }
            }
            "removed" => {
                if let Some(change) = parse_simple(body) {
                    diff.removed.push(change);
                }
            }
            "upgraded" => {
                if let Some(change) = parse_version_change(body) {
                    diff.upgraded.push(change);
                }
            }
            "downgraded" => {
                if let Some(change) = parse_version_change(body) {
                    diff.downgraded.push(change);
                }
            }
            _ => {}
        }
    }
    diff
}

fn alpm_rest(line: &str) -> Option<&str> {
    let (_, rest) = line.split_once("[ALPM]")?;
    Some(rest.trim())
}

fn parse_simple(body: &str) -> Option<PackageChange> {
    let (name, rest) = body.split_once(char::is_whitespace)?;
    let version = rest
        .trim()
        .strip_prefix('(')?
        .strip_suffix(')')?
        .trim();
    if name.is_empty() || version.is_empty() {
        return None;
    }
    Some(PackageChange {
        name: name.to_string(),
        version: version.to_string(),
    })
}

fn parse_version_change(body: &str) -> Option<PackageVersionChange> {
    let (name, rest) = body.split_once(char::is_whitespace)?;
    let inner = rest
        .trim()
        .strip_prefix('(')?
        .strip_suffix(')')?
        .trim();
    let (old_version, new_version) = inner.split_once("->")?;
    let old_version = old_version.trim();
    let new_version = new_version.trim();
    if name.is_empty() || old_version.is_empty() || new_version.is_empty() {
        return None;
    }
    Some(PackageVersionChange {
        name: name.to_string(),
        old_version: old_version.to_string(),
        new_version: new_version.to_string(),
    })
}
