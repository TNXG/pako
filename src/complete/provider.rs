//! Fast package candidate provider for dynamic completion.

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;

pub const PACMAN_LOCAL_DIR: &str = "/var/lib/pacman/local";
pub const PACMAN_SYNC_DIR: &str = "/var/lib/pacman/sync";
/// All visible top-level subcommands, in CLI declaration order.
pub const TOP_LEVEL_SUBCOMMANDS: [&str; 21] = [
    "add", "remove", "sync", "upgrade", "update", "search", "list", "outdated", "info", "graph",
    "why", "files", "which", "verify", "history", "prune", "store", "doctor", "raw", "completion",
    "hook",
];
/// All hook event names, in CLI declaration order.
pub const HOOK_EVENTS: [&str; 14] = [
    "pre_upgrade", "post_upgrade", "pre_add", "post_add", "pre_update", "post_update",
    "pre_remove", "post_remove", "pre_prune", "post_prune", "pre_sync", "post_sync",
    "pre_raw", "post_raw",
];

/// Extracts the package name from a pacman local database directory name.
pub fn parse_local_pkg_name(dir_name: &str) -> Option<&str> {
    let mut parts = dir_name.rsplitn(3, '-');
    let rel = parts.next()?;
    let ver = parts.next()?;
    let name = parts.next()?;
    (!rel.is_empty() && !ver.is_empty() && !name.is_empty()).then_some(name)
}

/// Lists installed package names from a pacman local database directory.
pub fn list_installed_from_dir(local_dir: &Path) -> Option<Vec<String>> {
    let mut packages = Vec::new();
    for entry in fs::read_dir(local_dir).ok()?.flatten() {
        let Ok(file_type) = entry.file_type() else { continue };
        if !file_type.is_dir() {
            continue;
        }
        let file_name = entry.file_name();
        let Some(name) = file_name.to_str() else { continue };
        if let Some(pkg) = parse_local_pkg_name(name) {
            packages.push(pkg.to_string());
        }
    }
    packages.sort();
    packages.dedup();
    Some(packages)
}

/// Lists installed package names, falling back to `pacman -Qq`.
pub fn list_installed() -> Vec<String> {
    let dir = Path::new(PACMAN_LOCAL_DIR);
    list_installed_from_dir(dir).unwrap_or_else(|| query_pacman(&["-Qq"]))
}

/// Builds a stamp from the count and newest mtime of `*.db` files.
pub fn sync_db_stamp(sync_dir: &Path) -> Option<String> {
    let mut count = 0usize;
    let mut max: Option<(u64, u32)> = None;
    for entry in fs::read_dir(sync_dir).ok()?.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("db") {
            continue;
        }
        let Ok(meta) = fs::metadata(&path) else { continue };
        let Ok(modified) = meta.modified() else { continue };
        if !meta.is_file() {
            continue;
        }
        let elapsed = modified.duration_since(UNIX_EPOCH).unwrap_or_default();
        let ts = (elapsed.as_secs(), elapsed.subsec_nanos());
        count += 1;
        if max.is_none_or(|current| ts > current) {
            max = Some(ts);
        }
    }
    let (secs, nanos) = max?;
    Some(format!("# stamp:{count}:{secs}:{nanos}"))
}

/// Reads a cached repo package list, or queries and refreshes the cache.
pub fn list_repo_from_cache_or_query<F>(
    sync_dir: &Path,
    cache_file: Option<&Path>,
    query_fn: F,
) -> Vec<String>
where
    F: FnOnce() -> Vec<String>,
{
    let stamp = sync_db_stamp(sync_dir);
    if let (Some(stamp), Some(cache_file)) = (stamp.as_deref(), cache_file) {
        if let Ok(content) = fs::read_to_string(cache_file) {
            let mut lines = content.lines();
            if lines.next() == Some(stamp) {
                return lines.filter(|l| !l.is_empty()).map(ToOwned::to_owned).collect();
            }
        }
    }
    let mut items = query_fn();
    items.sort();
    items.dedup();
    if let (Some(stamp), Some(cache_file)) = (stamp.as_deref(), cache_file) {
        write_cache(cache_file, stamp, &items);
    }
    items
}

