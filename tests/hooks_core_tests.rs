use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use pako::hooks::{
    collect_elf_files, evaluate_trigger, expand_tilde, glob_match, is_elf_file, parse_ldd_missing,
    parse_transaction_diff, BrokenBinary, HookErrorPolicy, HookEvent, HookMatchMode, HookSpec,
    PacmanLogSnapshot, PackageChange, PackageVersionChange, TransactionDiff,
};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("pako-hooks-core-{tag}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    fn path(&self) -> &Path { &self.0 }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn spec(events: Vec<HookEvent>) -> HookSpec {
    HookSpec {
        name: "t".into(), description: None, source: PathBuf::from("/tmp/t.lua"), priority: false,
        events, packages: vec![], watch_libs: vec![], match_mode: HookMatchMode::Any,
        on_error: None, run_on_failure: false, enabled: true,
    }
}

fn broken(path: &str, lib: &str) -> Vec<BrokenBinary> {
    vec![BrokenBinary { binary: PathBuf::from(path), missing: vec![lib.into()] }]
}

#[test]
fn hook_event_parse_round_trip_and_classification() {
    let all = [
        HookEvent::PreUpgrade, HookEvent::PostUpgrade, HookEvent::PreAdd, HookEvent::PostAdd,
        HookEvent::PreUpdate, HookEvent::PostUpdate, HookEvent::PreRemove, HookEvent::PostRemove,
        HookEvent::PrePrune, HookEvent::PostPrune, HookEvent::PreSync, HookEvent::PostSync,
        HookEvent::PreRaw, HookEvent::PostRaw,
    ];
    for event in all {
        let raw = event.as_str();
        assert_eq!(HookEvent::parse(raw), Some(event));
        assert_eq!(HookEvent::parse(&format!(" {raw} ")), Some(event));
        assert_ne!(event.is_pre(), event.is_post());
        assert_eq!(event.command_name(), raw.split_once('_').unwrap().1);
    }
    assert_eq!(HookEvent::PreUpgrade.command_name(), "upgrade");
    assert_eq!(HookEvent::PostRaw.command_name(), "raw");
    assert_eq!(HookEvent::parse("bogus"), None);
    assert_eq!(HookEvent::parse(""), None);
}

#[test]
fn match_mode_and_error_policy_parse() {
    assert_eq!(HookMatchMode::default(), HookMatchMode::Any);
    for (mode, raw) in [(HookMatchMode::Any, "any"), (HookMatchMode::All, "all"), (HookMatchMode::Always, "always")] {
        assert_eq!(HookMatchMode::parse(raw), Some(mode));
        assert_eq!(HookMatchMode::parse(&format!(" {raw} ")), Some(mode));
        assert_eq!(mode.as_str(), raw);
    }
    assert_eq!(HookMatchMode::parse("none"), None);
    for (policy, raw) in [(HookErrorPolicy::Warn, "warn"), (HookErrorPolicy::Abort, "abort")] {
        assert_eq!(HookErrorPolicy::parse(raw), Some(policy));
        assert_eq!(policy.as_str(), raw);
    }
    assert_eq!(HookErrorPolicy::parse("ignore"), None);
    let s = spec(vec![HookEvent::PreUpgrade, HookEvent::PostUpgrade]);
    assert_eq!(s.effective_error_policy(HookEvent::PreUpgrade), HookErrorPolicy::Abort);
    assert_eq!(s.effective_error_policy(HookEvent::PostUpgrade), HookErrorPolicy::Warn);
    let mut explicit = spec(vec![]);
    explicit.on_error = Some(HookErrorPolicy::Warn);
    assert_eq!(explicit.effective_error_policy(HookEvent::PreUpgrade), HookErrorPolicy::Warn);
    explicit.on_error = Some(HookErrorPolicy::Abort);
    assert_eq!(explicit.effective_error_policy(HookEvent::PostUpgrade), HookErrorPolicy::Abort);
}

#[test]
fn glob_match_handles_wildcards_and_edges() {
    assert!(glob_match("pacman", "pacman"));
    assert!(!glob_match("pacman", "pacman-git"));
    assert!(glob_match("*", ""));
    assert!(glob_match("*", "anything"));
    assert!(glob_match("foo*", "foo"));
    assert!(glob_match("foo*", "foobar"));
    assert!(glob_match("*bar", "foobar"));
    assert!(glob_match("foo*bar", "foobazbar"));
    assert!(glob_match("*a*b*c*", "xxaxxbxxcxx"));
    assert!(glob_match("a*b*c", "abc"));
    assert!(glob_match("", ""));
    assert!(!glob_match("", "x"));
    assert!(glob_match("lib?o", "liboo"));
    assert!(!glob_match("lib?o", "libo"));
    assert!(!glob_match("a?c", "abbc"));
    assert!(!glob_match("foo*bar", "foobaz"));
    assert!(!glob_match("foo", "fo"));
    assert!(glob_match("a*b*c*d", "a1b2c3d"));
    assert!(!glob_match("a*b*c*d", "a1b2c3"));
    assert!(glob_match("**", "whatever"));
}

