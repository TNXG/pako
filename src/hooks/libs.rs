use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::types::{expand_tilde, BrokenBinary};

/// Returns true if `path` is a regular file starting with `\x7fELF`.
pub fn is_elf_file(path: &Path) -> bool {
    if !fs::metadata(path).map(|m| m.is_file()).unwrap_or(false) {
        return false;
    }
    let mut magic = [0u8; 4];
    match fs::File::open(path).and_then(|mut file| file.read_exact(&mut magic)) {
        Ok(()) => magic == [0x7f, b'E', b'L', b'F'],
        Err(_) => false,
    }
}

/// Expands `~`, walks files and directories recursively (deduplicating canonical paths),
/// and returns sorted ELF file paths. Missing paths are silently skipped.
pub fn collect_elf_files(paths: &[String]) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in paths {
        let path = expand_tilde(raw);
        walk_elf(&path, &mut seen, &mut out);
    }
    out.sort();
    out.dedup();
    out
}

fn walk_elf(path: &Path, seen: &mut HashSet<PathBuf>, out: &mut Vec<PathBuf>) {
    let Ok(canon) = fs::canonicalize(path) else {
        return;
    };
    if !seen.insert(canon.clone()) {
        return;
    }
    let Ok(meta) = fs::metadata(&canon) else {
        return;
    };
    if meta.is_dir() {
        let Ok(entries) = fs::read_dir(&canon) else {
            return;
        };
        for entry in entries.flatten() {
            walk_elf(&entry.path(), seen, out);
        }
    } else if meta.is_file() && is_elf_file(&canon) {
        out.push(canon);
    }
}

/// Parses `LC_ALL=C ldd` stdout and returns deduplicated library names marked `=> not found`.
pub fn parse_ldd_missing(stdout: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut missing = Vec::new();
    for line in stdout.lines() {
        let Some((left, right)) = line.split_once("=>") else {
            continue;
        };
        if !right.trim_start().starts_with("not found") {
            continue;
        }
        let Some(name) = left.split_whitespace().next() else {
            continue;
        };
        if seen.insert(name.to_string()) {
            missing.push(name.to_string());
        }
    }
    missing
}

/// Runs `LC_ALL=C ldd <path>` and returns `Some(BrokenBinary)` if any `.so` is missing.
pub fn check_binary_libs(path: &Path) -> Option<BrokenBinary> {
    let output = Command::new("ldd")
        .arg(path)
        .env("LC_ALL", "C")
        .output()
        .ok()?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let missing = parse_ldd_missing(&stdout);
    if missing.is_empty() {
        None
    } else {
        Some(BrokenBinary {
            binary: path.to_path_buf(),
            missing,
        })
    }
}

/// Scans all ELF files under `paths` and returns those with missing shared libraries.
pub fn check_libs(paths: &[String]) -> Vec<BrokenBinary> {
    collect_elf_files(paths)
        .into_iter()
        .filter_map(|path| check_binary_libs(&path))
        .collect()
}
