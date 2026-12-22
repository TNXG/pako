use std::ffi::OsString;

use pako::cli::HistoryAction;
use pako::commands::outdated::OutdatedStatus;
use pako::commands::{history, list, outdated, prune, store};
use pako::executor::CapturedOutput;

fn sample_log() -> &'static str {
    "\
[2026-12-20T10:15:30+0800] [ALPM] installed ripgrep (14.1.1-1)
[2026-12-20T10:16:00+0800] [ALPM] upgraded neovim (0.10.1-1 -> 0.10.2-1)
[2026-12-20T10:17:00+0800] [ALPM] removed firefox (133.0-1)
[2026-12-20T10:18:00+0800] [PACMAN] Running 'pacman -Syu'
[2026-12-20T10:18:01+0800] [ALPM-SCRIPTLET] some script output
[2026-12-20T10:18:02+0800] [ALPM] transaction started
[2026-12-20T10:18:03+0800] [ALPM] transaction completed
[2026-12-20T10:18:04+0800] [ALPM] warning: something odd
[2026-12-20T10:18:05+0800] [ALPM] reinstalled bash (5.2-1)
[2026-12-20T10:18:06+0800] [ALPM] installed
malformed line without brackets
"
}

#[test]
fn history_parses_installed_upgraded_and_removed() {
    let entries = history::parse_history_lines(sample_log(), HistoryAction::All, None, 100);
    assert_eq!(entries.len(), 3);

    assert_eq!(
        entries[0],
        history::HistoryEntry {
            timestamp: "2026-12-20T10:15:30+0800".to_string(),
            action: HistoryAction::Installed,
            package: "ripgrep".to_string(),
            details: "14.1.1-1".to_string(),
        }
    );
    assert_eq!(
        entries[1],
        history::HistoryEntry {
            timestamp: "2026-12-20T10:16:00+0800".to_string(),
            action: HistoryAction::Upgraded,
            package: "neovim".to_string(),
            details: "0.10.1-1 -> 0.10.2-1".to_string(),
        }
    );
    assert_eq!(
        entries[2],
        history::HistoryEntry {
            timestamp: "2026-12-20T10:17:00+0800".to_string(),
            action: HistoryAction::Removed,
            package: "firefox".to_string(),
            details: "133.0-1".to_string(),
        }
    );
}

#[test]
fn history_ignores_non_alpm_transactions_and_malformed_lines() {
    let log = sample_log();
    let all = history::parse_history_lines(log, HistoryAction::All, None, 100);
    assert!(all.iter().all(|e| e.package != "some"));
    assert!(all.iter().all(|e| e.package != "transaction"));
    assert!(all.iter().all(|e| e.package != "bash"));
    assert!(all.iter().all(|e| e.package != "warning:"));
    assert_eq!(all.len(), 3);
}

#[test]
fn history_filters_by_action() {
    let log = sample_log();
    let installed = history::parse_history_lines(log, HistoryAction::Installed, None, 100);
    assert_eq!(installed.len(), 1);
    assert_eq!(installed[0].package, "ripgrep");

    let upgraded = history::parse_history_lines(log, HistoryAction::Upgraded, None, 100);
    assert_eq!(upgraded.len(), 1);
    assert_eq!(upgraded[0].package, "neovim");

    let removed = history::parse_history_lines(log, HistoryAction::Removed, None, 100);
    assert_eq!(removed.len(), 1);
    assert_eq!(removed[0].package, "firefox");
}

#[test]
fn history_filters_package_names_case_insensitively() {
    let log = sample_log();
    let rip = history::parse_history_lines(log, HistoryAction::All, Some("RIP"), 100);
    assert_eq!(rip.len(), 1);
    assert_eq!(rip[0].package, "ripgrep");

    let neo = history::parse_history_lines(log, HistoryAction::All, Some("neo"), 100);
    assert_eq!(neo.len(), 1);
    assert_eq!(neo[0].package, "neovim");

    let none = history::parse_history_lines(log, HistoryAction::All, Some("zzz"), 100);
    assert!(none.is_empty());
}

#[test]
fn history_limit_returns_last_entries_and_zero_is_empty() {
    let log = sample_log();
    let last_one = history::parse_history_lines(log, HistoryAction::All, None, 1);
    assert_eq!(last_one.len(), 1);
    assert_eq!(last_one[0].package, "firefox");

    let last_two = history::parse_history_lines(log, HistoryAction::All, None, 2);
    let packages: Vec<&str> = last_two.iter().map(|e| e.package.as_str()).collect();
    assert_eq!(packages, vec!["neovim", "firefox"]);

    let none = history::parse_history_lines(log, HistoryAction::All, None, 0);
    assert!(none.is_empty());

    let all = history::parse_history_lines(log, HistoryAction::All, None, 50);
    assert_eq!(all.len(), 3);
}