fn write_cache(cache_file: &Path, stamp: &str, items: &[String]) {
    let Some(parent) = cache_file.parent() else { return };
    if !parent.as_os_str().is_empty() {
        let _ = fs::create_dir_all(parent);
    }
    let cap = stamp.len() + 1 + items.iter().map(|s| s.len() + 1).sum::<usize>();
    let mut content = String::with_capacity(cap);
    content.push_str(stamp);
    content.push('\n');
    for item in items {
        content.push_str(item);
        content.push('\n');
    }
    static NEXT_TMP: AtomicU64 = AtomicU64::new(0);
    let seq = NEXT_TMP.fetch_add(1, Ordering::Relaxed);
    let mut tmp_name = OsString::from(cache_file.as_os_str());
    tmp_name.push(format!(".tmp.{}.{}", std::process::id(), seq));
    let tmp_path = PathBuf::from(tmp_name);
    if fs::write(&tmp_path, content).is_ok() {
        if fs::rename(&tmp_path, cache_file).is_err() {
            let _ = fs::remove_file(&tmp_path);
        }
    } else {
        let _ = fs::remove_file(&tmp_path);
    }
}

/// Default path for the cached repository package list.
pub fn default_repo_cache_path() -> Option<PathBuf> {
    dirs::cache_dir().map(|dir| dir.join("pako").join("repo-packages.txt"))
}

/// Lists repository package names, using the cache when fresh.
pub fn list_repo() -> Vec<String> {
    let cache = default_repo_cache_path();
    let dir = Path::new(PACMAN_SYNC_DIR);
    list_repo_from_cache_or_query(dir, cache.as_deref(), || query_pacman(&["-Slq"]))
}

/// Returns installed packages that are not present in the repo list.
pub fn compute_foreign(installed: &[String], repo: &[String]) -> Vec<String> {
    let repo_set: HashSet<&str> = repo.iter().map(String::as_str).collect();
    installed.iter().filter(|p| !repo_set.contains(p.as_str())).cloned().collect()
}

/// Lists foreign packages, falling back to `pacman -Qmq`.
pub fn list_foreign() -> Vec<String> {
    let installed = list_installed();
    let repo = list_repo();
    if repo.is_empty() {
        query_pacman(&["-Qmq"])
    } else {
        compute_foreign(&installed, &repo)
    }
}

/// Lists all installed and repository package names, sorted and deduplicated.
pub fn list_all() -> Vec<String> {
    let mut items = list_installed();
    items.extend(list_repo());
    items.sort();
    items.dedup();
    items
}

/// Filters items by prefix, trying case-sensitive first then ASCII-insensitive.
pub fn filter_prefix(items: Vec<String>, prefix: &str) -> Vec<String> {
    if prefix.is_empty() {
        return items;
    }
    let exact: Vec<String> = items.iter().filter(|i| i.starts_with(prefix)).cloned().collect();
    if !exact.is_empty() {
        return exact;
    }
    let lowered = prefix.to_ascii_lowercase();
    items.into_iter().filter(|i| i.to_ascii_lowercase().starts_with(&lowered)).collect()
}

/// Lists hook names loaded from the given paths.
pub fn list_hooks_from_paths(paths: &crate::hooks::HookPaths) -> Vec<String> {
    let engine = crate::hooks::HookEngine::load(paths);
    engine.specs().iter().map(|s| s.name.clone()).collect()
}

/// Lists hook names from the resolved configuration paths.
pub fn list_hooks() -> Vec<String> {
    let config = crate::config::AppConfig::load().unwrap_or_default().merge_hook_overrides(false);
    match crate::hooks::HookEngine::discover_paths(&config) {
        Some(paths) => list_hooks_from_paths(&paths),
        None => Vec::new(),
    }
}

/// Returns completion candidates for a provider kind and prefix.
pub fn complete_kind(kind: &str, prefix: &str) -> Vec<String> {
    match kind {
        "installed" => filter_prefix(list_installed(), prefix),
        "repo" => filter_prefix(list_repo(), prefix),
        "foreign" => filter_prefix(list_foreign(), prefix),
        "all" => filter_prefix(list_all(), prefix),
        "backend" => filter_prefix(vec!["auto".into(), "paru".into(), "yay".into(), "pacman".into()], prefix),
        "lang" => filter_prefix(vec!["auto".into(), "en".into(), "zh".into()], prefix),
        "subcommands" => filter_prefix(TOP_LEVEL_SUBCOMMANDS.iter().map(|s| (*s).to_string()).collect(), prefix),
        "store-subcommands" => filter_prefix(vec!["prune".into(), "status".into()], prefix),
        "hook-subcommands" => {
            filter_prefix(vec!["list".into(), "check".into(), "run".into(), "init".into()], prefix)
        }
        "hooks" => filter_prefix(list_hooks(), prefix),
        "hook-events" => filter_prefix(HOOK_EVENTS.iter().map(|s| (*s).to_string()).collect(), prefix),
        _ => Vec::new(),
    }
}

fn query_pacman(args: &[&str]) -> Vec<String> {
    let Ok(output) = Command::new("pacman")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
    else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}
