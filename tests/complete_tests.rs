use std::cell::Cell;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use clap::CommandFactory;
use clap_complete::Shell;
use pako::cli::Cli;
use pako::complete::generate_completion;
use pako::complete::provider;
use pako::hooks::HookPaths;
use pako::i18n::help::localize_command;
use pako::i18n::Locale;

fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "pako-complete-test-{tag}-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn completion_for(shell: Shell) -> String {
    let mut cmd = localize_command(Cli::command(), Locale::ZhCn);
    let mut out = Vec::new();
    generate_completion(shell, &mut cmd, &mut out).expect("generate completion");
    String::from_utf8(out).expect("completion script must be UTF-8")
}

fn syntax_check(program: &str, script: &str) {
    let mut child = match Command::new(program)
        .arg("-n")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return,
        Err(err) => panic!("failed to spawn {program}: {err}"),
    };
    child
        .stdin
        .take()
        .expect("piped stdin")
        .write_all(script.as_bytes())
        .expect("write completion script");
    let output = child.wait_with_output().expect("wait for syntax check");
    assert!(
        output.status.success(),
        "{program} -n failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn parse_local_pkg_name_handles_normal_multi_hyphen_and_invalid_names() {
    assert_eq!(provider::parse_local_pkg_name("neovim-0.10.2-1"), Some("neovim"));
    assert_eq!(
        provider::parse_local_pkg_name("linux-zen-headers-6.12.1.zen1-1"),
        Some("linux-zen-headers")
    );
    assert_eq!(provider::parse_local_pkg_name("ALPM_DB_VERSION"), None);
    assert_eq!(provider::parse_local_pkg_name("single"), None);
    assert_eq!(provider::parse_local_pkg_name(""), None);
}