#[test]
fn expand_tilde_uses_home_dir() {
    let home = dirs::home_dir().expect("home dir");
    assert_eq!(expand_tilde("~"), home);
    assert_eq!(expand_tilde("~/hooks/x.lua"), home.join("hooks/x.lua"));
    assert_eq!(expand_tilde("/usr/bin"), PathBuf::from("/usr/bin"));
    assert_eq!(expand_tilde("relative/path"), PathBuf::from("relative/path"));
    assert_eq!(expand_tilde("~other/file"), PathBuf::from("~other/file"));
}

#[test]
fn parse_transaction_diff_parses_all_actions_and_ignores_noise() {
    let content = "\
[2024-01-01 10:00] [PACMAN] Running 'pacman -Syu'
[2024-01-01 10:00] [ALPM] installed newpkg (1.0-1)
[2024-01-01 10:00] [ALPM] upgraded oldpkg (1.0-1 -> 2.0-1)
[2024-01-01 10:00] [ALPM] downgraded downpkg (3.0-1 -> 2.0-1)
[2024-01-01 10:00] [ALPM] removed gone (0.5-1)
[2024-01-01 10:00] [ALPM-SCRIPTLET] some script output
[2024-01-01 10:00] [ALPM] reinstalled newpkg (1.0-1)
[2024-01-01 10:00] [ALPM] upgraded broken (1.0)
[2024-01-01 10:00] [ALPM] installed badversion not-parens
no timestamp at all
";
    let diff = parse_transaction_diff(content);
    assert_eq!(diff.installed, vec![PackageChange { name: "newpkg".into(), version: "1.0-1".into() }]);
    assert_eq!(diff.removed, vec![PackageChange { name: "gone".into(), version: "0.5-1".into() }]);
    assert_eq!(diff.upgraded, vec![PackageVersionChange {
        name: "oldpkg".into(), old_version: "1.0-1".into(), new_version: "2.0-1".into()
    }]);
    assert_eq!(diff.downgraded, vec![PackageVersionChange {
        name: "downpkg".into(), old_version: "3.0-1".into(), new_version: "2.0-1".into()
    }]);
}

#[test]
fn transaction_diff_helpers_and_patterns() {
    let diff = TransactionDiff {
        installed: vec![PackageChange { name: "foo".into(), version: "1".into() }],
        upgraded: vec![PackageVersionChange { name: "bar".into(), old_version: "1".into(), new_version: "2".into() }],
        downgraded: vec![PackageVersionChange { name: "baz".into(), old_version: "4".into(), new_version: "3".into() }],
        removed: vec![PackageChange { name: "bar".into(), version: "1".into() }],
    };
    assert_eq!(diff.changed_names(), vec!["foo", "bar", "baz"]);
    assert!(diff.has_changed("f*") && diff.has_changed("b*") && !diff.has_changed("z*"));
    assert!(diff.has_installed("foo") && !diff.has_installed("bar"));
    assert!(diff.has_upgraded("bar") && !diff.has_upgraded("foo"));
    assert!(diff.has_downgraded("baz") && diff.has_removed("bar") && !diff.has_removed("foo"));
}

#[test]
fn log_snapshot_append_unchanged_truncation_and_missing_file() {
    let tmp = TempDir::new("append");
    let log = tmp.path().join("pacman.log");
    fs::write(&log, "[2024-01-01] [ALPM] upgraded a (1 -> 2)\n").unwrap();
    let snap = PacmanLogSnapshot::capture(&log);
    assert_eq!(snap.diff_since(), TransactionDiff::default());
    fs::write(&log, "[2024-01-01] [ALPM] upgraded a (1 -> 2)\n[2024-01-01] [ALPM] installed b (1.0-1)\n").unwrap();
    let diff = snap.diff_since();
    assert_eq!(diff.installed, vec![PackageChange { name: "b".into(), version: "1.0-1".into() }]);
    assert!(diff.upgraded.is_empty());
    fs::write(&log, "[2024] [ALPM] removed oldverylongpackagename (1.0-1)\n").unwrap();
    let snap = PacmanLogSnapshot::capture(&log);
    fs::write(&log, "[2024] [ALPM] removed x (1)\n").unwrap();
    assert_eq!(snap.diff_since().removed, vec![PackageChange { name: "x".into(), version: "1".into() }]);

    let missing = tmp.path().join("absent.log");
    let snap = PacmanLogSnapshot::capture(&missing);
    assert_eq!(snap.diff_since(), TransactionDiff::default());
    fs::write(&missing, "[2024] [ALPM] installed y (1)\n").unwrap();
    assert_eq!(snap.diff_since().installed.len(), 1);
    fs::remove_file(&missing).unwrap();
    assert_eq!(snap.diff_since(), TransactionDiff::default());
}

