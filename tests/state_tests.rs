use std::io::Cursor;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use clap::Parser;

use pako::cli::{Cli, Commands};
use pako::i18n::{catalog, set_locale, Locale};
use pako::state::{
    command_requires_remote_guard, prompt_confirm, SyncState,
};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "pako-state-test-{tag}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn parse_cmd(args: &[&str]) -> Commands {
    let mut full = vec!["pako"];
    full.extend_from_slice(args);
    Cli::try_parse_from(full).expect("parse").command
}

fn guard_for(args: &[&str]) -> bool {
    command_requires_remote_guard(&parse_cmd(args))
}

#[test]
fn save_and_load_round_trip_in_nested_dir() {
    let dir = temp_dir("roundtrip");
    let path = dir.join("nested").join("state.toml");

    let mut state = SyncState::default();
    state.mark_synced(111);
    state.mark_upgraded(222);
    state.save_to(&path).unwrap();

    let loaded = SyncState::load_from(&path);
    assert_eq!(loaded, state);
    assert!(!loaded.sync_pending_upgrade);
    assert_eq!(loaded.last_sync_unix, Some(111));
    assert_eq!(loaded.last_upgrade_unix, Some(222));

    let text = std::fs::read_to_string(&path).unwrap();
    let parsed: SyncState = toml::from_str(&text).unwrap();
    assert_eq!(parsed, state);

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn load_missing_or_corrupt_returns_default() {
    let dir = temp_dir("missing");
    assert_eq!(SyncState::load_from(&dir.join("absent.toml")), SyncState::default());

    let corrupt = dir.join("corrupt.toml");
    std::fs::write(&corrupt, "this is not = [valid toml").unwrap();
    assert_eq!(SyncState::load_from(&corrupt), SyncState::default());

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn mark_synced_and_mark_upgraded_transitions() {
    let mut state = SyncState::default();
    assert!(!state.sync_pending_upgrade);
    assert_eq!(state.last_sync_unix, None);
    assert_eq!(state.last_upgrade_unix, None);

    state.mark_synced(1000);
    assert!(state.sync_pending_upgrade);
    assert_eq!(state.last_sync_unix, Some(1000));
    assert_eq!(state.last_upgrade_unix, None);

    state.mark_upgraded(2000);
    assert!(!state.sync_pending_upgrade);
    assert_eq!(state.last_sync_unix, Some(1000));
    assert_eq!(state.last_upgrade_unix, Some(2000));

    // Another sync re-arms the guard without losing upgrade history.
    state.mark_synced(3000);
    assert!(state.sync_pending_upgrade);
    assert_eq!(state.last_sync_unix, Some(3000));
    assert_eq!(state.last_upgrade_unix, Some(2000));
}

#[test]
fn prompt_confirm_accepts_affirmatives() {
    set_locale(Locale::En);
    for input in ["y\n", "Y\n", "yes\n", "YES\n", "YeS\n", " y \n", "yes\r\n"] {
        let mut reader = Cursor::new(input.as_bytes());
        let mut out = Vec::new();
        let confirmed = prompt_confirm(&mut reader, &mut out).unwrap();
        assert!(confirmed, "expected {input:?} to be accepted");
    }
}

#[test]
fn prompt_confirm_rejects_negative_empty_eof_and_whitespace() {
    set_locale(Locale::En);
    for input in ["n\n", "N\n", "no\n", "\n", "", "   \n", "\t\n", "yep\n", "yes please\n"] {
        let mut reader = Cursor::new(input.as_bytes());
        let mut out = Vec::new();
        let confirmed = prompt_confirm(&mut reader, &mut out).unwrap();
        assert!(!confirmed, "expected {input:?} to be rejected");
    }
}

#[test]
fn prompt_confirm_writes_warning_and_prompt() {
    set_locale(Locale::En);
    let cat = catalog();
    let mut reader = Cursor::new(b"y\n".as_slice());
    let mut out = Vec::new();
    assert!(prompt_confirm(&mut reader, &mut out).unwrap());
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains(cat.warn_prefix));
    assert!(text.contains(cat.guard_dirty_warn));
    assert!(text.contains(cat.guard_confirm_prompt));
}

#[test]
fn remote_guard_applies_to_add_update_sync_upgrade() {
    assert!(guard_for(&["add", "ripgrep"]));
    assert!(guard_for(&["add", "--aur", "spotify"]));
    assert!(guard_for(&["update", "--aur", "spotify"]));
    assert!(!guard_for(&["update", "ripgrep"]));
    assert!(!guard_for(&["update", "--refresh", "ripgrep"]));
    assert!(!guard_for(&["upgrade"]));
    assert!(!guard_for(&["up"]));
    assert!(!guard_for(&["sync"]));
    assert!(!guard_for(&["sync", "--files"]));
}

#[test]
fn remote_guard_applies_to_remote_queries_only() {
    assert!(guard_for(&["search", "ripgrep"]));
    assert!(guard_for(&["search", "--aur", "ripgrep"]));
    assert!(!guard_for(&["search", "--local", "ripgrep"]));

    assert!(guard_for(&["info", "ripgrep"]));
    assert!(guard_for(&["info", "--remote", "ripgrep"]));
    assert!(!guard_for(&["info", "--local", "ripgrep"]));

    assert!(guard_for(&["files", "--remote", "ripgrep"]));
    assert!(!guard_for(&["files", "ripgrep"]));

    assert!(guard_for(&["which", "--remote", "/usr/bin/rg"]));
    assert!(!guard_for(&["which", "/usr/bin/rg"]));
}

#[test]
fn remote_guard_handles_raw_operations() {
    assert!(guard_for(&["raw", "-S", "ripgrep"]));
    assert!(guard_for(&["raw", "-Sy"]));
    assert!(guard_for(&["raw", "-U", "pkg.pkg.tar.zst"]));
    assert!(guard_for(&["raw", "-Fy"]));
    assert!(!guard_for(&["raw", "-Syu"]));
    assert!(!guard_for(&["raw", "-S", "--sysupgrade"]));
    assert!(!guard_for(&["raw", "-Sc"]));
    assert!(!guard_for(&["raw", "-Scc"]));
    assert!(!guard_for(&["raw", "-Qs", "ripgrep"]));
}

#[test]
fn local_only_commands_never_require_remote_guard() {
    for args in [
        &["remove", "ripgrep"][..],
        &["list"][..],
        &["outdated"][..],
        &["graph", "ripgrep"][..],
        &["why", "ripgrep"][..],
        &["verify", "ripgrep"][..],
        &["history"][..],
        &["prune"][..],
        &["store", "status"][..],
        &["doctor"][..],
        &["completion", "bash"][..],
    ] {
        assert!(!guard_for(args), "expected {args:?} to be unguarded");
    }
}