#[test]
fn list_installed_from_dir_filters_sorts_and_deduplicates() {
    let dir = temp_dir("local");
    for name in [
        "zeta-1.0-1",
        "neovim-0.10.2-1",
        "neovim-0.10.1-1",
        "linux-zen-headers-6.12.1.zen1-1",
        "invalid-name",
    ] {
        std::fs::create_dir_all(dir.join(name)).unwrap();
    }
    std::fs::write(dir.join("ALPM_DB_VERSION"), b"9").unwrap();
    std::fs::write(dir.join("not-a-dir-1.0-1"), b"").unwrap();

    let installed = provider::list_installed_from_dir(&dir).expect("read local dir");
    assert_eq!(
        installed,
        vec!["linux-zen-headers", "neovim", "zeta"]
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn list_repo_from_cache_or_query_reuses_cache_until_db_changes() {
    let root = temp_dir("repo-cache");
    let sync = root.join("sync");
    std::fs::create_dir_all(&sync).unwrap();
    let db = sync.join("core.db");
    std::fs::write(&db, b"v1").unwrap();
    let cache = root.join("cache").join("repo-packages.txt");

    let calls = Cell::new(0);
    let first = provider::list_repo_from_cache_or_query(&sync, Some(&cache), || {
        calls.set(calls.get() + 1);
        vec![
            "zlib".to_string(),
            "neovim".to_string(),
            "neovim".to_string(),
            "bash".to_string(),
        ]
    });
    let expected = vec!["bash".to_string(), "neovim".to_string(), "zlib".to_string()];
    assert_eq!(first, expected);
    assert_eq!(calls.get(), 1);

    let stamp1 = provider::sync_db_stamp(&sync).expect("db stamp");
    let cached = std::fs::read_to_string(&cache).expect("cache file written");
    assert_eq!(cached.lines().next(), Some(stamp1.as_str()));
    assert_eq!(cached.lines().skip(1).collect::<Vec<_>>(), vec!["bash", "neovim", "zlib"]);

    let hits = Cell::new(0);
    let second = provider::list_repo_from_cache_or_query(&sync, Some(&cache), || {
        hits.set(hits.get() + 1);
        vec!["unexpected".to_string()]
    });
    assert_eq!(second, expected);
    assert_eq!(hits.get(), 0, "unchanged db must hit the cache");

    let old_mtime = std::fs::metadata(&db).unwrap().modified().unwrap();
    let db_file = std::fs::OpenOptions::new().write(true).open(&db).unwrap();
    db_file
        .set_modified(old_mtime + Duration::from_secs(10))
        .unwrap();
    drop(db_file);

    let refreshed = Cell::new(0);
    let third = provider::list_repo_from_cache_or_query(&sync, Some(&cache), || {
        refreshed.set(refreshed.get() + 1);
        vec!["ripgrep".to_string(), "fd".to_string()]
    });
    assert_eq!(third, vec!["fd".to_string(), "ripgrep".to_string()]);
    assert_eq!(refreshed.get(), 1, "changed db mtime must invalidate cache");

    let stamp2 = provider::sync_db_stamp(&sync).expect("db stamp");
    assert_ne!(stamp2, stamp1);
    let cached2 = std::fs::read_to_string(&cache).unwrap();
    assert_eq!(cached2.lines().next(), Some(stamp2.as_str()));
    assert_eq!(cached2.lines().skip(1).collect::<Vec<_>>(), vec!["fd", "ripgrep"]);
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn compute_foreign_returns_installed_packages_absent_from_repo() {
    let installed = vec![
        "bash".to_string(),
        "neovim".to_string(),
        "yay".to_string(),
        "zzz".to_string(),
    ];
    let repo = vec!["neovim".to_string(), "repo-only".to_string()];
    assert_eq!(
        provider::compute_foreign(&installed, &repo),
        vec!["bash".to_string(), "yay".to_string(), "zzz".to_string()]
    );
    assert_eq!(provider::compute_foreign(&installed, &[]), installed);
}

#[test]
fn filter_prefix_handles_empty_exact_case_and_case_insensitive_fallback() {
    let items = vec![
        "bash".to_string(),
        "Bash".to_string(),
        "bass".to_string(),
        "zlib".to_string(),
    ];
    assert_eq!(provider::filter_prefix(items.clone(), ""), items);
    assert_eq!(
        provider::filter_prefix(items.clone(), "ba"),
        vec!["bash".to_string(), "bass".to_string()]
    );
    assert_eq!(
        provider::filter_prefix(items, "BA"),
        vec!["bash".to_string(), "Bash".to_string(), "bass".to_string()]
    );
}

#[test]
fn complete_kind_supports_static_kinds_and_rejects_unknown_kinds() {
    assert_eq!(
        provider::complete_kind("backend", ""),
        vec!["auto", "paru", "yay", "pacman"]
    );
    assert_eq!(provider::complete_kind("lang", ""), vec!["auto", "en", "zh"]);

    let subcommands = provider::complete_kind("subcommands", "");
    for expected in ["add", "upgrade", "sync", "completion", "store", "hook"] {
        assert!(subcommands.iter().any(|item| item == expected), "missing {expected}");
    }
    assert_eq!(subcommands.len(), 21);
    assert!(!subcommands.iter().any(|item| item == "__complete"));

    assert_eq!(provider::complete_kind("store-subcommands", ""), vec!["prune", "status"]);
    assert_eq!(
        provider::complete_kind("hook-subcommands", ""),
        vec!["list", "check", "run", "init"]
    );
    assert!(provider::complete_kind("does-not-exist", "").is_empty());
}

#[test]
fn complete_kind_supports_hook_events() {
    assert_eq!(
        provider::complete_kind("hook-events", "post_"),
        vec!["post_upgrade", "post_add", "post_update", "post_remove", "post_prune", "post_sync", "post_raw"]
    );
    assert_eq!(provider::complete_kind("hook-events", "").len(), 14);
}

#[test]
fn list_hooks_from_paths_reads_priority_and_dir_scripts() {
    let dir = temp_dir("hooks");
    let paths = HookPaths {
        priority_file: dir.join("hooks.lua"),
        hooks_dir: dir.join("hooks"),
    };
    std::fs::create_dir_all(&paths.hooks_dir).unwrap();
    let hook = |name: &str, event: &str| {
        format!("pako.hook {{ name = '{name}', on = '{event}', run = function() end }}")
    };
    std::fs::write(&paths.priority_file, hook("caelestia-rebuild", "post_upgrade")).unwrap();
    std::fs::write(paths.hooks_dir.join("10-extra.lua"), hook("extra-hook", "post_add")).unwrap();
    assert_eq!(
        provider::list_hooks_from_paths(&paths),
        vec!["caelestia-rebuild", "extra-hook"]
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn zsh_completion_has_dynamic_helpers_and_syntax() {
    let zsh = completion_for(Shell::Zsh);
    for helper in [
        "_pako_complete_add",
        "_pako_complete_installed",
        "_pako_complete_update",
        "_pako_complete_info",
        "_pako_complete_files",
        "_pako_complete_which",
        "_pako_complete_backend",
        "_pako_complete_lang",
        "_pako_complete_help",
        "_pako_complete_hooks",
        "_pako_complete_hook_events",
    ] {
        assert!(zsh.contains(helper), "zsh completion missing {helper}:\n{zsh}");
    }
    assert!(!zsh.contains("(__complete)"), "zsh exposed __complete branch:\n{zsh}");
    assert!(!zsh.contains("__complete:"), "zsh exposed __complete command:\n{zsh}");
    syntax_check("zsh", &zsh);
}

#[test]
fn bash_completion_has_dynamic_wrapper_and_syntax() {
    let bash = completion_for(Shell::Bash);
    assert!(bash.contains("_pako_dynamic"), "bash completion missing _pako_dynamic:\n{bash}");
    assert!(bash.contains("pako __complete"), "bash completion missing dynamic query:\n{bash}");
    assert!(bash.contains("hook-events"), "bash completion missing hook-events:\n{bash}");
    assert!(bash.contains("pako __complete hooks"), "bash completion missing hooks query:\n{bash}");
    syntax_check("bash", &bash);
}

#[test]
fn fish_completion_has_dynamic_rules_and_using_subcommand() {
    let fish = completion_for(Shell::Fish);
    assert!(fish.contains("pako __complete"), "fish completion missing dynamic query:\n{fish}");
    assert!(fish.contains("pako __complete hooks"), "fish completion missing hooks query:\n{fish}");
    assert!(fish.contains("hook-events"), "fish completion missing hook-events:\n{fish}");
    assert!(fish.contains("__fish_pako_using_subcommand"), "fish completion missing subcommand helper:\n{fish}");
}

#[test]
fn root_help_hides_internal_complete_subcommand() {
    for locale in [Locale::En, Locale::ZhCn] {
        let mut cmd = localize_command(Cli::command(), locale);
        let help = cmd.render_help().to_string();
        assert!(!help.contains("__complete"), "root help exposed __complete:\n{help}");
    }
}