#[test]
fn elf_detection_and_collection() {
    let tmp = TempDir::new("elf");
    let bin = tmp.path().join("tool");
    fs::write(&bin, b"\x7fELFrest").unwrap();
    let text = tmp.path().join("notes.txt");
    fs::write(&text, b"plain text").unwrap();
    let short = tmp.path().join("short");
    fs::write(&short, b"\x7fEL").unwrap();
    let nested_dir = tmp.path().join("nested");
    fs::create_dir_all(&nested_dir).unwrap();
    let nested = nested_dir.join("lib.so");
    fs::write(&nested, b"\x7fELFdata").unwrap();
    fs::write(nested_dir.join("readme"), b"nope").unwrap();

    assert!(is_elf_file(&bin));
    assert!(!is_elf_file(&text));
    assert!(!is_elf_file(&short));
    assert!(!is_elf_file(&tmp.path().join("missing")));
    assert!(!is_elf_file(tmp.path()));

    let found = collect_elf_files(&[
        bin.to_string_lossy().into_owned(),
        nested_dir.to_string_lossy().into_owned(),
        text.to_string_lossy().into_owned(),
        tmp.path().join("missing").to_string_lossy().into_owned(),
    ]);
    let mut expected = vec![fs::canonicalize(&bin).unwrap(), fs::canonicalize(&nested).unwrap()];
    expected.sort();
    assert_eq!(found, expected);
}

#[test]
fn parse_ldd_missing_extracts_and_dedups() {
    let output = "\
\tlinux-vdso.so.1 (0x00007fff)
\tlibfoo.so.1 => /usr/lib/libfoo.so.1 (0x00007f)
\tlibbar.so.2 => not found
\tlibbaz.so => not found
\tlibbar.so.2 => not found
\tlibqux.so.3 => /usr/lib/libqux.so.3 (0x00007f)
";
    assert_eq!(parse_ldd_missing(output), vec!["libbar.so.2", "libbaz.so"]);
    assert!(parse_ldd_missing("").is_empty());
    assert!(parse_ldd_missing("\tnot a dynamic executable\n").is_empty());
    assert!(parse_ldd_missing("\tlibfoo.so => /usr/lib/libfoo.so (0x0)\n").is_empty());
}

#[test]
fn evaluate_trigger_enabled_pre_post_packages_libs_and_match_modes() {
    let diff = TransactionDiff::default();
    let s = spec(vec![HookEvent::PostUpgrade]);
    assert!(evaluate_trigger(&s, HookEvent::PostUpgrade, &diff, &[]));
    assert!(!evaluate_trigger(&s, HookEvent::PostAdd, &diff, &[]));
    let mut disabled = s.clone();
    disabled.enabled = false;
    assert!(!evaluate_trigger(&disabled, HookEvent::PostUpgrade, &diff, &[]));
    let diff = TransactionDiff::default();
    let pre = spec(vec![HookEvent::PreUpgrade]);
    assert!(evaluate_trigger(&pre, HookEvent::PreUpgrade, &diff, &[]));
    let mut watching = pre.clone();
    watching.watch_libs = vec!["/usr/bin/x".into()];
    assert!(!evaluate_trigger(&watching, HookEvent::PreUpgrade, &diff, &[]));
    assert!(evaluate_trigger(&watching, HookEvent::PreUpgrade, &diff, &broken("/usr/bin/x", "libx.so")));
    let mut always = watching.clone();
    always.match_mode = HookMatchMode::Always;
    assert!(evaluate_trigger(&always, HookEvent::PreUpgrade, &diff, &[]));

    let mut diff = TransactionDiff::default();
    diff.installed.push(PackageChange { name: "foo".into(), version: "1".into() });
    let broken = broken("/bin/y", "liby.so");
    let post = spec(vec![HookEvent::PostUpgrade]);

    let mut pkg_only = post.clone();
    pkg_only.packages = vec!["f*".into()];
    assert!(evaluate_trigger(&pkg_only, HookEvent::PostUpgrade, &diff, &[]));
    assert!(!evaluate_trigger(&pkg_only, HookEvent::PostUpgrade, &TransactionDiff::default(), &[]));

    let mut libs_only = post.clone();
    libs_only.watch_libs = vec!["/bin/y".into()];
    assert!(evaluate_trigger(&libs_only, HookEvent::PostUpgrade, &diff, &broken));
    assert!(!evaluate_trigger(&libs_only, HookEvent::PostUpgrade, &diff, &[]));

    let mut both = post.clone();
    both.packages = vec!["f*".into()];
    both.watch_libs = vec!["/bin/y".into()];
    assert!(evaluate_trigger(&both, HookEvent::PostUpgrade, &TransactionDiff::default(), &broken));
    assert!(evaluate_trigger(&both, HookEvent::PostUpgrade, &diff, &[]));
    assert!(!evaluate_trigger(&both, HookEvent::PostUpgrade, &TransactionDiff::default(), &[]));
    both.match_mode = HookMatchMode::All;
    assert!(evaluate_trigger(&both, HookEvent::PostUpgrade, &diff, &broken));
    both.match_mode = HookMatchMode::Always;
    assert!(evaluate_trigger(&both, HookEvent::PostUpgrade, &TransactionDiff::default(), &[]));
}