#[test]
fn filter_lines_is_case_insensitive_and_skips_blank_lines() {
    let output = "ripgrep 14.1.1-1\n\n   \nneovim 0.10.2-1\nFirefox 133.0-1\n";

    assert_eq!(
        list::filter_lines(output, "RIP"),
        vec!["ripgrep 14.1.1-1".to_string()]
    );
    assert_eq!(
        list::filter_lines(output, "neo"),
        vec!["neovim 0.10.2-1".to_string()]
    );
    assert_eq!(
        list::filter_lines(output, "r"),
        vec![
            "ripgrep 14.1.1-1".to_string(),
            "Firefox 133.0-1".to_string()
        ]
    );
    assert!(list::filter_lines(output, "does-not-exist").is_empty());
    assert_eq!(list::filter_lines(output, "").len(), 3);
}

fn captured(exit_code: i32, stdout: &str, stderr: &str) -> CapturedOutput {
    CapturedOutput {
        exit_code,
        stdout: stdout.to_string(),
        stderr: stderr.to_string(),
    }
}

#[test]
fn classify_outdated_empty_exit_one_is_up_to_date() {
    let out = captured(1, "", "");
    assert_eq!(outdated::classify_outdated(&out), OutdatedStatus::UpToDate);

    let out_ws = captured(1, "  \n", "  ");
    assert_eq!(
        outdated::classify_outdated(&out_ws),
        OutdatedStatus::UpToDate
    );
}

#[test]
fn classify_outdated_exit_one_with_stderr_is_error() {
    let err = "error: failed to synchronize all databases";
    let out = captured(1, "", err);
    assert_eq!(
        outdated::classify_outdated(&out),
        OutdatedStatus::Error {
            code: 1,
            stderr: err.to_string(),
        }
    );
}

#[test]
fn classify_outdated_other_codes_are_errors() {
    let out = captured(2, "", "");
    assert_eq!(
        outdated::classify_outdated(&out),
        OutdatedStatus::Error {
            code: 2,
            stderr: String::new(),
        }
    );
}

#[test]
fn classify_outdated_exit_zero_with_stdout_is_updates_available() {
    let stdout = "ripgrep 14.1.1-1 -> 14.1.2-1\n";
    let out = captured(0, stdout, "");
    assert_eq!(
        outdated::classify_outdated(&out),
        OutdatedStatus::UpdatesAvailable(stdout.to_string())
    );
}

#[test]
fn classify_outdated_exit_zero_with_empty_stdout_is_up_to_date() {
    let out = captured(0, "", "");
    assert_eq!(outdated::classify_outdated(&out), OutdatedStatus::UpToDate);

    let ws = captured(0, " \n\t\n", "");
    assert_eq!(outdated::classify_outdated(&ws), OutdatedStatus::UpToDate);
}

#[test]
fn parse_orphans_handles_empty_and_whitespace() {
    assert!(prune::parse_orphans("").is_empty());
    assert!(prune::parse_orphans("   \n\t\n").is_empty());
}

#[test]
fn parse_orphans_trims_package_lines() {
    let parsed = prune::parse_orphans("  pkg-one  \n\n\tpkg-two\t\n   \npkg-three\n");
    assert_eq!(
        parsed,
        vec![
            OsString::from("pkg-one"),
            OsString::from("pkg-two"),
            OsString::from("pkg-three"),
        ]
    );
}

fn has_digit(s: &str) -> bool {
    s.chars().any(|c| c.is_ascii_digit())
}

#[test]
fn format_bytes_uses_expected_unit_prefixes() {
    let zero = store::format_bytes(0);
    assert!(zero.contains('B'), "zero should contain B: {zero}");
    assert!(has_digit(&zero), "zero should contain a digit: {zero}");

    let bytes = store::format_bytes(512);
    assert!(bytes.contains('B'), "512 should contain B: {bytes}");
    assert!(has_digit(&bytes), "512 should contain a digit: {bytes}");

    let kb = store::format_bytes(1024);
    assert!(kb.contains('K'), "1024 should contain K: {kb}");
    assert!(has_digit(&kb), "1024 should contain a digit: {kb}");

    let mb = store::format_bytes(1024 * 1024);
    assert!(mb.contains('M'), "1 MiB should contain M: {mb}");
    assert!(has_digit(&mb), "1 MiB should contain a digit: {mb}");

    let gb = store::format_bytes(1024 * 1024 * 1024);
    assert!(gb.contains('G'), "1 GiB should contain G: {gb}");
    assert!(has_digit(&gb), "1 GiB should contain a digit: {gb}");

    assert_ne!(bytes, kb);
    assert_ne!(kb, mb);
    assert_ne!(mb, gb);
}
